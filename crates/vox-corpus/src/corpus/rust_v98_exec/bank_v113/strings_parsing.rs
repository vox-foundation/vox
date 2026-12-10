use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. Delimiter-separated record/field parsers across delimiters (20 tasks)
    for (delim, dname) in [
        (',', "comma"),
        (';', "semi"),
        ('|', "pipe"),
        (':', "colon"),
        ('\t', "tab"),
    ] {
        let dlit = format!("{delim:?}");
        let fn_split = format!("split_trimmed_{dname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Split `input` on `{dlit}`, trim ASCII whitespace from each field, and return all non-empty fields as `Vec<String>`."),
            format!("pub fn {fn_split}(input: &str) -> Vec<String>"),
            format!("pub fn {fn_split}(input: &str) -> Vec<String> {{\n    input.split({dlit}).map(|s| s.trim()).filter(|s| !s.is_empty()).map(str::to_string).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = format!(\" a {{0}} {{0}} b \", {dlit}); assert_eq!({fn_split}(&s), vec![\"a\", \"b\"]); }} }}"),
        ));
        seq += 1;

        let fn_quote = format!("split_quoted_{dname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Split `input` on `{dlit}` while ignoring `{dlit}` inside double-quoted `\"...\"` segments (stripping outer quotes). Return `None` if a quote is unclosed."),
            format!("pub fn {fn_quote}(input: &str) -> Option<Vec<String>>"),
            format!("pub fn {fn_quote}(input: &str) -> Option<Vec<String>> {{\n    let mut out = Vec::new();\n    let mut cur = String::new();\n    let mut in_q = false;\n    for ch in input.chars() {{\n        if ch == '\"' {{\n            in_q = !in_q;\n        }} else if ch == {dlit} && !in_q {{\n            out.push(std::mem::take(&mut cur));\n        }} else {{\n            cur.push(ch);\n        }}\n    }}\n    if in_q {{ return None; }}\n    out.push(cur);\n    Some(out)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = format!(\"x{{0}}\\\"y{{0}}z\\\"{{0}}w\", {dlit}); assert_eq!({fn_quote}(&s), Some(vec![\"x\".into(), format!(\"y{{0}}z\", {dlit}), \"w\".into()])); assert_eq!({fn_quote}(\"\\\"open\"), None); }} }}"),
        ));
        seq += 1;

        let fn_kv = format!("parse_kv_pairs_{dname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Parse `key=value` entries separated by `{dlit}` into a `Vec<(String, String)>`, trimming whitespace and skipping blank entries. Return `None` if any non-blank entry lacks `=` or has an empty key."),
            format!("pub fn {fn_kv}(input: &str) -> Option<Vec<(String, String)>>"),
            format!("pub fn {fn_kv}(input: &str) -> Option<Vec<(String, String)>> {{\n    let mut out = Vec::new();\n    for part in input.split({dlit}) {{\n        let p = part.trim();\n        if p.is_empty() {{ continue; }}\n        let (k, v) = p.split_once('=')?;\n        let k = k.trim();\n        if k.is_empty() {{ return None; }}\n        out.push((k.to_string(), v.trim().to_string()));\n    }}\n    Some(out)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = format!(\"a = 1{{0}} b = 2\", {dlit}); assert_eq!({fn_kv}(&s), Some(vec![(\"a\".into(), \"1\".into()), (\"b\".into(), \"2\".into())])); assert_eq!({fn_kv}(\"bad\"), None); }} }}"),
        ));
        seq += 1;

        let fn_join = format!("join_non_empty_{dname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Trim each string in `items`, drop empty ones, and join the remaining items with `{dlit}`."),
            format!("pub fn {fn_join}(items: &[&str]) -> String"),
            format!("pub fn {fn_join}(items: &[&str]) -> String {{\n    let mut out = String::new();\n    for item in items {{\n        let t = item.trim();\n        if t.is_empty() {{ continue; }}\n        if !out.is_empty() {{ out.push({dlit}); }}\n        out.push_str(t);\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_join}(&[\" a \", \"\", \"  \", \"b\"]), format!(\"a{{0}}b\", {dlit})); }} }}"),
        ));
        seq += 1;
    }

    // 2. Bracket/tag/identifier/escape parsers & formatters (60 tasks — 30 pairs/families)
    let extras: &[(&str, &str, &str, &str)] = &[
        (
            "Convert `camelCase` or `PascalCase` ASCII identifier `s` into `snake_case`.",
            "pub fn camel_to_snake(s: &str) -> String",
            "pub fn camel_to_snake(s: &str) -> String {\n    let mut out = String::with_capacity(s.len() + 4);\n    for (i, ch) in s.chars().enumerate() {\n        if ch.is_ascii_uppercase() {\n            if i > 0 { out.push('_'); }\n            out.push(ch.to_ascii_lowercase());\n        } else {\n            out.push(ch);\n        }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(camel_to_snake(\"helloWorld\"), \"hello_world\"); assert_eq!(camel_to_snake(\"ParseInt\"), \"parse_int\"); } }",
        ),
        (
            "Convert `snake_case` ASCII identifier `s` into `UpperCamelCase`, ignoring leading/trailing/consecutive underscores.",
            "pub fn snake_to_pascal(s: &str) -> String",
            "pub fn snake_to_pascal(s: &str) -> String {\n    let mut out = String::with_capacity(s.len());\n    for part in s.split('_').filter(|p| !p.is_empty()) {\n        let mut chars = part.chars();\n        if let Some(first) = chars.next() {\n            out.push(first.to_ascii_uppercase());\n            for c in chars { out.push(c.to_ascii_lowercase()); }\n        }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(snake_to_pascal(\"__foo_bar_baz__\"), \"FooBarBaz\"); } }",
        ),
        (
            "Collapse every run of ASCII whitespace in `s` into a single `' '` and trim leading/trailing whitespace.",
            "pub fn normalize_spaces(s: &str) -> String",
            "pub fn normalize_spaces(s: &str) -> String {\n    s.split_whitespace().collect::<Vec<_>>().join(\" \")\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(normalize_spaces(\"  a\\t\\nb   c  \"), \"a b c\"); } }",
        ),
        (
            "Unescape C-style `\\n`, `\\t`, `\\r`, `\\\\`, and `\\\"` sequences in `s`. Return `None` on a trailing lone backslash or unknown escape.",
            "pub fn unescape_c_str(s: &str) -> Option<String>",
            "pub fn unescape_c_str(s: &str) -> Option<String> {\n    let mut out = String::with_capacity(s.len());\n    let mut chars = s.chars();\n    while let Some(c) = chars.next() {\n        if c == '\\\\' {\n            match chars.next()? {\n                'n' => out.push('\\n'),\n                't' => out.push('\\t'),\n                'r' => out.push('\\r'),\n                '\\\\' => out.push('\\\\'),\n                '\"' => out.push('\"'),\n                _ => return None,\n            }\n        } else {\n            out.push(c);\n        }\n    }\n    Some(out)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(unescape_c_str(r\"a\\nb\\t\\\\\"), Some(\"a\\nb\\t\\\\\".into())); assert_eq!(unescape_c_str(r\"bad\\q\"), None); assert_eq!(unescape_c_str(r\"end\\\"), None); } }",
        ),
        (
            "Escape `'\\\\'`, `'\"'`, `'\\n'`, `'\\r'`, and `'\\t'` in `s` into their C-style two-character escape sequences.",
            "pub fn escape_c_str(s: &str) -> String",
            "pub fn escape_c_str(s: &str) -> String {\n    let mut out = String::with_capacity(s.len());\n    for c in s.chars() {\n        match c {\n            '\\\\' => out.push_str(\"\\\\\\\\\"),\n            '\"' => out.push_str(\"\\\\\\\"\"),\n            '\\n' => out.push_str(\"\\\\n\"),\n            '\\r' => out.push_str(\"\\\\r\"),\n            '\\t' => out.push_str(\"\\\\t\"),\n            other => out.push(other),\n        }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(escape_c_str(\"a\\nb\\\"c\"), \"a\\\\nb\\\\\\\"c\"); assert_eq!(escape_c_str(\"hi\\tthere\"), \"hi\\\\tthere\"); } }",
        ),
        (
            "Parse a semantic version `MAJOR.MINOR.PATCH` where each component is a non-negative `u32` with no leading zeros (except `0` itself).",
            "pub fn parse_semver_strict(s: &str) -> Option<(u32, u32, u32)>",
            "pub fn parse_semver_strict(s: &str) -> Option<(u32, u32, u32)> {\n    let mut parts = s.split('.');\n    let parse_part = |p: &str| -> Option<u32> {\n        if p.is_empty() || (p.len() > 1 && p.starts_with('0')) || !p.bytes().all(|b| b.is_ascii_digit()) {\n            return None;\n        }\n        p.parse().ok()\n    };\n    let a = parse_part(parts.next()?)?;\n    let b = parse_part(parts.next()?)?;\n    let c = parse_part(parts.next()?)?;\n    if parts.next().is_some() { return None; }\n    Some((a, b, c))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(parse_semver_strict(\"1.0.23\"), Some((1, 0, 23))); assert_eq!(parse_semver_strict(\"01.2.3\"), None); assert_eq!(parse_semver_strict(\"1.2\"), None); } }",
        ),
        (
            "Normalize a POSIX-like path by resolving `.` and `..` segments and collapsing repeated `/`. Preserve a leading `/` if absolute.",
            "pub fn normalize_posix_path(path: &str) -> String",
            "pub fn normalize_posix_path(path: &str) -> String {\n    let abs = path.starts_with('/');\n    let mut stack: Vec<&str> = Vec::new();\n    for seg in path.split('/') {\n        match seg {\n            \"\" | \".\" => {}\n            \"..\" => {\n                if let Some(&top) = stack.last() {\n                    if top != \"..\" { stack.pop(); } else if !abs { stack.push(\"..\"); }\n                } else if !abs {\n                    stack.push(\"..\");\n                }\n            }\n            other => stack.push(other),\n        }\n    }\n    if abs { format!(\"/{}\", stack.join(\"/\")) } else if stack.is_empty() { \".\".into() } else { stack.join(\"/\") }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(normalize_posix_path(\"/a/b/../c//./d\"), \"/a/c/d\"); assert_eq!(normalize_posix_path(\"a/../../b\"), \"../b\"); assert_eq!(normalize_posix_path(\"/../..\"), \"/\"); } }",
        ),
        (
            "Return the longest common prefix of a slice of `&str` values (UTF-8 safe on `char` boundaries).",
            "pub fn longest_common_prefix<'a>(items: &[&'a str]) -> &'a str",
            "pub fn longest_common_prefix<'a>(items: &[&'a str]) -> &'a str {\n    let Some((&first, rest)) = items.split_first() else { return \"\"; };\n    let mut end = first.len();\n    for &s in rest {\n        let mut matched = 0usize;\n        for ((i, ca), cb) in first[..end].char_indices().zip(s.chars()) {\n            if ca == cb { matched = i + ca.len_utf8(); } else { break; }\n        }\n        end = matched;\n        if end == 0 { break; }\n    }\n    &first[..end]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longest_common_prefix(&[\"flower\", \"flow\", \"flight\"]), \"fl\"); assert_eq!(longest_common_prefix(&[]), \"\"); } }",
        ),
        (
            "Parse a compact duration token ending in `ms`, `s`, `m`, or `h` (with a non-empty ASCII unsigned integer prefix) into total milliseconds using checked multiplication, or `None` on invalid syntax or overflow.",
            "pub fn parse_duration_ms(token: &str) -> Option<u64>",
            "pub fn parse_duration_ms(token: &str) -> Option<u64> {\n    let (num_str, mult) = if let Some(s) = token.strip_suffix(\"ms\") {\n        (s, 1u64)\n    } else if let Some(s) = token.strip_suffix('s') {\n        (s, 1_000u64)\n    } else if let Some(s) = token.strip_suffix('m') {\n        (s, 60_000u64)\n    } else if let Some(s) = token.strip_suffix('h') {\n        (s, 3_600_000u64)\n    } else {\n        return None;\n    };\n    if num_str.is_empty() || !num_str.bytes().all(|b| b.is_ascii_digit()) { return None; }\n    num_str.parse::<u64>().ok()?.checked_mul(mult)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(parse_duration_ms(\"250ms\"), Some(250)); assert_eq!(parse_duration_ms(\"3s\"), Some(3000)); assert_eq!(parse_duration_ms(\"2m\"), Some(120000)); assert_eq!(parse_duration_ms(\"5x\"), None); } }",
        ),
        (
            "Expand `{{key}}` placeholders in `template` using `vars: &[(&str, &str)]`. Leave unknown keys untouched (`{{unknown}}`).",
            "pub fn expand_double_brace_template(template: &str, vars: &[(&str, &str)]) -> String",
            "pub fn expand_double_brace_template(template: &str, vars: &[(&str, &str)]) -> String {\n    let mut out = String::with_capacity(template.len());\n    let mut rest = template;\n    while let Some(start) = rest.find(\"{{\") {\n        out.push_str(&rest[..start]);\n        let after = &rest[start + 2..];\n        if let Some(end) = after.find(\"}}\") {\n            let key = after[..end].trim();\n            if let Some((_, val)) = vars.iter().find(|(k, _)| *k == key) {\n                out.push_str(val);\n            } else {\n                out.push_str(&rest[start..start + 2 + end + 2]);\n            }\n            rest = &after[end + 2..];\n        } else {\n            out.push_str(&rest[start..]);\n            rest = \"\";\n        }\n    }\n    out.push_str(rest);\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(expand_double_brace_template(\"hi {{ name }}, {{missing}}!\", &[(\"name\", \"vox\")]), \"hi vox, {{missing}}!\"); } }",
        ),
        (
            "Parse an IPv4 dotted-quad string `a.b.c.d` into `[u8; 4]` with strict no-leading-zero decimal octets.",
            "pub fn parse_ipv4_strict(s: &str) -> Option<[u8; 4]>",
            "pub fn parse_ipv4_strict(s: &str) -> Option<[u8; 4]> {\n    let mut out = [0u8; 4];\n    let mut parts = s.split('.');\n    for slot in &mut out {\n        let p = parts.next()?;\n        if p.is_empty() || (p.len() > 1 && p.starts_with('0')) || !p.bytes().all(|b| b.is_ascii_digit()) {\n            return None;\n        }\n        *slot = p.parse::<u8>().ok()?;\n    }\n    if parts.next().is_some() { return None; }\n    Some(out)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(parse_ipv4_strict(\"192.168.0.1\"), Some([192,168,0,1])); assert_eq!(parse_ipv4_strict(\"01.2.3.4\"), None); assert_eq!(parse_ipv4_strict(\"256.0.0.1\"), None); } }",
        ),
        (
            "Return `true` iff `s` is a valid ASCII Rust identifier (`[A-Za-z_][A-Za-z0-9_]*`, non-empty, and not solely `_`).",
            "pub fn is_valid_ident(s: &str) -> bool",
            "pub fn is_valid_ident(s: &str) -> bool {\n    if s.is_empty() || s == \"_\" { return false; }\n    let bytes = s.as_bytes();\n    (bytes[0].is_ascii_alphabetic() || bytes[0] == b'_') && bytes[1..].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(is_valid_ident(\"_foo2\")); assert!(!is_valid_ident(\"_\")); assert!(!is_valid_ident(\"2foo\")); } }",
        ),
        (
            "Wrap words in `text` into lines of at most `width` ASCII characters (breaking only at whitespace; a word longer than `width` sits alone on its line). Return empty `Vec` if `width == 0`.",
            "pub fn word_wrap_lines(text: &str, width: usize) -> Vec<String>",
            "pub fn word_wrap_lines(text: &str, width: usize) -> Vec<String> {\n    if width == 0 { return Vec::new(); }\n    let mut lines: Vec<String> = Vec::new();\n    let mut cur = String::new();\n    for w in text.split_whitespace() {\n        if cur.is_empty() {\n            cur.push_str(w);\n        } else if cur.len() + 1 + w.len() <= width {\n            cur.push(' ');\n            cur.push_str(w);\n        } else {\n            lines.push(std::mem::take(&mut cur));\n            cur.push_str(w);\n        }\n    }\n    if !cur.is_empty() { lines.push(cur); }\n    lines\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(word_wrap_lines(\"one two three four\", 7), vec![\"one two\", \"three\", \"four\"]); } }",
        ),
        (
            "Extract all contiguous unsigned decimal integers from `s` into `Vec<u64>`, returning `None` if any integer overflows `u64`.",
            "pub fn extract_u64_numbers(s: &str) -> Option<Vec<u64>>",
            "pub fn extract_u64_numbers(s: &str) -> Option<Vec<u64>> {\n    let mut out = Vec::new();\n    let mut cur: Option<u64> = None;\n    for b in s.bytes() {\n        if b.is_ascii_digit() {\n            let d = (b - b'0') as u64;\n            cur = Some(cur.unwrap_or(0).checked_mul(10)?.checked_add(d)?);\n        } else if let Some(v) = cur.take() {\n            out.push(v);\n        }\n    }\n    if let Some(v) = cur { out.push(v); }\n    Some(out)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(extract_u64_numbers(\"x12y003z99\"), Some(vec![12, 3, 99])); } }",
        ),
        (
            "Parse a duration string composed of `<u64><unit>` tokens (`h`, `m`, `s`, `ms`, e.g. `1h30m500ms`) into total milliseconds, or `None` if malformed/overflowing.",
            "pub fn parse_duration_ms(s: &str) -> Option<u64>",
            "pub fn parse_duration_ms(s: &str) -> Option<u64> {\n    if s.is_empty() { return None; }\n    let bytes = s.as_bytes();\n    let mut i = 0usize;\n    let mut total = 0u64;\n    while i < bytes.len() {\n        let start = i;\n        while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }\n        if i == start { return None; }\n        let val: u64 = s[start..i].parse().ok()?;\n        let ustart = i;\n        while i < bytes.len() && bytes[i].is_ascii_alphabetic() { i += 1; }\n        let mult: u64 = match &s[ustart..i] {\n            \"ms\" => 1,\n            \"s\" => 1_000,\n            \"m\" => 60_000,\n            \"h\" => 3_600_000,\n            _ => return None,\n        };\n        total = total.checked_add(val.checked_mul(mult)?)?;\n    }\n    Some(total)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(parse_duration_ms(\"1m2s50ms\"), Some(62_050)); assert_eq!(parse_duration_ms(\"5x\"), None); assert_eq!(parse_duration_ms(\"\"), None); } }",
        ),
        (
            "Strip `//` line comments and `/* ... */` block comments from ASCII source text `src` (non-nested). Return `None` if a block comment is unclosed.",
            "pub fn strip_c_comments(src: &str) -> Option<String>",
            "pub fn strip_c_comments(src: &str) -> Option<String> {\n    let b = src.as_bytes();\n    let mut out = Vec::with_capacity(b.len());\n    let mut i = 0usize;\n    while i < b.len() {\n        if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'/' {\n            i += 2;\n            while i < b.len() && b[i] != b'\\n' { i += 1; }\n        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {\n            i += 2;\n            let mut closed = false;\n            while i + 1 < b.len() {\n                if b[i] == b'*' && b[i + 1] == b'/' { i += 2; closed = true; break; }\n                i += 1;\n            }\n            if !closed { return None; }\n        } else {\n            out.push(b[i]);\n            i += 1;\n        }\n    }\n    String::from_utf8(out).ok()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(strip_c_comments(\"let x = /*mid*/ 1; // tail\\nlet y = 2;\"), Some(\"let x =  1; \\nlet y = 2;\".into())); assert_eq!(strip_c_comments(\"/*unclosed\"), None); } }",
        ),
        (
            "Encode a UTF-8 string using percent-encoding for URL query components: keep ASCII alphanumerics and `-`, `_`, `.`, `~` unescaped, and encode every other byte as `%XX` (uppercase hex).",
            "pub fn percent_encode_rfc3986(s: &str) -> String",
            "pub fn percent_encode_rfc3986(s: &str) -> String {\n    const HEX: &[u8; 16] = b\"0123456789ABCDEF\";\n    let mut out = String::with_capacity(s.len());\n    for b in s.bytes() {\n        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {\n            out.push(b as char);\n        } else {\n            out.push('%');\n            out.push(HEX[(b >> 4) as usize] as char);\n            out.push(HEX[(b & 0x0f) as usize] as char);\n        }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(percent_encode_rfc3986(\"a b/c~1\"), \"a%20b%2Fc~1\"); } }",
        ),
        (
            "Decode a percent-encoded UTF-8 string (`%XX` hex pairs). Return `None` on truncated/invalid hex or invalid UTF-8.",
            "pub fn percent_decode_utf8(s: &str) -> Option<String>",
            "pub fn percent_decode_utf8(s: &str) -> Option<String> {\n    let b = s.as_bytes();\n    let mut out = Vec::with_capacity(b.len());\n    let mut i = 0usize;\n    let hex = |c: u8| -> Option<u8> {\n        match c {\n            b'0'..=b'9' => Some(c - b'0'),\n            b'a'..=b'f' => Some(c - b'a' + 10),\n            b'A'..=b'F' => Some(c - b'A' + 10),\n            _ => None,\n        }\n    };\n    while i < b.len() {\n        if b[i] == b'%' {\n            if i + 2 >= b.len() { return None; }\n            let hi = hex(b[i + 1])?;\n            let lo = hex(b[i + 2])?;\n            out.push((hi << 4) | lo);\n            i += 3;\n        } else {\n            out.push(b[i]);\n            i += 1;\n        }\n    }\n    String::from_utf8(out).ok()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(percent_decode_utf8(\"a%20b%2Fc\"), Some(\"a b/c\".into())); assert_eq!(percent_decode_utf8(\"%2\"), None); assert_eq!(percent_decode_utf8(\"%ZZ\"), None); } }",
        ),
        (
            "Return `true` iff `a` and `b` are ASCII case-insensitive anagrams (ignoring non-alphanumeric characters).",
            "pub fn is_alnum_anagram(a: &str, b: &str) -> bool",
            "pub fn is_alnum_anagram(a: &str, b: &str) -> bool {\n    let mut counts = [0i32; 128];\n    for ch in a.bytes().filter(|b| b.is_ascii_alphanumeric()) { counts[ch.to_ascii_lowercase() as usize] += 1; }\n    for ch in b.bytes().filter(|b| b.is_ascii_alphanumeric()) { counts[ch.to_ascii_lowercase() as usize] -= 1; }\n    counts.iter().all(|&c| c == 0)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(is_alnum_anagram(\"Listen!\", \"Silent\")); assert!(!is_alnum_anagram(\"abc\", \"abd\")); } }",
        ),
        (
            "Return the length of the longest substring of `s` without repeating Unicode scalar `char`s.",
            "pub fn longest_unique_char_substr(s: &str) -> usize",
            "pub fn longest_unique_char_substr(s: &str) -> usize {\n    use std::collections::HashMap;\n    let mut last: HashMap<char, usize> = HashMap::new();\n    let mut start = 0usize;\n    let mut best = 0usize;\n    for (i, ch) in s.chars().enumerate() {\n        if let Some(&prev) = last.get(&ch) {\n            if prev >= start { start = prev + 1; }\n        }\n        last.insert(ch, i);\n        best = best.max(i - start + 1);\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longest_unique_char_substr(\"abcabcbb\"), 3); assert_eq!(longest_unique_char_substr(\"bbbbb\"), 1); } }",
        ),
    ];
    for &(prompt, sig, code, tests) in extras {
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            prompt,
            sig,
            code,
            tests,
        ));
        seq += 1;
    }

    // 3. Programmatic prefix/suffix/tag/pad/mask string transforms (40 tasks)
    for (open, close, bname) in [
        ('[', ']', "brackets"),
        ('{', '}', "braces"),
        ('(', ')', "parens"),
        ('<', '>', "angles"),
    ] {
        let fn_ext = format!("extract_top_{bname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Extract the inner substrings of all balanced top-level `{open}...{close}` groups in `s`. Return `None` if delimiters are unbalanced."),
            format!("pub fn {fn_ext}(s: &str) -> Option<Vec<String>>"),
            format!("pub fn {fn_ext}(s: &str) -> Option<Vec<String>> {{\n    let mut out = Vec::new();\n    let mut depth = 0usize;\n    let mut start = 0usize;\n    for (i, ch) in s.char_indices() {{\n        if ch == {open:?} {{\n            if depth == 0 {{ start = i + ch.len_utf8(); }}\n            depth += 1;\n        }} else if ch == {close:?} {{\n            if depth == 0 {{ return None; }}\n            depth -= 1;\n            if depth == 0 {{ out.push(s[start..i].to_string()); }}\n        }}\n    }}\n    if depth != 0 {{ return None; }}\n    Some(out)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = format!(\"{{0}}ab{{1}}x{{0}}c{{0}}d{{1}}{{1}}\", {open:?}, {close:?}); assert_eq!({fn_ext}(&s), Some(vec![\"ab\".into(), format!(\"c{{0}}d{{1}}\", {open:?}, {close:?})])); assert_eq!({fn_ext}(&format!(\"{{0}}x\", {open:?})), None); }} }}"),
        ));
        seq += 1;

        let fn_dep = format!("max_depth_{bname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Return the maximum nesting depth of `{open}`/`{close}` pairs in `s`, or `None` if unbalanced."),
            format!("pub fn {fn_dep}(s: &str) -> Option<usize>"),
            format!("pub fn {fn_dep}(s: &str) -> Option<usize> {{\n    let mut depth = 0usize;\n    let mut best = 0usize;\n    for ch in s.chars() {{\n        if ch == {open:?} {{\n            depth += 1;\n            best = best.max(depth);\n        }} else if ch == {close:?} {{\n            if depth == 0 {{ return None; }}\n            depth -= 1;\n        }}\n    }}\n    (depth == 0).then_some(best)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = format!(\"{{0}}{{0}}{{1}}{{1}}\", {open:?}, {close:?}); assert_eq!({fn_dep}(&s), Some(2)); assert_eq!({fn_dep}(&format!(\"{{0}}\", {close:?})), None); }} }}"),
        ));
        seq += 1;
    }

    // 4. Case/filter/count/pad/truncate/substring utilities (32 tasks)
    for (width, wname) in [(4usize, "w4"), (8, "w8"), (12, "w12"), (16, "w16")] {
        let fn_lp = format!("left_pad_zero_{wname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Left-pad `s` with `'0'` to at least `{width}` characters (by `char` count); return `s` unchanged if already `>= {width}` chars."),
            format!("pub fn {fn_lp}(s: &str) -> String"),
            format!("pub fn {fn_lp}(s: &str) -> String {{\n    let len = s.chars().count();\n    if len >= {width} {{ return s.to_string(); }}\n    let mut out = String::with_capacity({width});\n    for _ in 0..({width} - len) {{ out.push('0'); }}\n    out.push_str(s);\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_lp}(\"42\").len(), {width}); assert!({fn_lp}(\"42\").ends_with(\"42\")); }} }}"),
        ));
        seq += 1;

        let fn_tr = format!("truncate_ellipsis_{wname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Truncate `s` to at most `{width}` Unicode chars; if truncated, end with `\"...\"` so the returned string has exactly `{width}` chars."),
            format!("pub fn {fn_tr}(s: &str) -> String"),
            format!("pub fn {fn_tr}(s: &str) -> String {{\n    if s.chars().count() <= {width} {{ return s.to_string(); }}\n    let mut out: String = s.chars().take({width} - 3).collect();\n    out.push_str(\"...\");\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_tr}(\"hi\"), \"hi\"); let long = \"a\".repeat({width} + 5); let t = {fn_tr}(&long); assert_eq!(t.chars().count(), {width}); assert!(t.ends_with(\"...\")); }} }}"),
        ));
        seq += 1;

        let fn_chk = format!("chunk_chars_{wname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Split `s` into consecutive chunks of `{width}` Unicode characters (the final chunk may be shorter)."),
            format!("pub fn {fn_chk}(s: &str) -> Vec<String>"),
            format!("pub fn {fn_chk}(s: &str) -> Vec<String> {{\n    let chars: Vec<char> = s.chars().collect();\n    chars.chunks({width}).map(|c| c.iter().collect()).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = \"x\".repeat({width} + 1); let c = {fn_chk}(&s); assert_eq!(c.len(), 2); assert_eq!(c[0].len(), {width}); assert_eq!(c[1].len(), 1); }} }}"),
        ));
        seq += 1;

        let fn_msk = format!("mask_keep_last_{wname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Replace all but the last `{width}` Unicode characters of `s` with `'*'`. If `s` has `<= {width}` chars, return `s` unchanged."),
            format!("pub fn {fn_msk}(s: &str) -> String"),
            format!("pub fn {fn_msk}(s: &str) -> String {{\n    let chars: Vec<char> = s.chars().collect();\n    let n = chars.len();\n    if n <= {width} {{ return s.to_string(); }}\n    let mut out = String::with_capacity(s.len());\n    for _ in 0..(n - {width}) {{ out.push('*'); }}\n    for &c in &chars[n - {width}..] {{ out.push(c); }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = format!(\"ab{{}}\", \"9\".repeat({width})); let m = {fn_msk}(&s); assert!(m.starts_with(\"**\")); assert_eq!(m.len(), {width} + 2); }} }}"),
        ));
        seq += 1;

        let fn_rp = format!("right_pad_space_{wname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Right-pad `s` with `' '` to at least `{width}` Unicode characters; leave unchanged if already `>= {width}` chars."),
            format!("pub fn {fn_rp}(s: &str) -> String"),
            format!("pub fn {fn_rp}(s: &str) -> String {{\n    let len = s.chars().count();\n    if len >= {width} {{ return s.to_string(); }}\n    let mut out = String::from(s);\n    for _ in 0..({width} - len) {{ out.push(' '); }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let p = {fn_rp}(\"hi\"); assert_eq!(p.chars().count(), {width}); assert!(p.starts_with(\"hi\")); }} }}"),
        ));
        seq += 1;

        let fn_rev = format!("reverse_chunks_{wname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Reverse every consecutive group of `{width}` Unicode characters in `s` (including a shorter trailing group)."),
            format!("pub fn {fn_rev}(s: &str) -> String"),
            format!("pub fn {fn_rev}(s: &str) -> String {{\n    let chars: Vec<char> = s.chars().collect();\n    let mut out = String::with_capacity(s.len());\n    for chunk in chars.chunks({width}) {{\n        for &c in chunk.iter().rev() {{ out.push(c); }}\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_rev}(\"ab\"), \"ba\"); let s = \"1234567890abcdef\"; assert_eq!({fn_rev}(s).len(), s.len()); }} }}"),
        ));
        seq += 1;

        let fn_ng = format!("char_ngrams_{wname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Return all contiguous `{width}`-character n-grams of `s` in order (empty if `s` has fewer than `{width}` chars)."),
            format!("pub fn {fn_ng}(s: &str) -> Vec<String>"),
            format!("pub fn {fn_ng}(s: &str) -> Vec<String> {{\n    let chars: Vec<char> = s.chars().collect();\n    chars.windows({width}).map(|w| w.iter().collect()).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert!({fn_ng}(\"a\").is_empty()); let s = \"z\".repeat({width} + 2); assert_eq!({fn_ng}(&s).len(), 3); }} }}"),
        ));
        seq += 1;

        let fn_cp = format!("center_pad_dash_{wname}");
        out.push(cand(
            format!("rv113_str_{seq:03}"),
            "v113_strings_parsing",
            format!("Center `s` inside width `{width}` padded with `'-'` (extra pad goes on the right when odd). Return `s` unchanged if `>= {width}` chars."),
            format!("pub fn {fn_cp}(s: &str) -> String"),
            format!("pub fn {fn_cp}(s: &str) -> String {{\n    let len = s.chars().count();\n    if len >= {width} {{ return s.to_string(); }}\n    let total = {width} - len;\n    let left = total / 2;\n    let right = total - left;\n    format!(\"{{}}{{}}{{}}\", \"-\".repeat(left), s, \"-\".repeat(right))\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let c = {fn_cp}(\"x\"); assert_eq!(c.chars().count(), {width}); assert!(c.contains('x')); }} }}"),
        ));
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
