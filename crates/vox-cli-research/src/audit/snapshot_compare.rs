//! CR-L gate dispatch, GA snapshot baseline ratchet, and OpenWiki audit delta engine.

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use super::AuditArgs;

#[path = "openwiki_snapshot.rs"]
mod openwiki_snapshot;

pub(super) use openwiki_snapshot::load_openwiki_audit_snapshot;
pub use openwiki_snapshot::{
    AuditDeficitIdentity, OPENWIKI_AUDIT_SNAPSHOT_SCHEMA_VERSION, OpenWikiAuditSnapshot,
    capture_openwiki_audit_snapshot, render_openwiki_audit_delta_markdown,
};

/// Render every registered CR-L gate.
///
/// Honors `--format`:
/// - `json` (default for programmatic consumers like the dashboard): emits a
///   stable JSON array of `GateDescriptor` records;
/// - `markdown`/`md`: emits a Markdown bullet list;
/// - default text: the original human-readable two-line-per-gate format.
pub(super) fn run_list_cr_l_gates_with_format(
    format: &vox_audit::report::ReportFormat,
) -> Result<()> {
    use vox_audit::report::ReportFormat;
    let registry = vox_audit::registry();
    let descriptors: Vec<GateDescriptor> = registry
        .iter()
        .map(|sub| {
            let gate = sub.gate();
            GateDescriptor {
                name: gate.thing_name().to_string(),
                gate: format!("{gate:?}"),
                block_ga: gate.block_ga(),
                cost_metered: gate.cost_metered(),
                description: sub.description().to_string(),
            }
        })
        .collect();

    match format {
        ReportFormat::Json => {
            // A12: wrap in {schema_version, gates: [...]} envelope. Matches
            // the contract-wide JSON envelope convention so dashboards can
            // branch on schema versions.
            let envelope = GateListingEnvelope {
                schema_version: 1,
                gates: &descriptors,
            };
            let json = serde_json::to_string_pretty(&envelope)
                .map_err(|err| anyhow::anyhow!("serialize gate list: {err}"))?;
            println!("{json}");
        }
        ReportFormat::Markdown => {
            println!("# Registered CR-L gates ({})\n", descriptors.len());
            for d in &descriptors {
                println!(
                    "- **{name}** — `block_ga={block}`, `cost_metered={cost}`\n  > {desc}",
                    name = d.name,
                    block = d.block_ga,
                    cost = d.cost_metered,
                    desc = d.description,
                );
            }
        }
        ReportFormat::Html => {
            println!(
                "<table class=\"vox-audit-gates\"><thead><tr>\
                 <th>name</th><th>block_ga</th><th>cost_metered</th><th>description</th>\
                 </tr></thead><tbody>"
            );
            for d in &descriptors {
                println!(
                    "<tr><td>{name}</td><td>{block}</td><td>{cost}</td><td>{desc}</td></tr>",
                    name = html_escape(&d.name),
                    block = d.block_ga,
                    cost = d.cost_metered,
                    desc = html_escape(&d.description),
                );
            }
            println!("</tbody></table>");
        }
    }
    Ok(())
}

/// Stable JSON shape for `--list-gates --format json` consumers (dashboards,
/// other tooling). Field names are intentionally `snake_case` to match the
/// repo-wide telemetry/contract conventions.
#[derive(Debug, serde::Serialize)]
struct GateDescriptor {
    name: String,
    gate: String,
    block_ga: bool,
    cost_metered: bool,
    description: String,
}

/// Envelope shape (A12, ratified 2026-05-15) that wraps the array of
/// [`GateDescriptor`]s. Matches the contract-wide `{schema_version, ...}`
/// convention used by `AuditReport` and other CR-L surfaces, so dashboard
/// consumers can branch on schema versions across future revisions.
#[derive(Debug, serde::Serialize)]
struct GateListingEnvelope<'a> {
    schema_version: u32,
    gates: &'a [GateDescriptor],
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Resolve `gate_name` to a `CrlGate` and dispatch via the umbrella registry.
/// `gate_name == "all"` runs every gate and aggregates the exit code per
/// `contracts/ci/vox-audit-contract.v1.yaml` §umbrella.
pub(super) fn run_cr_l_gate(gate_name: &str, args: &AuditArgs) -> Result<()> {
    let common = build_common_args(args)?;

    if gate_name == "all" {
        if args.strict_block_ga {
            // v1.0 GA acceptance: foundation-first roll-up with
            // blocked_by_foundation + _snapshot artifact (CR-F0).
            let snap = vox_audit::run_ga_snapshot(&common, true);
            println!(
                "{}",
                serde_json::to_string_pretty(&snap)
                    .map_err(|err| anyhow::anyhow!("render GA snapshot: {err}"))?
            );
            if let Some(path) = &args.ga_baseline {
                let text = std::fs::read_to_string(path)
                    .map_err(|e| anyhow::anyhow!("read GA baseline {}: {e}", path.display()))?;
                let known = vox_audit::ga::parse_ga_baseline(&text)
                    .map_err(|e| anyhow::anyhow!("parse GA baseline {}: {e}", path.display()))?;
                let r = vox_audit::ga::ratchet(&snap, &known);
                let met = snap
                    .gates
                    .iter()
                    .filter(|g| g.tier != "tooling" && g.met)
                    .count();
                let total = snap.gates.iter().filter(|g| g.tier != "tooling").count();
                eprintln!(
                    "GA progress: {met}/{total} gates met (ga_met={}); {} known-unmet in {}",
                    snap.ga_met,
                    known.len(),
                    path.display()
                );
                for g in &r.newly_met {
                    eprintln!("GA ratchet: `{g}` is now met; remove it from the baseline");
                }
                if !r.regressions.is_empty() {
                    eprintln!(
                        "GA ratchet: REGRESSION, unmet and not known-unmet: {}",
                        r.regressions.join(", ")
                    );
                    std::process::exit(1);
                }
                std::process::exit(0);
            }
            std::process::exit(snap.exit_code);
        }
        let outcomes = vox_audit::run_all(&common);
        for outcome in &outcomes {
            render_outcome(&outcome.report, &common.format)?;
        }
        let exit_code = vox_audit::aggregate_exit_code(&outcomes);
        std::process::exit(exit_code.as_i32());
    }

    let Some(gate) = vox_audit::gate_from_name(gate_name) else {
        bail!(
            "unknown CR-L gate `{gate_name}`. Use `vox audit --list-gates` to see registered gates."
        );
    };
    let outcome = vox_audit::run_gate(gate, &common);
    render_outcome(&outcome.report, &common.format)?;
    std::process::exit(outcome.exit_code.as_i32());
}

fn render_outcome(
    report: &vox_audit::report::AuditReport,
    format: &vox_audit::report::ReportFormat,
) -> Result<()> {
    let text = report
        .render(*format)
        .map_err(|err| anyhow::anyhow!("render audit report: {err}"))?;
    println!("{text}");
    Ok(())
}

fn build_common_args(args: &AuditArgs) -> Result<vox_audit::CommonArgs> {
    let format =
        vox_audit::report::ReportFormat::parse(&args.format).map_err(|msg| anyhow::anyhow!(msg))?;
    Ok(vox_audit::CommonArgs {
        format,
        baseline: None,
        threshold: args.threshold,
        corpus: args.corpus.clone(),
        llm_panel: None,
        dry_run: args.dry_run,
        write_canonical_report: !args.no_canonical_report,
    })
}

/// Signed before/after counter delta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountDelta {
    pub before: usize,
    pub after: usize,
    pub delta: isize,
}

impl CountDelta {
    fn new(before: usize, after: usize) -> Self {
        let delta = isize::try_from(after)
            .unwrap_or(isize::MAX)
            .saturating_sub(isize::try_from(before).unwrap_or(isize::MAX));
        Self {
            before,
            after,
            delta,
        }
    }
}

/// Deterministic before/after delta between two [`OpenWikiAuditSnapshot`]s (`AUDIT-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenWikiAuditDelta {
    pub schema_version: u32,
    pub semantic_unchanged: bool,
    pub authored_reader_pages: CountDelta,
    pub active_non_archive_pages: CountDelta,
    pub openwiki_auto_reader_pages: CountDelta,
    pub openwiki_auto_total_pages: CountDelta,
    pub openwiki_auto_total_regions: CountDelta,
    pub code_anchors_reader_pages: CountDelta,
    pub code_anchors_total_pages: CountDelta,
    pub baseline_deficits: CountDelta,
    pub ratchet_deficits: CountDelta,
    pub open_p0: CountDelta,
    pub open_p1: CountDelta,
    pub redirects_rule_count: CountDelta,
    pub ledger_states: BTreeMap<String, CountDelta>,
    pub cache_verdicts: BTreeMap<String, CountDelta>,
    pub cache_top_rationales: BTreeMap<String, CountDelta>,
    pub matched_exact_fingerprint: usize,
    pub matched_shifted_identity: usize,
    pub fixed_in_active_prose: Vec<AuditDeficitIdentity>,
    pub demoted_to_research: Vec<AuditDeficitIdentity>,
    pub consolidated_redirect: Vec<AuditDeficitIdentity>,
    pub newly_introduced: Vec<AuditDeficitIdentity>,
}

fn map_delta(
    a: &BTreeMap<String, usize>,
    b: &BTreeMap<String, usize>,
) -> BTreeMap<String, CountDelta> {
    a.keys()
        .chain(b.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|k| {
            (
                k.clone(),
                CountDelta::new(
                    a.get(k).copied().unwrap_or(0),
                    b.get(k).copied().unwrap_or(0),
                ),
            )
        })
        .collect()
}

fn is_redirected(norm_page: &str, after: &OpenWikiAuditSnapshot) -> bool {
    if after.redirected_sources.is_empty() {
        return false;
    }
    let norm = openwiki_snapshot::norm_rel_path(norm_page);
    let url = openwiki_snapshot::norm_redirect_key(
        &vox_doc_pipeline::claims::doc_path_to_public_url(&norm),
    );
    after.redirected_sources.contains(&url)
        || after
            .redirected_sources
            .contains(&openwiki_snapshot::norm_redirect_key(&norm))
}

fn is_demoted(norm_page: &str, after: &OpenWikiAuditSnapshot) -> bool {
    let norm = openwiki_snapshot::norm_rel_path(norm_page);
    after.page_statuses.get(&norm).is_some_and(|st| {
        matches!(
            st.trim().to_ascii_lowercase().as_str(),
            "research"
                | "legacy"
                | "deprecated"
                | "historical"
                | "archived"
                | "retired"
                | "superseded"
        )
    })
}

fn tuple_key(d: &AuditDeficitIdentity) -> (String, String, String) {
    (
        openwiki_snapshot::norm_rel_path(&d.norm_page_path),
        d.raw_text.clone(),
        d.claim_type.clone(),
    )
}

/// Compare two [`OpenWikiAuditSnapshot`]s using two-pass multiset deficit matching (`AUDIT-01`).
pub fn compare_openwiki_audit_snapshots(
    before: &OpenWikiAuditSnapshot,
    after: &OpenWikiAuditSnapshot,
) -> Result<OpenWikiAuditDelta> {
    for (side, ver) in [
        ("before", before.schema_version),
        ("after", after.schema_version),
    ] {
        if ver != OPENWIKI_AUDIT_SNAPSHOT_SCHEMA_VERSION {
            bail!(
                "incompatible {side} snapshot schema_version {ver} (expected {OPENWIKI_AUDIT_SNAPSHOT_SCHEMA_VERSION})"
            );
        }
    }
    let mut b_done = vec![false; before.deficit_identities.len()];
    let mut a_done = vec![false; after.deficit_identities.len()];
    let (mut matched_exact_fingerprint, mut matched_shifted_identity) = (0usize, 0usize);

    let mut by_fp: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (j, a) in after.deficit_identities.iter().enumerate() {
        by_fp
            .entry(a.fingerprint.as_str())
            .or_default()
            .push_back(j);
    }
    for (i, b) in before.deficit_identities.iter().enumerate() {
        if let Some(j) = by_fp
            .get_mut(b.fingerprint.as_str())
            .and_then(VecDeque::pop_front)
        {
            b_done[i] = true;
            a_done[j] = true;
            matched_exact_fingerprint += 1;
        }
    }

    let mut by_tuple: HashMap<(String, String, String), VecDeque<usize>> = HashMap::new();
    for (j, a) in after.deficit_identities.iter().enumerate() {
        if !a_done[j] {
            by_tuple.entry(tuple_key(a)).or_default().push_back(j);
        }
    }
    for (i, b) in before.deficit_identities.iter().enumerate() {
        if !b_done[i]
            && let Some(j) = by_tuple
                .get_mut(&tuple_key(b))
                .and_then(VecDeque::pop_front)
        {
            b_done[i] = true;
            a_done[j] = true;
            matched_shifted_identity += 1;
        }
    }

    let mut fixed_in_active_prose = Vec::new();
    let mut demoted_to_research = Vec::new();
    let mut consolidated_redirect = Vec::new();
    for (i, b) in before.deficit_identities.iter().enumerate() {
        if b_done[i] {
            continue;
        }
        if is_redirected(&b.norm_page_path, after) {
            consolidated_redirect.push(b.clone());
        } else if is_demoted(&b.norm_page_path, after) {
            demoted_to_research.push(b.clone());
        } else {
            fixed_in_active_prose.push(b.clone());
        }
    }
    let newly_introduced: Vec<_> = after
        .deficit_identities
        .iter()
        .enumerate()
        .filter(|&(j, _)| !a_done[j])
        .map(|(_, a)| a.clone())
        .collect();

    let ledger_states = map_delta(&before.ledger_states, &after.ledger_states);
    let cache_verdicts = map_delta(&before.cache_verdicts, &after.cache_verdicts);
    let cache_top_rationales = map_delta(&before.cache_top_rationales, &after.cache_top_rationales);

    let (b, a, cd) = (before, after, CountDelta::new);
    let d = [
        cd(b.authored_reader_pages, a.authored_reader_pages),
        cd(b.active_non_archive_pages, a.active_non_archive_pages),
        cd(b.openwiki_auto_reader_pages, a.openwiki_auto_reader_pages),
        cd(b.openwiki_auto_total_pages, a.openwiki_auto_total_pages),
        cd(b.openwiki_auto_total_regions, a.openwiki_auto_total_regions),
        cd(b.code_anchors_reader_pages, a.code_anchors_reader_pages),
        cd(b.code_anchors_total_pages, a.code_anchors_total_pages),
        cd(b.baseline_deficits, a.baseline_deficits),
        cd(b.ratchet_deficits, a.ratchet_deficits),
        cd(b.open_p0, a.open_p0),
        cd(b.open_p1, a.open_p1),
        cd(b.redirects_rule_count, a.redirects_rule_count),
    ];
    let semantic_unchanged = d.iter().all(|c| c.delta == 0)
        && ledger_states.values().all(|c| c.delta == 0)
        && cache_verdicts.values().all(|c| c.delta == 0)
        && cache_top_rationales.values().all(|c| c.delta == 0)
        && fixed_in_active_prose.is_empty()
        && demoted_to_research.is_empty()
        && consolidated_redirect.is_empty()
        && newly_introduced.is_empty();

    Ok(OpenWikiAuditDelta {
        schema_version: OPENWIKI_AUDIT_SNAPSHOT_SCHEMA_VERSION,
        semantic_unchanged,
        authored_reader_pages: d[0],
        active_non_archive_pages: d[1],
        openwiki_auto_reader_pages: d[2],
        openwiki_auto_total_pages: d[3],
        openwiki_auto_total_regions: d[4],
        code_anchors_reader_pages: d[5],
        code_anchors_total_pages: d[6],
        baseline_deficits: d[7],
        ratchet_deficits: d[8],
        open_p0: d[9],
        open_p1: d[10],
        redirects_rule_count: d[11],
        ledger_states,
        cache_verdicts,
        cache_top_rationales,
        matched_exact_fingerprint,
        matched_shifted_identity,
        fixed_in_active_prose,
        demoted_to_research,
        consolidated_redirect,
        newly_introduced,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // -----------------------------------------------------------------------
    // CR-L gate bridge (B1) — verify routing into `vox_audit::registry()`.
    // -----------------------------------------------------------------------

    fn args_for_gate(gate: &str) -> AuditArgs {
        AuditArgs {
            command: None,
            category: None,
            list: false,
            dry_run: false,
            quick: false,
            gate: Some(gate.into()),
            list_gates: false,
            format: "json".into(),
            corpus: None,
            threshold: None,
            no_canonical_report: true,
            strict_block_ga: false,
            ga_baseline: None,
        }
    }

    #[test]
    fn build_common_args_round_trips_format_and_corpus() {
        let args = AuditArgs {
            // vox-arch-check: allow abs-path
            corpus: Some(std::path::PathBuf::from("/tmp/contracts")),
            threshold: Some(0.5),
            ..args_for_gate("retirement")
        };
        let common = build_common_args(&args).expect("build common args");
        assert_eq!(common.threshold, Some(0.5));
        assert_eq!(
            common.corpus.as_deref(),
            // vox-arch-check: allow abs-path
            Some(std::path::Path::new("/tmp/contracts"))
        );
        assert!(
            !common.write_canonical_report,
            "no_canonical_report: true should disable writing"
        );
    }

    #[test]
    fn build_common_args_rejects_bad_format_string() {
        let args = AuditArgs {
            format: "xml".into(),
            ..args_for_gate("retirement")
        };
        assert!(build_common_args(&args).is_err());
    }

    #[test]
    fn gate_descriptor_serializes_to_stable_json_shape() {
        // The dashboard and other tooling consume this JSON; lock the
        // field names so a rename here is a contract change.
        let d = GateDescriptor {
            name: "retirement".into(),
            gate: "L6Retirement".into(),
            block_ga: true,
            cost_metered: false,
            description: "CR-L6 description".into(),
        };
        let json = serde_json::to_string(&d).expect("ser");
        assert!(json.contains("\"name\":\"retirement\""));
        assert!(json.contains("\"gate\":\"L6Retirement\""));
        assert!(json.contains("\"block_ga\":true"));
        assert!(json.contains("\"cost_metered\":false"));
        assert!(json.contains("\"description\":\"CR-L6 description\""));
    }

    #[test]
    fn gate_listing_envelope_serializes_with_schema_version() {
        // A12: dashboards consume the envelope, not a bare array. The
        // top-level shape must match `{schema_version: 1, gates: [...]}`.
        let descriptors = vec![GateDescriptor {
            name: "retirement".into(),
            gate: "L6Retirement".into(),
            block_ga: true,
            cost_metered: false,
            description: "x".into(),
        }];
        let envelope = GateListingEnvelope {
            schema_version: 1,
            gates: &descriptors,
        };
        let json = serde_json::to_string(&envelope).expect("ser");
        assert!(
            json.starts_with("{\"schema_version\":1"),
            "envelope must start with schema_version field; got {json}"
        );
        assert!(json.contains("\"gates\":["));
        assert!(json.contains("\"name\":\"retirement\""));
    }

    #[test]
    fn html_escape_handles_special_chars() {
        assert_eq!(
            html_escape("<a href=\"x\">&amp;</a>"),
            "&lt;a href=&quot;x&quot;&gt;&amp;amp;&lt;/a&gt;"
        );
    }

    #[test]
    fn gate_from_name_resolves_known_gates_via_vox_audit() {
        // Smoke-check that the bridge depends on the same registry as the
        // umbrella binary — every thing_name must round-trip.
        for gate in vox_audit::CrlGate::all() {
            let name = gate.thing_name();
            assert_eq!(vox_audit::gate_from_name(name), Some(gate));
        }
        assert_eq!(vox_audit::gate_from_name("does-not-exist"), None);
    }

    fn base_snapshot() -> OpenWikiAuditSnapshot {
        OpenWikiAuditSnapshot {
            schema_version: OPENWIKI_AUDIT_SNAPSHOT_SCHEMA_VERSION,
            generated_at: "2026-12-27T00:00:00Z".to_string(),
            head_commit: Some("1111111111111111111111111111111111111111".to_string()),
            authored_reader_pages: 180,
            active_non_archive_pages: 400,
            openwiki_auto_reader_pages: 10,
            openwiki_auto_total_pages: 12,
            openwiki_auto_total_regions: 24,
            code_anchors_reader_pages: 15,
            code_anchors_total_pages: 20,
            ledger_states: BTreeMap::from([("verified".to_string(), 100)]),
            cache_verdicts: BTreeMap::from([("uncertain".to_string(), 50)]),
            cache_top_rationales: BTreeMap::from([("offline".to_string(), 50)]),
            baseline_deficits: 0,
            ratchet_deficits: 3,
            open_p0: 0,
            open_p1: 3,
            redirects_rule_count: 10,
            deficit_identities: Vec::new(),
            page_statuses: BTreeMap::new(),
            redirected_sources: BTreeSet::new(),
        }
    }

    fn deficit(fp: &str, page: &str, raw: &str) -> AuditDeficitIdentity {
        AuditDeficitIdentity {
            fingerprint: fp.to_string(),
            norm_page_path: page.to_string(),
            raw_text: raw.to_string(),
            claim_type: "normative_requirement".to_string(),
            status: "new".to_string(),
        }
    }

    #[test]
    fn compare_openwiki_audit_snapshots_rejects_incompatible_schema_version() {
        let mut before = base_snapshot();
        let after = base_snapshot();
        before.schema_version = 2;
        let err = compare_openwiki_audit_snapshots(&before, &after)
            .expect_err("must reject incompatible before schema_version");
        assert!(err.to_string().contains("schema_version"));

        let before_ok = base_snapshot();
        let mut after_bad = base_snapshot();
        after_bad.schema_version = 99;
        let err2 = compare_openwiki_audit_snapshots(&before_ok, &after_bad)
            .expect_err("must reject incompatible after schema_version");
        assert!(err2.to_string().contains("schema_version"));
    }

    #[test]
    fn compare_openwiki_audit_snapshots_strips_wall_clock_timestamps_and_head_commit() {
        let before = base_snapshot();
        let mut after = base_snapshot();
        after.generated_at = "2027-01-05T12:34:56Z".to_string();
        after.head_commit = Some("2222222222222222222222222222222222222222".to_string());

        assert!(before.same_semantic_content(&after));
        let delta1 = compare_openwiki_audit_snapshots(&before, &after).expect("delta");
        let delta2 = compare_openwiki_audit_snapshots(&before, &before).expect("self delta");
        assert!(delta1.semantic_unchanged);
        assert_eq!(delta1, delta2);
    }

    #[test]
    fn compare_openwiki_audit_snapshots_is_invariant_to_line_shifts_under_two_pass_multiset_matching()
     {
        let mut before = base_snapshot();
        before.deficit_identities = vec![
            deficit("fp-exact", "docs/src/reference/a.md", "vox-old"),
            deficit("fp-shift-1", "docs/src/reference/b.md", "vox-pm"),
            deficit("fp-shift-2", "docs/src/reference/b.md", "vox-pm"),
        ];

        // Inserting `code_anchors:` frontmatter shifts line numbers, changing fingerprints of both
        // occurrences on `b.md` without introducing or resolving any real deficits.
        let mut after = base_snapshot();
        after.deficit_identities = vec![
            deficit("fp-exact", "docs/src/reference/a.md", "vox-old"),
            deficit("fp-shift-1-new-line", "docs/src/reference/b.md", "vox-pm"),
            deficit("fp-shift-2-new-line", "docs/src/reference/b.md", "vox-pm"),
        ];

        let delta = compare_openwiki_audit_snapshots(&before, &after).expect("line-shift delta");
        assert!(delta.semantic_unchanged);
        assert_eq!(delta.matched_exact_fingerprint, 1);
        assert_eq!(delta.matched_shifted_identity, 2);
        assert!(delta.fixed_in_active_prose.is_empty());
        assert!(delta.demoted_to_research.is_empty());
        assert!(delta.consolidated_redirect.is_empty());
        assert!(delta.newly_introduced.is_empty());

        // Fixing one of two duplicate mentions on `b.md` while shifting the remaining one records
        // exactly 1 shifted match and 1 fixed_in_active_prose (multiset accounting, not set).
        after.deficit_identities.pop();
        let partial =
            compare_openwiki_audit_snapshots(&before, &after).expect("partial fix multiset delta");
        assert!(!partial.semantic_unchanged);
        assert_eq!(partial.matched_exact_fingerprint, 1);
        assert_eq!(partial.matched_shifted_identity, 1);
        assert_eq!(partial.fixed_in_active_prose.len(), 1);
        assert!(partial.newly_introduced.is_empty());
    }

    #[test]
    fn compare_openwiki_audit_snapshots_classifies_fixed_demoted_redirected_and_newly_introduced() {
        let mut before = base_snapshot();
        before.deficit_identities = vec![
            deficit("fp-fixed", "docs/src/reference/active.md", "vox-pm"),
            deficit(
                "fp-demoted",
                "docs/src/architecture/2026-05-08-old-plan.md",
                "vox-ludus",
            ),
            deficit("fp-redirected", "docs/src/ref/env-vars.md", "TURSO_URL"),
        ];
        before.page_statuses.insert(
            "docs/src/reference/active.md".to_string(),
            "current".to_string(),
        );
        before.page_statuses.insert(
            "docs/src/architecture/2026-05-08-old-plan.md".to_string(),
            "current".to_string(),
        );
        before.page_statuses.insert(
            "docs/src/ref/env-vars.md".to_string(),
            "current".to_string(),
        );

        let mut after = base_snapshot();
        after.ratchet_deficits = 1;
        after.open_p1 = 1;
        after.redirects_rule_count = 11;
        after.deficit_identities = vec![deficit(
            "fp-new",
            "docs/src/reference/new-guide.md",
            "vox-missing",
        )];
        after.page_statuses.insert(
            "docs/src/reference/active.md".to_string(),
            "current".to_string(),
        );
        after.page_statuses.insert(
            "docs/src/architecture/2026-05-08-old-plan.md".to_string(),
            "research".to_string(),
        );
        after
            .page_statuses
            .insert("docs/src/ref/env-vars.md".to_string(), "legacy".to_string());
        after.redirected_sources.insert("/ref/env-vars".to_string());

        let delta = compare_openwiki_audit_snapshots(&before, &after).expect("classified delta");
        assert!(!delta.semantic_unchanged);
        assert_eq!(delta.fixed_in_active_prose.len(), 1);
        assert_eq!(delta.fixed_in_active_prose[0].fingerprint, "fp-fixed");
        assert_eq!(delta.demoted_to_research.len(), 1);
        assert_eq!(delta.demoted_to_research[0].fingerprint, "fp-demoted");
        assert_eq!(delta.consolidated_redirect.len(), 1);
        assert_eq!(delta.consolidated_redirect[0].fingerprint, "fp-redirected");
        assert_eq!(delta.newly_introduced.len(), 1);
        assert_eq!(delta.newly_introduced[0].fingerprint, "fp-new");

        // Accounting invariant: before == matched + fixed + demoted + redirected
        assert_eq!(
            before.deficit_identities.len(),
            delta.matched_exact_fingerprint
                + delta.matched_shifted_identity
                + delta.fixed_in_active_prose.len()
                + delta.demoted_to_research.len()
                + delta.consolidated_redirect.len()
        );

        let md = render_openwiki_audit_delta_markdown(&delta);
        assert!(md.contains("# OpenWiki Audit Delta (schema v1)"));
        assert!(md.contains("| Fixed in active prose | 1 |"));
        assert!(md.contains("| Demoted to research | 1 |"));
        assert!(md.contains("| Consolidated redirect | 1 |"));
        assert!(md.contains("| Newly introduced | 1 |"));
    }

    #[test]
    fn docs_audit_cli_runs_snapshot_out_and_compare_end_to_end() {
        use super::super::docs_cli::{DocsAuditArgs, run_docs_audit_with_writer};
        use clap::Parser;

        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            docs: DocsAuditArgs,
        }

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        std::fs::create_dir_all(root.join("docs/src/reference")).unwrap();
        std::fs::write(
            root.join("docs/src/reference/guide.md"),
            "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n",
        )
        .unwrap();

        let snap1_args =
            Cli::try_parse_from(["docs", "--snapshot-out", "before.json", "--format", "json"])
                .expect("parse snapshot-out");
        let mut out1 = Vec::new();
        run_docs_audit_with_writer(root, &snap1_args.docs, &mut out1).expect("run snapshot-out");
        let snap1_json: serde_json::Value =
            serde_json::from_slice(&out1).expect("valid snapshot json");
        assert_eq!(snap1_json["schema_version"], serde_json::json!(1));
        assert_eq!(snap1_json["authored_reader_pages"], serde_json::json!(1));

        std::fs::write(
            root.join("docs/src/reference/guide.md"),
            "---\ntitle: \"Guide\"\nstatus: \"current\"\ncode_anchors:\n  - \"Cargo.toml\"\n---\n\n# Guide\n",
        )
        .unwrap();

        let snap2_args = Cli::try_parse_from([
            "docs",
            "--snapshot-out",
            "after.json",
            "--compare-before",
            "before.json",
            "--compare-after",
            "after.json",
            "--format",
            "json",
        ])
        .expect("parse snapshot-out + compare");
        let mut out2 = Vec::new();
        run_docs_audit_with_writer(root, &snap2_args.docs, &mut out2).expect("run compare");
        let delta_json: serde_json::Value =
            serde_json::from_slice(&out2).expect("valid delta json");
        assert_eq!(delta_json["schema_version"], serde_json::json!(1));
        assert_eq!(
            delta_json["code_anchors_reader_pages"]["delta"],
            serde_json::json!(1)
        );
    }
}
