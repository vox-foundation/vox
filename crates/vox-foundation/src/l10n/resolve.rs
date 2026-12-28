//! Locale resolution with hard English locks for machine-facing surfaces (`CLI-02`).

/// Canonical Tier-1 locales shared across Vox surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    En,
    ZhHans,
    Ja,
    Ko,
    Es,
    PtBr,
    De,
    Fr,
}

impl Locale {
    /// Canonical BCP-47 / `contracts/l10n/locales.v1.json` code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::ZhHans => "zh-Hans",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Es => "es",
            Self::PtBr => "pt-BR",
            Self::De => "de",
            Self::Fr => "fr",
        }
    }

    /// Normalize a POSIX or BCP-47 locale tag into a Tier-1 [`Locale`].
    #[must_use]
    pub fn from_tag(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let without_suffix = trimmed.split(['.', '@']).next().unwrap_or(trimmed);
        let norm = without_suffix.replace('_', "-").to_ascii_lowercase();
        match norm.as_str() {
            "en" | "en-us" | "en-gb" => Some(Self::En),
            // Do not silently serve Simplified Chinese to Traditional Chinese users.
            "zh-hant" | "zh-tw" | "zh-hk" | "zh-mo" => None,
            "zh-hans" | "zh-cn" | "zh-sg" | "zh" => Some(Self::ZhHans),
            "ja" | "ja-jp" => Some(Self::Ja),
            "ko" | "ko-kr" => Some(Self::Ko),
            "es" | "es-419" | "es-es" | "es-mx" => Some(Self::Es),
            "pt-br" | "pt" => Some(Self::PtBr),
            "de" | "de-de" => Some(Self::De),
            "fr" | "fr-fr" | "fr-ca" => Some(Self::Fr),
            _ => match norm.split('-').next().unwrap_or("") {
                "en" => Some(Self::En),
                "zh" => Some(Self::ZhHans),
                "ja" => Some(Self::Ja),
                "ko" => Some(Self::Ko),
                "es" => Some(Self::Es),
                "pt" => Some(Self::PtBr),
                "de" => Some(Self::De),
                "fr" => Some(Self::Fr),
                _ => None,
            },
        }
    }
}

/// Pure input context for deterministic locale resolution tests.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocaleEnvContext<'a> {
    pub json_output: bool,
    pub for_llm: bool,
    pub is_ci: bool,
    pub is_mcp: bool,
    pub explicit_flag: Option<&'a str>,
    pub vox_locale: Option<&'a str>,
    pub lc_all: Option<&'a str>,
    pub lc_messages: Option<&'a str>,
    pub lang: Option<&'a str>,
}

/// Resolve the active [`Locale`], unconditionally locking machine-facing modes to [`Locale::En`].
#[must_use]
pub fn resolve_locale(ctx: &LocaleEnvContext<'_>) -> Locale {
    if ctx.json_output || ctx.for_llm || ctx.is_ci || ctx.is_mcp {
        return Locale::En;
    }
    for candidate in [
        ctx.explicit_flag,
        ctx.vox_locale,
        ctx.lc_all,
        ctx.lc_messages,
        ctx.lang,
    ]
    .into_iter()
    .flatten()
    {
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            continue;
        }
        let base = trimmed.split(['.', '@']).next().unwrap_or(trimmed);
        if base.eq_ignore_ascii_case("C") || base.eq_ignore_ascii_case("POSIX") {
            return Locale::En;
        }
        if let Some(locale) = Locale::from_tag(trimmed) {
            return locale;
        }
    }
    Locale::En
}

fn env_truthy(name: &str) -> bool {
    match std::env::var(name) {
        Ok(val) => {
            let v = val.trim().to_ascii_lowercase();
            !v.is_empty() && v != "0" && v != "false"
        }
        Err(_) => false,
    }
}

/// Read the active locale from process environment variables while honoring global machine locks.
#[must_use]
pub fn current_locale_from_env(json_output: bool, for_llm: bool, is_mcp: bool) -> Locale {
    let global_json = env_truthy("VOX_CLI_GLOBAL_JSON");
    let env_mcp = env_truthy("VOX_MCP");
    let is_ci = env_truthy("CI");
    let vox_locale = std::env::var("VOX_LOCALE").ok();
    let lc_all = std::env::var("LC_ALL").ok();
    let lc_messages = std::env::var("LC_MESSAGES").ok();
    let lang = std::env::var("LANG").ok();
    resolve_locale(&LocaleEnvContext {
        json_output: json_output || global_json,
        for_llm,
        is_ci,
        is_mcp: is_mcp || env_mcp,
        explicit_flag: None,
        vox_locale: vox_locale.as_deref(),
        lc_all: lc_all.as_deref(),
        lc_messages: lc_messages.as_deref(),
        lang: lang.as_deref(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machine_modes_always_lock_to_english() {
        let base = LocaleEnvContext {
            vox_locale: Some("ja"),
            lang: Some("de_DE.UTF-8"),
            ..Default::default()
        };
        assert_eq!(resolve_locale(&base), Locale::Ja);
        assert_eq!(
            resolve_locale(&LocaleEnvContext {
                json_output: true,
                ..base
            }),
            Locale::En
        );
        assert_eq!(
            resolve_locale(&LocaleEnvContext {
                for_llm: true,
                ..base
            }),
            Locale::En
        );
        assert_eq!(
            resolve_locale(&LocaleEnvContext {
                is_ci: true,
                ..base
            }),
            Locale::En
        );
        assert_eq!(
            resolve_locale(&LocaleEnvContext {
                is_mcp: true,
                ..base
            }),
            Locale::En
        );
    }

    #[test]
    fn parses_aliases_underscores_and_posix_suffixes() {
        assert_eq!(Locale::from_tag("ja_JP.UTF-8"), Some(Locale::Ja));
        assert_eq!(Locale::from_tag("zh-CN"), Some(Locale::ZhHans));
        assert_eq!(Locale::from_tag("zh-Hant"), None);
        assert_eq!(Locale::from_tag("zh-TW"), None);
        assert_eq!(
            resolve_locale(&LocaleEnvContext {
                lc_all: Some("C"),
                lang: Some("ja_JP.UTF-8"),
                ..Default::default()
            }),
            Locale::En
        );
        assert_eq!(Locale::from_tag("es-419"), Some(Locale::Es));
        assert_eq!(Locale::from_tag("pt"), Some(Locale::PtBr));
        assert_eq!(Locale::from_tag("fr_CA@euro"), Some(Locale::Fr));
        assert_eq!(Locale::from_tag("xx-ZZ"), None);
    }
}
