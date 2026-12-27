//! Freshness ledger, baseline, corpus-ratchet, and page attestation handlers for `vox audit docs`.

use anyhow::{Context, Result, bail};
use std::path::Path;

use super::docs_cli::DocsAuditArgs;
use super::git_cmd_isolated;

pub(super) fn handle_update_ledger(root: &Path) -> Result<()> {
    let ledger_path = root.join("contracts/reports/docs-freshness/ledger.v1.json");
    let existing = vox_doc_pipeline::claims::FreshnessLedger::load_from_file(&ledger_path);
    let head_out = git_cmd_isolated(root)
        .args(["rev-parse", "--verify", "HEAD^{commit}"])
        .output()
        .context("spawn git rev-parse HEAD")?;
    if !head_out.status.success() {
        anyhow::bail!(
            "git rev-parse --verify HEAD^{{commit}} failed: {}",
            String::from_utf8_lossy(&head_out.stderr).trim()
        );
    }
    let head_commit = String::from_utf8_lossy(&head_out.stdout).trim().to_string();
    if head_commit.is_empty() {
        anyhow::bail!("git rev-parse --verify HEAD^{{commit}} returned empty output");
    }

    let ledger =
        vox_doc_pipeline::claims::generate_freshness_ledger(root, &head_commit, existing.as_ref());
    if vox_doc_pipeline::claims::write_ledger_if_changed(&ledger_path, &ledger)? {
        eprintln!(
            "Freshness ledger written to {} ({} pages, {} verified, {} drifting, {} broken, {} historical, {} unanchored)",
            ledger_path.display(),
            ledger.metrics.total_pages,
            ledger.metrics.verified_count,
            ledger.metrics.drifting_count,
            ledger.metrics.broken_count,
            ledger.metrics.historical_count,
            ledger.metrics.unanchored_count,
        );
    } else {
        eprintln!("Freshness ledger unchanged");
    }
    Ok(())
}

pub(super) fn handle_generate_baseline(
    root: &Path,
    findings: &[vox_doc_pipeline::claims::RealityAuditFinding],
) -> Result<()> {
    let baseline_path = root.join("contracts/reports/docs-freshness/baseline.v1.json");
    let mut deficits = Vec::new();
    for f in findings {
        if f.doc_paths
            .iter()
            .any(|p| vox_doc_pipeline::claims::is_reader_facing_page(p))
        {
            deficits.push(vox_doc_pipeline::claims::GrandfatheredDeficit {
                fingerprint: f.fingerprint.clone().unwrap_or_else(|| f.id.clone()),
                page_path: f.doc_paths.first().cloned().unwrap_or_default(),
                raw_text: f.claim_ids.first().cloned().unwrap_or_default(),
            });
        }
    }
    let baseline = vox_doc_pipeline::claims::BaselineFile {
        schema_version: 1,
        generated_at: chrono::Utc::now().to_rfc3339(),
        deficits,
    };
    baseline.save_to_file(&baseline_path)?;
    eprintln!(
        "Generated grandfathered baseline at {} with {} deficits",
        baseline_path.display(),
        baseline.deficits.len()
    );
    Ok(())
}

pub(super) fn handle_seed_corpus_ratchet(
    root: &Path,
    findings: &[vox_doc_pipeline::claims::RealityAuditFinding],
) -> Result<()> {
    let ratchet_path = root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json");
    let managed_froms = vox_doc_pipeline::claims::load_managed_redirect_source_routes(root);
    let mut deficits = Vec::new();
    for f in findings {
        if f.doc_paths.iter().any(|p| {
            vox_doc_pipeline::claims::is_active_corpus_page_in_repo(root, p, &managed_froms)
        }) {
            deficits.push(vox_doc_pipeline::claims::GrandfatheredDeficit {
                fingerprint: f.fingerprint.clone().unwrap_or_else(|| f.id.clone()),
                page_path: f.doc_paths.first().cloned().unwrap_or_default(),
                raw_text: f.claim_ids.first().cloned().unwrap_or_default(),
            });
        }
    }
    deficits.sort_by(|a, b| {
        (&a.page_path, &a.raw_text, &a.fingerprint).cmp(&(
            &b.page_path,
            &b.raw_text,
            &b.fingerprint,
        ))
    });
    let ratchet = vox_doc_pipeline::claims::CorpusRatchetFile {
        schema_version: 1,
        generated_at: chrono::Utc::now().to_rfc3339(),
        deficits,
    };
    ratchet.save_to_file(&ratchet_path)?;
    eprintln!(
        "Seeded corpus ratchet at {} with {} deficits (baseline.v1.json kept at 0)",
        ratchet_path.display(),
        ratchet.deficits.len()
    );
    Ok(())
}

pub(super) fn load_before_ratchet(
    root: &Path,
    args: &DocsAuditArgs,
) -> Result<Option<vox_doc_pipeline::claims::CorpusRatchetFile>> {
    if !args.ratchet_report {
        return Ok(None);
    }
    let before_path = match &args.ratchet_before {
        Some(p) if p.is_absolute() => p.clone(),
        Some(p) => root.join(p),
        None => root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json"),
    };
    if before_path.is_file() {
        Ok(Some(
            vox_doc_pipeline::claims::CorpusRatchetFile::load_from_file(&before_path)
                .map_err(|e| anyhow::anyhow!(e))?,
        ))
    } else if args.ratchet_before.is_some() {
        bail!(
            "ratchet-before snapshot not found at {}",
            before_path.display()
        );
    } else {
        Ok(None)
    }
}

pub(super) fn handle_tighten_baseline(
    root: &Path,
    findings: &[vox_doc_pipeline::claims::RealityAuditFinding],
) -> Result<()> {
    let baseline_path = root.join("contracts/reports/docs-freshness/baseline.v1.json");
    let mut baseline = vox_doc_pipeline::claims::BaselineFile::load_from_file(&baseline_path)
        .map_err(|e| anyhow::anyhow!(e))?;
    let tightened = baseline.tighten_with_findings(findings);
    baseline.save_to_file(&baseline_path)?;
    eprintln!(
        "Tightened baseline at {}: removed {} resolved deficits (remaining: {})",
        baseline_path.display(),
        tightened,
        baseline.deficits.len()
    );

    let ratchet_path = root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json");
    if ratchet_path.is_file() {
        let managed_froms = vox_doc_pipeline::claims::load_managed_redirect_source_routes(root);
        let active_findings: Vec<vox_doc_pipeline::claims::RealityAuditFinding> = findings
            .iter()
            .filter(|f| {
                f.doc_paths.iter().any(|p| {
                    vox_doc_pipeline::claims::is_active_corpus_page_in_repo(root, p, &managed_froms)
                })
            })
            .cloned()
            .collect();
        let mut ratchet =
            vox_doc_pipeline::claims::CorpusRatchetFile::load_from_file(&ratchet_path)
                .map_err(|e| anyhow::anyhow!(e))?;
        let ratchet_tightened = ratchet.tighten_with_findings(&active_findings);
        ratchet.save_to_file(&ratchet_path)?;
        eprintln!(
            "Tightened corpus ratchet at {}: removed {} resolved deficits (remaining: {})",
            ratchet_path.display(),
            ratchet_tightened,
            ratchet.deficits.len()
        );
    }
    Ok(())
}

pub(super) fn handle_attest_page(root: &Path, attest_path: &Path) -> Result<()> {
    let ledger_path = root.join("contracts/reports/docs-freshness/ledger.v1.json");
    let mut ledger = vox_doc_pipeline::claims::FreshnessLedger::load_from_file(&ledger_path)
        .ok_or_else(|| {
            anyhow::anyhow!("Freshness ledger not found at {}", ledger_path.display())
        })?;

    let head_out = git_cmd_isolated(root)
        .args(["rev-parse", "--verify", "HEAD^{commit}"])
        .output()
        .context("spawn git rev-parse HEAD")?;
    if !head_out.status.success() {
        anyhow::bail!(
            "git rev-parse --verify HEAD^{{commit}} failed: {}",
            String::from_utf8_lossy(&head_out.stderr).trim()
        );
    }
    let head_commit = String::from_utf8_lossy(&head_out.stdout).trim().to_string();
    if head_commit.is_empty() {
        anyhow::bail!("git rev-parse --verify HEAD^{{commit}} returned empty output");
    }

    let norm_path = attest_path
        .strip_prefix(root)
        .unwrap_or(attest_path)
        .to_string_lossy()
        .replace('\\', "/");

    let page_rec = ledger
        .pages
        .get_mut(&norm_path)
        .ok_or_else(|| anyhow::anyhow!("Page '{}' not found in freshness ledger", norm_path))?;

    for anchor in &mut page_rec.anchors {
        anchor.verified_hash = anchor.content_hash.clone();
    }
    page_rec.last_verified_commit = Some(head_commit);
    if page_rec.broken_mentions.is_empty() {
        page_rec.state = vox_doc_pipeline::claims::DocState::Verified;
    }
    let new_state = page_rec.state.clone();
    ledger.recompute_metrics();
    ledger.save_to_file(&ledger_path)?;
    eprintln!(
        "Attested '{}': state set to {:?}, updated anchors to match disk hashes",
        norm_path, new_state
    );
    Ok(())
}
