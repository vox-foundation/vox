//! EOF-only `--scaffold-undocumented` discovery and `CR-15` plan split (`TRIAGE-02`, `TRIAGE-03`).

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use vox_bounded_fs::read_utf8_path_capped as read_capped;
use vox_doc_pipeline::claims::{
    hasher::hash_normalized_code as hash_md,
    llm_verifier::{
        contains_whole_identifier_token as has_tok, is_valid_line_range_citation as is_cit,
        validate_jailed_doc_path as jail_doc,
    },
};
use vox_doc_pipeline::pipeline::openwiki_heal::{
    Tier2GateReport, verify_tier2_candidate_four_gates as four_gates,
};

use super::docs_cli::DocsAuditArgs;

const PLAN_V: u32 = 1;
const MAX_APPEND_BYTES: usize = 2400;
const CLI_REG: &str = "contracts/cli/command-registry.yaml";
const MCP_REG: &str = "contracts/mcp/tool-registry.canonical.yaml";
const CLI_HUB: &str = "docs/src/reference/cli.md";
const MCP_HUB: &str = "docs/src/reference/mcp-tool-registry-contract.md";
const MCP_COMPAT: &str = "docs/src/reference/vscode-mcp-compat.md";
const CLI_SECTION_HDR: &str = "## Undocumented CLI command groups";
const MCP_SECTION_HDR: &str = "## Undocumented MCP tool families";
const CLI_SPEC: [&str; 3] = [
    CLI_SECTION_HDR,
    "| Group | Lane | Evidence |",
    "|---|---|---|",
];
const MCP_SPEC: [&str; 3] = [
    MCP_SECTION_HDR,
    "| Family | Representative tool | Lane | Evidence |",
    "|---|---|---|---|",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScaffoldCandidate {
    pub doc_path: String,
    pub surface: String,
    pub original_hash: String,
    pub appended_markdown: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patched_markdown: Option<String>,
    pub evidence_citations: Vec<String>,
    #[serde(default)]
    pub cli_commands: Vec<String>,
    pub gate_report: Tier2GateReport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScaffoldPlanFile {
    pub schema_version: u32,
    pub candidates: Vec<ScaffoldCandidate>,
}

fn load_yaml_items(
    root: &Path,
    rel: &str,
    sec: &str,
) -> Result<Vec<(serde_yaml::Value, usize, usize)>> {
    let p = root.join(rel);
    if !p.is_file() {
        return Ok(Vec::new());
    }
    let raw = read_capped(&p)?;
    let doc: serde_yaml::Value = serde_yaml::from_str(&raw).context(rel.to_string())?;
    let (key, lines) = (format!("{sec}:"), raw.lines().collect::<Vec<_>>());
    let (mut on, mut ind_opt, mut starts) = (false, None, Vec::new());
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim();
        if !on {
            on = t == key;
        } else if !t.is_empty() && !t.starts_with('#') {
            let ind = l.len() - l.trim_start().len();
            if ind == 0 && !t.starts_with('-') {
                break;
            }
            if t.starts_with("- ") && *ind_opt.get_or_insert(ind) == ind {
                starts.push(i + 1);
            }
        }
    }
    let (last, mut out) = (lines.len().max(1), Vec::new());
    for (i, v) in doc[sec].as_sequence().into_iter().flatten().enumerate() {
        let s = starts.get(i).copied().unwrap_or(1);
        let e = starts.get(i + 1).map_or(last, |&n| n.saturating_sub(1));
        out.push((v.clone(), s, e.max(s)));
    }
    Ok(out)
}

fn lane_of(v: &serde_yaml::Value) -> String {
    v["product_lane"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("platform")
        .into()
}

fn load_active_cli_groups(root: &Path) -> Result<BTreeMap<String, (String, usize, usize)>> {
    let mut out = BTreeMap::new();
    for (op, s, e) in load_yaml_items(root, CLI_REG, "operations")? {
        if op["surface"].as_str() == Some("vox-cli")
            && op["status"].as_str() == Some("active")
            && let Some(top) = op["path"][0]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            out.entry(top.into())
                .or_insert_with(|| (lane_of(&op), s, e));
        }
    }
    Ok(out)
}

fn load_active_mcp_families(
    root: &Path,
) -> Result<BTreeMap<String, (String, String, usize, usize)>> {
    let mut prefs = BTreeMap::new();
    for (t, s, e) in load_yaml_items(root, MCP_REG, "tools")? {
        if t["status"].as_str().is_some_and(|st| st != "active") {
            continue;
        }
        let Some(name) = t["name"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let pts: Vec<&str> = name.split('_').collect();
        let pf = if pts.len() >= 3 && pts[0] == "vox" {
            format!("{}_{}_", pts[0], pts[1])
        } else {
            name.into()
        };
        prefs
            .entry(pf)
            .or_insert_with(|| (name.into(), lane_of(&t), s, e));
    }
    Ok(prefs)
}

fn build_eof_candidate(
    root: &Path,
    doc_path: &str,
    surface: &str,
    rows: Vec<(String, String, Option<String>)>,
) -> Result<Option<ScaffoldCandidate>> {
    if rows.is_empty() {
        return Ok(None);
    }
    let [heading, tbl_hdr, tbl_sep] = if surface == "cli" { CLI_SPEC } else { MCP_SPEC };
    let disk = read_capped(&jail_doc(root, doc_path).map_err(|e| anyhow!("{e}"))?)?;
    let eol = if disk.contains("\r\n") { "\r\n" } else { "\n" };
    let lead = if disk.ends_with('\n') { "" } else { eol };
    let mut app = if disk.lines().any(|l| l.trim() == heading) {
        lead.to_string()
    } else {
        format!("{lead}{eol}{heading}{eol}{eol}{tbl_hdr}{eol}{tbl_sep}{eol}")
    };
    let (mut cits, mut cmds) = (Vec::new(), Vec::new());
    for (row, cit, cmd) in rows.into_iter().take(5) {
        if app.chars().count() + row.len() + eol.len() > 1150 {
            break;
        }
        app.push_str(&format!("{row}{eol}"));
        cits.push(cit);
        cmds.extend(cmd);
    }
    if cits.is_empty() {
        return Ok(None);
    }
    let rebuilt = format!("{disk}{app}");
    let gate_report = four_gates(root, doc_path, &disk, &rebuilt, &cits);
    Ok(Some(ScaffoldCandidate {
        doc_path: doc_path.into(),
        surface: surface.into(),
        original_hash: hash_md(&disk),
        appended_markdown: app,
        patched_markdown: Some(rebuilt),
        evidence_citations: cits,
        cli_commands: cmds,
        gate_report,
    }))
}

pub(super) fn discover_scaffold_candidates(root: &Path) -> Result<Vec<ScaffoldCandidate>> {
    let mut out = Vec::new();
    if root.join(CLI_HUB).is_file() {
        let md = read_capped(&root.join(CLI_HUB))?;
        let mut rows = Vec::new();
        for (g, (lane, s, e)) in load_active_cli_groups(root)? {
            if !has_tok(&md, &format!("vox {g}")) && !md.contains(&format!("`{g}`")) {
                let cit = format!("[{CLI_REG}:L{s}-L{e}]");
                rows.push((format!("| `{g}` | `{lane}` | {cit} |"), cit, Some(g)));
            }
        }
        out.extend(build_eof_candidate(root, CLI_HUB, "cli", rows)?);
    }
    if root.join(MCP_HUB).is_file() {
        let mut body = read_capped(&root.join(MCP_HUB))?;
        if root.join(MCP_COMPAT).is_file() {
            body.push('\n');
            body.push_str(&read_capped(&root.join(MCP_COMPAT))?);
        }
        let mut rows = Vec::new();
        for (p, (rep, lane, s, e)) in load_active_mcp_families(root)? {
            if !body.contains(p.as_str()) && !has_tok(&body, &rep) {
                let cit = format!("[{MCP_REG}:L{s}-L{e}]");
                let lbl = if p.ends_with('_') { format!("{p}*") } else { p };
                rows.push((format!("| {lbl} | `{rep}` | `{lane}` | {cit} |"), cit, None));
            }
        }
        out.extend(build_eof_candidate(root, MCP_HUB, "mcp", rows)?);
    }
    Ok(out)
}

pub(super) fn write_scaffold_plan(path: &Path, cands: &[ScaffoldCandidate]) -> Result<usize> {
    let candidates: Vec<_> = cands
        .iter()
        .filter(|c| c.gate_report.passed)
        .cloned()
        .collect();
    let n = candidates.len();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let plan = ScaffoldPlanFile {
        schema_version: PLAN_V,
        candidates,
    };
    std::fs::write(path, serde_json::to_string_pretty(&plan)?)?;
    Ok(n)
}

fn validate_and_extract_scaffold_rows<'a>(
    surface: &str,
    p: &str,
    app: &'a str,
) -> Result<Vec<&'a str>> {
    let (spec, cols) = if surface == "cli" {
        (CLI_SPEC, 3)
    } else {
        (MCP_SPEC, 4)
    };
    let (mut seen, mut rows) = ([0u8; 3], Vec::new());
    for l in app.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(i) = spec.iter().position(|&exp| l == exp) {
            seen[i] += 1;
            if seen[i] > 1 {
                let kind = ["heading", "table header", "table separator"][i];
                bail!("duplicate scaffold {kind} in `{p}`");
            }
        } else if l.starts_with('|') && l.ends_with('|') {
            let cells: Vec<&str> = l[1..l.len() - 1].split('|').map(str::trim).collect();
            let bad = |c: &&str| {
                c.is_empty()
                    || ["<", ">", "](", "http://", "https://"]
                        .iter()
                        .any(|k| c.contains(k))
            };
            if cells.len() != cols || !is_cit(cells[cols - 1]) || cells.iter().any(bad) {
                bail!("invalid scaffold table row `{l}` in `{p}`");
            }
            rows.push(l);
        } else {
            bail!("forbidden non-table scaffold line `{l}` in `{p}`");
        }
    }
    Ok(rows)
}

pub(super) fn load_and_verify_scaffold_plan(
    root: &Path,
    path: &Path,
) -> Result<Vec<ScaffoldCandidate>> {
    let plan: ScaffoldPlanFile = serde_json::from_str(&read_capped(path)?)?;
    if plan.schema_version != PLAN_V {
        bail!("unsupported scaffold version {}", plan.schema_version);
    }
    let active_cli: BTreeSet<String> = load_active_cli_groups(root)?.into_keys().collect();
    let active_mcp = load_active_mcp_families(root)?;
    let mut verified = Vec::with_capacity(plan.candidates.len());
    for mut c in plan.candidates {
        let p = &c.doc_path;
        let lo = p.to_ascii_lowercase();
        if !matches!(
            (c.surface.as_str(), p.as_str()),
            ("cli", CLI_HUB) | ("mcp", MCP_HUB)
        ) || p.contains("/archive/")
            || p.contains("/.well-known/")
            || lo.ends_with(".generated.md")
            || lo.ends_with(".generated.mdx")
        {
            bail!(
                "scaffold target rejected: surface=`{}` doc_path=`{p}`",
                c.surface
            );
        }
        let disk = read_capped(&jail_doc(root, p).map_err(|e| anyhow!("{e}"))?)?;
        if c.original_hash.trim() != hash_md(&disk) {
            bail!("original_hash mismatch for `{p}`");
        }
        let app = &c.appended_markdown;
        if app.trim().is_empty()
            || app.len() > MAX_APPEND_BYTES
            || app.to_ascii_lowercase().contains("vox:skip")
        {
            bail!(
                "empty, oversized (> {MAX_APPEND_BYTES}B), or forbidden `vox:skip` scaffold for `{p}`"
            );
        }
        let rebuilt = format!("{disk}{app}");
        if !rebuilt.starts_with(&disk)
            || rebuilt.len() <= disk.len()
            || c.patched_markdown.as_ref().is_some_and(|pm| pm != &rebuilt)
        {
            bail!("non-EOF tamper or EOF-only append check failed for `{p}`");
        }
        let rows = validate_and_extract_scaffold_rows(&c.surface, p, app)?;
        if rows.is_empty() {
            bail!("scaffold candidate for `{p}` contains no table data rows");
        }
        if c.surface == "cli" {
            if c.cli_commands.is_empty() || c.cli_commands.iter().any(|x| !active_cli.contains(x)) {
                bail!("inactive or undeclared CLI command in `{p}`");
            }
            if rows.len() != c.cli_commands.len() {
                bail!("CLI row count mismatch in `{p}`");
            }
            for (row, cmd) in rows.iter().zip(&c.cli_commands) {
                let first = row.split('|').nth(1).map(str::trim).unwrap_or("");
                if first != format!("`{cmd}`") {
                    bail!("CLI row `{first}` does not match declared command `{cmd}` in `{p}`");
                }
            }
        } else {
            if !c.cli_commands.is_empty() {
                bail!("MCP scaffold candidate must not declare cli_commands in `{p}`");
            }
            for row in &rows {
                let rep = row.split('|').nth(2).unwrap_or("").trim().trim_matches('`');
                if !active_mcp.values().any(|(name, _, _, _)| name == rep) {
                    bail!("inactive or undeclared MCP tool `{rep}` in `{p}`");
                }
            }
        }
        let fresh = four_gates(root, p, &disk, &rebuilt, &c.evidence_citations);
        if !fresh.passed {
            bail!("4-gate failed for `{p}`: {}", fresh.diagnostics.join("; "));
        }
        c.gate_report = fresh;
        c.patched_markdown = Some(rebuilt);
        verified.push(c);
    }
    Ok(verified)
}

pub(super) fn run_scaffold_cli(
    root: &Path,
    args: &DocsAuditArgs,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    if args.write_scaffold_plan.is_some() && args.from_scaffold_plan.is_some() {
        bail!("--write-scaffold-plan and --from-scaffold-plan are mutually exclusive");
    }
    let cands = match &args.from_scaffold_plan {
        Some(p) => load_and_verify_scaffold_plan(root, p)?,
        None => discover_scaffold_candidates(root)?,
    };
    if let Some(p) = &args.write_scaffold_plan {
        let n = write_scaffold_plan(p, &cands)?;
        eprintln!("Wrote {n} scaffold candidate(s) to `{}`.", p.display());
    }
    let apply = args.apply && !args.dry_run;
    let mut applied = Vec::new();
    if apply {
        for c in cands.iter().filter(|c| c.gate_report.passed) {
            let canon = jail_doc(root, &c.doc_path).map_err(|e| anyhow!("{e}"))?;
            let disk = read_capped(&canon)?;
            let rebuilt = format!("{disk}{}", c.appended_markdown);
            if c.original_hash.trim() != hash_md(&disk) || !rebuilt.starts_with(&disk) {
                bail!("doc `{}` failed pre-apply hash/EOF check", c.doc_path);
            }
            std::fs::write(&canon, rebuilt)?;
            applied.push(c.doc_path.clone());
        }
    }
    if args.format == "jsonl" {
        for c in &cands {
            let line = serde_json::json!({"schema_version": PLAN_V, "discriminator": "scaffold_candidate", "applied": apply, "candidate": c});
            writeln!(out, "{}", serde_json::to_string(&line)?)?;
        }
        let summary = serde_json::json!({"schema_version": PLAN_V, "discriminator": "scaffold_summary", "applied": apply, "applied_paths": applied, "total": cands.len()});
        writeln!(out, "{}", serde_json::to_string(&summary)?)?;
    } else if args.format == "json" {
        let v = serde_json::json!({"schema_version": PLAN_V, "applied": apply, "applied_paths": applied, "candidates": cands});
        writeln!(out, "{}", serde_json::to_string_pretty(&v)?)?;
    } else {
        let (n, pass) = (
            cands.len(),
            cands.iter().filter(|c| c.gate_report.passed).count(),
        );
        writeln!(out, "Scaffold (applied={apply}): {n} total, {pass} pass")?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "scaffold_cli_tests.rs"]
mod scaffold_cli_tests;
