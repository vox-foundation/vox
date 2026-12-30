//! `workflow_policy_guard` — the hosted-CI contract for workflow YAML
//! (docs/superpowers/specs/2026-09-21-hosted-primary-ci-design.md):
//!
//! 1. Every job declares a literal integer `timeout-minutes`.
//! 2. Jobs in a *fast* workflow — triggered by `pull_request`,
//!    `pull_request_target`, `merge_group`, or a branch `push` — cap at
//!    [`FAST_CAP_MINS`]; everything else (schedule, dispatch, tag-only push,
//!    workflow_run) caps at [`SLOW_CAP_MINS`]. A job that needs more belongs in
//!    nightly, or needs caching/sharding — not a higher cap.
//! 3. Every `schedule`-triggered workflow's `name:` is listed in
//!    [`REPORT_WORKFLOW`]'s `on.workflow_run.workflows`, so a failing nightly
//!    becomes an open `nightly-failure` issue agents are shown.
//! 4. No job declares a literal `runs-on: self-hosted...` outside
//!    [`SELF_HOSTED_ALLOWLIST`] — the hosted-primary-CI migration's whole
//!    point is zero self-hosted runners with runners actually registered;
//!    the one allowlisted workflow is disabled at the repo level and stays
//!    that way until a GPU runner exists.
//! 5. No bash step reads `$?` into a variable or output while `-e` is on: the step ends at
//!    the failing command, so the code is only ever recorded as 0 (see [`unreachable_captures`]).
//!
//! 6. [`WORKFLOW_TABLE`] has one row for each workflow file, with its triggers in alphabetical
//!    order, and no row for a file that is gone.
//!
//! Always fails on a violation. Runs inside `ssot-drift` (pre-push fast tier + ci.yml gate).

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use serde_yaml::Value;

pub const FAST_CAP_MINS: u64 = 30;
pub const SLOW_CAP_MINS: u64 = 180;
/// Owner-authorised (2026-12-12) cap for the tag-triggered release build only, set to
/// the hosted-runner maximum (360) so no vox release build is ever cut off by it:
/// hosted-Mac links ran 2h19m to 3h+ and rc.4's Apple Silicon build was cancelled at
/// 180. Any other slow workflow stays at [`SLOW_CAP_MINS`]; adding to this list needs
/// the owner's say-so. A fast (PR/branch-push) workflow can never use it.
pub const RELEASE_CAP_MINS: u64 = 360;
pub const RELEASE_CAP_WORKFLOWS: &[&str] = &["release-binaries.yml"];
pub const REPORT_WORKFLOW: &str = "nightly-report.yml";
pub const WORKFLOW_TABLE: &str = "docs/src/ci/workflow-enumeration.md";
/// Disabled at the repo level (`gh workflow disable`) — need a GPU runner
/// that doesn't exist yet. `runs-on` here is dead until one is registered.
pub const SELF_HOSTED_ALLOWLIST: &[&str] = &["ml_data_extraction.yml"];

/// `serde_yaml_ng` parses `on:` as a string key; the `Bool(true)` fallback
/// covers YAML-1.1 parsers (mirrors workflow_concurrency_guard).
fn triggers(doc: &Value) -> Option<&Value> {
    let m = doc.as_mapping()?;
    m.get(Value::String("on".into()))
        .or_else(|| m.get(Value::Bool(true)))
}

pub(crate) fn trigger_keys(doc: &Value) -> Vec<(&str, Option<&Value>)> {
    match triggers(doc) {
        Some(Value::String(s)) => vec![(s.as_str(), None)],
        Some(Value::Sequence(seq)) => seq
            .iter()
            .filter_map(Value::as_str)
            .map(|s| (s, None))
            .collect(),
        Some(Value::Mapping(m)) => m
            .iter()
            .filter_map(|(k, v)| k.as_str().map(|k| (k, Some(v))))
            .collect(),
        _ => Vec::new(),
    }
}

/// A push filtered to tags only is a release, not the dev loop.
fn is_tag_only_push(filters: Option<&Value>) -> bool {
    let Some(m) = filters.and_then(Value::as_mapping) else {
        return false;
    };
    let has = |k: &str| m.contains_key(Value::String(k.into()));
    (has("tags") || has("tags-ignore")) && !has("branches") && !has("branches-ignore")
}

fn is_fast(doc: &Value) -> bool {
    trigger_keys(doc).into_iter().any(|(k, v)| match k {
        "pull_request" | "pull_request_target" | "merge_group" => true,
        "push" => !is_tag_only_push(v),
        _ => false,
    })
}

fn has_schedule(doc: &Value) -> bool {
    trigger_keys(doc).iter().any(|(k, _)| *k == "schedule")
}

fn workflow_name(file: &str, doc: &Value) -> String {
    doc.get("name")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| file.to_string())
}

fn report_listed(report: &Value) -> Vec<String> {
    trigger_keys(report)
        .into_iter()
        .find(|(k, _)| *k == "workflow_run")
        .and_then(|(_, v)| v?.get("workflows")?.as_sequence())
        .map(|s| {
            s.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// `runs-on` as a literal string or sequence naming `self-hosted` — an
/// expression (`${{ fromJson(matrix.runs_on) }}`) isn't statically knowable
/// here and is intentionally out of scope: the one existing case is already
/// gated by a job-level `if:` (nightly-artifacts.yml's GPU matrix leg).
fn is_self_hosted(job: &Value) -> bool {
    match job.get("runs-on") {
        Some(Value::String(s)) => s.contains("self-hosted"),
        Some(Value::Sequence(seq)) => seq
            .iter()
            .filter_map(Value::as_str)
            .any(|s| s == "self-hosted"),
        _ => false,
    }
}

/// Whether GitHub starts this step's shell with `-e`; `None` when it is not bash or sh.
fn starts_with_errexit(doc: &Value, job: &Value, step: &Value) -> Option<bool> {
    let default = |v: &Value| v.get("defaults")?.get("run")?.get("shell").cloned();
    let shell = step
        .get("shell")
        .cloned()
        .or_else(|| default(job))
        .or_else(|| default(doc));
    let Some(shell) = shell else {
        let windows = match job.get("runs-on") {
            Some(Value::String(s)) => s.contains("windows"),
            Some(Value::Sequence(seq)) => seq
                .iter()
                .filter_map(Value::as_str)
                .any(|s| s.contains("windows")),
            _ => false,
        };
        return (!windows).then_some(true);
    };
    let words: Vec<&str> = shell.as_str()?.split_whitespace().collect();
    // GitHub adds `-e` to plain `bash` and `sh`. A custom command line gets only what it says.
    matches!(words.first(), Some(&"bash" | &"sh")).then(|| {
        words.len() == 1
            || words
                .iter()
                .any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('e'))
    })
}

/// Lines that assign `$?` while errexit is on. With `-e` a failing command ends the script
/// before that line, so it can only ever record 0. `|| rc=$?` on the command itself works.
// ponytail: line-based, not a shell parser. A capture in an `else` branch or in a multi-line
// `|| {` block is flagged too; write it as `|| rc=$?`.
fn unreachable_captures(script: &str, mut errexit: bool) -> Vec<String> {
    let script = script.replace("\\\n", " ");
    let mut out = Vec::new();
    for line in script.lines().map(str::trim) {
        if line.starts_with('#') || line.starts_with("trap ") {
            continue;
        }
        for part in line.split(';').map(str::trim) {
            let mut words = part.split_whitespace();
            if words.next() == Some("set") {
                for word in words {
                    if word.contains('e') && word.starts_with(['+', '-']) || word == "errexit" {
                        errexit = !part.contains('+');
                    }
                }
            } else if errexit
                && ["=$?", "=\"$?"]
                    .iter()
                    .filter_map(|capture| part.find(capture))
                    .any(|at| !part[..at].contains("||"))
            {
                out.push(part.to_string());
            }
        }
    }
    out
}

/// Timeout, runner-policy and exit-code violations for one parsed workflow, each
/// prefixed with `file`.
pub fn check_doc(file: &str, doc: &Value) -> Vec<String> {
    let cap = if is_fast(doc) {
        FAST_CAP_MINS
    } else if RELEASE_CAP_WORKFLOWS.contains(&file) {
        RELEASE_CAP_MINS
    } else {
        SLOW_CAP_MINS
    };
    let jobs = doc.get("jobs").and_then(Value::as_mapping);
    let mut out = Vec::new();
    for (name, job) in jobs.into_iter().flatten() {
        let name = name.as_str().unwrap_or("?");
        // Reusable-workflow calls inherit the callee's job timeouts.
        if job.get("uses").is_some() {
            continue;
        }
        match job.get("timeout-minutes") {
            None => out.push(format!(
                "{file}: job `{name}` has no timeout-minutes (cap {cap})"
            )),
            Some(t) => match t.as_u64() {
                Some(m) if m <= cap => {}
                Some(m) => out.push(format!(
                    "{file}: job `{name}` timeout-minutes {m} exceeds cap {cap}"
                )),
                None => out.push(format!(
                    "{file}: job `{name}` timeout-minutes must be a literal integer (got {t:?})"
                )),
            },
        }
        if is_self_hosted(job) && !SELF_HOSTED_ALLOWLIST.contains(&file) {
            out.push(format!(
                "{file}: job `{name}` declares runs-on: self-hosted — not in SELF_HOSTED_ALLOWLIST \
                 (the hosted-primary-CI migration means zero self-hosted runners outside the \
                 disabled GPU workflows; move this job to a hosted runner)"
            ));
        }
        let steps = job.get("steps").and_then(Value::as_sequence);
        for (i, step) in steps.into_iter().flatten().enumerate() {
            let Some(script) = step.get("run").and_then(Value::as_str) else {
                continue;
            };
            let Some(errexit) = starts_with_errexit(doc, job, step) else {
                continue;
            };
            let label = step
                .get("name")
                .and_then(Value::as_str)
                .map_or_else(|| format!("#{}", i + 1), str::to_string);
            for capture in unreachable_captures(script, errexit) {
                out.push(format!(
                    "{file}: job `{name}` step `{label}`: `{capture}` never sees a failure, \
                     because `bash -e` stops at the failing command. End that command with \
                     `|| rc=$?` and use `$rc`"
                ));
            }
        }
    }
    out
}

/// Scheduled workflow names absent from the report workflow's list.
pub fn missing_from_report(scheduled: &[String], listed: &[String]) -> Vec<String> {
    scheduled
        .iter()
        .filter(|n| !listed.contains(n))
        .map(|n| format!("scheduled workflow `{n}` is not listed in {REPORT_WORKFLOW} on.workflow_run.workflows"))
        .collect()
}

/// Compares the rows of [`WORKFLOW_TABLE`] with `workflows` (file name, triggers).
fn table_violations(table: &str, workflows: &[(String, String)]) -> Vec<String> {
    let rows: Vec<(&str, &str)> = table
        .lines()
        .filter_map(|line| {
            let (file, rest) = line
                .strip_prefix("| `.github/workflows/")?
                .split_once("` |")?;
            Some((file, rest.split('|').next()?.trim()))
        })
        .collect();
    let mut out = Vec::new();
    for (file, triggers) in workflows {
        let found: Vec<&str> = rows
            .iter()
            .filter(|(f, _)| f == file)
            .map(|(_, t)| *t)
            .collect();
        match found[..] {
            [] => out.push(format!(
                "{file} has no row in {WORKFLOW_TABLE} (triggers: {triggers})"
            )),
            [row] if row == triggers => {}
            [row] => out.push(format!(
                "{file} has the triggers `{triggers}`, but its row in {WORKFLOW_TABLE} says `{row}`"
            )),
            _ => out.push(format!("{file} has more than one row in {WORKFLOW_TABLE}")),
        }
    }
    for (file, _) in rows {
        if !workflows.iter().any(|(f, _)| f == file) {
            out.push(format!(
                "{WORKFLOW_TABLE} has a row for {file}, which does not exist"
            ));
        }
    }
    out
}

pub fn run(repo_root: &Path) -> Result<()> {
    let dir = repo_root.join(".github").join("workflows");
    if !dir.is_dir() {
        return Ok(());
    }
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .with_context(|| format!("read {}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "yml" || x == "yaml"))
        .collect();
    paths.sort();
    let mut violations = Vec::new();
    let mut scheduled = Vec::new();
    let mut listed = Vec::new();
    let mut workflows = Vec::new();
    for path in paths {
        let file = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let text =
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        let doc: Value =
            serde_yaml::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
        violations.extend(check_doc(&file, &doc));
        if has_schedule(&doc) {
            scheduled.push(workflow_name(&file, &doc));
        }
        if file == REPORT_WORKFLOW {
            listed = report_listed(&doc);
        }
        let mut triggers: Vec<&str> = trigger_keys(&doc).into_iter().map(|(k, _)| k).collect();
        triggers.sort_unstable();
        workflows.push((file, triggers.join(", ")));
    }
    violations.extend(missing_from_report(&scheduled, &listed));
    // A missing page reads as an empty table, so every workflow is reported.
    let table = std::fs::read_to_string(repo_root.join(WORKFLOW_TABLE)).unwrap_or_default();
    violations.extend(table_violations(&table, &workflows));
    if violations.is_empty() {
        println!("workflow-policy-guard OK");
        return Ok(());
    }
    Err(anyhow!(
        "workflow-policy-guard: {} violation(s):\n  {}\n\
         Fast workflows (PR / merge_group / branch push) cap jobs at {FAST_CAP_MINS} min; \
         others at {SLOW_CAP_MINS}. Over budget? Cache, shard, or move the job to nightly.yml. \
         Every scheduled workflow must be listed in {REPORT_WORKFLOW}.",
        violations.len(),
        violations.join("\n  ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(y: &str) -> serde_yaml::Value {
        serde_yaml::from_str(y).unwrap()
    }

    #[test]
    fn pr_workflow_job_over_30_is_flagged() {
        let v = check_doc(
            "ci.yml",
            &doc(
                "on: { pull_request: {} }\njobs:\n  a:\n    runs-on: ubuntu-latest\n    timeout-minutes: 31\n    steps: []",
            ),
        );
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].contains("exceeds cap 30"), "{v:?}");
    }

    #[test]
    fn sequence_trigger_caps_at_30() {
        let at = doc("on: [pull_request]\njobs:\n  a:\n    timeout-minutes: 30\n    steps: []");
        assert!(check_doc("ci.yml", &at).is_empty());
        let over = doc("on: [pull_request]\njobs:\n  a:\n    timeout-minutes: 31\n    steps: []");
        assert_eq!(check_doc("ci.yml", &over).len(), 1);
    }

    #[test]
    fn missing_expression_or_quoted_timeout_is_flagged() {
        let v = check_doc(
            "x.yml",
            &doc(
                "on: workflow_dispatch\njobs:\n  a:\n    steps: []\n  b:\n    timeout-minutes: ${{ matrix.t }}\n    steps: []\n  c:\n    timeout-minutes: \"30\"\n    steps: []",
            ),
        );
        assert_eq!(v.len(), 3, "{v:?}");
        assert!(v.iter().any(|m| m.contains("`a` has no timeout-minutes")));
        assert!(
            v.iter()
                .any(|m| m.contains("`b` timeout-minutes must be a literal integer"))
        );
        assert!(
            v.iter()
                .any(|m| m.contains("`c` timeout-minutes must be a literal integer"))
        );
    }

    #[test]
    fn trigger_classes() {
        let job = |on: &str, mins: u32| {
            doc(&format!(
                "on: {on}\njobs:\n  a:\n    timeout-minutes: {mins}\n    steps: []"
            ))
        };
        // fast (cap 30)
        assert_eq!(check_doc("w", &job("push", 31)).len(), 1);
        assert_eq!(
            check_doc("w", &job("{ pull_request_target: {} }", 31)).len(),
            1
        );
        assert_eq!(check_doc("w", &job("{ merge_group: {} }", 31)).len(), 1);
        assert_eq!(
            check_doc(
                "w",
                &job("{ push: { branches: [main], tags: ['v*'] } }", 31)
            )
            .len(),
            1
        );
        // slow (cap 180)
        assert!(check_doc("w", &job("{ push: { tags: ['v*'] } }", 180)).is_empty());
        assert!(check_doc("w", &job("{ workflow_run: { workflows: [CI] } }", 180)).is_empty());
        assert!(check_doc("w", &job("{ schedule: [ { cron: '0 6 * * *' } ] }", 180)).is_empty());
        assert_eq!(
            check_doc("w", &job("{ schedule: [ { cron: '0 6 * * *' } ] }", 181)).len(),
            1
        );
    }

    #[test]
    fn release_binaries_alone_gets_the_release_cap() {
        let tag = "{ push: { tags: ['v*'] } }";
        let wf = |mins| {
            doc(&format!(
                "on: {tag}\njobs:\n  a:\n    timeout-minutes: {mins}\n    steps: []"
            ))
        };
        assert!(check_doc("release-binaries.yml", &wf(RELEASE_CAP_MINS)).is_empty());
        assert_eq!(
            check_doc("release-binaries.yml", &wf(RELEASE_CAP_MINS + 1)).len(),
            1
        );
        // Every other slow workflow keeps the 180 cap.
        assert_eq!(check_doc("release-gui.yml", &wf(181)).len(), 1);
        // A fast workflow of the same name is still capped at 30.
        let fast = doc("on: pull_request\njobs:\n  a:\n    timeout-minutes: 31\n    steps: []");
        assert_eq!(check_doc("release-binaries.yml", &fast).len(), 1);
    }

    #[test]
    fn self_hosted_runs_on_is_flagged_outside_the_allowlist() {
        let literal = doc(
            "on: [pull_request]\njobs:\n  a:\n    runs-on: self-hosted\n    timeout-minutes: 10\n    steps: []",
        );
        let v = check_doc("new-workflow.yml", &literal);
        assert!(
            v.iter()
                .any(|m| m.contains("declares runs-on: self-hosted")),
            "{v:?}"
        );

        let sequence = doc(
            "on: [pull_request]\njobs:\n  a:\n    runs-on: [self-hosted, linux]\n    timeout-minutes: 10\n    steps: []",
        );
        let v = check_doc("new-workflow.yml", &sequence);
        assert!(
            v.iter()
                .any(|m| m.contains("declares runs-on: self-hosted")),
            "{v:?}"
        );

        // Allowlisted (disabled, GPU-only) workflows are exempt.
        let v = check_doc("ml_data_extraction.yml", &sequence);
        assert!(!v.iter().any(|m| m.contains("self-hosted")), "{v:?}");

        // A hosted runner never trips it.
        let hosted = doc(
            "on: [pull_request]\njobs:\n  a:\n    runs-on: ubuntu-latest\n    timeout-minutes: 10\n    steps: []",
        );
        assert!(check_doc("new-workflow.yml", &hosted).is_empty());

        // An unresolvable expression (matrix-driven) is out of scope, not flagged.
        let expr = doc(
            "on: [schedule]\njobs:\n  a:\n    runs-on: ${{ fromJson(matrix.runs_on) }}\n    timeout-minutes: 10\n    steps: []",
        );
        assert!(check_doc("new-workflow.yml", &expr).is_empty());
    }

    #[test]
    fn reusable_workflow_call_jobs_are_skipped() {
        let v = check_doc(
            "x.yml",
            &doc("on: [pull_request]\njobs:\n  a:\n    uses: ./.github/workflows/y.yml"),
        );
        assert!(v.is_empty(), "{v:?}");
    }

    #[test]
    fn scheduled_names_missing_from_report_are_named() {
        let scheduled = vec!["Nightly".to_string(), "CodeQL".to_string()];
        let listed = vec!["Nightly".to_string()];
        let v = missing_from_report(&scheduled, &listed);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(
            v[0].contains("CodeQL") && v[0].contains("nightly-report.yml"),
            "{v:?}"
        );
        assert!(missing_from_report(&scheduled, &scheduled).is_empty());
    }

    /// Violations for one step; `extra` holds more keys for the step, `job` for the job.
    fn captures(run: &str, extra: &str, job: &str) -> Vec<String> {
        let mut d = doc(&format!(
            "on: [pull_request]\njobs:\n  a:\n    timeout-minutes: 10\n    {job}\n    steps:\n      - name: S\n        {extra}\n        run: x"
        ));
        d["jobs"]["a"]["steps"][0]["run"] = Value::String(run.into());
        check_doc("w.yml", &d)
    }

    #[test]
    fn exit_code_read_after_a_command_under_errexit_is_flagged() {
        let linux = "runs-on: ubuntu-latest";
        let old = "cargo run \\\n  > out.json\necho \"EXIT=$?\" >> \"$GITHUB_OUTPUT\"\n";
        let v = captures(old, "", linux);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(
            v[0].contains("w.yml: job `a` step `S`") && v[0].contains("|| rc=$?"),
            "{v:?}"
        );
        assert_eq!(captures(old, "shell: bash", linux).len(), 1);
        assert_eq!(
            captures(old, "shell: bash -leo pipefail {0}", linux).len(),
            1
        );
        for run in [
            "set -euo pipefail\ncmd\nrc=$?",
            "set +e\ncmd\nset -e\nrc=$?",
            "set +e\nset -o errexit\ncmd\nrc=\"$?\"",
            "cmd; rc=$?",
            "cmd\nrc=$? || true",
        ] {
            assert_eq!(captures(run, "", linux).len(), 1, "{run}");
        }
    }

    #[test]
    fn exit_code_captures_that_work_are_allowed() {
        let linux = "runs-on: ubuntu-latest";
        for run in [
            "set +e\ncmd\nrc=$?",
            "set +e; cmd; rc=$?",
            "set +o errexit\ncmd\nrc=$?",
            "rc=0\ncmd || rc=$?",
            "rc=0\ncmd \\\n  --flag \\\n  || rc=$?",
            "trap 'rc=$?; cleanup; exit $rc' EXIT",
            "# rc=$?",
        ] {
            let v = captures(run, "", linux);
            assert!(v.is_empty(), "{run}: {v:?}");
        }
        let run = "cmd\nrc=$?";
        assert!(captures(run, "shell: pwsh", linux).is_empty());
        // A custom command line without `-e` runs on after a failure.
        assert!(captures(run, "shell: \"bash {0}\"", linux).is_empty());
        assert!(captures(run, "", "runs-on: windows-latest").is_empty());
        assert_eq!(
            captures(run, "shell: bash", "runs-on: windows-latest").len(),
            1
        );
    }

    #[test]
    fn exit_code_rule_uses_inherited_shells() {
        let run = "cmd\nrc=$?";
        let pwsh = "runs-on: ubuntu-latest\n    defaults: { run: { shell: pwsh } }";
        assert!(captures(run, "", pwsh).is_empty());
        assert_eq!(captures(run, "shell: bash", pwsh).len(), 1);
        let top = doc(
            "on: [pull_request]\ndefaults: { run: { shell: pwsh } }\njobs:\n  a:\n    timeout-minutes: 10\n    steps:\n      - run: \"rc=$?\"",
        );
        assert!(check_doc("w.yml", &top).is_empty());
    }

    #[test]
    fn workflow_table_names_each_workflow_once_with_its_triggers() {
        let row = |file: &str, triggers: &str| {
            format!("| `.github/workflows/{file}` | {triggers} | Why, or `a \\| b` | 1 min |\n")
        };
        let head = "# Page\n\n| File | Triggers | Purpose | Cost |\n|---|---|---|---|\n";
        let good = [
            row("a.yml", "merge_group, pull_request"),
            row("b.yml", "push"),
        ]
        .concat();
        let workflows = [
            ("a.yml".to_string(), "merge_group, pull_request".to_string()),
            ("b.yml".to_string(), "push".to_string()),
        ];
        let check = |rows: &str| table_violations(&format!("{head}{rows}"), &workflows);
        assert_eq!(check(&good), Vec::<String>::new());

        for (rows, file, says) in [
            (row("a.yml", "merge_group, pull_request"), "b.yml", "no row"),
            (
                good.clone() + &row("c.yml", "push"),
                "c.yml",
                "does not exist",
            ),
            (
                good.clone() + &row("b.yml", "push"),
                "b.yml",
                "more than one row",
            ),
            (
                good.replace("| push |", "| schedule |"),
                "b.yml",
                "says `schedule`",
            ),
        ] {
            let got = check(&rows);
            assert_eq!(got.len(), 1, "{got:?}");
            assert!(got[0].contains(file) && got[0].contains(says), "{got:?}");
        }
        assert_eq!(table_violations("", &workflows).len(), 2);
    }

    #[test]
    fn repo_workflows_satisfy_policy() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        run(&root).unwrap();
    }

    /// A YAML comment cannot set an env var; only a real mapping entry can.
    fn pins_graphify_ttl(line: &str) -> bool {
        !line.trim_start().starts_with('#')
            && line.contains(vox_config::graphify::GRAPHIFY_TTL_DAYS_ENV)
    }

    #[test]
    fn graphify_ttl_is_not_pinned_by_a_workflow() {
        let var = vox_config::graphify::GRAPHIFY_TTL_DAYS_ENV;
        assert!(pins_graphify_ttl(&format!("      {var}: 7")));
        assert!(!pins_graphify_ttl(&format!("      # {var}: 7")));

        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
        let mut scanned = 0usize;
        let mut offenders = Vec::new();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let ext = path.extension().and_then(|e| e.to_str());
            if ext != Some("yml") && ext != Some("yaml") {
                continue;
            }
            scanned += 1;
            let raw = std::fs::read_to_string(&path).unwrap();
            for (i, line) in raw.lines().enumerate() {
                if pins_graphify_ttl(line) {
                    offenders.push(format!("{}:{}", path.display(), i + 1));
                }
            }
        }
        // A scan that found nothing to read would assert "no offenders" vacuously.
        assert!(scanned > 0, "no workflow files under {}", dir.display());
        assert!(
            offenders.is_empty(),
            "workflows must not pin {var} — it overrides ttl_days_default in {}, so CI would \
             enforce a different staleness window than the GUI and CLI report. Set the value in \
             the contract instead. Offenders: {offenders:?}",
            vox_config::graphify::CORPORA_REL_PATH,
        );
    }
}
