//! The one copy of what the prediction engine asks and what it shows (664-07).
//!
//! The prompt text, the per-kind output caps and the three output filters live here, and both the
//! live engine (`vox-orchestrator-mcp`) and the offline evaluation (`vox mens predict-eval`) call
//! this copy, so the quality measured offline is the quality of what the engine actually asks and
//! shows. The secret check is deliberately not here (`vox-populi` has no `vox-redact` edge); the
//! engine wraps the filters and applies `contains_secret` to what they return. Plain string
//! operations only: `vox-populi` has no regex dependency.

use std::sync::OnceLock;

use serde::Deserialize;

use super::frozen_baselines::blake3_hex;

/// The embedded prompts file (repository-relative `include_str!`).
pub const PROMPTS_JSON: &str = include_str!("../../../../contracts/mens/predict-prompts.v1.json");
pub const PROMPTS_SCHEMA: &str = "vox_predict_prompts_v1";

/// Bumped by a human whenever prompt-core layout or filter behavior changes. A recorded offline
/// result binds this number, so a bump makes every recorded result stale (the gate fails closed).
/// `predict_core_tests::behavior_pin_*` fails when behavior changes without the bump.
pub const LOGIC_VERSION: u32 = 1;

const GHOST_CAP: usize = 120;
const NEXT_PROMPT_CAP: usize = 200;
const CHIP_CAP: usize = 80;
const MAX_CHIPS: usize = 3;

const DRAFT_MARKER: &str = "{draft}";
const THINK_OPEN: &str = "<think>";
const THINK_CLOSE: &str = "</think>";

/// The three things the engine can predict. Same slugs and order as the engine's `PredictKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    NextPrompt,
    LiveGhost,
    ReplyChips,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::NextPrompt, Self::LiveGhost, Self::ReplyChips];

    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::NextPrompt => "next_prompt",
            Self::LiveGhost => "live_ghost",
            Self::ReplyChips => "reply_chips",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.slug() == s)
    }

    /// Position in [`Kind::ALL`].
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::NextPrompt => 0,
            Self::LiveGhost => 1,
            Self::ReplyChips => 2,
        }
    }

    /// Output token cap per kind.
    #[must_use]
    pub fn max_output_tokens(self) -> u64 {
        match self {
            Self::LiveGhost => 24,
            Self::NextPrompt | Self::ReplyChips => 48,
        }
    }

    /// `next_prompt` and `live_ghost` are one line; `reply_chips` keeps every line.
    #[must_use]
    pub fn single_line(self) -> bool {
        !matches!(self, Self::ReplyChips)
    }

    /// Character cap of one prediction (one chip for `reply_chips`).
    #[must_use]
    pub fn char_cap(self) -> usize {
        match self {
            Self::LiveGhost => GHOST_CAP,
            Self::NextPrompt => NEXT_PROMPT_CAP,
            Self::ReplyChips => CHIP_CAP,
        }
    }

    /// How many predictions one answer holds at most.
    #[must_use]
    pub fn max_items(self) -> usize {
        match self {
            Self::ReplyChips => MAX_CHIPS,
            Self::NextPrompt | Self::LiveGhost => 1,
        }
    }
}

/// One chat message of a prediction request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Msg {
    pub role: &'static str,
    pub content: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prompts {
    pub schema: String,
    pub system: String,
    pub context_prefix: String,
    pub instructions: Instructions,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instructions {
    pub next_prompt: String,
    pub live_ghost: String,
    pub reply_chips: String,
}

/// Strict parse: unknown keys, a wrong schema id, an empty text, or a draft marker anywhere but
/// exactly once in the `live_ghost` instruction are all errors.
pub fn parse_prompts(text: &str) -> Result<Prompts, String> {
    let p: Prompts = serde_json::from_str(text).map_err(|e| format!("invalid prompts: {e}"))?;
    if p.schema != PROMPTS_SCHEMA {
        return Err(format!("prompts schema is {:?}", p.schema));
    }
    let i = &p.instructions;
    let texts = [
        &p.system,
        &p.context_prefix,
        &i.next_prompt,
        &i.live_ghost,
        &i.reply_chips,
    ];
    if texts.iter().any(|t| t.trim().is_empty()) {
        return Err("a prompt text is empty".into());
    }
    if i.live_ghost.matches(DRAFT_MARKER).count() != 1 {
        return Err("live_ghost must contain the draft marker exactly once".into());
    }
    let marker_elsewhere = [&p.system, &p.context_prefix, &i.next_prompt, &i.reply_chips]
        .iter()
        .any(|t| t.contains(DRAFT_MARKER));
    if marker_elsewhere {
        return Err("only the live_ghost instruction may hold the draft marker".into());
    }
    Ok(p)
}

/// The embedded prompts, validated by the tests (a build whose file is invalid has no prompts).
#[must_use]
pub fn prompts() -> &'static Prompts {
    static P: OnceLock<Prompts> = OnceLock::new();
    P.get_or_init(|| {
        parse_prompts(PROMPTS_JSON)
            .expect("contracts/mens/predict-prompts.v1.json is validated by the predict_core tests")
    })
}

/// Digest of the embedded prompts file bytes.
#[must_use]
pub fn prompts_blake3() -> String {
    blake3_hex(PROMPTS_JSON.as_bytes())
}

/// System, context, instruction. The draft is placed in the instruction, and only for
/// `live_ghost`; callers pass an already scrubbed context and draft. Everything before the last
/// message is identical for a given context across kinds and drafts (prefix cache, PRED-04).
#[must_use]
pub fn build_messages(kind: Kind, context: &str, draft: Option<&str>) -> Vec<Msg> {
    let p = prompts();
    let instruction = match kind {
        Kind::NextPrompt => p.instructions.next_prompt.clone(),
        Kind::ReplyChips => p.instructions.reply_chips.clone(),
        Kind::LiveGhost => {
            p.instructions
                .live_ghost
                .replacen(DRAFT_MARKER, draft.unwrap_or_default(), 1)
        }
    };
    vec![
        Msg {
            role: "system",
            content: p.system.clone(),
        },
        Msg {
            role: "user",
            content: format!("{}{context}", p.context_prefix),
        },
        Msg {
            role: "user",
            content: instruction,
        },
    ]
}

/// Canonical text of every cap the filters and the request use. Built from the very accessors the
/// filters call, so a cap cannot change without changing this text.
#[must_use]
pub fn caps_text() -> String {
    Kind::ALL
        .iter()
        .map(|k| {
            format!(
                "{} tokens={} chars={} items={}\n",
                k.slug(),
                k.max_output_tokens(),
                k.char_cap(),
                k.max_items()
            )
        })
        .collect()
}

/// Digest of [`caps_text`].
#[must_use]
pub fn caps_blake3() -> String {
    blake3_hex(caps_text().as_bytes())
}

/// Remove reasoning blocks. `None` when a block is opened and never closed (the visible text is
/// then unknowable). A lone closing tag drops everything before it.
fn strip_think(raw: &str) -> Option<String> {
    let mut text = raw.to_string();
    while let Some(open) = text.find(THINK_OPEN) {
        let after = open + THINK_OPEN.len();
        let close = text[after..].find(THINK_CLOSE)?;
        text.replace_range(open..after + close + THINK_CLOSE.len(), "");
    }
    if let Some(close) = text.rfind(THINK_CLOSE) {
        text = text[close + THINK_CLOSE.len()..].to_string();
    }
    Some(text)
}

fn without_controls(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

fn cap_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn first_line(s: &str) -> &str {
    s.split(['\n', '\r']).next().unwrap_or("")
}

fn strip_wrapping_quotes(s: &str) -> &str {
    let pairs = [
        ('"', '"'),
        ('\'', '\''),
        ('\u{201c}', '\u{201d}'),
        ('`', '`'),
    ];
    for (open, close) in pairs {
        if let Some(inner) = s.strip_prefix(open).and_then(|r| r.strip_suffix(close)) {
            return inner;
        }
    }
    s
}

/// Ghost-text continuation of `draft`. `None` when nothing usable is left.
#[must_use]
pub fn filter_ghost(draft: &str, raw: &str) -> Option<String> {
    let text = strip_think(raw)?;
    let line = first_line(text.trim_start_matches(['\n', '\r']));
    let mut text = without_controls(line);
    for echo in [draft, draft.trim_end()] {
        if !echo.is_empty()
            && let Some(rest) = text.strip_prefix(echo)
        {
            text = rest.to_string();
            break;
        }
    }
    let text = cap_chars(text.trim_end(), Kind::LiveGhost.char_cap());
    let text = text.trim_end().to_string();
    if text.trim().is_empty() || text.trim() == draft.trim() {
        return None;
    }
    Some(text)
}

/// A single predicted next user message. `None` when nothing usable is left.
#[must_use]
pub fn filter_next_prompt(last_assistant_turn: &str, raw: &str) -> Option<String> {
    let text = strip_think(raw)?;
    let line = first_line(text.trim());
    let line = line.trim();
    let line = strip_wrapping_quotes(line.trim());
    let line = match line.get(..5) {
        Some(label) if label.eq_ignore_ascii_case("user:") => line[5..].trim(),
        _ => line,
    };
    let line = strip_wrapping_quotes(line.trim());
    let text = cap_chars(without_controls(line).trim(), Kind::NextPrompt.char_cap());
    let text = text.trim().to_string();
    if text.is_empty() || text == last_assistant_turn.trim() {
        return None;
    }
    Some(text)
}

fn strip_list_marker(line: &str) -> &str {
    let line = line.trim();
    if let Some(rest) = line
        .strip_prefix(['-', '*', '\u{2022}'])
        .filter(|r| r.starts_with(' ') || r.starts_with('\t'))
    {
        return rest.trim();
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && digits <= 2 {
        let rest = &line[digits..];
        if let Some(after) = rest.strip_prefix(['.', ')']) {
            return after.trim();
        }
    }
    line
}

/// Up to three short reply chips. Empty when nothing usable is left.
#[must_use]
pub fn filter_chips(raw: &str) -> Vec<String> {
    let Some(text) = strip_think(raw) else {
        return Vec::new();
    };
    let mut chips: Vec<String> = Vec::new();
    for line in text.lines() {
        let chip = without_controls(strip_wrapping_quotes(strip_list_marker(line).trim()))
            .trim()
            .to_string();
        let chip = strip_wrapping_quotes(&chip).trim().to_string();
        if chip.is_empty()
            || chip.chars().count() > Kind::ReplyChips.char_cap()
            || chips.contains(&chip)
        {
            continue;
        }
        chips.push(chip);
        if chips.len() == Kind::ReplyChips.max_items() {
            break;
        }
    }
    chips
}

/// The kind's filter over a raw model answer, as a list of predictions (0 or 1 for the two
/// single-line kinds, up to three for chips). The evaluation scores exactly this list. The two
/// single-line filters cut at the first line themselves.
#[must_use]
pub fn apply_filter(kind: Kind, context: &str, draft: Option<&str>, raw: &str) -> Vec<String> {
    match kind {
        Kind::LiveGhost => filter_ghost(draft.unwrap_or_default(), raw)
            .into_iter()
            .collect(),
        Kind::NextPrompt => filter_next_prompt(context, raw).into_iter().collect(),
        Kind::ReplyChips => filter_chips(raw),
    }
}

/// Sentences of `text`: split after `.`, `!`, `?` or a newline, trimmed, blanks dropped.
fn sentences(text: &str) -> Vec<&str> {
    text.split_inclusive(['.', '!', '?', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// The last-message-echo baseline: what a model that only repeated the end of the context would
/// have predicted, run through the same filter. The last sentence (cut to the kind's cap) for the
/// two single-line kinds, the last up to three sentences as lines for `reply_chips`.
#[must_use]
pub fn echo_prediction(kind: Kind, context: &str, draft: Option<&str>) -> Vec<String> {
    let all = sentences(context);
    let raw = if kind.single_line() {
        cap_chars(all.last().copied().unwrap_or(""), kind.char_cap())
    } else {
        let from = all.len().saturating_sub(kind.max_items());
        all[from..]
            .iter()
            .map(|s| cap_chars(s, kind.char_cap()))
            .collect::<Vec<_>>()
            .join("\n")
    };
    apply_filter(kind, context, draft, &raw)
}

#[cfg(test)]
#[path = "predict_core_tests.rs"]
mod tests;
