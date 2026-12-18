//! Deterministic prose compression for XML-fenced natural language (SSOT §2.1).
//!
//! Only text inside `<prose>`, `<session_history>` or `<history>` fences is touched.
//! Markdown code fences inside those regions, and everything outside them, pass
//! through byte-for-byte: code is never compressed. The default backend is a
//! deterministic extractive scorer; an LLMLingua-2-class model can be dropped in via
//! [`set_prose_backend`]. Because a model backend may not be deterministic, every
//! result is memoised per `(session, input)` so identical input within a session
//! always yields byte-identical output (prefix-cache stable).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::OnceLock;

/// XML fences whose content is natural-language prose eligible for compression.
pub const PROSE_FENCES: &[&str] = &["prose", "session_history", "history"];

/// Default fraction of prose words to keep.
pub const DEFAULT_KEEP_RATIO: f32 = 0.55;

/// Below this many words a prose block is left alone (nothing worth saving).
const MIN_WORDS: usize = 40;

/// A prose compression backend. Implementations receive plain prose only (never
/// code fences) and return a shorter rendering that keeps the load-bearing facts.
pub trait ProseCompressor: Send + Sync {
    /// Stable backend name (recorded in telemetry / cache keys).
    fn name(&self) -> &'static str;
    /// Compress `prose`, aiming to keep about `keep_ratio` of its words.
    fn compress(&self, prose: &str, keep_ratio: f32) -> String;
}

/// Default deterministic extractive backend: sentence scoring by in-block term
/// frequency with bonuses for identifiers, numbers and the opening sentence;
/// exact duplicate sentences are dropped. Kept sentences stay in original order.
pub struct ExtractiveCompressor;

const STOPWORDS: &[&str] = &[
    "the", "and", "for", "that", "this", "with", "was", "were", "are", "you", "your", "but", "not",
    "have", "has", "had", "from", "they", "them", "then", "than", "there", "their", "which",
    "what", "when", "will", "would", "could", "should", "about", "into", "also", "just", "some",
    "very", "really", "been", "being", "its", "our", "out", "all", "any", "can", "did", "does",
    "let", "lets", "okay", "sure", "well", "now", "here", "like",
];

struct Unit<'a> {
    text: &'a str,
    sep: &'a str,
}

fn split_units(prose: &str) -> Vec<Unit<'_>> {
    let mut out = Vec::new();
    let bytes = prose.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        let ends = b == b'\n'
            || (matches!(b, b'.' | b'!' | b'?')
                && bytes.get(i + 1).is_some_and(|n| n.is_ascii_whitespace()));
        if ends {
            let text_end = if b == b'\n' { i } else { i + 1 };
            let mut j = text_end;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let text = prose[start..text_end].trim();
            if !text.is_empty() {
                out.push(Unit {
                    text,
                    sep: &prose[text_end..j],
                });
            }
            start = j;
            i = j;
            continue;
        }
        i += 1;
    }
    let tail = prose[start..].trim();
    if !tail.is_empty() {
        out.push(Unit {
            text: tail,
            sep: "",
        });
    }
    out
}

fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
}

fn is_identifier_like(raw: &str) -> bool {
    raw.chars().any(|c| c.is_ascii_digit())
        || raw.contains(['_', '/', '`', ':'])
        || raw.chars().skip(1).any(|c| c.is_ascii_uppercase())
}

impl ProseCompressor for ExtractiveCompressor {
    fn name(&self) -> &'static str {
        "extractive-v1"
    }

    fn compress(&self, prose: &str, keep_ratio: f32) -> String {
        let units = split_units(prose);
        let total_words: usize = units.iter().map(|u| words(u.text).count()).sum();
        if total_words < MIN_WORDS || units.len() < 3 {
            return prose.to_string();
        }
        // Drop exact duplicate sentences (session history repeats itself a lot).
        let mut seen = std::collections::BTreeSet::new();
        let unique: Vec<usize> = (0..units.len())
            .filter(|&i| {
                let norm: String = words(units[i].text)
                    .map(str::to_lowercase)
                    .collect::<Vec<_>>()
                    .join(" ");
                seen.insert(norm)
            })
            .collect();

        let content = |w: &str| w.len() >= 3 && !STOPWORDS.contains(&w);
        let mut tf: BTreeMap<String, usize> = BTreeMap::new();
        for &i in &unique {
            for w in words(units[i].text)
                .map(str::to_lowercase)
                .filter(|w| content(w))
            {
                *tf.entry(w).or_default() += 1;
            }
        }
        let mut scored: Vec<(u64, usize)> = unique
            .iter()
            .map(|&i| {
                let ws: Vec<&str> = words(units[i].text).collect();
                let n = ws.len().max(1) as f64;
                let tf_sum: usize = ws
                    .iter()
                    .map(|w| w.to_lowercase())
                    .filter(|w| content(w))
                    .map(|w| tf.get(&w).copied().unwrap_or(0))
                    .sum();
                let ident = units[i]
                    .text
                    .split_whitespace()
                    .filter(|r| is_identifier_like(r))
                    .count() as f64;
                let mut score = tf_sum as f64 / n.sqrt() + 2.0 * ident;
                if i == 0 {
                    score += 3.0;
                }
                // Fixed-point so ordering is exact and platform-independent.
                ((score * 1000.0).round() as u64, i)
            })
            .collect();
        // Highest score first; ties broken by original position.
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));

        let budget = ((total_words as f32) * keep_ratio.clamp(0.05, 1.0)).ceil() as usize;
        let mut kept = Vec::new();
        let mut kept_words = 0usize;
        for (_, i) in scored {
            if kept_words >= budget {
                break;
            }
            kept_words += words(units[i].text).count();
            kept.push(i);
        }
        kept.sort_unstable();
        let mut out = String::with_capacity(prose.len());
        for (k, &i) in kept.iter().enumerate() {
            out.push_str(units[i].text);
            if k + 1 < kept.len() {
                out.push_str(if units[i].sep.contains('\n') {
                    "\n"
                } else {
                    " "
                });
            }
        }
        out
    }
}

/// Compress only the prose inside [`PROSE_FENCES`]; code fences and all other text
/// are copied through unchanged. Unterminated fences are left untouched.
#[must_use]
pub fn compress_fenced(text: &str, backend: &dyn ProseCompressor, keep_ratio: f32) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let next = PROSE_FENCES
            .iter()
            .filter_map(|tag| rest.find(&format!("<{tag}>")).map(|p| (p, *tag)))
            .min();
        let Some((open_at, tag)) = next else { break };
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        let body_start = open_at + open.len();
        let Some(close_rel) = rest[body_start..].find(&close) else {
            break;
        };
        out.push_str(&rest[..body_start]);
        out.push_str(&compress_preserving_code(
            &rest[body_start..body_start + close_rel],
            backend,
            keep_ratio,
        ));
        out.push_str(&close);
        rest = &rest[body_start + close_rel + close.len()..];
    }
    out.push_str(rest);
    out
}

/// Split a fenced body on markdown code fences; compress prose segments only.
fn compress_preserving_code(body: &str, backend: &dyn ProseCompressor, keep_ratio: f32) -> String {
    let mut out = String::with_capacity(body.len());
    let mut prose = String::new();
    let mut in_code = false;
    for line in body.split_inclusive('\n') {
        let is_fence = line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~");
        if in_code {
            out.push_str(line);
            in_code = !is_fence;
        } else if is_fence {
            flush_prose(&mut out, &mut prose, backend, keep_ratio);
            out.push_str(line);
            in_code = true;
        } else {
            prose.push_str(line);
        }
    }
    flush_prose(&mut out, &mut prose, backend, keep_ratio);
    out
}

fn flush_prose(out: &mut String, prose: &mut String, backend: &dyn ProseCompressor, ratio: f32) {
    if prose.is_empty() {
        return;
    }
    // Keep the surrounding whitespace so fence layout is unchanged.
    let lead = &prose[..prose.len() - prose.trim_start().len()];
    let trail = &prose[prose.trim_end().len()..];
    let core = prose.trim();
    if core.is_empty() {
        out.push_str(prose);
    } else {
        out.push_str(lead);
        out.push_str(&backend.compress(core, ratio));
        out.push_str(trail);
    }
    prose.clear();
}

static BACKEND: OnceLock<Box<dyn ProseCompressor>> = OnceLock::new();

/// Install a non-default backend (e.g. an LLMLingua-2 model). First call wins;
/// returns `false` if a backend was already installed.
pub fn set_prose_backend(backend: Box<dyn ProseCompressor>) -> bool {
    BACKEND.set(backend).is_ok()
}

fn backend() -> &'static dyn ProseCompressor {
    BACKEND
        .get_or_init(|| Box::new(ExtractiveCompressor))
        .as_ref()
}

const MEMO_CAP: usize = 2048;

#[derive(Default)]
struct Memo {
    map: HashMap<(String, [u8; 32]), String>,
    order: VecDeque<(String, [u8; 32])>,
}

static MEMO: OnceLock<parking_lot::Mutex<Memo>> = OnceLock::new();

/// Session-stable compression: identical `text` in the same `session` always returns
/// the same bytes, whatever the backend does. Text without a prose fence is returned
/// unchanged without touching the memo.
#[must_use]
pub fn compress_for_session(session: &str, text: &str) -> String {
    compress_for_session_with(session, text, backend())
}

fn compress_for_session_with(session: &str, text: &str, b: &dyn ProseCompressor) -> String {
    if !PROSE_FENCES
        .iter()
        .any(|t| text.contains(&format!("<{t}>")))
    {
        return text.to_string();
    }
    let key = (
        format!("{session}\u{0}{}", b.name()),
        *blake3::hash(text.as_bytes()).as_bytes(),
    );
    let memo = MEMO.get_or_init(Default::default);
    if let Some(hit) = memo.lock().map.get(&key) {
        return hit.clone();
    }
    let out = compress_fenced(text, b, DEFAULT_KEEP_RATIO);
    let mut g = memo.lock();
    // A racing writer may have filled it first: keep theirs so output stays identical.
    if let Some(hit) = g.map.get(&key) {
        return hit.clone();
    }
    g.map.insert(key.clone(), out.clone());
    g.order.push_back(key);
    while g.order.len() > MEMO_CAP {
        if let Some(old) = g.order.pop_front() {
            g.map.remove(&old);
        }
    }
    out
}

/// Agent-loop hook: compress fenced prose in every message before an LLM call.
/// Returns `None` when nothing changed (callers keep the original slice), or when
/// disabled with `VOX_PROSE_COMPRESS=0`.
#[must_use]
pub fn compress_messages_for_session(
    session: Option<&str>,
    messages: &[vox_actor_runtime::llm::LlmChatMessage],
) -> Option<Vec<vox_actor_runtime::llm::LlmChatMessage>> {
    if std::env::var("VOX_PROSE_COMPRESS").is_ok_and(|v| v == "0") {
        return None;
    }
    let session = session.unwrap_or("anonymous");
    let mut changed = false;
    let out: Vec<_> = messages
        .iter()
        .map(|m| {
            let c = compress_for_session(session, &m.content);
            if c == m.content {
                m.clone()
            } else {
                changed = true;
                let mut m = m.clone();
                m.content = c;
                m
            }
        })
        .collect();
    changed.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(s: &str) -> usize {
        tiktoken_rs::o200k_base_singleton()
            .encode_with_special_tokens(s)
            .len()
    }

    const HISTORY: &str = "The user asked to fix the failing build in crates/vox-cli/src/main.rs. \
        I ran cargo check and it reported error E0308 at line 42 of main.rs. \
        Okay, sure, that sounds good to me. \
        Let me think about this for a moment before doing anything else here. \
        The mismatch was between a String and a &str in the parse_args function. \
        I changed parse_args to take &str and the error E0308 went away. \
        Okay, sure, that sounds good to me. \
        Then the user asked whether tests still pass, so I ran cargo test -p vox-cli. \
        All 37 tests passed, including parse_args_handles_empty. \
        Well, it is really just a very small change overall, nothing much to say about it. \
        The user then said thanks and asked to also update the CHANGELOG entry for 0.4.2. \
        I added a line under 0.4.2 describing the parse_args fix.";

    fn fixture() -> String {
        format!(
            "System preamble stays.\n<session_history>\n{HISTORY}\n```rust\nfn parse_args(a: &str) {{}}\n// Okay, sure, that sounds good to me.\n```\n{HISTORY}\n</session_history>\nTrailing text. Okay, sure."
        )
    }

    #[test]
    fn reduces_tokens_on_fixture_and_keeps_facts() {
        let input = fixture();
        let out = compress_fenced(&input, &ExtractiveCompressor, DEFAULT_KEEP_RATIO);
        let (before, after) = (tokens(&input), tokens(&out));
        eprintln!("prose fixture o200k tokens: {before} -> {after}");
        assert!(
            after * 100 <= before * 75,
            "expected >=25% token cut: {before} -> {after}\n{out}"
        );
        for fact in ["E0308", "crates/vox-cli/src/main.rs", "parse_args", "0.4.2"] {
            assert!(out.contains(fact), "lost fact {fact}:\n{out}");
        }
    }

    #[test]
    fn code_fences_and_unfenced_text_are_byte_identical() {
        let input = fixture();
        let out = compress_fenced(&input, &ExtractiveCompressor, DEFAULT_KEEP_RATIO);
        let code =
            "```rust\nfn parse_args(a: &str) {}\n// Okay, sure, that sounds good to me.\n```\n";
        assert!(out.contains(code), "code fence altered:\n{out}");
        assert!(out.starts_with("System preamble stays.\n<session_history>\n"));
        assert!(out.ends_with("</session_history>\nTrailing text. Okay, sure."));
        // Text with no prose fence (e.g. bare code) is never touched.
        let bare = format!("```\n{HISTORY}\n```");
        assert_eq!(compress_for_session("s", &bare), bare);
        assert_eq!(compress_for_session("s", HISTORY), HISTORY);
    }

    #[test]
    fn identical_input_is_byte_identical_within_session() {
        let input = fixture();
        let a = compress_for_session("sess-det", &input);
        let b = compress_for_session("sess-det", &input);
        let c = compress_fenced(&input, &ExtractiveCompressor, DEFAULT_KEEP_RATIO);
        assert_eq!(a, b);
        assert_eq!(a, c, "extractive backend is itself deterministic");
        assert_ne!(a, input);
    }

    #[test]
    fn memo_pins_output_even_for_nondeterministic_backend() {
        struct Flaky(std::sync::atomic::AtomicUsize);
        impl ProseCompressor for Flaky {
            fn name(&self) -> &'static str {
                "flaky"
            }
            fn compress(&self, p: &str, _: f32) -> String {
                let n = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                format!("{n}:{}", p.chars().take(10).collect::<String>())
            }
        }
        let flaky = Flaky(Default::default());
        let input = fixture();
        assert_ne!(
            compress_fenced(&input, &flaky, 0.5),
            compress_fenced(&input, &flaky, 0.5),
            "backend really is nondeterministic"
        );
        // compress_for_session memoises on (session, input): identical bytes on repeat.
        let a = compress_for_session_with("sess-memo", &input, &flaky);
        assert_eq!(a, compress_for_session_with("sess-memo", &input, &flaky));
    }

    #[test]
    fn unterminated_fence_and_short_prose_pass_through() {
        let open_only = format!("<prose>\n{HISTORY}");
        assert_eq!(
            compress_fenced(&open_only, &ExtractiveCompressor, 0.5),
            open_only
        );
        let short = "<prose>Fixed E0308 in main.rs. Tests pass.</prose>";
        assert_eq!(compress_fenced(short, &ExtractiveCompressor, 0.5), short);
    }

    #[test]
    fn message_hook_only_returns_changes() {
        use vox_actor_runtime::llm::LlmChatMessage;
        let msgs = vec![
            LlmChatMessage {
                role: "user".into(),
                content: "plain".into(),
                ..Default::default()
            },
            LlmChatMessage {
                role: "system".into(),
                content: fixture(),
                ..Default::default()
            },
        ];
        assert!(compress_messages_for_session(Some("h"), &msgs[..1]).is_none());
        let out = compress_messages_for_session(Some("h"), &msgs).expect("fenced prose compressed");
        assert_eq!(out[0].content, "plain");
        assert!(tokens(&out[1].content) < tokens(&msgs[1].content));
    }
}
