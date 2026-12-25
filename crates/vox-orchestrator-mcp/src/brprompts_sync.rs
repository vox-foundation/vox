//! Bidirectional `brPrompts` <-> `agentskills.io` `SKILL.md` adapter, lockfile-tracked
//! sync state machine, and `.vox/skills/overlays/` composition layer
//! (Milestone `v12.6`, Phase 715 / Slice 3).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Overlay marker separating portable upstream `brPrompts` content from `vox`-only rules.
pub const VOX_OVERLAY_START: &str = "<!-- vox:overlay:start -->";
/// Closing overlay marker.
pub const VOX_OVERLAY_END: &str = "<!-- vox:overlay:end -->";

/// Portable prompt document mirroring `~/dev/brPrompts/SCHEMA.md` frontmatter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrPromptDoc {
    pub id: String,
    pub name: String,
    pub version: String,
    pub category: String,
    pub when_to_use: Vec<String>,
    pub do_not_use_when: Vec<String>,
    pub tags: Vec<String>,
    pub body: String,
}

fn split_frontmatter(raw: &str) -> Result<(&str, &str), String> {
    let trimmed = raw.trim_start();
    let Some(rest) = trimmed.strip_prefix("---") else {
        return Err("missing opening YAML frontmatter delimiter '---'".into());
    };
    let rest = rest.strip_prefix('\n').unwrap_or(rest);
    let Some(end_idx) = rest.find("\n---") else {
        return Err("missing closing YAML frontmatter delimiter '---'".into());
    };
    let fm = &rest[..end_idx];
    let after = &rest[end_idx + 4..];
    let body = after.strip_prefix('\n').unwrap_or(after).trim();
    Ok((fm, body))
}

fn unquote(val: &str) -> String {
    let t = val.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

/// Parse a `brPrompts` Markdown document into [`BrPromptDoc`].
pub fn parse_brprompt_markdown(raw: &str) -> Result<BrPromptDoc, String> {
    let (fm, body) = split_frontmatter(raw)?;
    let mut doc = BrPromptDoc {
        version: "0.1.0".into(),
        category: "general".into(),
        body: body.to_string(),
        ..Default::default()
    };
    let mut current_list: Option<&str> = None;
    for line in fm.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(item) = trimmed.strip_prefix("- ") {
            let val = unquote(item);
            match current_list {
                Some("when_to_use") => doc.when_to_use.push(val),
                Some("do_not_use_when") => doc.do_not_use_when.push(val),
                Some("tags") => doc.tags.push(val),
                _ => {}
            }
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = unquote(v);
            current_list = None;
            match key {
                "id" => doc.id = val,
                "name" => doc.name = val,
                "version" => doc.version = val,
                "category" => doc.category = val,
                "when_to_use" => current_list = Some("when_to_use"),
                "do_not_use_when" => current_list = Some("do_not_use_when"),
                "tags" => current_list = Some("tags"),
                _ => {}
            }
        }
    }
    if doc.id.is_empty() {
        return Err("brPrompts frontmatter missing required 'id'".into());
    }
    if doc.name.is_empty() {
        doc.name = doc.id.clone();
    }
    Ok(doc)
}

fn escape_yaml_str(val: &str) -> String {
    val.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ")
}

fn strip_newlines(val: &str) -> String {
    val.replace(['\r', '\n'], " ").trim().to_string()
}

/// Convert a [`BrPromptDoc`] into an `agentskills.io` `SKILL.md` string preserving
/// `when_to_use`, `do_not_use_when`, `category`, `version`, and `tags`.
#[must_use]
pub fn brprompt_to_skill_md(doc: &BrPromptDoc) -> String {
    let description = if doc.when_to_use.is_empty() {
        doc.name.clone()
    } else {
        doc.when_to_use.join("; ")
    };
    let safe_id = strip_newlines(&doc.id);
    let safe_version = escape_yaml_str(&doc.version);
    let safe_category = strip_newlines(&doc.category);
    let mut out = format!(
        "---\nname: {}\ndescription: \"{}\"\nmetadata:\n  brprompts_id: {}\n  brprompts_version: \"{}\"\n  brprompts_category: {}\n",
        safe_id,
        escape_yaml_str(&description),
        safe_id,
        safe_version,
        safe_category,
    );
    if !doc.tags.is_empty() {
        out.push_str("  brprompts_tags:\n");
        for t in &doc.tags {
            out.push_str(&format!("    - \"{}\"\n", escape_yaml_str(t)));
        }
    }
    if !doc.when_to_use.is_empty() {
        out.push_str("  when_to_use:\n");
        for w in &doc.when_to_use {
            out.push_str(&format!("    - \"{}\"\n", escape_yaml_str(w)));
        }
    }
    if !doc.do_not_use_when.is_empty() {
        out.push_str("  do_not_use_when:\n");
        for d in &doc.do_not_use_when {
            out.push_str(&format!("    - \"{}\"\n", escape_yaml_str(d)));
        }
    }
    out.push_str("---\n\n");
    out.push_str(doc.body.trim());
    out.push('\n');
    out
}

/// Convert an `agentskills.io` `SKILL.md` string back into a portable [`BrPromptDoc`],
/// stripping any `vox`-specific overlay block before upstreaming.
pub fn skill_md_to_brprompt(skill_md: &str) -> Result<BrPromptDoc, String> {
    let (fm, raw_body) = split_frontmatter(skill_md)?;
    let portable_body = extract_portable_for_upstream_promotion(raw_body);
    let mut doc = BrPromptDoc {
        version: "0.1.0".into(),
        category: "general".into(),
        body: portable_body,
        ..Default::default()
    };
    let mut current_list: Option<&str> = None;
    for line in fm.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(item) = trimmed.strip_prefix("- ") {
            let val = unquote(item).replace("\\\"", "\"").replace("\\\\", "\\");
            match current_list {
                Some("when_to_use") => doc.when_to_use.push(val),
                Some("do_not_use_when") => doc.do_not_use_when.push(val),
                Some("tags") => doc.tags.push(val),
                _ => {}
            }
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = unquote(v).replace("\\\"", "\"");
            current_list = None;
            match key {
                "name" if doc.id.is_empty() => doc.id = val,
                "brprompts_id" => doc.id = val,
                "brprompts_version" => doc.version = val,
                "brprompts_category" => doc.category = val,
                "when_to_use" => current_list = Some("when_to_use"),
                "do_not_use_when" => current_list = Some("do_not_use_when"),
                "brprompts_tags" => current_list = Some("tags"),
                _ => {}
            }
        }
    }
    if doc.id.is_empty() {
        return Err("SKILL.md missing 'name' or 'brprompts_id'".into());
    }
    if doc.name.is_empty() {
        doc.name = doc.id.clone();
    }
    Ok(doc)
}

/// Layer a `vox`-specific overlay onto a portable upstream body without mutating the source.
#[must_use]
pub fn compose_with_overlay(portable_body: &str, overlay_body: &str) -> String {
    let base = portable_body.trim();
    let ov = overlay_body.trim();
    if ov.is_empty() {
        return base.to_string();
    }
    format!("{base}\n\n{VOX_OVERLAY_START}\n{ov}\n{VOX_OVERLAY_END}")
}

/// Strip `vox`-only overlay sections before promoting portable prompt edits back to `brPrompts`.
#[must_use]
pub fn extract_portable_for_upstream_promotion(composed_body: &str) -> String {
    if let Some(start) = composed_body.find(VOX_OVERLAY_START)
        && let Some(rel_end) = composed_body[start..].find(VOX_OVERLAY_END)
    {
        let end = start + rel_end + VOX_OVERLAY_END.len();
        let before = composed_body[..start].trim_end();
        let after = composed_body[end..].trim_start();
        if after.is_empty() {
            return before.to_string();
        }
        return format!("{before}\n\n{after}");
    }
    composed_body.trim().to_string()
}

/// Lockfile entry pinning one synced `brPrompts` prompt hash to its local portable hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrPromptsLockEntry {
    pub id: String,
    pub upstream_path: String,
    pub base_hash: String,
    pub version: String,
    pub has_vox_overlay: bool,
}

/// Lockfile persisted at `.vox/skills/brprompts.lock.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrPromptsLockfile {
    pub schema_version: u32,
    pub source_repo: String,
    pub entries: BTreeMap<String, BrPromptsLockEntry>,
}

/// Three-way sync status between lockfile base, upstream `brPrompts`, and local portable copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncEntryStatus {
    InSync,
    PullAvailable,
    PushCandidate,
    Conflict,
    NewUpstream,
}

/// Classify sync state from `(base_hash, upstream_hash, local_portable_hash)`.
#[must_use]
pub fn classify_sync_status(
    base_hash: Option<&str>,
    upstream_hash: &str,
    local_portable_hash: Option<&str>,
) -> SyncEntryStatus {
    match (base_hash, local_portable_hash) {
        (None, None) => SyncEntryStatus::NewUpstream,
        (None, Some(local)) if local == upstream_hash => SyncEntryStatus::InSync,
        (None, Some(_)) => SyncEntryStatus::Conflict,
        (Some(base), Some(local)) => {
            let up_changed = upstream_hash != base;
            let local_changed = local != base;
            match (up_changed, local_changed) {
                (false, false) => SyncEntryStatus::InSync,
                (true, false) => SyncEntryStatus::PullAvailable,
                (false, true) => SyncEntryStatus::PushCandidate,
                (true, true) if upstream_hash == local => SyncEntryStatus::InSync,
                (true, true) => SyncEntryStatus::Conflict,
            }
        }
        (Some(_), None) => SyncEntryStatus::PullAvailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_brprompt_schema_to_skill_md_and_back_preserving_triggers() {
        let raw = r#"---
id: grill-plan-stress-test
name: "Grill & Review Plan"
version: "2.1.0"
category: planning
tags:
  - multi-turn
  - structured-output
when_to_use:
  - "After drafting a plan before execution starts"
do_not_use_when:
  - "For trivial one-line edits"
---

# Body

Run the critique loop cleanly.
"#;
        let doc = parse_brprompt_markdown(raw).expect("parse brprompt");
        let skill_md = brprompt_to_skill_md(&doc);
        assert!(skill_md.contains("name: grill-plan-stress-test"));
        assert!(skill_md.contains("when_to_use:"));
        assert!(skill_md.contains("do_not_use_when:"));

        let back = skill_md_to_brprompt(&skill_md).expect("round-trip back");
        assert_eq!(back.id, "grill-plan-stress-test");
        assert_eq!(back.version, "2.1.0");
        assert_eq!(back.category, "planning");
        assert_eq!(back.when_to_use, doc.when_to_use);
        assert_eq!(back.do_not_use_when, doc.do_not_use_when);
        assert_eq!(back.tags, doc.tags);
        assert_eq!(back.body, "# Body\n\nRun the critique loop cleanly.");
    }

    #[test]
    fn overlay_composition_and_upstream_promotion_keep_portable_content_clean() {
        let portable = "Check invariants before editing.";
        let overlay = "Use vox_crypto instead of raw sha2 crates.";
        let composed = compose_with_overlay(portable, overlay);
        assert!(composed.contains(VOX_OVERLAY_START));
        assert!(composed.contains("vox_crypto"));

        let stripped = extract_portable_for_upstream_promotion(&composed);
        assert_eq!(stripped, portable);
        assert!(!stripped.contains("vox_crypto"));
    }

    #[test]
    fn three_way_sync_classifier_detects_in_sync_pull_push_new_and_conflict() {
        assert_eq!(
            classify_sync_status(None, "h1", None),
            SyncEntryStatus::NewUpstream
        );
        assert_eq!(
            classify_sync_status(Some("h1"), "h1", Some("h1")),
            SyncEntryStatus::InSync
        );
        assert_eq!(
            classify_sync_status(Some("h1"), "h2", Some("h1")),
            SyncEntryStatus::PullAvailable
        );
        assert_eq!(
            classify_sync_status(Some("h1"), "h1", Some("h3")),
            SyncEntryStatus::PushCandidate
        );
        assert_eq!(
            classify_sync_status(Some("h1"), "h2", Some("h3")),
            SyncEntryStatus::Conflict
        );
    }
}
