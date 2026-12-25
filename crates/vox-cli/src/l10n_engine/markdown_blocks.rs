//! Deterministic Markdown/MDX block-level chunker and depth-safe reassembler (`DOCS-03`).

use std::collections::BTreeMap;
use std::path::Path;

/// Classification of one Markdown/MDX line or fenced block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockKind {
    FrontmatterRaw,
    FrontmatterTranslatable { key: String },
    CodeFence,
    MdxImportOrTag,
    IncludeDirective,
    HtmlCommentBoundary,
    ProseParagraph,
    Heading,
    ListBlock,
    Blank,
}

/// Deterministic block emitted by [`parse_markdown_blocks`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdBlock {
    pub id: String,
    pub kind: BlockKind,
    pub raw: String,
    pub translatable: bool,
}

fn split_query_and_fragment(spec: &str) -> (&str, &str) {
    match spec.find(['?', '#']) {
        Some(idx) => (&spec[..idx], &spec[idx..]),
        None => (spec, ""),
    }
}

fn is_relative_specifier(spec: &str) -> bool {
    spec.starts_with("./") || spec.starts_with("../")
}

/// Rewrite a relative path specifier by prepending `../` ONLY when it exists relative to
/// `docs/src/<rel_dir>` and does NOT already resolve relative to `docs/i18n/<slug>/<rel_dir>`.
fn adjust_relative_path_if_needed(
    spec: &str,
    repo_root: &Path,
    rel_path: &str,
    locale_slug: &str,
) -> String {
    if !is_relative_specifier(spec) {
        return spec.to_string();
    }
    let (path_part, suffix) = split_query_and_fragment(spec);
    let src_dir = repo_root
        .join("docs/src")
        .join(Path::new(rel_path).parent().unwrap_or(Path::new("")));
    let i18n_dir = repo_root
        .join("docs/i18n")
        .join(locale_slug)
        .join(Path::new(rel_path).parent().unwrap_or(Path::new("")));
    let src_candidate = src_dir.join(path_part);
    let i18n_candidate = i18n_dir.join(path_part);
    if src_candidate.exists() && !i18n_candidate.exists() {
        format!("../{path_part}{suffix}")
    } else {
        spec.to_string()
    }
}

fn rewrite_import_line(line: &str, repo_root: &Path, rel_path: &str, locale_slug: &str) -> String {
    for quote in ['"', '\''] {
        let marker = format!("from {quote}");
        if let Some(pos) = line.find(&marker) {
            let start = pos + marker.len();
            if let Some(end_rel) = line[start..].find(quote) {
                let spec = &line[start..start + end_rel];
                let rewritten =
                    adjust_relative_path_if_needed(spec, repo_root, rel_path, locale_slug);
                if rewritten != spec {
                    let mut out = String::with_capacity(line.len() + 3);
                    out.push_str(&line[..start]);
                    out.push_str(&rewritten);
                    out.push_str(&line[start + end_rel..]);
                    return out;
                }
            }
        }
    }
    line.to_string()
}

fn rewrite_include_line(line: &str, repo_root: &Path, rel_path: &str, locale_slug: &str) -> String {
    let Some(pos) = line.find("{{#include ") else {
        return line.to_string();
    };
    let start = pos + "{{#include ".len();
    let Some(end_rel) = line[start..].find("}}") else {
        return line.to_string();
    };
    let inner = line[start..start + end_rel].trim();
    let (file_part, anchor) = match inner.find(':') {
        Some(idx) => (&inner[..idx], &inner[idx..]),
        None => (inner, ""),
    };
    let rewritten = adjust_relative_path_if_needed(file_part, repo_root, rel_path, locale_slug);
    if rewritten != file_part {
        let mut out = String::with_capacity(line.len() + 3);
        out.push_str(&line[..start]);
        out.push_str(&rewritten);
        out.push_str(anchor);
        out.push_str(&line[start + end_rel..]);
        out
    } else {
        line.to_string()
    }
}

fn yaml_double_quote(val: &str) -> String {
    let mut escaped = String::with_capacity(val.len() + 2);
    for ch in val.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            c if c.is_control() => escaped.push_str(&format!("\\u{:04x}", c as u32)),
            c => escaped.push(c),
        }
    }
    format!("\"{escaped}\"")
}

/// Strip optional leading `{key}:` prefix and matching outer quotes from translated frontmatter.
pub(crate) fn clean_frontmatter_value(key: &str, raw: &str) -> String {
    let mut s = raw.trim();
    let prefix = format!("{key}:");
    if let Some(rest) = s.strip_prefix(&prefix) {
        s = rest.trim();
    }
    let was_double_quoted = s.len() >= 2 && s.starts_with('"') && s.ends_with('"');
    let was_single_quoted = s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'');
    if was_double_quoted || was_single_quoted {
        s = s[1..s.len() - 1].trim();
    }
    if was_double_quoted {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(ch);
            }
        }
        out
    } else if was_single_quoted {
        s.replace("''", "'")
    } else {
        s.to_string()
    }
}

/// Return `true` when `{` and `}` outside inline backticks are unbalanced.
fn has_unbalanced_braces(s: &str) -> bool {
    let mut in_tick = false;
    let mut depth = 0i32;
    for ch in s.chars() {
        if ch == '`' {
            in_tick = !in_tick;
            continue;
        }
        if in_tick {
            continue;
        }
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth < 0 {
                return true;
            }
        }
    }
    depth != 0
}

fn is_boundary_comment(trimmed: &str) -> bool {
    trimmed == "<!-- kb:summary -->"
        || trimmed == "<!-- /kb:summary -->"
        || trimmed == "{/* kb:summary */}"
        || trimmed == "{/* /kb:summary */}"
}

fn is_mdx_tag_only_line(trimmed: &str) -> bool {
    if trimmed.starts_with("import ") && trimmed.contains(" from ") {
        return true;
    }
    if trimmed.starts_with("</") && trimmed.ends_with('>') {
        return true;
    }
    if trimmed.starts_with('<') && trimmed.ends_with("/>") {
        return true;
    }
    if trimmed.starts_with('<')
        && trimmed.ends_with('>')
        && !trimmed[1..trimmed.len() - 1].contains('<')
    {
        return true;
    }
    false
}

/// Split a Markdown/MDX document into deterministic blocks with stable IDs.
pub fn parse_markdown_blocks(rel_path: &str, content: &str) -> Vec<MdBlock> {
    let lines: Vec<&str> = content.split_inclusive('\n').collect();
    let mut blocks = Vec::new();
    let mut idx = 0usize;
    let mut i = 0usize;

    let mut push_block = |kind: BlockKind, raw: String, translatable: bool| {
        let id = format!("{rel_path}::b{idx:04}");
        idx += 1;
        blocks.push(MdBlock {
            id,
            kind,
            raw,
            translatable,
        });
    };

    // YAML frontmatter
    if lines
        .first()
        .is_some_and(|l| l.trim_end_matches(['\r', '\n']) == "---")
    {
        push_block(BlockKind::FrontmatterRaw, lines[0].to_string(), false);
        i = 1;
        while i < lines.len() {
            let line = lines[i];
            if line.trim_end_matches(['\r', '\n']) == "---" {
                push_block(BlockKind::FrontmatterRaw, line.to_string(), false);
                i += 1;
                break;
            }
            // Match only column-0 title/description scalars; skip YAML block scalars (`|`, `>`).
            if let Some(rest) = line.strip_prefix("title:") {
                let rv = rest.trim();
                let is_block = matches!(rv, "|" | ">" | "|-" | ">-" | "|+" | ">+");
                push_block(
                    if is_block {
                        BlockKind::FrontmatterRaw
                    } else {
                        BlockKind::FrontmatterTranslatable {
                            key: "title".into(),
                        }
                    },
                    line.to_string(),
                    !is_block,
                );
            } else if let Some(rest) = line.strip_prefix("description:") {
                let rv = rest.trim();
                let is_block = matches!(rv, "|" | ">" | "|-" | ">-" | "|+" | ">+");
                push_block(
                    if is_block {
                        BlockKind::FrontmatterRaw
                    } else {
                        BlockKind::FrontmatterTranslatable {
                            key: "description".into(),
                        }
                    },
                    line.to_string(),
                    !is_block,
                );
            } else {
                push_block(BlockKind::FrontmatterRaw, line.to_string(), false);
            }
            i += 1;
        }
    }

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            push_block(BlockKind::Blank, line.to_string(), false);
            i += 1;
            continue;
        }

        // Fenced code or vox-diagram block (respect exact fence char and length >= 3).
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let fence_ch = trimmed.chars().next().unwrap_or('`');
            let fence_len = trimmed.chars().take_while(|&c| c == fence_ch).count();
            let mut raw = String::from(line);
            i += 1;
            while i < lines.len() {
                raw.push_str(lines[i]);
                let close_t = lines[i].trim();
                let run = close_t.chars().take_while(|&c| c == fence_ch).count();
                if run >= fence_len && close_t[run * fence_ch.len_utf8()..].trim().is_empty() {
                    i += 1;
                    break;
                }
                i += 1;
            }
            push_block(BlockKind::CodeFence, raw, false);
            continue;
        }

        if line.contains("{{#include ") {
            push_block(BlockKind::IncludeDirective, line.to_string(), false);
            i += 1;
            continue;
        }

        if is_boundary_comment(trimmed) {
            push_block(BlockKind::HtmlCommentBoundary, line.to_string(), false);
            i += 1;
            continue;
        }

        if is_mdx_tag_only_line(trimmed) {
            push_block(BlockKind::MdxImportOrTag, line.to_string(), false);
            i += 1;
            continue;
        }

        if has_unbalanced_braces(trimmed) {
            push_block(BlockKind::MdxImportOrTag, line.to_string(), false);
            i += 1;
            continue;
        }

        if trimmed.starts_with('#') {
            push_block(BlockKind::Heading, line.to_string(), true);
            i += 1;
            continue;
        }

        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            push_block(BlockKind::ListBlock, line.to_string(), true);
            i += 1;
            continue;
        }

        // Prose paragraph (including inner text lines inside HTML/JSX wrappers)
        push_block(BlockKind::ProseParagraph, line.to_string(), true);
        i += 1;
    }

    blocks
}

/// Reassemble Markdown/MDX from parsed blocks and translated text map.
pub fn reassemble_markdown(
    blocks: &[MdBlock],
    translations: &BTreeMap<String, String>,
    repo_root: &Path,
    rel_path: &str,
    locale_slug: Option<&str>,
) -> String {
    let mut out = String::new();
    for block in blocks {
        if let Some(slug) = locale_slug {
            match &block.kind {
                BlockKind::MdxImportOrTag if block.raw.trim_start().starts_with("import ") => {
                    out.push_str(&rewrite_import_line(&block.raw, repo_root, rel_path, slug));
                    continue;
                }
                BlockKind::IncludeDirective => {
                    out.push_str(&rewrite_include_line(&block.raw, repo_root, rel_path, slug));
                    continue;
                }
                _ => {}
            }
        }

        if block.translatable {
            if let Some(translated) = translations.get(&block.id) {
                match &block.kind {
                    BlockKind::FrontmatterTranslatable { key } => {
                        let newline = if block.raw.ends_with("\r\n") {
                            "\r\n"
                        } else if block.raw.ends_with('\n') {
                            "\n"
                        } else {
                            ""
                        };
                        out.push_str(&format!(
                            "{key}: {}{newline}",
                            yaml_double_quote(&clean_frontmatter_value(key, translated))
                        ));
                        continue;
                    }
                    _ => {
                        let newline = if block.raw.ends_with("\r\n") {
                            "\r\n"
                        } else if block.raw.ends_with('\n') {
                            "\n"
                        } else {
                            ""
                        };
                        out.push_str(translated.trim_end_matches(['\r', '\n']));
                        out.push_str(newline);
                        continue;
                    }
                }
            }
        }
        out.push_str(&block.raw);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn roundtrip_empty_translations_is_byte_identical() {
        let md = "---\ntitle: \"Vox: Hello\"\ncategory: \"tutorials\"\n---\n\nimport VoxPlayground from '../../../docs-astro/src/components/VoxPlayground.astro';\n\n{/* kb:summary */}\nQuick summary line.\n{/* /kb:summary */}\n\n```vox\nfn main() -> int { return 0 }\n```\n";
        let blocks = parse_markdown_blocks("tutorials/demo.mdx", md);
        let dir = TempDir::new().expect("tmp");
        let rebuilt = reassemble_markdown(
            &blocks,
            &BTreeMap::new(),
            dir.path(),
            "tutorials/demo.mdx",
            None,
        );
        assert_eq!(rebuilt, md);
        assert!(
            blocks
                .iter()
                .any(|b| b.kind == BlockKind::HtmlCommentBoundary)
        );
        assert!(
            blocks
                .iter()
                .any(|b| b.kind == BlockKind::CodeFence && !b.translatable)
        );
    }

    #[test]
    fn adjusts_only_existing_relative_imports_and_includes_for_i18n_depth() {
        let dir = TempDir::new().expect("tmp");
        std::fs::create_dir_all(dir.path().join("docs/src/tutorials")).expect("mkdir");
        std::fs::create_dir_all(dir.path().join("docs/i18n/ja/tutorials")).expect("mkdir");
        std::fs::create_dir_all(dir.path().join("docs-astro/src/components")).expect("mkdir");
        std::fs::write(
            dir.path()
                .join("docs-astro/src/components/VoxPlayground.astro"),
            "",
        )
        .expect("astro");
        std::fs::create_dir_all(dir.path().join("examples/golden")).expect("mkdir");
        std::fs::write(dir.path().join("examples/golden/demo.vox"), "").expect("vox");

        let md = "import VoxPlayground from '../../../docs-astro/src/components/VoxPlayground.astro';\nimport { Card } from '@astrojs/starlight/components';\n{{#include ../../../examples/golden/demo.vox:logic}}\n";
        let blocks = parse_markdown_blocks("tutorials/demo.mdx", md);
        let rebuilt = reassemble_markdown(
            &blocks,
            &BTreeMap::new(),
            dir.path(),
            "tutorials/demo.mdx",
            Some("ja"),
        );
        assert!(
            rebuilt.contains("from '../../../../docs-astro/src/components/VoxPlayground.astro'")
        );
        assert!(rebuilt.contains("from '@astrojs/starlight/components'"));
        assert!(rebuilt.contains("{{#include ../../../../examples/golden/demo.vox:logic}}"));
    }

    #[test]
    fn quotes_translated_yaml_title_safely() {
        let md = "---\ntitle: \"Vox\"\n---\n\nHello\n";
        let blocks = parse_markdown_blocks("index.mdx", md);
        let title_id = blocks
            .iter()
            .find(|b| matches!(b.kind, BlockKind::FrontmatterTranslatable { .. }))
            .expect("title block")
            .id
            .clone();
        let mut tr = BTreeMap::new();
        tr.insert(title_id, "Vox: \"Build\" with AI".to_string());
        let dir = TempDir::new().expect("tmp");
        let rebuilt = reassemble_markdown(&blocks, &tr, dir.path(), "index.mdx", None);
        assert!(rebuilt.contains("title: \"Vox: \\\"Build\\\" with AI\"\n"));
    }

    #[test]
    fn single_paragraph_edit_changes_only_one_block() {
        let make = |p: &str| format!("---\ntitle: \"T\"\n---\n\nPara 1\n\n{p}\n\nPara 3\n");
        let a = parse_markdown_blocks("p.md", &make("Original"));
        let b = parse_markdown_blocks("p.md", &make("Edited"));
        assert_eq!(a.len(), b.len());
        let diffs: Vec<_> = a
            .iter()
            .zip(b.iter())
            .filter(|(x, y)| x.raw != y.raw)
            .collect();
        assert_eq!(diffs.len(), 1);
    }

    #[test]
    fn strips_echoed_frontmatter_prefix_and_outer_quotes() {
        let md = "---\ntitle: \"Vox\"\ndescription: \"Hello\"\n---\n\nBody\n";
        let blocks = parse_markdown_blocks("index.mdx", md);
        let mut tr = BTreeMap::new();
        for b in &blocks {
            if let BlockKind::FrontmatterTranslatable { key } = &b.kind {
                if key == "title" {
                    tr.insert(b.id.clone(), "title: \"日本語\"".to_string());
                } else {
                    tr.insert(b.id.clone(), "description: '説明'".to_string());
                }
            }
        }
        let dir = TempDir::new().expect("tmp");
        let rebuilt = reassemble_markdown(&blocks, &tr, dir.path(), "index.mdx", None);
        assert!(rebuilt.contains("title: \"日本語\"\n"), "got: {rebuilt}");
        assert!(
            rebuilt.contains("description: \"説明\"\n"),
            "got: {rebuilt}"
        );
    }

    #[test]
    fn marks_unbalanced_mdx_brace_lines_non_translatable() {
        let md = "const x = {\n  label: 'ok',\n}\n\nRegular prose with {param}.\n";
        let blocks = parse_markdown_blocks("demo.mdx", md);
        assert!(!blocks[0].translatable);
        assert!(!blocks[2].translatable);
        assert!(
            blocks
                .iter()
                .any(|b| b.raw.contains("Regular prose") && b.translatable)
        );
    }

    #[test]
    fn respects_four_backtick_outer_fence_and_skips_yaml_block_scalar() {
        let md = "---\ntitle: \"T\"\ndescription: |\n  line 1\n  line 2\n---\n\n````markdown\n```vox\nfn main() {}\n```\n````\n";
        let blocks = parse_markdown_blocks("demo.md", md);
        let desc = blocks
            .iter()
            .find(|b| b.raw.starts_with("description:"))
            .expect("desc");
        assert!(!desc.translatable);
        let fences: Vec<_> = blocks
            .iter()
            .filter(|b| b.kind == BlockKind::CodeFence)
            .collect();
        assert_eq!(fences.len(), 1);
        assert!(fences[0].raw.contains("fn main() {}"));
    }
}
