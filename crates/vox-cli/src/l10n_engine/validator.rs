//! Parity validator for translated messages (placeholders, ICU, fullwidth brackets, flags, DNT).

use std::collections::{BTreeMap, BTreeSet};

use crate::l10n_engine::types::GlossaryV1;

/// Single validation issue returned by [`validate_translation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: &'static str,
    pub message: String,
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn has_fullwidth_wrapped_ident(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\u{FF5B}' {
            let mut j = i + 1;
            let mut saw_ident = false;
            while j < chars.len() && is_ident_char(chars[j]) {
                saw_ident = true;
                j += 1;
            }
            if saw_ident && j < chars.len() && chars[j] == '\u{FF5D}' {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn check_icu_braces_and_plural(text: &str, issues: &mut Vec<ValidationIssue>) {
    let mut depth: i32 = 0;
    let mut in_backtick = false;
    for ch in text.chars() {
        if ch == '`' {
            in_backtick = !in_backtick;
            continue;
        }
        if in_backtick {
            continue;
        }
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth < 0 {
                issues.push(ValidationIssue {
                    code: "icu_unbalanced",
                    message: "unexpected closing `}` in ICU expression".into(),
                });
                return;
            }
        }
    }
    if depth != 0 {
        issues.push(ValidationIssue {
            code: "icu_unbalanced",
            message: format!("unbalanced ICU braces (final depth {depth})"),
        });
        return;
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains(", plural,") || lower.contains(", select,") {
        let has_other = lower.match_indices("other").any(|(idx, _)| {
            let prev_ok = idx == 0 || !lower.as_bytes()[idx - 1].is_ascii_alphanumeric();
            let rest = lower[idx + "other".len()..].trim_start();
            prev_ok && rest.starts_with('{')
        });
        if !has_other {
            issues.push(ValidationIssue {
                code: "icu_missing_other",
                message: "ICU plural/select block is missing required `other {` branch".into(),
            });
        }
    }
}

fn extract_placeholders(text: &str) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_whitespace() {
                j += 1;
            }
            let start = j;
            while j < chars.len() && is_ident_char(chars[j]) {
                j += 1;
            }
            if j > start {
                let name: String = chars[start..j].iter().collect();
                while j < chars.len() && chars[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < chars.len() && (chars[j] == '}' || chars[j] == ',') {
                    names.insert(name);
                }
            }
        }
        i += 1;
    }
    names
}

fn extract_cli_flags(text: &str) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i + 2 < chars.len() {
        let prev_ok = i == 0
            || (!chars[i - 1].is_ascii_alphanumeric()
                && chars[i - 1] != '-'
                && chars[i - 1] != '_');
        if prev_ok && chars[i] == '-' && chars[i + 1] == '-' && chars[i + 2].is_ascii_alphanumeric()
        {
            let start = i;
            let mut j = i + 2;
            while j < chars.len()
                && (chars[j].is_ascii_alphanumeric() || chars[j] == '-' || chars[j] == '_')
            {
                j += 1;
            }
            let flag: String = chars[start..j].iter().collect();
            *counts.entry(flag).or_insert(0) += 1;
            i = j;
            continue;
        }
        i += 1;
    }
    counts
}

fn extract_error_codes(text: &str) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i + 4 < chars.len() {
        let prev_ok = i == 0 || !chars[i - 1].is_ascii_alphanumeric();
        let next_ok = i + 5 == chars.len() || !chars[i + 5].is_ascii_alphanumeric();
        if prev_ok
            && next_ok
            && chars[i] == 'E'
            && chars[i + 1] == '0'
            && chars[i + 2].is_ascii_digit()
            && chars[i + 3].is_ascii_digit()
            && chars[i + 4].is_ascii_digit()
        {
            let code: String = chars[i..i + 5].iter().collect();
            *counts.entry(code).or_insert(0) += 1;
            i += 5;
            continue;
        }
        i += 1;
    }
    counts
}

fn extract_backtick_spans(text: &str) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('`') else {
            break;
        };
        let span = after_open[..close].to_string();
        *counts.entry(span).or_insert(0) += 1;
        rest = &after_open[close + 1..];
    }
    counts
}

fn match_dnt_terms(text: &str, terms: &[String]) -> BTreeSet<String> {
    let mut sorted = terms.to_vec();
    sorted.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    let mut remaining = text.to_string();
    let mut found = BTreeSet::new();
    for term in sorted {
        if term.is_empty() {
            continue;
        }
        if remaining.contains(&term) {
            found.insert(term.clone());
            remaining = remaining.replace(&term, "\u{0000}");
        }
    }
    found
}

/// Validate a translated message against its English source and `glossary.v1.yaml`.
pub fn validate_translation(
    source: &str,
    target: &str,
    glossary: &GlossaryV1,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    if !source.trim().is_empty() && target.trim().is_empty() {
        issues.push(ValidationIssue {
            code: "empty_translation",
            message: "translated output is empty for a non-empty source".into(),
        });
        return issues;
    }

    if has_fullwidth_wrapped_ident(target) {
        issues.push(ValidationIssue {
            code: "fullwidth_bracket",
            message: "fullwidth CJK braces wrapping an ASCII identifier are forbidden".into(),
        });
    }

    check_icu_braces_and_plural(target, &mut issues);

    let src_ph = extract_placeholders(source);
    let tgt_ph = extract_placeholders(target);
    if src_ph != tgt_ph {
        issues.push(ValidationIssue {
            code: "placeholder_mismatch",
            message: format!("placeholder mismatch: source={src_ph:?} target={tgt_ph:?}"),
        });
    }

    let src_flags = extract_cli_flags(source);
    let tgt_flags = extract_cli_flags(target);
    if src_flags != tgt_flags {
        issues.push(ValidationIssue {
            code: "code_or_flag_mismatch",
            message: format!("CLI flag mismatch: source={src_flags:?} target={tgt_flags:?}"),
        });
    }

    let src_codes = extract_error_codes(source);
    let tgt_codes = extract_error_codes(target);
    if src_codes != tgt_codes {
        issues.push(ValidationIssue {
            code: "code_or_flag_mismatch",
            message: format!("error code mismatch: source={src_codes:?} target={tgt_codes:?}"),
        });
    }

    let src_bt = extract_backtick_spans(source);
    let tgt_bt = extract_backtick_spans(target);
    if src_bt != tgt_bt {
        issues.push(ValidationIssue {
            code: "code_or_flag_mismatch",
            message: format!("inline backtick span mismatch: source={src_bt:?} target={tgt_bt:?}"),
        });
    }

    let required_dnt = match_dnt_terms(source, &glossary.dnt_terms);
    let target_dnt = match_dnt_terms(target, &glossary.dnt_terms);
    for term in required_dnt {
        if !target_dnt.contains(&term) {
            issues.push(ValidationIssue {
                code: "dnt_term_missing",
                message: format!("Do-Not-Translate term `{term}` missing from target"),
            });
        }
    }

    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_glossary() -> GlossaryV1 {
        GlossaryV1 {
            schema_version: "1.0.0".into(),
            dnt_terms: vec![
                "Vox".into(),
                "VoxAxis".into(),
                ".vox".into(),
                "Clavis".into(),
            ],
            preserve_patterns: vec![],
            locale_term_pins: BTreeMap::new(),
        }
    }

    #[test]
    fn accepts_valid_multi_param_plural_flag_and_dnt_translation() {
        let src = "Run VoxAxis with `--for-llm` on {count, plural, one {{count} .vox file} other {{count} .vox files}} (E0123).";
        let tgt = "VoxAxis を `--for-llm` で {count, plural, other {{count} 件の .vox ファイル}} に実行します (E0123)。";
        let issues = validate_translation(src, tgt, &sample_glossary());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
    }

    #[test]
    fn rejects_fullwidth_cjk_braces_wrapping_identifier() {
        let issues = validate_translation("Open {path}", "開く ｛path｝", &sample_glossary());
        assert!(issues.iter().any(|i| i.code == "fullwidth_bracket"));
    }

    #[test]
    fn rejects_mutated_placeholder_inside_backticks() {
        let src = "`vox {old}` is deprecated — use `vox {new}` instead.";
        let tgt = "`vox {viejo}` está obsoleto — usa `vox {new}`.";
        let issues = validate_translation(src, tgt, &sample_glossary());
        assert!(issues.iter().any(|i| i.code == "placeholder_mismatch"));
    }

    #[test]
    fn rejects_dropped_cli_flag() {
        let issues = validate_translation(
            "Pass `--for-llm` to check",
            "Pass flag to check",
            &sample_glossary(),
        );
        assert!(issues.iter().any(|i| i.code == "code_or_flag_mismatch"));
    }

    #[test]
    fn rejects_missing_icu_other_branch() {
        let issues = validate_translation(
            "{count, plural, one {1 file} other {{count} files}}",
            "{count, plural, one {1 fichier}}",
            &sample_glossary(),
        );
        assert!(issues.iter().any(|i| i.code == "icu_missing_other"));
    }

    #[test]
    fn rejects_missing_dnt_term_without_false_matching_vox_in_voxaxis() {
        let issues = validate_translation(
            "Open VoxAxis for diagnostics",
            "Open Axis for diagnostics",
            &sample_glossary(),
        );
        assert!(issues.iter().any(|i| i.code == "dnt_term_missing"));
        let ok = validate_translation(
            "Open VoxAxis for diagnostics",
            "VoxAxisを開く",
            &sample_glossary(),
        );
        assert!(ok.is_empty(), "unexpected issues: {ok:?}");
    }

    #[test]
    fn rejects_broken_backtick_span() {
        let issues = validate_translation(
            "Run `vox check` now",
            "Run vox check now",
            &sample_glossary(),
        );
        assert!(issues.iter().any(|i| i.code == "code_or_flag_mismatch"));
    }

    #[test]
    fn validator_catches_empty_and_dnt_superstring_and_allows_cjk_flag_bounds() {
        let g = sample_glossary();
        assert!(
            validate_translation("Hello", "   ", &g)
                .iter()
                .any(|i| i.code == "empty_translation")
        );
        // Dropping `Vox` while keeping `VoxAxis` must fail longest-first DNT matching.
        assert!(
            validate_translation("Vox and VoxAxis", "VoxAxis のみ", &g)
                .iter()
                .any(|i| i.code == "dnt_term_missing")
        );
        // Fullwidth punctuation adjacent to CLI flags must be accepted.
        let ok = validate_translation("Pass --json here", "フラグ（--json）を渡す", &g);
        assert!(ok.is_empty(), "unexpected issues: {ok:?}");
        // Braces inside inline backticks must not trigger icu_unbalanced.
        let ok_bt = validate_translation("Use `{` to open", "`{` で開く", &g);
        assert!(ok_bt.is_empty(), "unexpected issues: {ok_bt:?}");
    }
}
