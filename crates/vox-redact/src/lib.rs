//! Conservative PII/secret redaction. Moved from `vox-terminal-core::corpus::redact`
//! so non-terminal crates (e.g. agent operation capture) can reuse it without a
//! backwards dependency edge.
//!
//! Redaction is conservative: unknown patterns are left as-is. Only patterns with
//! high precision (low false-positive rate) are elided.

use regex::Regex;
use std::sync::OnceLock;

/// Canonical version identifier stamped onto redacted `vox.trace_event.v1` rows.
pub const REDACTION_VERSION: &str = "vox-redact-v2";

static RE_PEM: OnceLock<Regex> = OnceLock::new();
static RE_URL_CRED: OnceLock<Regex> = OnceLock::new();
static RE_EMAIL: OnceLock<Regex> = OnceLock::new();
static RE_API_KEY: OnceLock<Regex> = OnceLock::new();
static RE_TOKEN: OnceLock<Regex> = OnceLock::new();
static RE_IPV4: OnceLock<Regex> = OnceLock::new();
static RE_HOME: OnceLock<Regex> = OnceLock::new();

fn re_pem() -> &'static Regex {
    RE_PEM.get_or_init(|| {
        Regex::new(
            r"(?s)-----BEGIN [A-Z0-9 _\-]*PRIVATE KEY-----.*?-----END [A-Z0-9 _\-]*PRIVATE KEY-----",
        )
        .expect("valid pem regex")
    })
}

fn re_url_cred() -> &'static Regex {
    RE_URL_CRED.get_or_init(|| {
        Regex::new(r"([a-zA-Z][a-zA-Z0-9+.\-]*://[^/\s:@]+:)([^@\s/]+)@")
            .expect("valid url cred regex")
    })
}

fn re_email() -> &'static Regex {
    RE_EMAIL
        .get_or_init(|| Regex::new(r"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}").unwrap())
}

fn re_api_key() -> &'static Regex {
    RE_API_KEY.get_or_init(|| {
        // Matches bearer tokens (>=8 chars) and api_key=/token= assignments (>=32 chars).
        Regex::new(
            r"(?i)(?:\bbearer\s+[A-Za-z0-9+/\-._]{8,}|(?:api[_-]?key[=:]\s*|token[=:]\s*)[A-Za-z0-9+/\-_]{32,})",
        )
        .unwrap()
    })
}

fn re_ipv4() -> &'static Regex {
    RE_IPV4.get_or_init(|| {
        // Matches 127.x, 10.x, 192.168.x, 172.16-31.x
        Regex::new(
            r"\b(?:127|10|192\.168|172\.(?:1[6-9]|2\d|3[01]))\.\d{1,3}\.\d{1,3}(?:\.\d{1,3})?\b",
        )
        .unwrap()
    })
}

fn re_home() -> &'static Regex {
    RE_HOME.get_or_init(|| {
        // Matches /Users/<user>, /home/<user>, or C:\Users\<user> (starts with `(?:` so no-hardcoded-abs-path stays clean).
        Regex::new(r"(?:/(?:Users|home)/[^/\s]+|[A-Za-z]:\\Users\\[^\\\s]+)")
            .expect("valid home regex")
    })
}

fn re_token() -> &'static Regex {
    // High-precision, low-false-positive vendor token shapes that appear as bare
    // VALUES (no `key=` prefix) — catches secrets stored under non-secret JSON keys.
    RE_TOKEN.get_or_init(|| {
        Regex::new(
            r"(?x)
            \b(?:
              AIza[0-9A-Za-z\-_]{16,}
            | hf_[A-Za-z0-9]{12,}\b
            | npm_[A-Za-z0-9]{30,}\b
            | gh[pousr]_[A-Za-z0-9]{12,}\b               # GitHub PAT / OAuth / server / refresh
            | github_pat_[A-Za-z0-9_]{20,}\b               # GitHub fine-grained PAT
            | sk-ant-[A-Za-z0-9\-_]{8,}                    # Anthropic secret key
            | sk-(?:proj-|svcacct-)?[A-Za-z0-9_\-]{8,}     # OpenAI-style / sk-* secret key
            | xox[baprs]-[A-Za-z0-9-]{10,}                 # Slack tokens
            | AKIA[0-9A-Z]{16}\b                           # AWS access key id
            | eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}  # JWT
            )",
        )
        .expect("valid token regex")
    })
}

/// Redact PII/secret patterns in free text, returning `(redacted_text, replacement_count)`.
/// Conservative: unknown patterns pass through.
#[must_use]
pub fn redact_with_count(text: &str) -> (String, usize) {
    if text.is_empty() {
        return (String::new(), 0);
    }
    let rules: [(&'static Regex, &'static str); 7] = [
        (re_pem(), "[REDACTED_PEM]"),
        (re_url_cred(), "${1}[REDACTED_CRED]@"),
        (re_email(), "[REDACTED_EMAIL]"),
        (re_api_key(), "[REDACTED_KEY]"),
        (re_token(), "[REDACTED_KEY]"),
        (re_ipv4(), "[REDACTED_IP]"),
        (re_home(), "~[REDACTED_PATH]"),
    ];
    let mut current = text.to_string();
    let mut count = 0usize;
    for (re, replacement) in rules {
        let hits = re.find_iter(&current).count();
        if hits > 0 {
            count += hits;
            current = re.replace_all(&current, replacement).into_owned();
        }
    }
    (current, count)
}

/// Returns `true` if `text` contains any secret/credential/PII pattern matched by `vox-redact`.
#[must_use]
pub fn contains_secret(text: &str) -> bool {
    re_pem().is_match(text)
        || re_url_cred().is_match(text)
        || re_api_key().is_match(text)
        || re_token().is_match(text)
}

/// Redact PII/secret patterns in free text. Conservative: unknown patterns pass through.
pub fn redact_owned(text: &str) -> String {
    redact_with_count(text).0
}

// ponytail: denylist is intentionally over-broad (substring match). Over-redaction
// is the safe failure mode for secrets — e.g. "author" matches "auth". The mining
// sub-project tolerates a few redacted fields; a leaked token is unacceptable.
fn key_is_secret(key: &str) -> bool {
    const DENY: &[&str] = &[
        "token",
        "key",
        "secret",
        "password",
        "passwd",
        "authorization",
        "auth",
        "credential",
        "apikey",
        "bearer",
        "cookie",
        "session",
    ];
    let k = key.to_ascii_lowercase();
    DENY.iter().any(|d| k.contains(d))
}

/// Recursively redact a JSON value: values under secret-ish keys become
/// `"[REDACTED]"`; all other string scalars are run through [`redact_owned`].
pub fn redact_args(value: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::with_capacity(map.len());
            for (k, v) in map {
                if key_is_secret(k) {
                    out.insert(k.clone(), Value::String("[REDACTED]".into()));
                } else {
                    out.insert(k.clone(), redact_args(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(redact_args).collect()),
        Value::String(s) => Value::String(redact_owned(s)),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // --- redact_owned (moved verbatim from vox-terminal-core) ---

    #[test]
    fn email_redacted() {
        let r = redact_owned("contact me at alice@example.com please");
        assert!(!r.contains("alice@example.com"));
        assert!(r.contains("[REDACTED_EMAIL]"));
    }

    #[test]
    fn api_key_redacted() {
        let r = redact_owned("Authorization: Bearer sk-abcdefghijklmnopqrstuvwxyz123456");
        assert!(r.contains("[REDACTED_KEY]"), "got: {r}");
    }

    #[test]
    fn loopback_ip_redacted() {
        let r = redact_owned("server at 127.0.0.1:8080");
        assert!(r.contains("[REDACTED_IP]"), "got: {r}");
    }

    #[test]
    fn clean_text_unchanged() {
        let text = "hello world, run: cargo test --lib";
        assert_eq!(redact_owned(text), text);
    }

    // --- redact_args (new) ---

    #[test]
    fn redacts_value_under_secret_key() {
        let out = redact_args(&json!({ "api_key": "abc", "Authorization": "Bearer z" }));
        assert_eq!(out["api_key"], json!("[REDACTED]"));
        assert_eq!(out["Authorization"], json!("[REDACTED]"));
    }

    #[test]
    fn redacts_secret_pattern_in_nonsecret_field() {
        let out =
            redact_args(&json!({ "note": "use api_key= ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789" }));
        assert!(
            out["note"].as_str().unwrap().contains("[REDACTED_KEY]"),
            "got {out}"
        );
    }

    #[test]
    fn bare_vendor_tokens_redacted_without_key_prefix() {
        // Secret as a bare value under a non-secret key — caught by re_token.
        let out = redact_args(&json!({ "data": "ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789" }));
        assert!(
            out["data"].as_str().unwrap().contains("[REDACTED_KEY]"),
            "got {out}"
        );
        assert!(redact_owned("token is AKIAIOSFODNN7EXAMPLE here").contains("[REDACTED_KEY]"));
        // A plain non-secret value is untouched.
        assert_eq!(
            redact_owned("just some normal text"),
            "just some normal text"
        );
    }

    #[test]
    fn recurses_objects_and_arrays_preserves_plain_values() {
        let out = redact_args(&json!({
            "outer": { "password": "p" },
            "list": ["alice@example.com", "ok"],
            "count": 3
        }));
        assert_eq!(out["outer"]["password"], json!("[REDACTED]"));
        assert!(
            out["list"][0]
                .as_str()
                .unwrap()
                .contains("[REDACTED_EMAIL]")
        );
        assert_eq!(out["list"][1], json!("ok"));
        assert_eq!(out["count"], json!(3));
    }

    #[test]
    fn home_paths_redacted_across_macos_linux_windows() {
        // vox-arch-check: allow abs-path
        let mac = redact_owned("key at /Users/alice/.ssh/id_ed25519 loaded");
        assert_eq!(mac, "key at ~[REDACTED_PATH]/.ssh/id_ed25519 loaded");

        // vox-arch-check: allow abs-path
        let linux = redact_owned("cwd=/home/bob/project ok");
        assert_eq!(linux, "cwd=~[REDACTED_PATH]/project ok");

        // vox-arch-check: allow abs-path
        let win = redact_owned(r"reading C:\Users\carol\secrets.txt and C:\Users\dave done");
        assert_eq!(
            win,
            r"reading ~[REDACTED_PATH]\secrets.txt and ~[REDACTED_PATH] done"
        );
    }

    #[test]
    fn pem_url_credentials_and_expanded_vendor_tokens_redacted() {
        let pem = "header\n-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmU=\n-----END OPENSSH PRIVATE KEY-----\nfooter";
        assert_eq!(redact_owned(pem), "header\n[REDACTED_PEM]\nfooter");

        let rsa_pem =
            "-----BEGIN RSA PRIVATE KEY-----\nMIIEpAIBAAKCAQEA\n-----END RSA PRIVATE KEY-----";
        assert_eq!(redact_owned(rsa_pem), "[REDACTED_PEM]");

        let url = "connecting to https://admin:s3cr3tPass!@db.internal.org:5432/app now";
        assert_eq!(
            redact_owned(url),
            "connecting to https://admin:[REDACTED_CRED]@db.internal.org:5432/app now"
        );

        let tokens = [
            "AIzaSyDaGmWKa4JsXZ-HjGw7ISLn_3namBGewQe",
            "hf_abcdefghijklmnopqrstuvwxyz01234567",
            "npm_abcdefghijklmnopqrstuvwxyz01234567",
            "ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
            "github_pat_11ABCDEFG0123456789_abcdefghijklmnop",
            "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123",
            "sk-proj-abcdefghijklmnopqrstuvwxyz012345",
        ];
        for tok in tokens {
            let out = redact_owned(&format!("val={tok} end"));
            assert_eq!(
                out, "val=[REDACTED_KEY] end",
                "token failed to redact: {tok}"
            );
        }

        assert_eq!(redact_owned(""), "");
        assert!(!REDACTION_VERSION.is_empty());
        let (out, cnt) = redact_with_count("sk-1234567890abcdef and Bearer tok_1234567890");
        assert_eq!(cnt, 2);
        assert!(!out.contains("sk-"));
        assert!(contains_secret("hf_abcdefghijkl5678"));
    }
}
