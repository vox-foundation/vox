//! Orthogonal 2-stage AST-distinct `string_parsing` (`12 x 11 = 132` singletons)
//! plus delegation to `grid_seeds` (`11 x 10 = 110` `matrix_grid` singletons).

#[path = "grid_seeds.rs"]
mod grid_seeds;

use super::GapfillSeed;

#[allow(clippy::type_complexity)]
fn build_str_stage_a(
    l_kind: usize,
    lname: &str,
) -> (&'static str, String, Box<dyn Fn(&str) -> Vec<String>>) {
    match l_kind {
        0 => (
            "split on `:` and keep non-empty trimmed segments",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let parts: list[str] = raw.split(\":\")\n    let mut out: list[str] = []\n    for p in parts {{\n        let t: str = p.trim()\n        if t.len() > 0 {{ out = out.push(t) }}\n    }}\n    return out\n}}"
            ),
            Box::new(|raw| {
                raw.split(':')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            }),
        ),
        1 => (
            "lowercase the string, split on spaces, and drop `#`-prefixed comment tokens",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let parts: list[str] = raw.to_lower().split(\" \")\n    let mut out: list[str] = []\n    for p in parts {{\n        let t: str = p.trim()\n        if t.len() > 0 and not t.starts_with(\"#\") {{ out = out.push(t) }}\n    }}\n    return out\n}}"
            ),
            Box::new(|raw| {
                raw.to_lowercase()
                    .split(' ')
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.starts_with('#'))
                    .map(str::to_string)
                    .collect()
            }),
        ),
        2 => (
            "extract bracketed `[...]` spans (without brackets) left-to-right",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let chs: list[str] = raw.chars()\n    let mut out: list[str] = []\n    let mut cur: str = \"\"\n    let mut inside: bool = false\n    for c in chs {{\n        if c == \"[\" {{\n            inside = true\n            cur = \"\"\n        }} else if c == \"]\" and inside {{\n            out = out.push(cur)\n            inside = false\n        }} else if inside {{\n            cur = cur + c\n        }}\n    }}\n    return out\n}}"
            ),
            Box::new(|raw| {
                let (mut out, mut cur, mut inside) = (Vec::new(), String::new(), false);
                for c in raw.chars() {
                    if c == '[' {
                        inside = true;
                        cur.clear();
                    } else if c == ']' && inside {
                        out.push(cur.clone());
                        inside = false;
                    } else if inside {
                        cur.push(c);
                    }
                }
                out
            }),
        ),
        3 => (
            "extract non-empty `key=value` right-hand values from comma-separated items",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let items: list[str] = raw.split(\",\")\n    let mut vals: list[str] = []\n    for it in items {{\n        let kv: list[str] = it.split(\"=\")\n        if kv.len() == 2 {{\n            let v: str = kv[1].unwrap().trim()\n            if v.len() > 0 {{ vals = vals.push(v) }}\n        }}\n    }}\n    return vals\n}}"
            ),
            Box::new(|raw| {
                raw.split(',')
                    .filter_map(|it| {
                        let kv: Vec<&str> = it.split('=').collect();
                        (kv.len() == 2)
                            .then(|| kv[1].trim().to_string())
                            .filter(|v| !v.is_empty())
                    })
                    .collect()
            }),
        ),
        4 => (
            "scan contiguous ASCII digit runs as separate numeric token strings",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let chs: list[str] = raw.chars()\n    let mut out: list[str] = []\n    let mut cur: str = \"\"\n    for c in chs {{\n        let code: int = c.ord()\n        if code >= 48 and code <= 57 {{\n            cur = cur + c\n        }} else if cur.len() > 0 {{\n            out = out.push(cur)\n            cur = \"\"\n        }}\n    }}\n    if cur.len() > 0 {{ out = out.push(cur) }}\n    return out\n}}"
            ),
            Box::new(|raw| {
                let (mut out, mut cur) = (Vec::new(), String::new());
                for c in raw.chars() {
                    if c.is_ascii_digit() {
                        cur.push(c);
                    } else if !cur.is_empty() {
                        out.push(cur.clone());
                        cur.clear();
                    }
                }
                if !cur.is_empty() {
                    out.push(cur);
                }
                out
            }),
        ),
        5 => (
            "split path segments on `/` ignoring `.`, `..`, and empty segments",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let segs: list[str] = raw.split(\"/\")\n    let mut out: list[str] = []\n    for s in segs {{\n        let t: str = s.trim()\n        if t == \"..\" {{\n            if out.len() > 0 {{ out = out.remove_at(out.len() - 1) }}\n        }} else if t.len() > 0 and t != \".\" {{\n            out = out.push(t)\n        }}\n    }}\n    return out\n}}"
            ),
            Box::new(|raw| {
                let mut out = Vec::new();
                for s in raw.split('/') {
                    let t = s.trim();
                    if t == ".." {
                        out.pop();
                    } else if !t.is_empty() && t != "." {
                        out.push(t.to_string());
                    }
                }
                out
            }),
        ),
        6 => (
            "tokenize odd-indexed double-quoted `\"...\"` substrings in appearance order",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let parts: list[str] = raw.split(\"\\\"\")\n    let mut out: list[str] = []\n    let mut idx: int = 1\n    while idx < parts.len() {{\n        out = out.push(parts[idx].unwrap())\n        idx = idx + 2\n    }}\n    return out\n}}"
            ),
            Box::new(|raw| {
                let p: Vec<&str> = raw.split('"').collect();
                (1..p.len()).step_by(2).map(|i| p[i].to_string()).collect()
            }),
        ),
        7 => (
            "split on `_`, uppercase non-empty words, and keep words of length `>= 2`",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let words: list[str] = raw.split(\"_\")\n    let mut out: list[str] = []\n    for w in words {{\n        let u: str = w.trim().to_upper()\n        if u.len() >= 2 {{ out = out.push(u) }}\n    }}\n    return out\n}}"
            ),
            Box::new(|raw| {
                raw.split('_')
                    .map(|w| w.trim().to_uppercase())
                    .filter(|u| u.len() >= 2)
                    .collect()
            }),
        ),
        8 => (
            "scan contiguous ASCII lowercase letter runs `'a'..'z'`",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let mut out: list[str] = []\n    let mut cur: str = \"\"\n    for c in raw.to_lower().chars() {{\n        let o: int = c.ord()\n        if o >= 97 and o <= 122 {{\n            cur = cur + c\n        }} else if cur.len() > 0 {{\n            out = out.push(cur)\n            cur = \"\"\n        }}\n    }}\n    if cur.len() > 0 {{ out = out.push(cur) }}\n    return out\n}}"
            ),
            Box::new(|raw| {
                let (mut out, mut cur) = (Vec::new(), String::new());
                for c in raw.to_ascii_lowercase().chars() {
                    if c.is_ascii_lowercase() {
                        cur.push(c);
                    } else if !cur.is_empty() {
                        out.push(cur.clone());
                        cur.clear();
                    }
                }
                if !cur.is_empty() {
                    out.push(cur);
                }
                out
            }),
        ),
        9 => (
            "split semicolon clauses and strip optional `item` prefix from each clause",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let clauses: list[str] = raw.split(\";\")\n    let mut out: list[str] = []\n    for cl in clauses {{\n        let t: str = cl.trim()\n        if t.starts_with(\"item\") {{\n            let rest: str = t.slice(4, t.len()).trim()\n            if rest.len() > 0 {{ out = out.push(rest) }}\n        }} else if t.len() > 0 {{\n            out = out.push(t)\n        }}\n    }}\n    return out\n}}"
            ),
            Box::new(|raw| {
                raw.split(';')
                    .filter_map(|cl| {
                        let t = cl.trim();
                        let s = t.strip_prefix("item").map(str::trim).unwrap_or(t);
                        (!s.is_empty()).then(|| s.to_string())
                    })
                    .collect()
            }),
        ),
        10 => (
            "extract `#`-prefixed tags from space-separated words (stripping leading `#`)",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let mut tags: list[str] = []\n    for w in raw.split(\" \") {{\n        let t: str = w.trim()\n        if t.len() > 1 and t.starts_with(\"#\") {{\n            tags = tags.push(t.slice(1, t.len()))\n        }}\n    }}\n    return tags\n}}"
            ),
            Box::new(|raw| {
                raw.split(' ')
                    .filter_map(|w| {
                        let t = w.trim();
                        (t.len() > 1 && t.starts_with('#')).then(|| t[1..].to_string())
                    })
                    .collect()
            }),
        ),
        _ => (
            "reverse token order of space-separated non-empty segments",
            format!(
                "fn {lname}(raw: str) to list[str] {{\n    let mut tmp: list[str] = []\n    for w in raw.split(\" \") {{\n        let t: str = w.trim()\n        if t.len() > 0 {{ tmp = tmp.push(t) }}\n    }}\n    return tmp.reversed()\n}}"
            ),
            Box::new(|raw| {
                let mut v: Vec<String> = raw
                    .split(' ')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                v.reverse();
                v
            }),
        ),
    }
}

#[allow(clippy::type_complexity)]
fn build_str_stage_b(
    p_kind: usize,
    lname: &str,
    pname: &str,
) -> (&'static str, String, Box<dyn Fn(&[String]) -> i64>) {
    match p_kind {
        0 => (
            "return `total_chars * 10 + non_single_char_count` (`0` if no tokens)",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    if toks.len() == 0 {{ return 0 }}\n    let mut n: int = 0\n    let mut multi: int = 0\n    for t in toks {{\n        n = n + t.len()\n        if t.len() >= 2 {{ multi = multi + 1 }}\n    }}\n    return n * 10 + multi\n}}"
            ),
            Box::new(|ts| {
                if ts.is_empty() {
                    0
                } else {
                    let n: i64 = ts.iter().map(|t| t.len() as i64).sum();
                    let m = ts.iter().filter(|t| t.len() >= 2).count() as i64;
                    n * 10 + m
                }
            }),
        ),
        1 => (
            "return `max_token_len * 100 - min_token_len` (`0` if no tokens)",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    if toks.len() == 0 {{ return 0 }}\n    let mut hi: int = toks[0].unwrap().len()\n    let mut lo: int = hi\n    for t in toks {{\n        if t.len() > hi {{ hi = t.len() }}\n        if t.len() < lo {{ lo = t.len() }}\n    }}\n    return hi * 100 - lo\n}}"
            ),
            Box::new(|ts| {
                if ts.is_empty() {
                    0
                } else {
                    let hi = ts.iter().map(|t| t.len() as i64).max().unwrap();
                    let lo = ts.iter().map(|t| t.len() as i64).min().unwrap();
                    hi * 100 - lo
                }
            }),
        ),
        2 => (
            "score tokens whose first and last characters match (`sum(len) + 50 * match_count`)",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    let mut hits: int = 0\n    let mut span_sum: int = 0\n    for t in toks {{\n        if t.len() > 0 {{\n            if t.slice(0, 1) == t.slice(t.len() - 1, t.len()) {{\n                hits = hits + 1\n                span_sum = span_sum + t.len()\n            }}\n        }}\n    }}\n    return span_sum + hits * 50\n}}"
            ),
            Box::new(|ts| {
                let (mut h, mut s) = (0i64, 0i64);
                for t in ts {
                    if !t.is_empty() && t.as_bytes()[0] == t.as_bytes()[t.len() - 1] {
                        h += 1;
                        s += t.len() as i64;
                    }
                }
                s + h * 50
            }),
        ),
        3 => (
            "compute rolling polynomial hash `acc = (acc * 13 + tok.len() + first_ord) % 997`",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    let mut acc: int = 0\n    for t in toks {{\n        let b0: int = if t.len() > 0 {{ t.slice(0, 1).ord() }} else {{ 0 }}\n        acc = (acc * 13 + t.len() + b0) % 997\n    }}\n    return acc\n}}"
            ),
            Box::new(|ts| {
                ts.iter().fold(0i64, |a, t| {
                    (a * 13 + t.len() as i64 + t.as_bytes().first().copied().unwrap_or(0) as i64)
                        % 997
                })
            }),
        ),
        4 => (
            "count distinct non-empty tokens and return `unique_count * 10 + duplicate_count`",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    let mut uniq: list[str] = []\n    let mut dups: int = 0\n    for t in toks {{\n        if uniq.contains(t) {{\n            dups = dups + 1\n        }} else {{\n            uniq = uniq.push(t)\n        }}\n    }}\n    return uniq.len() * 10 + dups\n}}"
            ),
            Box::new(|ts| {
                let (mut u, mut d) = (Vec::<&str>::new(), 0i64);
                for t in ts {
                    if u.contains(&t.as_str()) {
                        d += 1;
                    } else {
                        u.push(t);
                    }
                }
                u.len() as i64 * 10 + d
            }),
        ),
        5 => (
            "sum `(index + 1) * first_char_ascii` across non-empty tokens",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    let mut sum: int = 0\n    for i in range(0, toks.len()) {{\n        let t: str = toks[i].unwrap()\n        if t.len() > 0 {{\n            sum = sum + (i + 1) * t.slice(0, 1).ord()\n        }}\n    }}\n    return sum\n}}"
            ),
            Box::new(|ts| {
                ts.iter()
                    .enumerate()
                    .filter(|(_, t)| !t.is_empty())
                    .map(|(i, t)| (i as i64 + 1) * t.as_bytes()[0] as i64)
                    .sum()
            }),
        ),
        6 => (
            "count tokens containing at least one ASCII digit `'0'..'9'` vs pure non-digit tokens",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    let mut with_d: int = 0\n    let mut no_d: int = 0\n    for t in toks {{\n        let mut has_d: bool = false\n        for c in t.chars() {{\n            let o: int = c.ord()\n            if o >= 48 and o <= 57 {{ has_d = true }}\n        }}\n        if has_d {{ with_d = with_d + 1 }} else {{ no_d = no_d + 1 }}\n    }}\n    return with_d * 100 + no_d\n}}"
            ),
            Box::new(|ts| {
                let (mut w, mut n) = (0i64, 0i64);
                for t in ts {
                    if t.chars().any(|c| c.is_ascii_digit()) {
                        w += 1;
                    } else {
                        n += 1;
                    }
                }
                w * 100 + n
            }),
        ),
        7 => (
            "count adjacent token pairs where `toks[i].len() <= toks[i + 1].len()`",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    let mut pairs: int = 0\n    let mut i: int = 0\n    while i + 1 < toks.len() {{\n        if toks[i].unwrap().len() <= toks[i + 1].unwrap().len() {{\n            pairs = pairs + 1\n        }}\n        i = i + 1\n    }}\n    return pairs * 10 + toks.len()\n}}"
            ),
            Box::new(|ts| {
                ts.windows(2).filter(|w| w[0].len() <= w[1].len()).count() as i64 * 10
                    + ts.len() as i64
            }),
        ),
        8 => (
            "classify token lengths into short (`<= 3`), medium (`4..=6`), and long (`> 6`) buckets",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    let mut s_cnt: int = 0\n    let mut m_cnt: int = 0\n    let mut l_cnt: int = 0\n    for t in toks {{\n        if t.len() <= 3 {{ s_cnt = s_cnt + 1 }} else if t.len() <= 6 {{ m_cnt = m_cnt + 1 }} else {{ l_cnt = l_cnt + 1 }}\n    }}\n    return l_cnt * 100 + m_cnt * 10 + s_cnt\n}}"
            ),
            Box::new(|ts| {
                let (mut s, mut m, mut l) = (0i64, 0i64, 0i64);
                for t in ts {
                    if t.len() <= 3 {
                        s += 1;
                    } else if t.len() <= 6 {
                        m += 1;
                    } else {
                        l += 1;
                    }
                }
                l * 100 + m * 10 + s
            }),
        ),
        9 => (
            "compute alternating length checksum `toks[0].len() - toks[1].len() + ...`",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    let mut acc: int = 0\n    for i in range(0, toks.len()) {{\n        let ln: int = toks[i].unwrap().len()\n        if i % 2 == 0 {{ acc = acc + ln }} else {{ acc = acc - ln }}\n    }}\n    return acc\n}}"
            ),
            Box::new(|ts| {
                ts.iter()
                    .enumerate()
                    .map(|(i, t)| {
                        if i % 2 == 0 {
                            t.len() as i64
                        } else {
                            -(t.len() as i64)
                        }
                    })
                    .sum()
            }),
        ),
        _ => (
            "count total ASCII vowel occurrences (`a, e, i, o, u` case-insensitive) across extracted tokens",
            format!(
                "fn {pname}(raw: str) to int {{\n    let toks: list[str] = {lname}(raw)\n    let mut vowels: int = 0\n    for t in toks {{\n        for c in t.to_lower().chars() {{\n            if c == \"a\" or c == \"e\" or c == \"i\" or c == \"o\" or c == \"u\" {{\n                vowels = vowels + 1\n            }}\n        }}\n    }}\n    return vowels\n}}"
            ),
            Box::new(|ts| {
                ts.iter()
                    .map(|t| {
                        t.to_ascii_lowercase()
                            .chars()
                            .filter(|c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u'))
                            .count() as i64
                    })
                    .sum()
            }),
        ),
    }
}

#[must_use]
pub fn build_strings_and_grid_seeds() -> Vec<GapfillSeed> {
    let mut out = Vec::with_capacity(245);
    let s1 = "alpha:42;[tag1]/a=b9,c=aba \"q1\"_end #skip ; item beta:42";
    let s2 = "item_12: [xyx] /usr/local/.. #ops a=7,b=7 \"hi\"";
    let esc1 = s1.replace('\\', "\\\\").replace('"', "\\\"");
    let esc2 = s2.replace('\\', "\\\\").replace('"', "\\\"");

    for l_kind in 0..12usize {
        for p_kind in 0..11usize {
            let lname = format!("lex_stage_{l_kind}_{p_kind}");
            let pname = format!("parse_eval_{l_kind}_{p_kind}");
            let (l_desc, l_vox, l_sim) = build_str_stage_a(l_kind, &lname);
            let (p_desc, p_vox, p_sim) = build_str_stage_b(p_kind, &lname, &pname);
            let v1 = p_sim(&l_sim(s1));
            let v2 = p_sim(&l_sim(s2));
            let v0 = p_sim(&l_sim(""));
            let think_only = (l_kind + p_kind * 2) % 3 == 0;
            out.push(GapfillSeed {
                id: format!("v96_sp2_{l_kind}_{p_kind}"),
                category: "string_parsing".into(),
                spec_prose: format!("Write `{lname}(raw)` to {l_desc}, then `{pname}(raw)` to {p_desc}."),
                signature: format!("fn {lname}(raw: str) to list[str]\nfn {pname}(raw: str) to int"),
                reference_vox: format!("{l_vox}\n\n{p_vox}"),
                test_harness: Some(format!(
                    "fn __vox_eval_harness() to str {{\n    assert({pname}(\"{esc1}\") == {v1})\n    assert({pname}(\"{esc2}\") == {v2})\n    assert({pname}(\"\") == {v0})\n    return \"ok\"\n}}"
                )),
                wrong_stub: Some(format!("fn {lname}(raw: str) to list[str] {{ return [] }}\nfn {pname}(raw: str) to int {{ return -55555 }}")),
                think_plan: think_only.then(|| format!("1. Lex `raw` in `{lname}` using `list[str]` (1-char strings, no `char` type) to {l_desc}.\n2. In `{pname}`, {p_desc} and verify empty input `\"\"`.")),
                emit_think_bridge: think_only,
                difficulty: 6,
            });
        }
    }
    out.extend(grid_seeds::build_grid_seeds());
    out
}
