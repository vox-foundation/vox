//! CR-L gate dispatch and GA snapshot baseline ratchet comparison (B1, CR-F0).

use anyhow::{Result, bail};

use super::AuditArgs;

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
}
