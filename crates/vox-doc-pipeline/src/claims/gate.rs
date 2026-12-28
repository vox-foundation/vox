use super::findings::RealityAuditFinding;
use super::suppressions::SuppressionsFile;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::Path;

pub use super::consolidation::{
    is_managed_redirect_source_doc, load_managed_redirect_source_routes,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GrandfatheredDeficit {
    pub fingerprint: String,
    pub page_path: String,
    pub raw_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineFile {
    pub schema_version: u32,
    pub generated_at: String,
    pub deficits: Vec<GrandfatheredDeficit>,
}

impl BaselineFile {
    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self {
                schema_version: 1,
                generated_at: chrono::Utc::now().to_rfc3339(),
                deficits: Vec::new(),
            });
        }
        let content =
            fs::read_to_string(path).map_err(|e| format!("Failed to read baseline file: {}", e))?;
        serde_json::from_str(&content).map_err(|e| format!("Failed to parse baseline JSON: {}", e))
    }

    pub fn save_to_file(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        fs::write(path, json)
    }

    pub fn contains_fingerprint(&self, fp: &str) -> bool {
        self.deficits.iter().any(|d| d.fingerprint == fp)
    }

    /// Match either exact fingerprint or `(page_path, raw_text)` so line-number shifts
    /// caused by frontmatter or header edits do not invalidate grandfathered entries.
    pub fn contains_deficit(&self, fp: &str, doc_paths: &[String], claim_ids: &[String]) -> bool {
        if self.contains_fingerprint(fp) {
            return true;
        }
        let Some(raw) = claim_ids.first() else {
            return false;
        };
        doc_paths.iter().any(|p| {
            self.deficits
                .iter()
                .any(|d| d.page_path == *p && d.raw_text == *raw)
        })
    }

    /// Tighten baseline by removing deficits that have been resolved.
    /// Baseline can ONLY shrink, never grow.
    pub fn tighten(&mut self, active_fingerprints: &HashSet<String>) -> usize {
        let before = self.deficits.len();
        self.deficits
            .retain(|d| active_fingerprints.contains(&d.fingerprint));
        before - self.deficits.len()
    }

    /// Tighten baseline against live findings using one-for-one fingerprint-or-`(page_path, raw_text)`
    /// matching. Exact fingerprint matches consume their finding first; remaining unmatched active
    /// findings are consumed one-for-one per `(page_path, raw_text)` so shifted fingerprints refresh
    /// in place while resolved duplicates are dropped. Deduplicates `self.deficits` by `fingerprint`.
    pub fn tighten_with_findings(&mut self, findings: &[RealityAuditFinding]) -> usize {
        let before = self.deficits.len();
        let active_fps: HashSet<&str> = findings
            .iter()
            .map(|f| f.fingerprint.as_deref().unwrap_or(&f.id))
            .collect();

        let mut matched_exact = vec![false; self.deficits.len()];
        let mut consumed_fps: HashSet<String> = HashSet::new();
        for (idx, d) in self.deficits.iter().enumerate() {
            if active_fps.contains(d.fingerprint.as_str())
                && consumed_fps.insert(d.fingerprint.clone())
            {
                matched_exact[idx] = true;
            }
        }

        let mut unmatched_by_page_raw: HashMap<(String, String), VecDeque<String>> = HashMap::new();
        let mut queued_fps: HashSet<&str> = HashSet::new();
        for f in findings {
            let fp = f.fingerprint.as_deref().unwrap_or(&f.id);
            if consumed_fps.contains(fp) || !queued_fps.insert(fp) {
                continue;
            }
            if let Some(raw) = f.claim_ids.first() {
                for p in &f.doc_paths {
                    unmatched_by_page_raw
                        .entry((p.replace('\\', "/"), raw.clone()))
                        .or_default()
                        .push_back(fp.to_string());
                }
            }
        }

        let mut kept = Vec::with_capacity(self.deficits.len());
        let mut seen_out_fps: HashSet<String> = HashSet::new();
        for (idx, mut d) in self.deficits.drain(..).enumerate() {
            if matched_exact[idx] {
                if seen_out_fps.insert(d.fingerprint.clone()) {
                    kept.push(d);
                }
                continue;
            }
            let norm_page = d.page_path.replace('\\', "/");
            if let Some(queue) = unmatched_by_page_raw.get_mut(&(norm_page, d.raw_text.clone())) {
                while let Some(new_fp) = queue.pop_front() {
                    if consumed_fps.insert(new_fp.clone()) && seen_out_fps.insert(new_fp.clone()) {
                        d.fingerprint = new_fp;
                        kept.push(d);
                        break;
                    }
                }
            }
        }
        self.deficits = kept;
        before - self.deficits.len()
    }
}

/// Shrink-only deficit ratchet covering active non-reader-facing docs and root guides.
pub type CorpusRatchetFile = BaselineFile;

/// Check if a page path is reader-facing (tutorials, reference, how-to, explanation, concepts).
/// Excludes machine-generated reference pages (`*.generated.md`) and historical changelogs (`/changelog.md`).
pub fn is_reader_facing_page(page_path: &str) -> bool {
    let norm = page_path.replace('\\', "/");
    if norm.ends_with(".generated.md") || norm.ends_with("/changelog.md") {
        return false;
    }
    norm.contains("/tutorials/")
        || norm.contains("/reference/")
        || norm.contains("/how-to/")
        || norm.contains("/explanation/")
        || norm.contains("/concepts/")
}

/// Check if a page path belongs to the active maintained documentation corpus
/// (`docs/src/` non-archive/non-generated Markdown plus root `README.md` and `AGENTS.md`).
pub fn is_active_corpus_page(page_path: &str) -> bool {
    let norm = page_path.replace('\\', "/");
    if norm == "README.md" || norm == "AGENTS.md" {
        return true;
    }
    if !norm.starts_with("docs/src/") && !norm.contains("/docs/src/") {
        return false;
    }
    if !(norm.ends_with(".md") || norm.ends_with(".mdx")) {
        return false;
    }
    if norm.ends_with(".generated.md")
        || norm.ends_with("/changelog.md")
        || norm.contains("/archive/")
        || norm.contains(".planning/")
        || norm.contains("docs/superpowers/")
    {
        return false;
    }
    true
}

/// Repo-aware variant of [`is_active_corpus_page`] that also excludes duplicate source pages
/// whose Starlight route is listed in `managed_froms` (loaded via [`load_managed_redirect_source_routes`]).
pub fn is_active_corpus_page_in_repo(
    repo_root: &Path,
    page_path: &str,
    managed_froms: &HashSet<String>,
) -> bool {
    is_active_corpus_page(page_path)
        && !is_managed_redirect_source_doc(repo_root, page_path, managed_froms)
}

#[derive(Debug, Clone)]
pub struct DriftGateResult {
    pub passed: bool,
    pub new_deficits: Vec<RealityAuditFinding>,
    pub expired_suppression_errors: Vec<String>,
    pub active_baselined_count: usize,
    pub resolved_baselined_count: usize,
}

fn evaluate_scoped_gate<F>(
    findings: &[RealityAuditFinding],
    page_in_scope: F,
    baseline: &BaselineFile,
    ratchet: Option<&CorpusRatchetFile>,
    suppressions: &SuppressionsFile,
    today: NaiveDate,
) -> DriftGateResult
where
    F: Fn(&str) -> bool,
{
    let mut new_deficits = Vec::new();
    let mut active_baselined_count = 0;

    let suppression_errors = suppressions.validate(today).err().unwrap_or_default();

    for f in findings {
        if !f.doc_paths.iter().any(|p| page_in_scope(p)) {
            continue;
        }

        let fp = f.fingerprint.as_deref().unwrap_or(&f.id);
        let is_baselined = baseline.contains_deficit(fp, &f.doc_paths, &f.claim_ids)
            || ratchet.is_some_and(|r| r.contains_deficit(fp, &f.doc_paths, &f.claim_ids));
        if is_baselined {
            active_baselined_count += 1;
            continue;
        }

        // Check if covered by active suppression
        let is_suppressed = f.doc_paths.iter().any(|doc_path| {
            suppressions.is_suppressed(doc_path, &f.claim_type, today)
                || f.code_paths
                    .iter()
                    .any(|cp| suppressions.is_suppressed(doc_path, cp, today))
                || f.contract_paths
                    .iter()
                    .any(|cp| suppressions.is_suppressed(doc_path, cp, today))
                || f.claim_ids
                    .iter()
                    .any(|cid| suppressions.is_suppressed(doc_path, cid, today))
        });

        if is_suppressed {
            continue;
        }

        new_deficits.push(f.clone());
    }

    let active_fps: HashSet<&str> = findings
        .iter()
        .map(|f| f.fingerprint.as_deref().unwrap_or(&f.id))
        .collect();
    let mut active_by_page_raw: HashMap<(&str, &str), &str> = HashMap::new();
    for f in findings {
        let fp = f.fingerprint.as_deref().unwrap_or(&f.id);
        if let Some(raw) = f.claim_ids.first() {
            for p in &f.doc_paths {
                active_by_page_raw
                    .entry((p.as_str(), raw.as_str()))
                    .or_insert(fp);
            }
        }
    }
    let mut tracked_deficits: Vec<&GrandfatheredDeficit> = baseline.deficits.iter().collect();
    if let Some(r) = ratchet {
        tracked_deficits.extend(r.deficits.iter());
    }
    let resolved_baselined_count = tracked_deficits
        .into_iter()
        .filter(|d| {
            !active_fps.contains(d.fingerprint.as_str())
                && !active_by_page_raw.contains_key(&(d.page_path.as_str(), d.raw_text.as_str()))
        })
        .count();

    let passed = new_deficits.is_empty() && suppression_errors.is_empty();

    DriftGateResult {
        passed,
        new_deficits,
        expired_suppression_errors: suppression_errors,
        active_baselined_count,
        resolved_baselined_count,
    }
}

/// Evaluate the tighten-only drift gate for reader-facing pages.
/// Rules:
/// 1. Only blocks merges for defects on reader-facing `status: current` documents.
/// 2. Deficits already present in `baseline.v1.json` are permitted (grandfathered).
/// 3. Deficits covered by active unexpired suppressions are permitted.
/// 4. Any NEW unsuppressed deficit fails the gate.
/// 5. Any expired suppression fails the gate.
pub fn evaluate_drift_gate(
    findings: &[RealityAuditFinding],
    baseline: &BaselineFile,
    suppressions: &SuppressionsFile,
    today: NaiveDate,
) -> DriftGateResult {
    evaluate_scoped_gate(
        findings,
        is_reader_facing_page,
        baseline,
        None,
        suppressions,
        today,
    )
}

/// Evaluate the expanded tighten-only ratchet gate across all active documentation pages
/// (`docs/src/` non-archive/non-generated Markdown plus `README.md` and `AGENTS.md`).
pub fn evaluate_corpus_ratchet(
    findings: &[RealityAuditFinding],
    baseline: &BaselineFile,
    ratchet: &CorpusRatchetFile,
    suppressions: &SuppressionsFile,
    today: NaiveDate,
) -> DriftGateResult {
    evaluate_scoped_gate(
        findings,
        is_active_corpus_page,
        baseline,
        Some(ratchet),
        suppressions,
        today,
    )
}

/// Repo-aware variant of [`evaluate_corpus_ratchet`] that excludes consolidated duplicate source
/// pages present in `docs-astro/public/_redirects`'s managed redirect block.
pub fn evaluate_corpus_ratchet_in_repo(
    repo_root: &Path,
    findings: &[RealityAuditFinding],
    baseline: &BaselineFile,
    ratchet: &CorpusRatchetFile,
    suppressions: &SuppressionsFile,
    today: NaiveDate,
) -> DriftGateResult {
    let managed_froms = load_managed_redirect_source_routes(repo_root);
    evaluate_scoped_gate(
        findings,
        |p| is_active_corpus_page_in_repo(repo_root, p, &managed_froms),
        baseline,
        Some(ratchet),
        suppressions,
        today,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claims::findings::{FindingScores, RealityAuditFinding};
    use crate::claims::suppressions::DocSuppression;

    fn sample_finding(id: &str, fp: &str, doc_path: &str, target: &str) -> RealityAuditFinding {
        RealityAuditFinding {
            id: id.to_string(),
            claim_ids: vec![target.to_string()],
            doc_paths: vec![doc_path.to_string()],
            code_paths: vec![target.to_string()],
            contract_paths: Vec::new(),
            claim_type: "cli_command".to_string(),
            classification: "missing".to_string(),
            secondary_tags: Vec::new(),
            scores: FindingScores {
                impact: 3,
                blast_radius: 2,
                staleness: 1,
                enforcement_gap: 3,
                tractability: 3,
            },
            priority_score: 54,
            priority_band: "P1".to_string(),
            recommended_action: format!("Update mention {}", target),
            owner_candidate: None,
            status: "missing".to_string(),
            notes: None,
            source: Some("machine_audit".to_string()),
            fingerprint: Some(fp.to_string()),
            detector: Some("claims-extractor".to_string()),
        }
    }

    #[test]
    fn test_drift_gate_ratchet() {
        let today = NaiveDate::from_ymd_opt(2026, 10, 13).unwrap();

        let baselined_finding = sample_finding(
            "doc-deficit-0001",
            "fp-old",
            "docs/src/reference/cli.md",
            "vox old-cmd",
        );

        let new_finding = sample_finding(
            "doc-deficit-0002",
            "fp-new",
            "docs/src/tutorials/first-app.md",
            "vox broken-cmd",
        );

        let mut baseline = BaselineFile {
            schema_version: 1,
            generated_at: "2026-10-13T00:00:00Z".to_string(),
            deficits: vec![GrandfatheredDeficit {
                fingerprint: "fp-old".to_string(),
                page_path: "docs/src/reference/cli.md".to_string(),
                raw_text: "vox old-cmd".to_string(),
            }],
        };

        let suppressions = SuppressionsFile {
            schema_version: 1,
            suppressions: Vec::new(),
        };

        // 1. With only baselined finding -> pass
        let res1 = evaluate_drift_gate(
            std::slice::from_ref(&baselined_finding),
            &baseline,
            &suppressions,
            today,
        );
        assert!(res1.passed);
        assert_eq!(res1.new_deficits.len(), 0);
        assert_eq!(res1.active_baselined_count, 1);

        // 2. With new unsuppressed finding -> fail
        let res2 = evaluate_drift_gate(
            &[baselined_finding.clone(), new_finding.clone()],
            &baseline,
            &suppressions,
            today,
        );
        assert!(!res2.passed);
        assert_eq!(res2.new_deficits.len(), 1);
        assert_eq!(res2.new_deficits[0].fingerprint.as_deref(), Some("fp-new"));

        // 3. With suppression for new finding -> pass
        let mut suppressions_with_new = suppressions.clone();
        suppressions_with_new.suppressions.push(DocSuppression {
            id: "sup-01".to_string(),
            page_path: "docs/src/tutorials/first-app.md".to_string(),
            target: "vox broken-cmd".to_string(),
            owner: "team-docs".to_string(),
            reason: "Temporarily suppressing".to_string(),
            expires_after: "2026-11-01".to_string(),
        });
        let res3 = evaluate_drift_gate(
            &[baselined_finding.clone(), new_finding.clone()],
            &baseline,
            &suppressions_with_new,
            today,
        );
        assert!(res3.passed);

        // 4. Tighten removes resolved deficits from baseline
        let mut active_fps = HashSet::new();
        active_fps.insert("fp-new".to_string());
        let tightened_count = baseline.tighten(&active_fps);
        assert_eq!(tightened_count, 1);
        assert_eq!(baseline.deficits.len(), 0);
    }

    #[test]
    fn test_drift_gate_tolerates_line_number_shift() {
        let today = NaiveDate::from_ymd_opt(2026, 10, 14).unwrap();
        let shifted_finding = sample_finding(
            "doc-deficit-0001",
            "fp-shifted-line",
            "docs/src/reference/cli.md",
            "vox old-cmd",
        );
        let baseline = BaselineFile {
            schema_version: 1,
            generated_at: "2026-10-13T00:00:00Z".to_string(),
            deficits: vec![GrandfatheredDeficit {
                fingerprint: "fp-original-line".to_string(),
                page_path: "docs/src/reference/cli.md".to_string(),
                raw_text: "vox old-cmd".to_string(),
            }],
        };
        let suppressions = SuppressionsFile {
            schema_version: 1,
            suppressions: Vec::new(),
        };
        let res = evaluate_drift_gate(&[shifted_finding], &baseline, &suppressions, today);
        assert!(res.passed);
        assert_eq!(res.new_deficits.len(), 0);
        assert_eq!(res.active_baselined_count, 1);
    }

    #[test]
    fn corpus_ratchet_gates_active_non_reader_pages() {
        assert!(is_active_corpus_page("docs/src/architecture/foo.md"));
        assert!(is_active_corpus_page("docs/src/adr/001.md"));
        assert!(is_active_corpus_page("README.md"));
        assert!(is_active_corpus_page("AGENTS.md"));
        assert!(!is_active_corpus_page("docs/src/archive/old.md"));
        assert!(!is_active_corpus_page(
            "docs/src/reference/env-vars.generated.md"
        ));
        assert!(!is_active_corpus_page("docs/src/reference/changelog.md"));

        let today = NaiveDate::from_ymd_opt(2026, 11, 19).unwrap();
        let baseline = BaselineFile {
            schema_version: 1,
            generated_at: "2026-11-19T00:00:00Z".to_string(),
            deficits: Vec::new(),
        };
        let ratcheted_finding = sample_finding(
            "doc-deficit-1001",
            "fp-arch-old",
            "docs/src/architecture/legacy-map.md",
            "vox-arca",
        );
        let new_arch_finding = sample_finding(
            "doc-deficit-1002",
            "fp-arch-new",
            "docs/src/architecture/foo.md",
            "vox audit docs-reality",
        );
        let mut ratchet = CorpusRatchetFile {
            schema_version: 1,
            generated_at: "2026-11-19T00:00:00Z".to_string(),
            deficits: vec![GrandfatheredDeficit {
                fingerprint: "fp-arch-old".to_string(),
                page_path: "docs/src/architecture/legacy-map.md".to_string(),
                raw_text: "vox-arca".to_string(),
            }],
        };
        let suppressions = SuppressionsFile {
            schema_version: 1,
            suppressions: Vec::new(),
        };

        let res_ok = evaluate_corpus_ratchet(
            std::slice::from_ref(&ratcheted_finding),
            &baseline,
            &ratchet,
            &suppressions,
            today,
        );
        assert!(res_ok.passed);
        assert!(res_ok.new_deficits.is_empty());

        let res_fail = evaluate_corpus_ratchet(
            &[ratcheted_finding, new_arch_finding],
            &baseline,
            &ratchet,
            &suppressions,
            today,
        );
        assert!(!res_fail.passed);
        assert_eq!(res_fail.new_deficits.len(), 1);

        let mut active_fps = HashSet::new();
        active_fps.insert("fp-arch-new".to_string());
        assert_eq!(ratchet.tighten(&active_fps), 1);
        assert!(ratchet.deficits.is_empty());
    }

    #[test]
    fn tighten_with_findings_refreshes_shifted_fp_and_drops_resolved() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let baseline = BaselineFile {
            schema_version: 1,
            generated_at: "2026-12-24T00:00:00Z".to_string(),
            deficits: Vec::new(),
        };
        let mut ratchet = CorpusRatchetFile {
            schema_version: 1,
            generated_at: "2026-12-24T00:00:00Z".to_string(),
            deficits: vec![
                GrandfatheredDeficit {
                    fingerprint: "fp-old-shifted".to_string(),
                    page_path: "docs/src/architecture/where-things-live.md".to_string(),
                    raw_text: "vox-primitives".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-truly-resolved".to_string(),
                    page_path: "docs/src/architecture/old-audit.md".to_string(),
                    raw_text: "crates/_frozen.md".to_string(),
                },
            ],
        };
        let suppressions = SuppressionsFile {
            schema_version: 1,
            suppressions: Vec::new(),
        };

        let shifted_finding = sample_finding(
            "doc-deficit-0001",
            "fp-new-shifted",
            "docs/src/architecture/where-things-live.md",
            "vox-primitives",
        );

        let before = evaluate_corpus_ratchet(
            std::slice::from_ref(&shifted_finding),
            &baseline,
            &ratchet,
            &suppressions,
            today,
        );
        assert!(before.passed);
        assert_eq!(before.resolved_baselined_count, 1);

        let removed = ratchet.tighten_with_findings(std::slice::from_ref(&shifted_finding));
        assert_eq!(removed, 1);
        assert_eq!(ratchet.deficits.len(), 1);
        assert_eq!(ratchet.deficits[0].fingerprint, "fp-new-shifted");

        let after = evaluate_corpus_ratchet(
            &[shifted_finding],
            &baseline,
            &ratchet,
            &suppressions,
            today,
        );
        assert!(after.passed);
        assert_eq!(after.active_baselined_count, 1);
        assert_eq!(after.resolved_baselined_count, 0);
    }

    #[test]
    fn tighten_with_findings_consumes_duplicates_one_for_one_and_deduplicates_fingerprints() {
        let mut ratchet = CorpusRatchetFile {
            schema_version: 1,
            generated_at: "2026-12-26T00:00:00Z".to_string(),
            deficits: vec![
                GrandfatheredDeficit {
                    fingerprint: "fp-dup-a".to_string(),
                    page_path: "docs/src/architecture/dup.md".to_string(),
                    raw_text: "vox-pm".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-dup-b".to_string(),
                    page_path: "docs/src/architecture/dup.md".to_string(),
                    raw_text: "vox-pm".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-exact".to_string(),
                    page_path: "docs/src/architecture/other.md".to_string(),
                    raw_text: "vox-old".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-exact".to_string(),
                    page_path: "docs/src/architecture/other.md".to_string(),
                    raw_text: "vox-old".to_string(),
                },
            ],
        };

        let live = vec![
            sample_finding(
                "doc-deficit-0001",
                "fp-dup-shifted",
                "docs/src/architecture/dup.md",
                "vox-pm",
            ),
            sample_finding(
                "doc-deficit-0002",
                "fp-exact",
                "docs/src/architecture/other.md",
                "vox-old",
            ),
        ];

        let removed = ratchet.tighten_with_findings(&live);
        assert_eq!(removed, 2);
        assert_eq!(ratchet.deficits.len(), 2);
        let fps: Vec<&str> = ratchet
            .deficits
            .iter()
            .map(|d| d.fingerprint.as_str())
            .collect();
        assert_eq!(fps, vec!["fp-dup-shifted", "fp-exact"]);
    }

    #[test]
    fn corpus_ratchet_in_repo_excludes_managed_redirect_duplicate_sources() {
        let dir = std::env::temp_dir().join(format!(
            "vox-gate-managed-redirects-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("docs-astro/public")).expect("create public dir");
        fs::write(
            dir.join("docs-astro/public/_redirects"),
            concat!(
                "/legacy-unmanaged/ /target/ 301\n",
                "# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS\n",
                "/ref/env-vars/ /reference/env-vars/ 301\n",
                "# END OPENWIKI-CONSOLIDATED-REDIRECTS\n",
            ),
        )
        .expect("write _redirects");

        let managed_froms = load_managed_redirect_source_routes(&dir);
        assert!(!is_active_corpus_page_in_repo(
            &dir,
            "docs/src/ref/env-vars.md",
            &managed_froms
        ));
        assert!(is_active_corpus_page_in_repo(
            &dir,
            "docs/src/reference/env-vars.md",
            &managed_froms
        ));

        let today = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        let baseline = BaselineFile {
            schema_version: 1,
            generated_at: "2026-12-27T00:00:00Z".to_string(),
            deficits: Vec::new(),
        };
        let ratchet = CorpusRatchetFile {
            schema_version: 1,
            generated_at: "2026-12-27T00:00:00Z".to_string(),
            deficits: Vec::new(),
        };
        let suppressions = SuppressionsFile {
            schema_version: 1,
            suppressions: Vec::new(),
        };

        let redirected_finding = sample_finding(
            "doc-deficit-dup",
            "fp-dup",
            "docs/src/ref/env-vars.md",
            "vox-pm",
        );
        let active_finding = sample_finding(
            "doc-deficit-active",
            "fp-active",
            "docs/src/reference/env-vars.md",
            "vox-pm",
        );

        let res_redirected_only = evaluate_corpus_ratchet_in_repo(
            &dir,
            std::slice::from_ref(&redirected_finding),
            &baseline,
            &ratchet,
            &suppressions,
            today,
        );
        assert!(
            res_redirected_only.passed,
            "managed redirect duplicate source must be excluded from corpus ratchet"
        );
        assert!(res_redirected_only.new_deficits.is_empty());

        let res_with_active = evaluate_corpus_ratchet_in_repo(
            &dir,
            &[redirected_finding, active_finding],
            &baseline,
            &ratchet,
            &suppressions,
            today,
        );
        assert!(!res_with_active.passed);
        assert_eq!(res_with_active.new_deficits.len(), 1);
        assert_eq!(
            res_with_active.new_deficits[0].fingerprint.as_deref(),
            Some("fp-active")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
