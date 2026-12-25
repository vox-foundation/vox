//! Panic-free `{param}` interpolation and CLDR-aligned Tier-1 plural formatting.

use crate::l10n::catalog::{Namespace, lookup};
use crate::l10n::resolve::Locale;

/// Replace `{name}` placeholders using `args` in a single pass, leaving unknown placeholders intact.
#[must_use]
pub fn format_message(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let key = &after_open[..close];
        if let Some((_, val)) = args.iter().find(|(k, _)| *k == key) {
            out.push_str(val);
        } else {
            out.push('{');
            out.push_str(key);
            out.push('}');
        }
        rest = &after_open[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Select `one` or `other` according to Tier-1 CLDR cardinal plural rules and interpolate `{count}`.
#[must_use]
pub fn format_plural(count: u64, one: &str, other: &str, locale: Locale) -> String {
    let selected = match locale {
        Locale::ZhHans | Locale::Ja | Locale::Ko => other,
        Locale::Fr | Locale::PtBr => {
            if count == 0 || count == 1 {
                one
            } else {
                other
            }
        }
        Locale::En | Locale::Es | Locale::De => {
            if count == 1 {
                one
            } else {
                other
            }
        }
    };
    selected.replace("{count}", &count.to_string())
}

/// Look up and format a localized template, returning `key` if absent from both target and English.
#[must_use]
pub fn t(ns: Namespace, locale: Locale, key: &str, args: &[(&str, &str)]) -> String {
    let Some(template) = lookup(ns, locale, key) else {
        return key.to_string();
    };
    format_message(template, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_message_interpolates_and_preserves_missing_params() {
        let out = format_message(
            "`vox {old}` -> `vox {new}` ({keep})",
            &[("old", "a"), ("new", "b")],
        );
        assert_eq!(out, "`vox a` -> `vox b` ({keep})");
        // Single-pass prevents double-interpolation when values contain placeholder tokens.
        assert_eq!(
            format_message("{a} {b}", &[("a", "{b}"), ("b", "ok")]),
            "{b} ok"
        );
    }

    #[test]
    fn format_plural_matches_tier1_cldr_rules() {
        assert_eq!(
            format_plural(0, "{count} item", "{count} items", Locale::En),
            "0 items"
        );
        assert_eq!(
            format_plural(0, "{count} élément", "{count} éléments", Locale::Fr),
            "0 élément"
        );
        assert_eq!(
            format_plural(0, "{count} item", "{count} itens", Locale::PtBr),
            "0 item"
        );
        assert_eq!(
            format_plural(1, "{count} 件", "{count} 件", Locale::Ja),
            "1 件"
        );
    }

    #[test]
    fn t_returns_key_on_double_miss() {
        assert_eq!(
            t(Namespace::Cli, Locale::En, "cli.nonexistent.key", &[]),
            "cli.nonexistent.key"
        );
    }
}
