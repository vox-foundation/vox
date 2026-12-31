//! Rendering, selection, and search helpers for [`CommandCatalog`].

use serde::Serialize;

use super::{CatalogTier, CommandCatalog, CommandCatalogEntry};

pub fn render_text(entries: &[CommandCatalogEntry]) -> String {
    let mut out = String::new();
    out.push_str("Vox command catalog (clap-derived)\n");
    out.push_str("Command | Tier | Description\n");
    out.push_str("------- | ---- | -----------\n");
    for e in entries {
        let tier = match e.tier {
            CatalogTier::Recommended => "recommended",
            CatalogTier::Advanced => "advanced",
            CatalogTier::FeatureGated => "feature_gated",
        };
        out.push_str(&format!(
            "{} | {} | {}\n",
            e.command,
            tier,
            sanitize_about(&e.about)
        ));
    }
    out
}

/// Renders dynamic Nushell completion signatures (`extern "vox" [...]` and `extern "vox <subcommand>" [...]`).
pub fn render_nushell_completions(catalog: &CommandCatalog) -> String {
    let mut out = String::new();
    out.push_str("# Nushell completions for vox\n");
    out.push_str("# Generated dynamically by vox completions nushell\n\n");

    out.push_str("extern \"vox\" [\n");
    out.push_str("    --help(-h) # Display help for vox\n");
    out.push_str("    --version(-V) # Display version for vox\n");
    out.push_str("]\n\n");

    for entry in &catalog.entries {
        if !entry.compiled_in {
            continue;
        }
        let full_cmd = format!("vox {}", entry.path.join(" "));
        if !entry.about.is_empty() {
            out.push_str(&format!("# {}\n", entry.about.replace('\n', " ").trim()));
        }
        out.push_str(&format!("extern \"{}\" [\n", full_cmd));

        let mut has_help = false;
        for arg in &entry.arguments {
            if arg.name == "help" || arg.long.as_deref() == Some("help") {
                has_help = true;
            }

            let mut line = String::from("    ");
            if let Some(long) = &arg.long {
                line.push_str(&format!("--{}", long));
                if let Some(short) = arg.short {
                    line.push_str(&format!("(-{})", short));
                }
                if arg.takes_value {
                    line.push_str(": string");
                }
            } else {
                let safe_name = arg.name.to_lowercase().replace('-', "_");
                line.push_str(&safe_name);
                if !arg.required {
                    line.push('?');
                }
                line.push_str(": string");
            }

            if let Some(help) = &arg.help {
                line.push_str(&format!(" # {}", help.replace('\n', " ").trim()));
            }
            line.push('\n');
            out.push_str(&line);
        }

        if !has_help {
            out.push_str("    --help(-h) # Display help\n");
        }

        out.push_str("]\n\n");
    }

    out
}

pub fn select_entries(
    all_entries: Vec<CommandCatalogEntry>,
    recommended_only: bool,
    include_nested: bool,
) -> Vec<CommandCatalogEntry> {
    all_entries
        .into_iter()
        .filter(|e| include_nested || e.path.len() == 1)
        .filter(|e| !recommended_only || e.tier == CatalogTier::Recommended)
        .collect()
}

#[cfg(feature = "fuzzy-search")]
fn entry_search_key(e: &CommandCatalogEntry) -> String {
    if e.aliases.is_empty() {
        format!("{} — {}", e.command, e.about)
    } else {
        format!("{} ({}) — {}", e.command, e.aliases.join(", "), e.about)
    }
}

/// Filter and rank `entries` by fuzzy match against `pattern`.
pub fn search_entries(
    entries: Vec<CommandCatalogEntry>,
    pattern: &str,
) -> Vec<CommandCatalogEntry> {
    search_entries_scored(entries, pattern)
        .into_iter()
        .map(|s| s.entry)
        .collect()
}

/// A search hit carrying both the matched entry and its match score.
#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub entry: CommandCatalogEntry,
    pub score: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_via: Option<String>,
}

/// Same as [`search_entries`] but returns scores and match attribution for JSON output.
pub fn search_entries_scored(
    entries: Vec<CommandCatalogEntry>,
    pattern: &str,
) -> Vec<SearchResult> {
    if pattern.is_empty() {
        return entries
            .into_iter()
            .map(|entry| SearchResult {
                entry,
                score: 0,
                matched_via: None,
            })
            .collect();
    }

    #[cfg(feature = "fuzzy-search")]
    {
        let mut matcher = crate::fuzzy::FuzzyMatcher::new();
        let candidates: Vec<String> = entries.iter().map(entry_search_key).collect();
        matcher
            .rank(pattern, &candidates)
            .into_iter()
            .map(|(idx, score)| SearchResult {
                entry: entries[idx].clone(),
                score,
                matched_via: None,
            })
            .collect()
    }

    #[cfg(not(feature = "fuzzy-search"))]
    {
        let pat = pattern.to_ascii_lowercase();
        entries
            .into_iter()
            .filter_map(|entry| {
                let matched_via = if entry.command.to_ascii_lowercase().contains(&pat) {
                    Some("command".to_owned())
                } else if entry
                    .aliases
                    .iter()
                    .any(|a| a.to_ascii_lowercase().contains(&pat))
                {
                    Some("alias".to_owned())
                } else if entry.about.to_ascii_lowercase().contains(&pat) {
                    Some("about".to_owned())
                } else {
                    return None;
                };
                Some(SearchResult {
                    entry,
                    score: 0,
                    matched_via,
                })
            })
            .collect()
    }
}

/// JSON wrapper for search-mode output (richer than [`CommandCatalog`]).
#[derive(Debug, Clone, Serialize)]
pub struct SearchOutput {
    pub generated_from: String,
    pub pattern: String,
    pub match_count: usize,
    pub results: Vec<SearchResult>,
}

/// Render search results with alias context shown inline.
pub fn render_search_results(entries: &[CommandCatalogEntry], pattern: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "Search results for {:?} ({} match{})\n",
        pattern,
        entries.len(),
        if entries.len() == 1 { "" } else { "es" }
    ));
    out.push_str("Command | Aliases | Tier | Description\n");
    out.push_str("------- | ------- | ---- | -----------\n");
    for e in entries {
        let tier = match e.tier {
            CatalogTier::Recommended => "recommended",
            CatalogTier::Advanced => "advanced",
            CatalogTier::FeatureGated => "feature_gated",
        };
        let aliases = if e.aliases.is_empty() {
            "-".to_owned()
        } else {
            e.aliases.join(", ")
        };
        out.push_str(&format!(
            "{} | {} | {} | {}\n",
            e.command,
            aliases,
            tier,
            sanitize_about(&e.about)
        ));
    }
    out
}

fn sanitize_about(about: &str) -> String {
    about.replace('\n', " ").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_catalog::ExecutionProfile;

    fn sample_entries() -> Vec<CommandCatalogEntry> {
        vec![
            CommandCatalogEntry {
                path: vec!["build".to_string()],
                command: "vox build".to_string(),
                about: "Build a project".to_string(),
                aliases: vec!["b".to_string()],
                has_subcommands: false,
                compiled_in: true,
                source_group: "core".to_string(),
                feature_gate: None,
                tier: CatalogTier::Recommended,
                execution_profile: ExecutionProfile::Oneshot,
                capability_id: None,
                arguments: vec![],
            },
            CommandCatalogEntry {
                path: vec!["shell".to_string(), "check".to_string()],
                command: "vox shell check".to_string(),
                about: "Check shell config".to_string(),
                aliases: vec![],
                has_subcommands: false,
                compiled_in: true,
                source_group: "shell".to_string(),
                feature_gate: None,
                tier: CatalogTier::Advanced,
                execution_profile: ExecutionProfile::Oneshot,
                capability_id: None,
                arguments: vec![],
            },
        ]
    }

    #[test]
    fn render_and_select_cover_catalog_helpers() {
        let entries = sample_entries();
        let text = render_text(&entries);
        assert!(text.contains("vox build"));
        assert!(text.contains("recommended"));

        let catalog = CommandCatalog {
            generated_from: "test".to_string(),
            entries: entries.clone(),
        };
        let nu = render_nushell_completions(&catalog);
        assert!(nu.contains("extern \"vox build\" ["));

        let selected = select_entries(entries.clone(), true, false);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].path, vec!["build"]);

        let found = search_entries(entries.clone(), "shell");
        assert_eq!(found.len(), 1);
        let scored = search_entries_scored(entries.clone(), "build");
        assert!(!scored.is_empty());
        let search_txt = render_search_results(&found, "shell");
        assert!(search_txt.contains("Search results for \"shell\""));
    }
}
