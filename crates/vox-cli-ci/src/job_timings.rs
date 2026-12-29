//! `vox ci job-timings` — measure and surface CI **job run time** and warn on
//! anything slower than the budget (default 10 min).
//!
//! "Run time" is `completed_at - started_at` from the GitHub Actions jobs API —
//! i.e. the time a job spent **executing on a runner**, excluding the queue /
//! startup wait (`started_at` is stamped when the runner picks the job up). Jobs
//! that never started (queued/skipped) are ignored, per spec.
//!
//! Designed to run on demand (`vox ci job-timings --run-id <id> --annotate`
//! surfaces slow jobs as GitHub check annotations for a given run).
//!
//! `--report` instead prints the four CI speed measures for a date range, from the run
//! history that `ci-telemetry.yml` keeps on the `ci-metrics` branch (see [`run_report`]).

use anyhow::{Context, Result, anyhow, ensure};
use chrono::{DateTime, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use crate::affected::{Affected, compute_affected};
use crate::affected_cmd::CrateGraph;
use crate::constants::REPO_SLUG;

/// The budget: a CI job that *executes* longer than this is "too long" (10 min).
pub const SLOW_JOB_THRESHOLD_SECS: i64 = 600;

#[derive(Debug, Deserialize)]
struct JobsResponse {
    jobs: Vec<JobRow>,
}

#[derive(Debug, Deserialize, Clone, Default)]
struct JobRow {
    #[serde(default)]
    name: String,
    /// Stamped when the run is enqueued — used for queue-wait (`started_at - created_at`).
    #[serde(default)]
    created_at: Option<String>,
    /// `None`/absent until the runner picks the job up.
    started_at: Option<String>,
    completed_at: Option<String>,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    run_id: Option<u64>,
}

/// A job's measured run time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobTiming {
    pub name: String,
    pub run_secs: i64,
    /// Seconds queued before a runner picked the job up (fleet-starvation signal).
    pub queue_secs: i64,
    pub conclusion: String,
    pub run_id: u64,
}

// ---------------------------------------------------------------------------
// Pure logic (unit-tested)
// ---------------------------------------------------------------------------

/// Execution seconds between two RFC3339 stamps, or `None` if either is missing
/// or unparseable (a job that never started has no `started_at`).
pub fn run_seconds(started_at: Option<&str>, completed_at: Option<&str>) -> Option<i64> {
    let s = DateTime::parse_from_rfc3339(started_at?).ok()?;
    let c = DateTime::parse_from_rfc3339(completed_at?).ok()?;
    let secs = (c - s).num_seconds();
    (secs >= 0).then_some(secs)
}

/// Seconds a job waited in queue before a runner picked it up
/// (`started_at - created_at`). `None` if either timestamp is absent/unparseable.
/// Clamped at 0 to absorb clock skew. (`run_seconds` measures execution; this
/// measures the fleet-starvation wait.)
pub fn queue_wait_seconds(created_at: Option<&str>, started_at: Option<&str>) -> Option<i64> {
    let created = DateTime::parse_from_rfc3339(created_at?).ok()?;
    let started = DateTime::parse_from_rfc3339(started_at?).ok()?;
    Some((started - created).num_seconds().max(0))
}

/// True when a job's run time exceeds the budget.
pub fn is_slow(run_secs: i64, threshold_secs: i64) -> bool {
    run_secs > threshold_secs
}

fn fmt_dur(secs: i64) -> String {
    format!("{}m{:02}s", secs / 60, secs % 60)
}

// ---------------------------------------------------------------------------
// IO + reporting
// ---------------------------------------------------------------------------

fn gh_json(path: &str) -> Result<String> {
    // vox-arch-check: allow git-exec
    let out = Command::new("gh")
        .args(["api", path, "--paginate"])
        .output()
        .context("run gh (is the GitHub CLI installed and authenticated?)")?;
    if !out.status.success() {
        return Err(anyhow!(
            "gh api {path} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Parse one or more concatenated `{jobs: [...]}` pages (gh `--paginate` streams them).
fn parse_jobs(raw: &str) -> Vec<JobRow> {
    let mut out = Vec::new();
    let de = serde_json::Deserializer::from_str(raw).into_iter::<JobsResponse>();
    for page in de.flatten() {
        out.extend(page.jobs);
    }
    out
}

fn timings_from_rows(rows: &[JobRow]) -> Vec<JobTiming> {
    let mut t: Vec<JobTiming> = rows
        .iter()
        // Concurrency-cancelled runs have truncated durations that skew the
        // dataset.
        .filter(|j| j.conclusion.as_deref() != Some("cancelled"))
        .filter_map(|j| {
            run_seconds(j.started_at.as_deref(), j.completed_at.as_deref()).map(|secs| JobTiming {
                name: j.name.clone(),
                run_secs: secs,
                queue_secs: queue_wait_seconds(j.created_at.as_deref(), j.started_at.as_deref())
                    .unwrap_or(0),
                conclusion: j.conclusion.clone().unwrap_or_else(|| "—".into()),
                run_id: j.run_id.unwrap_or(0),
            })
        })
        .collect();
    t.sort_by_key(|j| std::cmp::Reverse(j.run_secs));
    t
}

fn recent_completed_run_ids(limit: u32) -> Result<Vec<u64>> {
    let raw = gh_json(&format!(
        "repos/{REPO_SLUG}/actions/runs?status=completed&per_page={limit}"
    ))?;
    #[derive(Deserialize)]
    struct Runs {
        workflow_runs: Vec<RunId>,
    }
    #[derive(Deserialize)]
    struct RunId {
        id: u64,
    }
    let mut ids = Vec::new();
    for page in serde_json::Deserializer::from_str(&raw)
        .into_iter::<Runs>()
        .flatten()
    {
        ids.extend(page.workflow_runs.into_iter().map(|r| r.id));
    }
    ids.truncate(limit as usize);
    Ok(ids)
}

fn fetch_timings(run_id: Option<u64>, limit: u32) -> Result<Vec<JobTiming>> {
    let ids = match run_id {
        Some(id) => vec![id],
        None => recent_completed_run_ids(limit)?,
    };
    let mut rows = Vec::new();
    for id in ids {
        let raw = gh_json(&format!("repos/{REPO_SLUG}/actions/runs/{id}/jobs"))?;
        rows.extend(parse_jobs(&raw));
    }
    Ok(timings_from_rows(&rows))
}

/// `vox ci job-timings`.
pub fn run(
    run_id: Option<u64>,
    threshold_mins: Option<i64>,
    limit: u32,
    json: bool,
    annotate: bool,
    strict: bool,
) -> Result<()> {
    let threshold = threshold_mins.map_or(SLOW_JOB_THRESHOLD_SECS, |m| m * 60);
    let timings = fetch_timings(run_id, limit)?;
    let slow: Vec<&JobTiming> = timings
        .iter()
        .filter(|t| is_slow(t.run_secs, threshold))
        .collect();

    if json {
        let rows: Vec<_> = timings
            .iter()
            .map(|t| {
                serde_json::json!({
                    "name": t.name,
                    "run_secs": t.run_secs,
                    "queue_secs": t.queue_secs,
                    "slow": is_slow(t.run_secs, threshold),
                    "conclusion": t.conclusion,
                    "run_id": t.run_id,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&rows)?);
    } else {
        println!(
            "job-timings: {} job(s) measured, budget {}m — {} over budget",
            timings.len(),
            threshold / 60,
            slow.len()
        );
        for t in timings.iter().take(20) {
            let flag = if is_slow(t.run_secs, threshold) {
                "  ⚠ OVER"
            } else {
                ""
            };
            println!(
                "  {:>8}  {} [{}]{flag}",
                fmt_dur(t.run_secs),
                t.name,
                t.conclusion
            );
        }
    }

    // GitHub check annotations so slow jobs surface in the PR UI.
    if annotate {
        for t in &slow {
            println!(
                "::warning title=Slow CI job::'{}' ran {} (> {}m budget) — consider moving it to merge-only or splitting it.",
                t.name,
                fmt_dur(t.run_secs),
                threshold / 60
            );
        }
    }

    if !slow.is_empty() {
        eprintln!(
            "warning: {} CI job(s) exceeded the {}-minute run-time budget.",
            slow.len(),
            threshold / 60
        );
        if strict {
            return Err(anyhow!(
                "{} job(s) over the {}-minute budget (strict mode)",
                slow.len(),
                threshold / 60
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// `--report`: the four CI speed measures
// ---------------------------------------------------------------------------

/// One line of `runs/YYYY-MM-DD.jsonl` on the `ci-metrics` branch.
#[derive(Debug, Deserialize)]
struct RunRecord {
    workflow: String,
    event: String,
    #[serde(default)]
    conclusion: Option<String>,
    head_sha: String,
    created_at: String,
    updated_at: String,
    #[serde(default)]
    jobs: Vec<JobRow>,
}

/// Median of `n` values. No values means no median, never 0.
#[derive(Debug, PartialEq, Serialize)]
struct Measure {
    p50: Option<f64>,
    n: usize,
}

#[derive(Debug, PartialEq, Serialize)]
struct WholeWorkspace {
    full: usize,
    commits: usize,
    percent: Option<f64>,
}

#[derive(Debug, Serialize)]
struct Report {
    data_commit: String,
    since: NaiveDate,
    /// Exclusive.
    until: NaiveDate,
    /// Days in the range without a data file: a gap in the data, not a quiet day.
    missing_days: Vec<NaiveDate>,
    pr_wall_min: Measure,
    runner_min_per_push: Measure,
    queue_wall_min: Measure,
    commits_since: NaiveDate,
    whole_workspace: WholeWorkspace,
}

fn measure(mut values: Vec<f64>) -> Measure {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    let p50 = (n > 0).then(|| (values[(n - 1) / 2] + values[n / 2]) / 2.0);
    Measure { p50, n }
}

fn parse_day(what: &str, text: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .with_context(|| format!("--{what} must be a date like 2026-12-18"))
}

fn parse_runs(file: &str, text: &str) -> Result<Vec<RunRecord>> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(i, line)| {
            serde_json::from_str(line)
                .with_context(|| format!("{file} line {}: not a run record", i + 1))
        })
        .collect()
}

/// Wall time of successful `CI` runs of one event, from creation to the last update.
fn ci_wall_minutes(runs: &[RunRecord], event: &str) -> Measure {
    measure(
        runs.iter()
            .filter(|r| {
                r.workflow == "CI" && r.event == event && r.conclusion.as_deref() == Some("success")
            })
            .filter_map(|r| run_seconds(Some(&r.created_at), Some(&r.updated_at)))
            .map(|secs| secs as f64 / 60.0)
            .collect(),
    )
}

/// Job execution time of all workflows that one PR push (`head_sha`) started.
fn runner_minutes_per_push(runs: &[RunRecord]) -> Measure {
    let mut pushes: BTreeMap<&str, i64> = BTreeMap::new();
    for run in runs
        .iter()
        .filter(|r| matches!(r.event.as_str(), "pull_request" | "pull_request_target"))
    {
        *pushes.entry(&run.head_sha).or_default() += run
            .jobs
            .iter()
            .filter(|j| j.conclusion.as_deref() != Some("skipped"))
            .filter_map(|j| run_seconds(j.started_at.as_deref(), j.completed_at.as_deref()))
            .sum::<i64>();
    }
    measure(pushes.values().map(|secs| *secs as f64 / 60.0).collect())
}

/// Changed paths per commit, from `git log -z --name-only --format=%x01`.
fn parse_commit_paths(log: &str) -> Vec<Vec<String>> {
    log.split('\u{1}')
        .skip(1)
        .map(|commit| {
            commit
                .split('\0')
                .map(|path| path.trim_matches('\n'))
                .filter(|path| !path.is_empty())
                .map(String::from)
                .collect()
        })
        .collect()
}

/// How many commits make the affected-crates rule test the whole workspace. It calls the rule
/// CI uses, so the number follows the rule. Old commits are judged with today's crate graph.
fn whole_workspace_share(
    commits: &[Vec<String>],
    graph: &BTreeMap<String, Vec<String>>,
) -> WholeWorkspace {
    let full = commits
        .iter()
        // A commit without paths has no diff to judge; the rule itself calls an empty list full.
        .filter(|paths| !paths.is_empty() && compute_affected(paths, graph) == Affected::Full)
        .count();
    WholeWorkspace {
        full,
        commits: commits.len(),
        percent: (!commits.is_empty()).then(|| 100.0 * full as f64 / commits.len() as f64),
    }
}

/// Splits the days in `[since, until)` into data files to read and days without one.
fn days_with_data(
    listing: &str,
    since: NaiveDate,
    until: NaiveDate,
) -> (Vec<String>, Vec<NaiveDate>) {
    let mut files = Vec::new();
    let mut missing = Vec::new();
    for day in since.iter_days().take_while(|d| *d < until) {
        let file = format!("runs/{day}.jsonl");
        if listing.lines().any(|l| l == file) {
            files.push(file);
        } else {
            missing.push(day);
        }
    }
    (files, missing)
}

fn resolve_commit(root: &Path, git_ref: &str) -> Result<String> {
    ensure!(!git_ref.starts_with('-'), "a ref cannot start with '-'");
    let commit = format!("{git_ref}^{{commit}}");
    let sha = vox_git::read_only(root, &["rev-parse", "--short", "--verify", &commit])?;
    Ok(sha.trim().to_string())
}

fn render_report(r: &Report) -> String {
    let minutes = |label: &str, m: &Measure| match m.p50 {
        Some(p50) => format!("{label}: {p50:.1} min (n={})\n", m.n),
        None => format!("{label}: no data (n=0)\n"),
    };
    let ws = &r.whole_workspace;
    let share = match ws.percent {
        Some(percent) => format!("{percent:.0}% ({} of {} commits)", ws.full, ws.commits),
        None => "no data (n=0)".to_string(),
    };
    let mut out = format!(
        "CI report, {} up to (not including) {}, data at {}. Medians.\n",
        r.since, r.until, r.data_commit
    );
    out += &minutes("PR CI wall time", &r.pr_wall_min);
    out += &minutes("Runner-minutes per PR push", &r.runner_min_per_push);
    out += &minutes("Merge queue wall time", &r.queue_wall_min);
    out += &format!(
        "Whole-workspace merges since {}: {share}\n",
        r.commits_since
    );
    if !r.missing_days.is_empty() {
        let days: Vec<String> = r.missing_days.iter().map(NaiveDate::to_string).collect();
        out += &format!("Days without data: {}\n", days.join(", "));
    }
    out
}

/// `vox ci job-timings --report`: PR wall time, runner-minutes per PR push, merge queue wall
/// time, and the share of merges that test the whole workspace, for `[since, until)` in UTC days.
///
/// Reads `data_ref` (normally `origin/ci-metrics`) from the local repository and never fetches.
/// `commits_since` gives the last measure its own start day.
pub fn run_report(
    root: &Path,
    since: &str,
    until: &str,
    commits_since: Option<&str>,
    commits_ref: &str,
    data_ref: &str,
    json: bool,
) -> Result<()> {
    let since = parse_day("since", since)?;
    let until = parse_day("until", until)?;
    ensure!(since < until, "--since must be before --until");
    let commits_since = commits_since.map_or(Ok(since), |d| parse_day("commits-since", d))?;

    let data_commit = resolve_commit(root, data_ref).with_context(|| {
        format!("no CI history at {data_ref}; run `git fetch origin ci-metrics` first")
    })?;
    let commits_tip = resolve_commit(root, commits_ref)
        .with_context(|| format!("--commits-ref {commits_ref} is not a commit here"))?;

    let listing = vox_git::read_only(root, &["ls-tree", "--name-only", &data_commit, "runs/"])?;
    let (files, missing_days) = days_with_data(&listing, since, until);
    let mut runs = Vec::new();
    for file in &files {
        let text = vox_git::read_only(root, &["show", &format!("{data_commit}:{file}")])?;
        runs.extend(parse_runs(file, &text)?);
    }

    // Midnight UTC, spelled out: git reads a bare date as that day at the current time.
    let log = vox_git::read_only(
        root,
        &[
            "log",
            "--first-parent",
            "-m",
            "-z",
            "--no-renames",
            "--name-only",
            "--format=%x01",
            &format!("--since={commits_since}T00:00:00Z"),
            &format!("--until={until}T00:00:00Z"),
            &commits_tip,
            "--",
        ],
    )?;
    let graph_path = root.join(crate::affected::CRATE_GRAPH_SENTINEL);
    let graph: CrateGraph = serde_json::from_str(
        &std::fs::read_to_string(&graph_path)
            .with_context(|| format!("read {}", graph_path.display()))?,
    )
    .with_context(|| format!("parse {}", graph_path.display()))?;

    let report = Report {
        data_commit,
        since,
        until,
        missing_days,
        pr_wall_min: ci_wall_minutes(&runs, "pull_request"),
        runner_min_per_push: runner_minutes_per_push(&runs),
        queue_wall_min: ci_wall_minutes(&runs, "merge_group"),
        commits_since,
        whole_workspace: whole_workspace_share(&parse_commit_paths(&log), &graph.crates),
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print!("{}", render_report(&report));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_seconds_is_execution_time_excluding_queue() {
        // started→completed spans 12 minutes of EXECUTION.
        let s = run_seconds(Some("2026-06-06T01:00:00Z"), Some("2026-06-06T01:12:00Z"));
        assert_eq!(s, Some(720));
    }

    #[test]
    fn run_seconds_none_when_not_started() {
        // A queued/skipped job has no started_at → ignored.
        assert_eq!(run_seconds(None, Some("2026-06-06T01:12:00Z")), None);
        assert_eq!(run_seconds(Some("2026-06-06T01:00:00Z"), None), None);
        assert_eq!(run_seconds(None, None), None);
    }

    #[test]
    fn run_seconds_rejects_negative_and_garbage() {
        assert_eq!(
            run_seconds(Some("2026-06-06T01:12:00Z"), Some("2026-06-06T01:00:00Z")),
            None
        );
        assert_eq!(
            run_seconds(Some("not-a-date"), Some("2026-06-06T01:00:00Z")),
            None
        );
    }

    #[test]
    fn slow_is_strictly_over_budget() {
        assert!(!is_slow(600, 600)); // exactly 10m is not "over"
        assert!(is_slow(601, 600));
        assert!(!is_slow(120, 600));
    }

    #[test]
    fn timings_sorted_desc_and_skip_unstarted() {
        let rows = vec![
            JobRow {
                name: "fast".into(),
                started_at: Some("2026-06-06T01:00:00Z".into()),
                completed_at: Some("2026-06-06T01:02:00Z".into()),
                conclusion: Some("success".into()),
                run_id: Some(1),
                ..Default::default()
            },
            JobRow {
                name: "slow".into(),
                started_at: Some("2026-06-06T01:00:00Z".into()),
                completed_at: Some("2026-06-06T01:25:00Z".into()),
                conclusion: Some("success".into()),
                run_id: Some(1),
                ..Default::default()
            },
            JobRow {
                name: "queued".into(),
                started_at: None,
                completed_at: None,
                conclusion: None,
                run_id: Some(1),
                ..Default::default()
            },
        ];
        let t = timings_from_rows(&rows);
        assert_eq!(t.len(), 2); // queued job dropped
        assert_eq!(t[0].name, "slow"); // sorted desc
        assert_eq!(t[0].run_secs, 1500);
    }

    #[test]
    fn queue_wait_is_started_minus_created() {
        assert_eq!(
            queue_wait_seconds(Some("2026-06-30T10:00:00Z"), Some("2026-06-30T10:00:30Z")),
            Some(30)
        );
    }

    #[test]
    fn queue_wait_none_when_either_missing() {
        assert_eq!(queue_wait_seconds(None, Some("2026-06-30T10:00:30Z")), None);
        assert_eq!(queue_wait_seconds(Some("2026-06-30T10:00:00Z"), None), None);
    }

    #[test]
    fn queue_wait_never_negative() {
        // clock skew: started before created => clamp to 0
        assert_eq!(
            queue_wait_seconds(Some("2026-06-30T10:00:30Z"), Some("2026-06-30T10:00:00Z")),
            Some(0)
        );
    }

    #[test]
    fn cancelled_jobs_excluded_from_timings() {
        let rows = vec![
            JobRow {
                name: "ok".into(),
                started_at: Some("2026-06-30T10:00:00Z".into()),
                completed_at: Some("2026-06-30T10:05:00Z".into()),
                ..Default::default()
            },
            JobRow {
                name: "killed".into(),
                started_at: Some("2026-06-30T10:00:00Z".into()),
                completed_at: Some("2026-06-30T10:01:00Z".into()),
                conclusion: Some("cancelled".into()),
                ..Default::default()
            },
        ];
        assert_eq!(
            timings_from_rows(&rows).len(),
            1,
            "cancelled run must not pollute dataset"
        );
    }

    fn day(text: &str) -> NaiveDate {
        parse_day("since", text).unwrap()
    }

    /// A `minutes`-long run with one job per `(conclusion, minutes)`.
    fn run_line(
        workflow: &str,
        event: &str,
        conclusion: &str,
        sha: &str,
        minutes: u32,
        jobs: &[(&str, u32)],
    ) -> String {
        let end = |m: u32| format!("2026-12-18T{:02}:{:02}:00Z", 10 + m / 60, m % 60);
        let jobs: Vec<_> = jobs
            .iter()
            .map(|(c, m)| {
                serde_json::json!({"name": "j", "conclusion": c, "started_at": end(0), "completed_at": end(*m)})
            })
            .collect();
        serde_json::json!({
            "workflow": workflow, "event": event, "conclusion": conclusion, "head_sha": sha,
            "created_at": end(0), "updated_at": end(minutes), "jobs": jobs,
        })
        .to_string()
    }

    fn runs(lines: &[String]) -> Vec<RunRecord> {
        parse_runs("runs/x.jsonl", &lines.join("\n")).unwrap()
    }

    #[test]
    fn report_median_of_nothing_is_absent() {
        assert_eq!(measure(vec![10.0, 1.0, 3.0, 2.0]).p50, Some(2.5));
        assert_eq!(
            measure(vec![7.0]),
            Measure {
                p50: Some(7.0),
                n: 1
            }
        );
        assert_eq!(measure(vec![]), Measure { p50: None, n: 0 });
    }

    #[test]
    fn report_range_includes_since_excludes_until_and_lists_gaps() {
        let listing = "runs/2026-12-17.jsonl\nruns/2026-12-18.jsonl\nruns/2026-12-21.jsonl\nruns/2026-12-22.jsonl\n";
        let (files, missing) = days_with_data(listing, day("2026-12-18"), day("2026-12-22"));
        assert_eq!(files, ["runs/2026-12-18.jsonl", "runs/2026-12-21.jsonl"]);
        assert_eq!(missing, [day("2026-12-19"), day("2026-12-20")]);
    }

    #[test]
    fn report_wall_time_counts_only_successful_ci_runs_of_the_event() {
        let runs = runs(&[
            run_line("CI", "pull_request", "success", "a", 40, &[]),
            run_line("CI", "pull_request", "failure", "b", 5, &[]),
            run_line("Other", "pull_request", "success", "a", 5, &[]),
            run_line("CI", "pull_request_target", "success", "a", 5, &[]),
            run_line("CI", "merge_group", "success", "c", 30, &[]),
        ]);
        let one = |p50| Measure {
            p50: Some(p50),
            n: 1,
        };
        assert_eq!(ci_wall_minutes(&runs, "pull_request"), one(40.0));
        assert_eq!(ci_wall_minutes(&runs, "merge_group"), one(30.0));
    }

    #[test]
    fn report_runner_minutes_add_up_all_workflows_of_a_push() {
        let mut lines = vec![
            run_line(
                "CI",
                "pull_request",
                "failure",
                "a",
                9,
                &[("success", 20), ("skipped", 50)],
            ),
            run_line(
                "Docs",
                "pull_request_target",
                "success",
                "a",
                9,
                &[("failure", 5)],
            ),
            run_line("CI", "merge_group", "success", "b", 9, &[("success", 90)]),
        ];
        // A job that never started adds nothing.
        lines[0] = lines[0].replacen(
            "\"jobs\":[",
            "\"jobs\":[{\"name\":\"queued\",\"conclusion\":null,\"started_at\":null,\"completed_at\":null},",
            1,
        );
        assert_eq!(
            runner_minutes_per_push(&runs(&lines)),
            Measure {
                p50: Some(25.0),
                n: 1
            }
        );
    }

    #[test]
    fn report_broken_line_names_file_and_line() {
        let text = format!(
            "{}\n{{broken",
            run_line("CI", "push", "success", "a", 1, &[])
        );
        let err = parse_runs("runs/2026-12-18.jsonl", &text).unwrap_err();
        assert!(
            err.to_string().contains("runs/2026-12-18.jsonl line 2"),
            "{err}"
        );
    }

    #[test]
    fn report_share_counts_commits_that_force_the_whole_workspace() {
        // The shape of `git log -z --name-only --format=%x01`, with a non-ASCII path.
        let log = "\u{1}\0\nCargo.lock\0packaging/a\0\0\u{1}\0\ncrates/a/src/é.rs\0\0\u{1}\0\npackaging/b\0";
        let commits = parse_commit_paths(log);
        assert_eq!(commits[0], ["Cargo.lock", "packaging/a"]);
        assert_eq!(commits[1], ["crates/a/src/é.rs"]);
        let graph = BTreeMap::from([("a".to_string(), vec![])]);
        let share = whole_workspace_share(&commits, &graph);
        assert_eq!((share.full, share.commits), (1, 3));
        let empty = whole_workspace_share(&[vec![]], &graph);
        assert_eq!((empty.full, empty.commits), (0, 1));
        let none = whole_workspace_share(&parse_commit_paths(""), &BTreeMap::new());
        assert_eq!((none.commits, none.percent), (0, None));
    }

    #[test]
    fn report_without_data_says_so_instead_of_zero() {
        let text = render_report(&Report {
            data_commit: "abc1234".into(),
            since: day("2026-12-18"),
            until: day("2026-12-19"),
            missing_days: vec![day("2026-12-18")],
            pr_wall_min: measure(vec![]),
            runner_min_per_push: measure(vec![]),
            queue_wall_min: measure(vec![]),
            commits_since: day("2026-12-18"),
            whole_workspace: whole_workspace_share(&[], &BTreeMap::new()),
        });
        assert_eq!(text.matches("no data (n=0)").count(), 4, "{text}");
        assert!(text.contains("abc1234") && text.contains("Days without data: 2026-12-18"));
        assert!(!text.contains("0.0 min"));
    }

    #[test]
    fn run_report_rejects_bad_input_and_names_the_fetch_command() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let report = |since: &str, until: &str, data_ref: &str| {
            let r = run_report(root, since, until, None, "HEAD", data_ref, false);
            format!("{:#}", r.unwrap_err())
        };
        let err = report("2026-12-18", "2026-12-19", "refs/heads/no-such-ref");
        assert!(err.contains("git fetch origin ci-metrics"), "{err}");
        let err = report("2026-12-18", "2026-12-19", "--output=x");
        assert!(err.contains("cannot start with '-'"), "{err}");
        assert!(report("yesterday", "2026-12-19", "HEAD").contains("--since"));
        assert!(report("2026-12-19", "2026-12-19", "HEAD").contains("before --until"));
    }
}
