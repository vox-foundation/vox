//! Milestone v9.9 Rust 2024 bank part 3: string lexing, format parsing, bit manipulation & binary encoding (66 tasks).

use crate::corpus::rust_v98_exec::bank::CuratedRustTask;

macro_rules! task {
    ($id:expr, $fam:expr, $prompt:expr, $sig:expr, $code:expr, $tests:expr) => {
        CuratedRustTask {
            id: $id,
            family: $fam,
            prompt: $prompt,
            signature: $sig,
            impl_code: $code,
            test_code: $tests,
        }
    };
}

pub fn tasks() -> Vec<CuratedRustTask> {
    let mut v = Vec::with_capacity(70);
    v.extend_from_slice(STRING_AND_PARSER);
    v.extend_from_slice(BITS_AND_CODECS);
    v
}

const STRING_AND_PARSER: &[CuratedRustTask] = &[
    task!(
        "rv99_133_toml_inline_string_array",
        "parsing_grammar",
        "Parse a flat bracketed string list like `[\"a\", \"b,c\", \"d\"]` (no nested arrays/escapes other than `\\\"` and `\\\\`). Reject unclosed brackets or missing commas with `Err`.",
        "pub fn parse_quoted_list(raw: &str) -> Result<Vec<String>, &'static str>",
        r#"pub fn parse_quoted_list(raw: &str) -> Result<Vec<String>, &'static str> {
    let inner = raw.trim().strip_prefix('[').and_then(|s| s.strip_suffix(']')).ok_or("missing brackets")?.trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut chars = inner.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            chars.next();
        }
        if chars.next() != Some('"') {
            return Err("expected quote");
        }
        let mut s = String::new();
        loop {
            match chars.next() {
                Some('\\') => match chars.next() {
                    Some('"') => s.push('"'),
                    Some('\\') => s.push('\\'),
                    _ => return Err("bad escape"),
                },
                Some('"') => break,
                Some(c) => s.push(c),
                None => return Err("unclosed quote"),
            }
        }
        out.push(s);
        while chars.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            chars.next();
        }
        match chars.next() {
            None => return Ok(out),
            Some(',') => continue,
            _ => return Err("expected comma"),
        }
    }
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_quoted_list(r#"["a,b", "c\"d"]"#), Ok(vec!["a,b".into(), "c\"d".into()])); assert_eq!(parse_quoted_list("[]"), Ok(vec![])); assert!(parse_quoted_list("[\"a\" \"b\"]").is_err()); } }"##
    ),
    task!(
        "rv99_134_parse_hhmmss_seconds",
        "format_parse",
        "Parse `\"HH:MM:SS\"` (2-digit or multi-digit hours >= 0, `MM` in `00..=59`, `SS` in `00..=59`) into total seconds; return `None` if malformed.",
        "pub fn parse_hms_to_secs(spec: &str) -> Option<u64>",
        r#"pub fn parse_hms_to_secs(spec: &str) -> Option<u64> {
    let mut parts = spec.trim().split(':');
    let h_s = parts.next()?;
    let m_s = parts.next()?;
    let s_s = parts.next()?;
    if parts.next().is_some() || m_s.len() != 2 || s_s.len() != 2 {
        return None;
    }
    let h = h_s.parse::<u64>().ok()?;
    let m = m_s.parse::<u64>().ok()?;
    let s = s_s.parse::<u64>().ok()?;
    if m >= 60 || s >= 60 {
        return None;
    }
    h.checked_mul(3600)?.checked_add(m * 60 + s)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_hms_to_secs("01:02:03"), Some(3723)); assert_eq!(parse_hms_to_secs("00:60:00"), None); assert_eq!(parse_hms_to_secs("1:2:3"), None); } }"#
    ),
    task!(
        "rv99_135_strip_ansi_csi_sgr",
        "string_lex",
        "Strip ANSI CSI escape sequences starting with `\\x1b[` and terminating at an ASCII byte in `0x40..=0x7E` from `input`.",
        "pub fn strip_ansi_csi(input: &str) -> String",
        r#"pub fn strip_ansi_csi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for seq_ch in chars.by_ref() {
                if seq_ch.is_ascii() && (0x40..=0x7E).contains(&(seq_ch as u32)) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(strip_ansi_csi("\x1b[31;1mERR\x1b[0m ok"), "ERR ok"); } }"#
    ),
    task!(
        "rv99_136_parse_version_prerelease",
        "format_parse",
        "Split `\"X.Y.Z\"` or `\"X.Y.Z-pre\"` (stripping optional leading `'v'`) into `Some((major, minor, patch, pre_opt))`, returning `None` if malformed.",
        "pub fn split_semver_parts(raw: &str) -> Option<(u64, u64, u64, Option<String>)>",
        r#"pub fn split_semver_parts(raw: &str) -> Option<(u64, u64, u64, Option<String>)> {
    let s = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) if !p.is_empty() => (c, Some(p.to_string())),
        Some(_) => return None,
        None => (s, None),
    };
    let mut it = core.split('.');
    let parse_u = |p: Option<&str>| -> Option<u64> {
        let tok = p?;
        if tok.is_empty() || !tok.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        tok.parse::<u64>().ok()
    };
    let maj = parse_u(it.next())?;
    let min = parse_u(it.next())?;
    let pat = parse_u(it.next())?;
    if it.next().is_some() {
        return None;
    }
    Some((maj, min, pat, pre))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_semver_parts("v1.2.3-rc.1"), Some((1, 2, 3, Some("rc.1".into())))); assert_eq!(split_semver_parts("1.2-rc"), None); } }"#
    ),
    task!(
        "rv99_137_count_non_overlapping_substr",
        "string_lex",
        "Count non-overlapping left-to-right occurrences of `needle` inside `haystack` (`0` if `needle` is empty).",
        "pub fn count_disjoint_substrings(haystack: &str, needle: &str) -> usize",
        r#"pub fn count_disjoint_substrings(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack.matches(needle).count()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_disjoint_substrings("aaaa", "aa"), 2); assert_eq!(count_disjoint_substrings("abc", ""), 0); } }"#
    ),
    task!(
        "rv99_138_balanced_quotes_and_brackets",
        "parsing_grammar",
        "Return `true` iff `()`, `[]`, `{}` are balanced outside double-quoted string literals (supporting `\\\"` and `\\\\` escapes inside quotes) and all quotes are closed.",
        "pub fn check_code_delimiters(src: &str) -> bool",
        r#"pub fn check_code_delimiters(src: &str) -> bool {
    let mut stack = Vec::new();
    let mut in_str = false;
    let mut esc = false;
    for ch in src.chars() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '(' => stack.push(')'),
            '[' => stack.push(']'),
            '{' => stack.push('}'),
            ')' | ']' | '}' => {
                if stack.pop() != Some(ch) {
                    return false;
                }
            }
            _ => {}
        }
    }
    !in_str && stack.is_empty()
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(check_code_delimiters(r#"fn a(s: &str) { let x = ["(\")"]; }"#)); assert!(!check_code_delimiters("fn a( {) }")); } }"##
    ),
    task!(
        "rv99_139_parse_host_port_strict",
        "format_parse",
        "Split `\"host:port\"` or `\"[ipv6]:port\"` into `Ok((host, port))` where `port` is a non-zero `u16`; reject empty host, port 0, or missing port with `Err`.",
        "pub fn split_host_port(addr: &str) -> Result<(String, u16), &'static str>",
        r#"pub fn split_host_port(addr: &str) -> Result<(String, u16), &'static str> {
    let s = addr.trim();
    let (host, port_s) = if let Some(rest) = s.strip_prefix('[') {
        let (h, p_part) = rest.split_once("]:").ok_or("bad bracketed host")?;
        (h, p_part)
    } else {
        let (h, p) = s.rsplit_once(':').ok_or("missing colon")?;
        if h.contains(':') {
            return Err("unbracketed colons");
        }
        (h, p)
    };
    if host.is_empty() || !port_s.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid host or port");
    }
    let port = port_s.parse::<u16>().map_err(|_| "bad port")?;
    if port == 0 {
        return Err("port zero");
    }
    Ok((host.to_string(), port))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_host_port("localhost:8080"), Ok(("localhost".into(), 8080))); assert_eq!(split_host_port("[::1]:443"), Ok(("::1".into(), 443))); assert!(split_host_port(":80").is_err()); assert!(split_host_port("a:0").is_err()); } }"#
    ),
    task!(
        "rv99_140_canonicalize_whitespace_lines",
        "string_lex",
        "Normalize line endings (`\\r\\n`/`\\r` -> `\\n`), trim trailing spaces/tabs from every line, and drop empty leading/trailing lines.",
        "pub fn normalize_text_lines(raw: &str) -> String",
        r#"pub fn normalize_text_lines(raw: &str) -> String {
    let norm = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = norm
        .split('\n')
        .map(|l| l.trim_end_matches([' ', '\t']))
        .collect();
    while lines.first().is_some_and(|l| l.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(normalize_text_lines("\r\n  hi  \t\r\n\r\nbye \r\n\r\n"), "  hi\n\nbye"); } }"#
    ),
    task!(
        "rv99_141_camel_split_words",
        "string_lex",
        "Split a camelCase or PascalCase ASCII identifier into lowercase word tokens (`\"httpServerID\"` -> `[\"http\", \"server\", \"id\"]`).",
        "pub fn split_camel_tokens(ident: &str) -> Vec<String>",
        r#"pub fn split_camel_tokens(ident: &str) -> Vec<String> {
    let chars: Vec<char> = ident.chars().collect();
    let mut words = Vec::new();
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev_lower = i > 0 && chars[i - 1].is_ascii_lowercase();
        let next_lower = i + 1 < chars.len() && chars[i + 1].is_ascii_lowercase();
        if c.is_ascii_uppercase() && !cur.is_empty() && (prev_lower || next_lower) {
            words.push(std::mem::take(&mut cur));
        }
        if c.is_ascii_alphanumeric() {
            cur.push(c.to_ascii_lowercase());
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_camel_tokens("httpServerID"), vec!["http", "server", "id"]); } }"#
    ),
    task!(
        "rv99_142_percent_encode_unreserved",
        "format_parse",
        "Percent-encode all bytes of `input` EXCEPT RFC-3986 unreserved bytes (`A-Z`, `a-z`, `0-9`, `-`, `_`, `.`, `~`) using uppercase hex (`%20`, `%2F`).",
        "pub fn url_encode_unreserved(input: &str) -> String",
        r#"pub fn url_encode_unreserved(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(url_encode_unreserved("a b/c~1"), "a%20b%2Fc~1"); } }"#
    ),
    task!(
        "rv99_143_eval_boolean_expr_no_var",
        "parsing_grammar",
        "Evaluate a parenthesized boolean expression containing `true`, `false`, `!`, `&`, `|` with standard precedence (`!` > `&` > `|`). Return `Err` on syntax error.",
        "pub fn eval_bool_expr(expr: &str) -> Result<bool, &'static str>",
        r#"pub fn eval_bool_expr(expr: &str) -> Result<bool, &'static str> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Tok { True, False, Not, And, Or, LP, RP }
    let bytes = expr.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            i += 1;
        } else if expr[i..].starts_with("true") && !bytes.get(i + 4).is_some_and(|b| b.is_ascii_alphanumeric()) {
            toks.push(Tok::True); i += 4;
        } else if expr[i..].starts_with("false") && !bytes.get(i + 5).is_some_and(|b| b.is_ascii_alphanumeric()) {
            toks.push(Tok::False); i += 5;
        } else {
            match bytes[i] {
                b'!' => toks.push(Tok::Not),
                b'&' => toks.push(Tok::And),
                b'|' => toks.push(Tok::Or),
                b'(' => toks.push(Tok::LP),
                b')' => toks.push(Tok::RP),
                _ => return Err("bad token"),
            }
            i += 1;
        }
    }
    fn parse_or(t: &[Tok], p: &mut usize) -> Result<bool, &'static str> {
        let mut lhs = parse_and(t, p)?;
        while t.get(*p) == Some(&Tok::Or) {
            *p += 1;
            let rhs = parse_and(t, p)?;
            lhs = lhs || rhs;
        }
        Ok(lhs)
    }
    fn parse_and(t: &[Tok], p: &mut usize) -> Result<bool, &'static str> {
        let mut lhs = parse_not(t, p)?;
        while t.get(*p) == Some(&Tok::And) {
            *p += 1;
            let rhs = parse_not(t, p)?;
            lhs = lhs && rhs;
        }
        Ok(lhs)
    }
    fn parse_not(t: &[Tok], p: &mut usize) -> Result<bool, &'static str> {
        if t.get(*p) == Some(&Tok::Not) {
            *p += 1;
            return Ok(!parse_not(t, p)?);
        }
        match t.get(*p).copied() {
            Some(Tok::True) => { *p += 1; Ok(true) }
            Some(Tok::False) => { *p += 1; Ok(false) }
            Some(Tok::LP) => {
                *p += 1;
                let v = parse_or(t, p)?;
                if t.get(*p) != Some(&Tok::RP) { return Err("unclosed paren"); }
                *p += 1;
                Ok(v)
            }
            _ => Err("unexpected token"),
        }
    }
    let mut pos = 0usize;
    let res = parse_or(&toks, &mut pos)?;
    if pos != toks.len() { return Err("trailing tokens"); }
    Ok(res)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(eval_bool_expr("!false & (false | true)"), Ok(true)); assert!(eval_bool_expr("true &").is_err()); } }"#
    ),
    task!(
        "rv99_144_parse_toml_kv_table",
        "parsing_grammar",
        "Parse key-value config lines of `key = \"val\"` (stripping `#` comments outside quotes) into a `BTreeMap<String, String>`. Reject missing quotes or `=` with `Err(1_based_line)`.",
        "pub fn parse_quoted_kv_lines(raw: &str) -> Result<std::collections::BTreeMap<String, String>, usize>",
        r#"use std::collections::BTreeMap;

pub fn parse_quoted_kv_lines(raw: &str) -> Result<BTreeMap<String, String>, usize> {
    let mut out = BTreeMap::new();
    for (idx, line) in raw.lines().enumerate() {
        let ln = idx + 1;
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let Some((k, rest)) = t.split_once('=') else { return Err(ln); };
        let key = k.trim();
        if key.is_empty() { return Err(ln); }
        let val_raw = rest.trim();
        let Some(after_q) = val_raw.strip_prefix('"') else { return Err(ln); };
        let Some((val, tail)) = after_q.split_once('"') else { return Err(ln); };
        let tail_t = tail.trim();
        if !tail_t.is_empty() && !tail_t.starts_with('#') {
            return Err(ln);
        }
        out.insert(key.to_string(), val.to_string());
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = parse_quoted_kv_lines("name = \"vox\" # comment\n").unwrap(); assert_eq!(m.get("name"), Some(&"vox".into())); assert_eq!(parse_quoted_kv_lines("a = unquoted"), Err(1)); } }"#
    ),
    task!(
        "rv99_145_split_path_components",
        "parsing_grammar",
        "Normalize a POSIX-like relative path by collapsing `.` and resolving `..` where possible (preserving leading `..`s on relative paths, returning `\".\"` if empty).",
        "pub fn clean_rel_posix_path(path: &str) -> String",
        r#"pub fn clean_rel_posix_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|&p| p != "..") {
                    parts.pop();
                } else {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() { ".".to_string() } else { parts.join("/") }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(clean_rel_posix_path("a/./b/../c"), "a/c"); assert_eq!(clean_rel_posix_path("../a/../.."), "../.."); assert_eq!(clean_rel_posix_path("a/.."), "."); } }"#
    ),
    task!(
        "rv99_146_word_frequency_casefold",
        "string_lex",
        "Split `text` into alphanumeric words (converting to ASCII lowercase and splitting on non-alphanumeric chars) and return counts in a `BTreeMap<String, usize>`.",
        "pub fn count_alnum_words(text: &str) -> std::collections::BTreeMap<String, usize>",
        r#"use std::collections::BTreeMap;

pub fn count_alnum_words(text: &str) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    for w in text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()) {
        *map.entry(w.to_ascii_lowercase()).or_insert(0) += 1;
    }
    map
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = count_alnum_words("Rust, rust! 2024."); assert_eq!(m.get("rust"), Some(&2)); assert_eq!(m.get("2024"), Some(&1)); } }"#
    ),
    task!(
        "rv99_147_redact_bearer_tokens",
        "string_lex",
        "Replace any token immediately following ASCII case-insensitive `\"Bearer \"` (up to whitespace) with `\"[REDACTED]\"`.",
        "pub fn redact_bearer(text: &str) -> String",
        r#"pub fn redact_bearer(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let lower = text.to_ascii_lowercase();
    while i < text.len() {
        if lower[i..].starts_with("bearer ") {
            out.push_str(&text[i..i + 7]);
            i += 7;
            let start = i;
            while i < text.len() && !text.as_bytes()[i].is_ascii_whitespace() {
                i += 1;
            }
            if i > start {
                out.push_str("[REDACTED]");
            }
        } else {
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(redact_bearer("auth: bearer sk_12345 next"), "auth: bearer [REDACTED] next"); } }"#
    ),
    task!(
        "rv99_148_expand_template_braces_escaped",
        "format_parse",
        "Expand `{name}` placeholders using `vars`, treating `{{` as literal `{` and `}}` as literal `}`; return `Err` on lone braces or missing key.",
        "pub fn format_escaped_braces(tpl: &str, vars: &std::collections::HashMap<&str, &str>) -> Result<String, String>",
        r#"use std::collections::HashMap;

pub fn format_escaped_braces(tpl: &str, vars: &HashMap<&str, &str>) -> Result<String, String> {
    let mut out = String::new();
    let mut chars = tpl.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            if chars.peek() == Some(&'{') {
                chars.next();
                out.push('{');
            } else {
                let mut key = String::new();
                let mut closed = false;
                for ch in chars.by_ref() {
                    if ch == '}' {
                        closed = true;
                        break;
                    }
                    key.push(ch);
                }
                if !closed {
                    return Err("unclosed brace".into());
                }
                let val = vars.get(key.as_str()).ok_or_else(|| key.clone())?;
                out.push_str(val);
            }
        } else if c == '}' {
            if chars.peek() == Some(&'}') {
                chars.next();
                out.push('}');
            } else {
                return Err("stray closing brace".into());
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let vars = HashMap::from([("x", "42")]); assert_eq!(format_escaped_braces("{{x}}={x}", &vars), Ok("{x}=42".into())); assert!(format_escaped_braces("{missing}", &vars).is_err()); } }"#
    ),
    task!(
        "rv99_149_parse_mac_address",
        "format_parse",
        "Parse a 6-octet `:`-separated MAC address (`\"01:23:45:67:89:ab\"`) into `[u8; 6]`; reject wrong group counts or non-2-digit hex octets.",
        "pub fn parse_mac_bytes(s: &str) -> Option<[u8; 6]>",
        r#"pub fn parse_mac_bytes(s: &str) -> Option<[u8; 6]> {
    let mut out = [0u8; 6];
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 6 {
        return None;
    }
    for (i, part) in parts.into_iter().enumerate() {
        if part.len() != 2 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        out[i] = u8::from_str_radix(part, 16).ok()?;
    }
    Some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_mac_bytes("aa:BB:00:ff:12:34"), Some([0xaa, 0xbb, 0x00, 0xff, 0x12, 0x34])); assert_eq!(parse_mac_bytes("aa:b:00:ff:12:34"), None); } }"#
    ),
    task!(
        "rv99_150_indent_lines_nonempty",
        "string_lex",
        "Prefix each non-empty line in `text` (preserving `\\n` joins) with `spaces` ASCII spaces while leaving empty lines completely empty.",
        "pub fn indent_nonblank_lines(text: &str, spaces: usize) -> String",
        r#"pub fn indent_nonblank_lines(text: &str, spaces: usize) -> String {
    let pad = " ".repeat(spaces);
    text.split('\n')
        .map(|l| if l.is_empty() { String::new() } else { format!("{pad}{l}") })
        .collect::<Vec<_>>()
        .join("\n")
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(indent_nonblank_lines("a\n\nb", 2), "  a\n\n  b"); } }"#
    ),
    task!(
        "rv99_151_extract_bracketed_tags",
        "parsing_grammar",
        "Extract non-empty `[tag]` payloads from `text` in order without nested brackets.",
        "pub fn extract_square_tags(text: &str) -> Vec<&str>",
        r#"pub fn extract_square_tags(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else { break; };
        let inner = &after[..close];
        if !inner.is_empty() && !inner.contains('[') {
            out.push(inner);
        }
        rest = &after[close + 1..];
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(extract_square_tags("hi [v1] and [] and [ok]!"), vec!["v1", "ok"]); } }"#
    ),
    task!(
        "rv99_152_is_balanced_html_simple",
        "parsing_grammar",
        "Validate simple XML/HTML tag nesting (`<tag>` and `</tag>`, ignoring self-closing `<tag/>` and text between tags; no attributes).",
        "pub fn validate_simple_tags(doc: &str) -> bool",
        r#"pub fn validate_simple_tags(doc: &str) -> bool {
    let mut stack: Vec<&str> = Vec::new();
    let mut rest = doc;
    while let Some(lt) = rest.find('<') {
        let after = &rest[lt + 1..];
        let Some(gt) = after.find('>') else { return false; };
        let tag = after[..gt].trim();
        if tag.is_empty() {
            return false;
        }
        if let Some(name) = tag.strip_prefix('/') {
            if stack.pop() != Some(name.trim()) {
                return false;
            }
        } else if !tag.ends_with('/') {
            stack.push(tag);
        }
        rest = &after[gt + 1..];
    }
    !rest.contains('>') && stack.is_empty()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(validate_simple_tags("<a><b><br/></b></a>")); assert!(!validate_simple_tags("<a><b></a></b>")); } }"#
    ),
    task!(
        "rv99_153_common_suffix_chars",
        "string_lex",
        "Return the longest common `char` suffix across `strings` (`\"\"` if empty).",
        "pub fn longest_common_suffix(strings: &[&str]) -> String",
        r#"pub fn longest_common_suffix(strings: &[&str]) -> String {
    let Some(&first) = strings.first() else {
        return String::new();
    };
    let mut suf: Vec<char> = first.chars().rev().collect();
    for &s in &strings[1..] {
        let keep = suf.iter().zip(s.chars().rev()).take_while(|(a, b)| **a == *b).count();
        suf.truncate(keep);
        if suf.is_empty() {
            break;
        }
    }
    suf.into_iter().rev().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(longest_common_suffix(&["test.rs", "main.rs", "lib.rs"]), ".rs"); } }"#
    ),
    task!(
        "rv99_154_unescape_c_simple",
        "string_lex",
        "Unescape `\\n`, `\\t`, `\\r`, `\\\\`, and `\\\"` inside `s`; return `Err(\"trailing backslash\")` or `Err(\"unknown escape\")` on invalid sequences.",
        "pub fn unescape_basic(s: &str) -> Result<String, &'static str>",
        r#"pub fn unescape_basic(s: &str) -> Result<String, &'static str> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some(_) => return Err("unknown escape"),
                None => return Err("trailing backslash"),
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(unescape_basic("a\\nb\\t\\\"c\\\""), Ok("a\nb\t\"c\"".into())); assert_eq!(unescape_basic("a\\x"), Err("unknown escape")); } }"#
    ),
    task!(
        "rv99_155_parse_hex_color_rgb",
        "format_parse",
        "Parse `#RRGGBB` or `#RGB` ASCII hex color into `Some((r, g, b))` (`#RGB` duplicates nibbles e.g. `#f0a -> (255, 0, 170)`).",
        "pub fn parse_hex_color(code: &str) -> Option<(u8, u8, u8)>",
        r#"pub fn parse_hex_color(code: &str) -> Option<(u8, u8, u8)> {
    let hex = code.trim().strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let b = hex.as_bytes();
            let d = |x: u8| u8::from_str_radix(std::str::from_utf8(&[x]).ok()?, 16).ok().map(|v| v * 17);
            Some((d(b[0])?, d(b[1])?, d(b[2])?))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_hex_color("#f0a"), Some((255, 0, 170))); assert_eq!(parse_hex_color("#102030"), Some((16, 32, 48))); assert_eq!(parse_hex_color("#1234"), None); } }"##
    ),
    task!(
        "rv99_156_is_valid_ascii_ident",
        "string_lex",
        "Return `true` iff `s` is non-empty, starts with `[A-Za-z_]`, and continues with `[A-Za-z0-9_]`.",
        "pub fn is_valid_ident(s: &str) -> bool",
        r#"pub fn is_valid_ident(s: &str) -> bool {
    let mut b = s.bytes();
    let Some(first) = b.next() else { return false; };
    (first.is_ascii_alphabetic() || first == b'_') && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(is_valid_ident("_foo2")); assert!(!is_valid_ident("2foo")); assert!(!is_valid_ident("")); } }"#
    ),
    task!(
        "rv99_157_split_quoted_lines_csv_count",
        "parsing_grammar",
        "Count commas in `line` that occur OUTSIDE balanced `\"...\"` double quotes (with `\"\"` escaped inside quotes); return `None` if quotes are unclosed.",
        "pub fn count_unquoted_commas(line: &str) -> Option<usize>",
        r#"pub fn count_unquoted_commas(line: &str) -> Option<usize> {
    let mut count = 0usize;
    let mut in_q = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_q {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                } else {
                    in_q = false;
                }
            }
        } else if c == '"' {
            in_q = true;
        } else if c == ',' {
            count += 1;
        }
    }
    (!in_q).then_some(count)
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_unquoted_commas(r#"a,"b,c",d"#), Some(2)); assert_eq!(count_unquoted_commas("\"abc"), None); } }"##
    ),
    task!(
        "rv99_158_parse_int_ranges_csv",
        "format_parse",
        "Parse comma-separated `N` or `A..=B` signed `i64` ranges into a flattened `Vec<i64>` (`Err` if `A > B`, empty, or malformed).",
        "pub fn expand_inclusive_ranges_csv(spec: &str) -> Result<Vec<i64>, String>",
        r#"pub fn expand_inclusive_ranges_csv(spec: &str) -> Result<Vec<i64>, String> {
    let s = spec.trim();
    if s.is_empty() {
        return Err("empty".into());
    }
    let mut out = Vec::new();
    for seg in s.split(',') {
        let t = seg.trim();
        if let Some((a_s, b_s)) = t.split_once("..=") {
            let a = a_s.trim().parse::<i64>().map_err(|e| e.to_string())?;
            let b = b_s.trim().parse::<i64>().map_err(|e| e.to_string())?;
            if a > b {
                return Err("inverted range".into());
            }
            for v in a..=b {
                out.push(v);
            }
        } else {
            out.push(t.parse::<i64>().map_err(|e| e.to_string())?);
        }
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(expand_inclusive_ranges_csv("1, 3..=5, -1"), Ok(vec![1, 3, 4, 5, -1])); assert!(expand_inclusive_ranges_csv("5..=3").is_err()); } }"#
    ),
    task!(
        "rv99_159_parse_signed_hex_or_dec",
        "format_parse",
        "Parse optional `+`/`-` integer literal supporting decimal (`\"-42\"`) or `0x`/`0X` hex (`\"-0xff\"`, `\"0x10\"`) into `i64` (`checked_neg` for `-` bounds).",
        "pub fn parse_flex_int_i64(s: &str) -> Option<i64>",
        r#"pub fn parse_flex_int_i64(s: &str) -> Option<i64> {
    let t = s.trim();
    let (neg, rest) = if let Some(r) = t.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = t.strip_prefix('+') {
        (false, r)
    } else {
        (false, t)
    };
    let mag = if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        if hex.is_empty() { return None; }
        u64::from_str_radix(hex, 16).ok()?
    } else {
        rest.parse::<u64>().ok()?
    };
    if neg {
        if mag == (i64::MIN.unsigned_abs()) {
            Some(i64::MIN)
        } else if mag <= i64::MAX as u64 {
            Some(-(mag as i64))
        } else {
            None
        }
    } else {
        i64::try_from(mag).ok()
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_flex_int_i64("-0x1a"), Some(-26)); assert_eq!(parse_flex_int_i64("+42"), Some(42)); assert_eq!(parse_flex_int_i64("-9223372036854775808"), Some(i64::MIN)); } }"#
    ),
    task!(
        "rv99_160_mask_email_local_part",
        "string_lex",
        "Mask an email string `\"local@domain\"`: keep the first byte/char of `local`, replace the rest of `local` with `'***'` (if length >= 2, else `\"*\"`), and preserve `@domain`; return `None` if `'@'` is missing or empty.",
        "pub fn mask_email(addr: &str) -> Option<String>",
        r#"pub fn mask_email(addr: &str) -> Option<String> {
    let (local, domain) = addr.trim().split_once('@')?;
    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return None;
    }
    let first = local.chars().next()?;
    let masked = if local.chars().count() == 1 {
        "*".to_string()
    } else {
        format!("{first}***")
    };
    Some(format!("{masked}@{domain}"))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(mask_email("alice@vox.org"), Some("a***@vox.org".into())); assert_eq!(mask_email("a@b.co"), Some("*@b.co".into())); } }"#
    ),
    task!(
        "rv99_161_parse_bool_flag_strict",
        "format_parse",
        "Parse case-insensitive `\"true\"`/`\"1\"`/`\"yes\"`/`\"on\"` -> `Some(true)`, `\"false\"`/`\"0\"`/`\"no\"`/`\"off\"` -> `Some(false)`, else `None`.",
        "pub fn parse_env_bool(raw: &str) -> Option<bool>",
        r#"pub fn parse_env_bool(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_env_bool(" YES "), Some(true)); assert_eq!(parse_env_bool("Off"), Some(false)); assert_eq!(parse_env_bool("maybe"), None); } }"#
    ),
    task!(
        "rv99_162_replace_env_placeholders",
        "string_lex",
        "Expand `$NAME` or `${NAME}` tokens (ASCII identifier `[A-Za-z_][A-Za-z0-9_]*`) from `vars`, leaving missing keys empty `\"\"`.",
        "pub fn expand_shell_vars(input: &str, vars: &std::collections::HashMap<&str, &str>) -> String",
        r#"use std::collections::HashMap;

pub fn expand_shell_vars(input: &str, vars: &HashMap<&str, &str>) -> String {
    let b = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'$' {
            if b.get(i + 1) == Some(&b'{') {
                if let Some(rel_end) = input[i + 2..].find('}') {
                    let name = &input[i + 2..i + 2 + rel_end];
                    if let Some(val) = vars.get(name) {
                        out.push_str(val);
                    }
                    i += 3 + rel_end;
                    continue;
                }
            } else if b.get(i + 1).is_some_and(|&c| c.is_ascii_alphabetic() || c == b'_') {
                let start = i + 1;
                let mut end = start;
                while end < b.len() && (b[end].is_ascii_alphanumeric() || b[end] == b'_') {
                    end += 1;
                }
                let name = &input[start..end];
                if let Some(val) = vars.get(name) {
                    out.push_str(val);
                }
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = HashMap::from([("USER", "vox")]); assert_eq!(expand_shell_vars("users/$USER/${MISSING}ok", &m), "users/vox/ok"); } }"#
    ),
    task!(
        "rv99_163_parse_http_status_line",
        "format_parse",
        "Parse `\"HTTP/1.1 200 OK\"` -> `Ok((version, status_u16, reason))` (`version` non-empty starting with `HTTP/`, `100 <= status <= 599`); `Err` if invalid.",
        "pub fn parse_http_status_line(line: &str) -> Result<(String, u16, String), &'static str>",
        r#"pub fn parse_http_status_line(line: &str) -> Result<(String, u16, String), &'static str> {
    let mut parts = line.trim().splitn(3, ' ');
    let ver = parts.next().ok_or("missing version")?;
    let code_s = parts.next().ok_or("missing code")?;
    let reason = parts.next().unwrap_or("").trim().to_string();
    if !ver.starts_with("HTTP/") || ver.len() <= 5 {
        return Err("bad version");
    }
    let code = code_s.parse::<u16>().map_err(|_| "bad code")?;
    if !(100..=599).contains(&code) {
        return Err("code out of range");
    }
    Ok((ver.to_string(), code, reason))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_http_status_line("HTTP/1.1 404 Not Found"), Ok(("HTTP/1.1".into(), 404, "Not Found".into()))); assert!(parse_http_status_line("HTTP/1.1 99 Low").is_err()); } }"#
    ),
    task!(
        "rv99_164_escape_xml_entities",
        "string_lex",
        "Escape `&`, `<`, `>`, `\"`, `'` into `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`.",
        "pub fn escape_xml_text(s: &str) -> String",
        r#"pub fn escape_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(escape_xml_text("<tag a='1'>&</tag>"), "&lt;tag a=&apos;1&apos;&gt;&amp;&lt;/tag&gt;"); } }"#
    ),
    task!(
        "rv99_165_parse_key_dot_path",
        "parsing_grammar",
        "Lookup a nested value in `&serde_json_free::Node`? Keep std-only: define `pub enum Val { Str(String), Map(std::collections::BTreeMap<String, Val>) }` and `pub fn get_dot_path<'a>(root: &'a Val, path: &str) -> Option<&'a str>` traversing `.`-separated segments.",
        "pub fn get_dot_path<'a>(root: &'a Val, path: &str) -> Option<&'a str>",
        r#"use std::collections::BTreeMap;

pub enum Val {
    Str(String),
    Map(BTreeMap<String, Val>),
}

pub fn get_dot_path<'a>(root: &'a Val, path: &str) -> Option<&'a str> {
    let mut cur = root;
    for seg in path.split('.') {
        match cur {
            Val::Map(m) => cur = m.get(seg)?,
            Val::Str(_) => return None,
        }
    }
    match cur {
        Val::Str(s) => Some(s.as_str()),
        Val::Map(_) => None,
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let inner = BTreeMap::from([("host".into(), Val::Str("127.0.0.1".into()))]); let root = Val::Map(BTreeMap::from([("db".into(), Val::Map(inner))])); assert_eq!(get_dot_path(&root, "db.host"), Some("127.0.0.1")); assert_eq!(get_dot_path(&root, "db"), None); } }"#
    ),
];

const BITS_AND_CODECS: &[CuratedRustTask] = &[
    task!(
        "rv99_166_pack_rgb565_u16",
        "bit_bytes",
        "Pack `(r, g, b)` `(u8, u8, u8)` into RGB565 `u16`: top 5 bits of `r` in bits `11..16`, top 6 bits of `g` in bits `5..11`, top 5 bits of `b` in bits `0..5`.",
        "pub fn rgb888_to_565(r: u8, g: u8, b: u8) -> u16",
        r#"pub fn rgb888_to_565(r: u8, g: u8, b: u8) -> u16 {
    ((u16::from(r) >> 3) << 11) | ((u16::from(g) >> 2) << 5) | (u16::from(b) >> 3)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(rgb888_to_565(0xFF, 0xFF, 0xFF), 0xFFFF); assert_eq!(rgb888_to_565(0xFF, 0, 0), 0xF800); } }"#
    ),
    task!(
        "rv99_167_unpack_rgb565_u16",
        "bit_bytes",
        "Unpack RGB565 `u16` fields `(r5, g6, b5)` scaled to 8-bit `(r5 << 3, g6 << 2, b5 << 3)`.",
        "pub fn rgb565_top_bits(pixel: u16) -> (u8, u8, u8)",
        r#"pub fn rgb565_top_bits(pixel: u16) -> (u8, u8, u8) {
    let r = (((pixel >> 11) & 0x1F) as u8) << 3;
    let g = (((pixel >> 5) & 0x3F) as u8) << 2;
    let b = ((pixel & 0x1F) as u8) << 3;
    (r, g, b)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(rgb565_top_bits(0xF800), (0xF8, 0, 0)); } }"#
    ),
    task!(
        "rv99_168_utf8_encode_codepoint_len",
        "bit_bytes",
        "Encode `Vec<u32>` Unicode scalar values into `Some(String)` if every `u32` is a valid `char::from_u32`, else `None`.",
        "pub fn scalars_to_string(cps: &[u32]) -> Option<String>",
        r#"pub fn scalars_to_string(cps: &[u32]) -> Option<String> {
    cps.iter().map(|&cp| char::from_u32(cp)).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(scalars_to_string(&[0x76, 0x6F, 0x78]), Some("vox".into())); assert_eq!(scalars_to_string(&[0xD800]), None); } }"#
    ),
    task!(
        "rv99_169_base32_hex_nibble_encode",
        "bit_bytes",
        "Encode `bytes` to lowercase hexadecimal string (`\"\"` for empty input).",
        "pub fn bytes_to_lower_hex(bytes: &[u8]) -> String",
        r#"pub fn bytes_to_lower_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(bytes_to_lower_hex(&[0x00, 0xAB, 0x5F]), "00ab5f"); } }"#
    ),
    task!(
        "rv99_170_read_u32_le_chunks",
        "bit_bytes",
        "Decode `bytes` as little-endian `u32` words; return `Err(\"unaligned length\")` if `bytes.len() % 4 != 0`.",
        "pub fn decode_u32_le_words(bytes: &[u8]) -> Result<Vec<u32>, &'static str>",
        r#"pub fn decode_u32_le_words(bytes: &[u8]) -> Result<Vec<u32>, &'static str> {
    if bytes.len() % 4 != 0 {
        return Err("unaligned length");
    }
    Ok(bytes
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(decode_u32_le_words(&[1, 0, 0, 0, 0xFF, 0x01, 0, 0]), Ok(vec![1, 0x01FF])); assert_eq!(decode_u32_le_words(&[1, 2]), Err("unaligned length")); } }"#
    ),
    task!(
        "rv99_171_encode_u64_be_stream",
        "bit_bytes",
        "Encode a slice of `u64` values into big-endian bytes.",
        "pub fn encode_u64_be_words(words: &[u64]) -> Vec<u8>",
        r#"pub fn encode_u64_be_words(words: &[u64]) -> Vec<u8> {
    let mut out = Vec::with_capacity(words.len() * 8);
    for &w in words {
        out.extend_from_slice(&w.to_be_bytes());
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(encode_u64_be_words(&[0x0102_0304_0506_0708]), vec![1, 2, 3, 4, 5, 6, 7, 8]); } }"#
    ),
    task!(
        "rv99_172_xor_checksum_bytes",
        "bit_bytes",
        "Compute `(xor_fold, sum_mod_256)` over `bytes` as `(u8, u8)` (`(0, 0)` on empty).",
        "pub fn xor_and_sum_u8(bytes: &[u8]) -> (u8, u8)",
        r#"pub fn xor_and_sum_u8(bytes: &[u8]) -> (u8, u8) {
    let mut x = 0u8;
    let mut s = 0u8;
    for &b in bytes {
        x ^= b;
        s = s.wrapping_add(b);
    }
    (x, s)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(xor_and_sum_u8(&[200, 100]), (200 ^ 100, 44)); } }"#
    ),
    task!(
        "rv99_173_adler32_checksum",
        "bit_bytes",
        "Compute the RFC-1950 Adler-32 checksum (`MOD = 65521`, `a = 1`, `b = 0`) over `data`.",
        "pub fn adler32(data: &[u8]) -> u32",
        r#"pub fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398); assert_eq!(adler32(b""), 1); } }"#
    ),
    task!(
        "rv99_174_luhn_digit_check",
        "bit_bytes",
        "Return `true` iff `digits` (stripping ASCII spaces; >= 2 ASCII digits, no non-digit/non-space chars) passes the Luhn mod-10 check.",
        "pub fn is_valid_luhn(digits: &str) -> bool",
        r#"pub fn is_valid_luhn(digits: &str) -> bool {
    let mut vals = Vec::new();
    for b in digits.bytes() {
        if b == b' ' {
            continue;
        }
        if !b.is_ascii_digit() {
            return false;
        }
        vals.push(u32::from(b - b'0'));
    }
    if vals.len() < 2 {
        return false;
    }
    let mut sum = 0u32;
    for (i, &d) in vals.iter().rev().enumerate() {
        if i % 2 == 1 {
            let doubled = d * 2;
            sum += if doubled > 9 { doubled - 9 } else { doubled };
        } else {
            sum += d;
        }
    }
    sum % 10 == 0
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(is_valid_luhn("79927398713")); assert!(!is_valid_luhn("79927398714")); assert!(!is_valid_luhn("0")); } }"#
    ),
    task!(
        "rv99_175_base64_url_nopad_encode",
        "bit_bytes",
        "Encode `data` into RFC-4648 URL-safe Base64 without padding (`-` and `_`, omitting `=`).",
        "pub fn base64url_encode_nopad(data: &[u8]) -> String",
        r#"pub fn base64url_encode_nopad(data: &[u8]) -> String {
    const ALPHA: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let t = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHA[((t >> 18) & 0x3F) as usize] as char);
        out.push(ALPHA[((t >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHA[((t >> 6) & 0x3F) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHA[(t & 0x3F) as usize] as char);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(base64url_encode_nopad(b"f"), "Zg"); assert_eq!(base64url_encode_nopad(&[0xFB, 0xFF]), "-_8"); } }"#
    ),
    task!(
        "rv99_176_bit_reverse_u32_range",
        "bit_bytes",
        "Extract `width` bits from `val` starting at LSB offset `shift` (`(val >> shift) & mask`) returning `0` if `width == 0 || shift >= 64` (`width >= 64` takes all shifted bits).",
        "pub fn extract_u64_bitfield(val: u64, shift: u32, width: u32) -> u64",
        r#"pub fn extract_u64_bitfield(val: u64, shift: u32, width: u32) -> u64 {
    if width == 0 || shift >= 64 {
        return 0;
    }
    let shifted = val >> shift;
    if width >= 64 {
        shifted
    } else {
        shifted & ((1u64 << width) - 1)
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(extract_u64_bitfield(0xABCD_1234, 8, 8), 0x12); assert_eq!(extract_u64_bitfield(u64::MAX, 0, 64), u64::MAX); assert_eq!(extract_u64_bitfield(u64::MAX, 64, 4), 0); } }"#
    ),
    task!(
        "rv99_177_set_u64_bitfield",
        "bit_bytes",
        "Insert low `width` bits of `field` at bit offset `shift` inside `base` (no-op if `width == 0 || shift >= 64`).",
        "pub fn replace_u64_bitfield(base: u64, shift: u32, width: u32, field: u64) -> u64",
        r#"pub fn replace_u64_bitfield(base: u64, shift: u32, width: u32, field: u64) -> u64 {
    if width == 0 || shift >= 64 {
        return base;
    }
    let eff = width.min(64 - shift);
    let mask = if eff == 64 { u64::MAX } else { ((1u64 << eff) - 1) << shift };
    (base & !mask) | ((field << shift) & mask)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(replace_u64_bitfield(0x1122_3344, 8, 8, 0xFF), 0x1122_FF44); } }"#
    ),
    task!(
        "rv99_178_encode_length_prefixed_strs",
        "bit_bytes",
        "Encode `&[&str]` into bytes where each string is prefixed with a 4-byte little-endian `u32` byte length.",
        "pub fn encode_len32_strings(items: &[&str]) -> Result<Vec<u8>, &'static str>",
        r#"pub fn encode_len32_strings(items: &[&str]) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::new();
    for &s in items {
        let len = u32::try_from(s.len()).map_err(|_| "string too large")?;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(encode_len32_strings(&["hi", ""]), Ok(vec![2, 0, 0, 0, b'h', b'i', 0, 0, 0, 0])); } }"#
    ),
    task!(
        "rv99_179_decode_length_prefixed_strs",
        "bit_bytes",
        "Decode UTF-8 strings from `encode_len32_strings` format (`u32` LE byte length followed by UTF-8 bytes); fail cleanly on truncation or invalid UTF-8.",
        "pub fn decode_len32_strings(bytes: &[u8]) -> Result<Vec<String>, &'static str>",
        r#"pub fn decode_len32_strings(bytes: &[u8]) -> Result<Vec<String>, &'static str> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 4 > bytes.len() {
            return Err("truncated len");
        }
        let len = u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        i += 4;
        if i + len > bytes.len() {
            return Err("truncated payload");
        }
        let s = std::str::from_utf8(&bytes[i..i + len]).map_err(|_| "bad utf8")?;
        out.push(s.to_string());
        i += len;
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(decode_len32_strings(&[2, 0, 0, 0, b'o', b'k', 0, 0, 0, 0]), Ok(vec!["ok".into(), "".into()])); assert!(decode_len32_strings(&[5, 0, 0, 0, b'a']).is_err()); } }"#
    ),
    task!(
        "rv99_180_xor_cipher_repeating_key",
        "bit_bytes",
        "XOR-transform `data` against repeating `key` bytes (`Err(\"empty key\")` if `key.is_empty()`).",
        "pub fn xor_repeating(data: &[u8], key: &[u8]) -> Result<Vec<u8>, &'static str>",
        r#"pub fn xor_repeating(data: &[u8], key: &[u8]) -> Result<Vec<u8>, &'static str> {
    if key.is_empty() {
        return Err("empty key");
    }
    Ok(data.iter().enumerate().map(|(i, &b)| b ^ key[i % key.len()]).collect())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let enc = xor_repeating(b"hello", b"ab").unwrap(); assert_eq!(xor_repeating(&enc, b"ab").unwrap(), b"hello"); assert_eq!(xor_repeating(b"a", b""), Err("empty key")); } }"#
    ),
    task!(
        "rv99_181_pack_nibbles_even_odd",
        "bit_bytes",
        "Pack pairs of 4-bit nibbles (`<= 15`) into bytes `(high << 4) | low`; pad a trailing odd nibble with `0` low nibble. Return `Err` if any nibble `> 15`.",
        "pub fn pack_nibble_pairs(nibbles: &[u8]) -> Result<Vec<u8>, &'static str>",
        r#"pub fn pack_nibble_pairs(nibbles: &[u8]) -> Result<Vec<u8>, &'static str> {
    if nibbles.iter().any(|&n| n > 15) {
        return Err("nibble out of range");
    }
    Ok(nibbles
        .chunks(2)
        .map(|c| (c[0] << 4) | *c.get(1).unwrap_or(&0))
        .collect())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(pack_nibble_pairs(&[0xA, 0xB, 0xC]), Ok(vec![0xAB, 0xC0])); assert!(pack_nibble_pairs(&[16]).is_err()); } }"#
    ),
    task!(
        "rv99_182_utf8_char_indices_slice",
        "bit_bytes",
        "Return byte range `(start, end)` containing `count` UTF-8 chars starting at char index `char_start` (`None` if `char_start > total_chars`; clamp end to `s.len()`).",
        "pub fn char_window_byte_span(s: &str, char_start: usize, count: usize) -> Option<(usize, usize)>",
        r#"pub fn char_window_byte_span(s: &str, char_start: usize, count: usize) -> Option<(usize, usize)> {
    let total = s.chars().count();
    if char_start > total {
        return None;
    }
    let start = s.char_indices().nth(char_start).map_or(s.len(), |(i, _)| i);
    let end_char = char_start.saturating_add(count).min(total);
    let end = s.char_indices().nth(end_char).map_or(s.len(), |(i, _)| i);
    Some((start, end))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(char_window_byte_span("aéb", 1, 1), Some((1, 3))); assert_eq!(char_window_byte_span("ab", 5, 1), None); } }"#
    ),
    task!(
        "rv99_183_count_bits_matching_mask",
        "bit_bytes",
        "Return `(all_bits_match, any_bit_matches)` testing whether `flags` has ALL bits in `mask` set and ANY bit in `mask` set.",
        "pub fn test_flag_mask(flags: u64, mask: u64) -> (bool, bool)",
        r#"pub fn test_flag_mask(flags: u64, mask: u64) -> (bool, bool) {
    ((flags & mask) == mask, (flags & mask) != 0)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(test_flag_mask(0b1010, 0b1100), (false, true)); assert_eq!(test_flag_mask(0b1110, 0b1100), (true, true)); } }"#
    ),
    task!(
        "rv99_184_endian_swap_u32_slice",
        "bit_bytes",
        "Return a `Vec<u32>` where each element's byte order is swapped (`swap_bytes()`).",
        "pub fn bswap_u32_vec(words: &[u32]) -> Vec<u32>",
        r#"pub fn bswap_u32_vec(words: &[u32]) -> Vec<u32> {
    words.iter().map(|w| w.swap_bytes()).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(bswap_u32_vec(&[0x1234_5678]), vec![0x7856_3412]); } }"#
    ),
    task!(
        "rv99_185_morton_interleave_u16",
        "bit_bytes",
        "Interleave 16-bit `(x, y)` coordinates into a 32-bit Morton Z-order code where bit `i` of `x` goes to bit `2*i` and bit `i` of `y` goes to bit `2*i + 1`.",
        "pub fn morton_encode_u16(x: u16, y: u16) -> u32",
        r#"pub fn morton_encode_u16(x: u16, y: u16) -> u32 {
    let mut z = 0u32;
    for i in 0..16u32 {
        z |= (u32::from((x >> i) & 1) << (2 * i)) | (u32::from((y >> i) & 1) << (2 * i + 1));
    }
    z
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(morton_encode_u16(0b10, 0b01), 0b0110); assert_eq!(morton_encode_u16(0xFFFF, 0), 0x5555_5555); } }"#
    ),
    task!(
        "rv99_186_morton_deinterleave_u32",
        "bit_bytes",
        "Decode a 32-bit Morton Z-order code back into `(x: u16, y: u16)` (inverse of bit-interleaving).",
        "pub fn morton_decode_u32(z: u32) -> (u16, u16)",
        r#"pub fn morton_decode_u32(z: u32) -> (u16, u16) {
    let (mut x, mut y) = (0u16, 0u16);
    for i in 0..16u32 {
        x |= (((z >> (2 * i)) & 1) as u16) << i;
        y |= (((z >> (2 * i + 1)) & 1) as u16) << i;
    }
    (x, y)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(morton_decode_u32(0b0110), (0b10, 0b01)); assert_eq!(morton_decode_u32(0x5555_5555), (0xFFFF, 0)); } }"#
    ),
    task!(
        "rv99_187_pack_bools_lsb",
        "bit_bytes",
        "Pack `&[bool]` LSB-first into bytes (`bits[8*j + k]` sets bit `k` of byte `j`), returning `Vec<u8>`.",
        "pub fn pack_bools_to_bytes(bits: &[bool]) -> Vec<u8>",
        r#"pub fn pack_bools_to_bytes(bits: &[bool]) -> Vec<u8> {
    bits.chunks(8)
        .map(|chunk| {
            let mut b = 0u8;
            for (k, &flag) in chunk.iter().enumerate() {
                if flag {
                    b |= 1u8 << k;
                }
            }
            b
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(pack_bools_to_bytes(&[true, false, true, false, false, false, false, false, false, true]), vec![0b0000_0101, 0b0000_0010]); } }"#
    ),
    task!(
        "rv99_188_cobs_encode",
        "bit_bytes",
        "Encode `input` using Consistent Overhead Byte Stuffing (COBS): frame non-zero segments with distance-to-next-zero bytes (`0x01`..=`0xFF`), splitting runs >= 254 bytes without inserting a trailing zero delimiter.",
        "pub fn cobs_encode_bytes(input: &[u8]) -> Vec<u8>",
        r#"pub fn cobs_encode_bytes(input: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8];
    let mut code_idx = 0usize;
    let mut code = 1u8;
    for &b in input {
        if b == 0 {
            out[code_idx] = code;
            code_idx = out.len();
            out.push(0);
            code = 1;
        } else {
            out.push(b);
            code += 1;
            if code == 0xFF {
                out[code_idx] = code;
                code_idx = out.len();
                out.push(0);
                code = 1;
            }
        }
    }
    out[code_idx] = code;
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(cobs_encode_bytes(&[0]), vec![1, 1]); assert_eq!(cobs_encode_bytes(&[1, 0, 2]), vec![2, 1, 2, 2]); } }"#
    ),
    task!(
        "rv99_189_cobs_decode",
        "bit_bytes",
        "Decode COBS-encoded bytes back to original payload; return `Err(\"bad cobs\")` if empty, contains unexpected `0`, or truncated.",
        "pub fn cobs_decode_bytes(encoded: &[u8]) -> Result<Vec<u8>, &'static str>",
        r#"pub fn cobs_decode_bytes(encoded: &[u8]) -> Result<Vec<u8>, &'static str> {
    if encoded.is_empty() {
        return Err("bad cobs");
    }
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < encoded.len() {
        let code = encoded[i];
        if code == 0 {
            return Err("bad cobs");
        }
        i += 1;
        let run = usize::from(code) - 1;
        if i + run > encoded.len() {
            return Err("bad cobs");
        }
        for &b in &encoded[i..i + run] {
            if b == 0 {
                return Err("bad cobs");
            }
            out.push(b);
        }
        i += run;
        if code < 0xFF && i < encoded.len() {
            out.push(0);
        }
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(cobs_decode_bytes(&[2, 1, 2, 2]), Ok(vec![1, 0, 2])); assert_eq!(cobs_decode_bytes(&[1, 1]), Ok(vec![0])); assert!(cobs_decode_bytes(&[4, 1]).is_err()); } }"#
    ),
    task!(
        "rv99_190_parity_even_bit_u8",
        "bit_bytes",
        "Return `(data & 0x7F) | (even_parity_bit << 7)` setting bit 7 so the resulting byte has an even number of set bits (only looking at low 7 bits).",
        "pub fn encode_7bit_even_parity(data7: u8) -> u8",
        r#"pub fn encode_7bit_even_parity(data7: u8) -> u8 {
    let low = data7 & 0x7F;
    let parity = (low.count_ones() & 1) as u8;
    low | (parity << 7)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(encode_7bit_even_parity(0b0101_0100).count_ones() % 2, 0); assert_eq!(encode_7bit_even_parity(0).count_ones(), 0); } }"#
    ),
    task!(
        "rv99_191_binary_to_gray_u64",
        "bit_bytes",
        "Convert an unsigned binary integer `n` to its reflected binary Gray code `n ^ (n >> 1)`.",
        "pub fn binary_to_gray(n: u64) -> u64",
        r#"pub fn binary_to_gray(n: u64) -> u64 {
    n ^ (n >> 1)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(binary_to_gray(0), 0); assert_eq!(binary_to_gray(3), 2); assert_eq!(binary_to_gray(4), 6); } }"#
    ),
    task!(
        "rv99_192_base58_check_chars",
        "bit_bytes",
        "Encode `n: u64` in Bitcoin Base58 alphabet (`\"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz\"`) returning `\"1\"` when `n == 0`.",
        "pub fn encode_u64_base58(mut n: u64) -> String",
        r#"pub fn encode_u64_base58(mut n: u64) -> String {
    const ALPHA: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    if n == 0 {
        return "1".to_string();
    }
    let mut chars = Vec::new();
    while n > 0 {
        chars.push(ALPHA[(n % 58) as usize] as char);
        n /= 58;
    }
    chars.into_iter().rev().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(encode_u64_base58(0), "1"); assert_eq!(encode_u64_base58(58), "21"); } }"#
    ),
    task!(
        "rv99_193_count_trailing_zero_bytes",
        "bit_bytes",
        "Count trailing zero bytes (`0x00`) at the end of `bytes`.",
        "pub fn trailing_zero_bytes(bytes: &[u8]) -> usize",
        r#"pub fn trailing_zero_bytes(bytes: &[u8]) -> usize {
    bytes.iter().rev().take_while(|&&b| b == 0).count()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(trailing_zero_bytes(&[1, 0, 2, 0, 0]), 2); assert_eq!(trailing_zero_bytes(&[]), 0); } }"#
    ),
    task!(
        "rv99_194_utf16_surrogate_check",
        "bit_bytes",
        "Decode `&[u16]` UTF-16 code units into `Option<String>` returning `None` on unpaired surrogates (`String::from_utf16`).",
        "pub fn decode_utf16_strict(units: &[u16]) -> Option<String>",
        r#"pub fn decode_utf16_strict(units: &[u16]) -> Option<String> {
    String::from_utf16(units).ok()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(decode_utf16_strict(&[0xD83D, 0xDE00]), Some("😀".into())); assert_eq!(decode_utf16_strict(&[0xD800]), None); } }"#
    ),
    task!(
        "rv99_195_pack_semver_u64",
        "bit_bytes",
        "Pack `(major: u16, minor: u16, patch: u32)` into a sortable `u64` (`(major << 48) | (minor << 32) | patch`).",
        "pub fn pack_semver_u64(major: u16, minor: u16, patch: u32) -> u64",
        r#"pub fn pack_semver_u64(major: u16, minor: u16, patch: u32) -> u64 {
    (u64::from(major) << 48) | (u64::from(minor) << 32) | u64::from(patch)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(pack_semver_u64(1, 10, 0) > pack_semver_u64(1, 2, 9)); } }"#
    ),
    task!(
        "rv99_196_mask_low_n_bits_u64",
        "bit_bytes",
        "Construct a `u64` bitmask with its lowest `n` bits set to `1` (`0` when `n == 0`, `u64::MAX` when `n >= 64`).",
        "pub fn low_bit_mask_u64(n: u32) -> u64",
        r#"pub fn low_bit_mask_u64(n: u32) -> u64 {
    if n == 0 { 0 } else if n >= 64 { u64::MAX } else { (1u64 << n) - 1 }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(low_bit_mask_u64(0), 0); assert_eq!(low_bit_mask_u64(4), 0xF); assert_eq!(low_bit_mask_u64(64), u64::MAX); } }"#
    ),
    task!(
        "rv99_197_find_first_zero_bit",
        "bit_bytes",
        "Find the lowest bit index (`usize`) across `words` (`&[u64]`, LSB bit 0 of `words[0]`) whose bit value is `0`, or `None` if all bits are `1`.",
        "pub fn first_clear_bit(words: &[u64]) -> Option<usize>",
        r#"pub fn first_clear_bit(words: &[u64]) -> Option<usize> {
    for (wi, &w) in words.iter().enumerate() {
        let inv = !w;
        if inv != 0 {
            return Some(wi * 64 + inv.trailing_zeros() as usize);
        }
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(first_clear_bit(&[u64::MAX, !0u64 ^ (1u64 << 3)]), Some(67)); assert_eq!(first_clear_bit(&[u64::MAX]), None); } }"#
    ),
    task!(
        "rv99_198_utf8_bytes_len_check",
        "bit_bytes",
        "Truncate `bytes` to the longest prefix that forms valid UTF-8, returning `&str` (`str::from_utf8` handling incomplete multi-byte tails via `Utf8Error::valid_up_to`).",
        "pub fn valid_utf8_prefix(bytes: &[u8]) -> &str",
        r#"pub fn valid_utf8_prefix(bytes: &[u8]) -> &str {
    match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or(""),
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let full = "aéb".as_bytes(); assert_eq!(valid_utf8_prefix(&full[..2]), "a"); assert_eq!(valid_utf8_prefix(full), "aéb"); } }"#
    ),
];
