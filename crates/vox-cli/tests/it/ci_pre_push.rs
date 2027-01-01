//! Smoke tests: `vox ci pre-push --dry-run` profiles and `--report-json`.

use std::process::Command;

use tempfile::tempdir;

#[test]
fn pre_push_dry_run_quick_lists_fast_steps() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--quick"])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    // fmt runs as chunked `rustfmt --check`, never `cargo fmt --all` (Windows
    // command-line limit — see AGENTS.md §Formatting Rust).
    for needle in [
        "rustfmt --check",
        "ci line-endings",
        "ci sync-ignore-files",
        "ci ssot-drift",
    ] {
        assert!(stdout.contains(needle), "missing `{needle}` in:\n{stdout}");
    }
    assert!(
        stdout.contains("vox-doc-pipeline"),
        "expected scoped doc lint step in:\n{stdout}"
    );
    assert!(
        stdout.contains("doctest-md"),
        "expected scoped doctest step in:\n{stdout}"
    );
    assert!(
        stdout.contains("vox-drift-check"),
        "missing drift-check in:\n{stdout}"
    );
    assert!(
        !stdout.contains("cargo clippy"),
        "fast profile must not run workspace clippy; got:\n{stdout}"
    );
}

#[test]
fn pre_push_dry_run_default_is_fast_profile() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run"])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("cargo clippy"),
        "default must be fast profile without clippy; got:\n{stdout}"
    );
}

#[test]
fn pre_push_dry_run_complete_includes_clippy_not_nextest() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--complete"])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("cargo clippy"),
        "complete profile must list clippy; got:\n{stdout}"
    );
    assert!(
        stdout.contains("doc-inventory"),
        "complete profile must list doc-inventory; got:\n{stdout}"
    );
    assert!(
        !stdout.contains("cargo nextest"),
        "`--complete` alone must not run nextest; got:\n{stdout}"
    );
}

#[test]
fn pre_push_dry_run_quick_writes_report_json_v4() {
    let dir = tempdir().expect("tempdir");
    let report = dir.path().join("pre-push-report.json");
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args([
            "ci",
            "pre-push",
            "--dry-run",
            "--quick",
            "--report-json",
            report.to_str().expect("utf8 path"),
        ])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let raw = std::fs::read_to_string(&report).expect("read report");
    assert!(
        raw.contains("\"schema_version\": 4"),
        "report missing schema_version 4:\n{raw}"
    );
    assert!(
        raw.contains("\"profile\": \"fast\""),
        "report missing profile fast:\n{raw}"
    );
    assert!(
        raw.contains("\"dry_run\": true"),
        "report missing dry_run:\n{raw}"
    );
    assert!(
        raw.contains("\"elapsed_ms\": null") || raw.contains("\"elapsed_ms\":null"),
        "dry-run steps should have null elapsed_ms:\n{raw}"
    );
}

#[test]
fn pre_push_dry_run_full_includes_nextest_ci_profile() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--full"])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("DRY-RUN: cargo nextest run --workspace --profile ci --no-fail-fast"),
        "expected nextest label in:\n{stdout}"
    );
    assert!(
        stdout.contains("cargo clippy"),
        "`--full` implies complete static checks; missing clippy in:\n{stdout}"
    );
}

#[test]
fn pre_push_dry_run_full_skip_complete_omits_clippy() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--full", "--skip-complete"])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("DRY-RUN: cargo nextest run"),
        "expected nextest in:\n{stdout}"
    );
    assert!(
        !stdout.contains("cargo clippy"),
        "`--skip-complete` must not replay clippy; got:\n{stdout}"
    );
    assert!(
        !stdout.contains("doc-inventory"),
        "`--skip-complete` must not replay doc-inventory; got:\n{stdout}"
    );
}

#[test]
fn pre_push_dry_run_full_with_coverage_uses_llvm_cov() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--full", "--with-coverage"])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("llvm-cov nextest"),
        "expected llvm-cov nextest step in:\n{stdout}"
    );
    assert!(
        stdout.contains("llvm-cov report"),
        "expected llvm-cov report step in:\n{stdout}"
    );
}

#[test]
fn pre_push_with_coverage_without_full_errors() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--with-coverage"])
        .output()
        .expect("spawn vox");
    assert!(
        !out.status.success(),
        "expected error for --with-coverage without --full"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("--with-coverage") || stderr.contains("requires"),
        "expected error message about --with-coverage requiring --full:\n{stderr}"
    );
}

#[test]
fn pre_push_dry_run_full_include_slow_adds_slow_step() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--full", "--include-slow"])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("slow partition"),
        "expected slow partition step in:\n{stdout}"
    );
}

#[test]
fn pre_push_dry_run_full_since_flag_accepted() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--full", "--since", "HEAD~3"])
        .output()
        .expect("spawn vox");
    // Dry-run builds steps (computing impacted crates), and HEAD~3 should work in
    // a git repo. The DRY-RUN label may vary (fallback/impacted), but the nextest
    // step should always appear.
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    // Should contain either "impacted pkg(s)" or "workspace" (fallback)
    assert!(
        stdout.contains("nextest") || stdout.contains("llvm-cov"),
        "expected a nextest/coverage step in dry-run output:\n{stdout}"
    );
}

#[test]
fn pre_push_enforce_budgets_flag_accepted_in_dry_run() {
    // --enforce-budgets is skipped in --dry-run (no elapsed times); flag must parse cleanly.
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--enforce-budgets"])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "--enforce-budgets with --dry-run must succeed;\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn pre_push_dry_run_act_lists_workflows() {
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push", "--dry-run", "--quick", "--act"])
        .output()
        .expect("spawn vox");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    for workflow in [
        ".github/workflows/docs-quality.yml",
        ".github/workflows/docs-drift-refresh.yml",
        ".github/workflows/ts-emit-noemit.yml",
    ] {
        assert!(
            stdout.contains(&format!("==> act: {workflow}")),
            "missing act workflow label `{workflow}` in:\n{stdout}"
        );
    }
    assert!(
        stdout.contains("DRY-RUN:") && stdout.contains("push --workflows"),
        "expected dry-run act command output in:\n{stdout}"
    );
}

/// Run the push hook's `vox ci pre-push` in a throwaway repo that is one commit
/// ahead of this binary, i.e. the binary is stale.
fn stale_pre_push(rs_source: &str) -> (std::process::Output, String) {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    let git = |args: &[&str], stdin: &str| {
        use std::io::Write as _;
        // vox-arch-check: allow git-exec — isolated tempdir fixture repo setup.
        let mut cmd = Command::new("git");
        for (key, _) in std::env::vars() {
            if key.starts_with("GIT_") {
                cmd.env_remove(key);
            }
        }
        let mut child = cmd
            .current_dir(root)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("spawn git");
        let mut pipe = child.stdin.take().expect("git stdin");
        pipe.write_all(stdin.as_bytes()).expect("write git stdin");
        drop(pipe);
        assert!(child.wait().expect("wait git").success(), "git {args:?}");
    };
    let commits = vox_cli::freshness::EMBEDDED_BUILD_NUMBER
        .parse::<u64>()
        .expect("numeric build number: run this test from a git checkout")
        + 1;
    let history: String = (0..commits)
        .map(|_| "commit refs/heads/main\ncommitter t <t@vox.dev> 0 +0000\ndata 0\n\n")
        .collect();
    git(&["init", "-q", "-b", "main"], "");
    git(&["fast-import", "--quiet"], &history);
    std::fs::write(root.join("rustfmt.toml"), "edition = \"2024\"\n").expect("rustfmt.toml");
    std::fs::write(root.join("new.rs"), rs_source).expect("new.rs");
    git(&["add", "-A"], "");

    // The env lefthook.yml sets for the hook.
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["ci", "pre-push"])
        .current_dir(root)
        .env("VOX_REPO_ROOT", root)
        .env("VOX_PREPUSH_BASE", "HEAD")
        .env("VOX_SKIP_FRESHNESS_CHECK", "1")
        .env("VOX_AUTO_HEAL", "1")
        .env_remove("CI")
        .env_remove("GITHUB_ACTIONS")
        .env_remove("VOX_PRE_PUSH_CI")
        .env_remove("VOX_PRE_PUSH_REFS")
        .output()
        .expect("spawn vox");
    let after = std::fs::read_to_string(root.join("new.rs")).expect("read new.rs");
    (out, after)
}

#[test]
fn stale_binary_skips_checks_built_into_it() {
    let (out, _) = stale_pre_push("fn main() {}\n");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "stdout: {stdout}\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("SKIPPED"), "must say so:\n{stdout}");
    assert!(!stdout.contains("ssot-drift\n"), "ran:\n{stdout}");
}

#[test]
fn stale_binary_reports_unformatted_rust_but_does_not_rewrite_it() {
    let source = "fn main( ) {}\n";
    let (out, after) = stale_pre_push(source);
    assert!(!out.status.success(), "unformatted Rust must still fail");
    assert_eq!(after, source, "a stale binary must not rewrite files");
}
