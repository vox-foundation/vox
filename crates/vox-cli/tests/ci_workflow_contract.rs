//! Regression: GitHub Actions CI must stay on `vox ci` / `cargo run -p vox-cli` guards
//! (hybrid migration — do not reintroduce Python doc-inventory or raw bash matrices).

#[test]
fn github_ci_doc_inventory_is_rust() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/nightly.yml"
    ));
    assert!(
        yml.contains("ci command-compliance") || yml.contains("ci ssot-drift"),
        "ci.yml should run `vox ci command-compliance` or `vox ci ssot-drift` (bundles command-compliance via run_ssot_drift)"
    );
    assert!(
        yml.contains("ci doc-inventory verify"),
        "ci.yml should verify inventory via `vox ci doc-inventory verify`"
    );
    assert!(
        !yml.contains("verify_doc_inventory_fresh.py"),
        "retired Python doc-inventory verifier must not return to ci.yml"
    );
}

#[test]
fn github_ci_populi_gate_is_unified() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/nightly.yml"
    ));
    assert!(
        yml.contains("ci mens-gate --profile ci_full"),
        "ci.yml should run a single Mens gate profile (ci_full)"
    );
    assert!(
        !yml.contains("populi_release_gate.sh"),
        "do not call populi_release_gate.sh from CI; use `vox ci mens-gate`"
    );
}

#[test]
fn github_ci_no_duplicate_mens_populi_gate_tests_after_manifest() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/nightly.yml"
    ));
    if yml.contains("ci mens-gate --profile ci_full") {
        assert!(
            !yml.contains("--test qwen35_native_parity"),
            "qwen35_native_parity is in scripts/populi/gates.yaml (ci_full); do not re-invoke in ci.yml"
        );
        assert!(
            !yml.contains("qwen35_linear_attention_forward_and_cache_progression"),
            "qwen35_linear_attention tests are in gates.yaml (ci_full); do not duplicate in ci.yml"
        );
    }
}

#[test]
fn github_ci_runs_llvm_cov_and_coverage_gates() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/nightly.yml"
    ));
    assert!(
        yml.contains("cargo llvm-cov nextest --workspace"),
        "ci.yml should run workspace tests under cargo-llvm-cov nextest (do not pass a bare `run` — it becomes a test filter)"
    );
    assert!(
        yml.contains("ci coverage-gates") && yml.contains("--mode enforce"),
        "ci.yml should run `vox ci coverage-gates --mode enforce` after llvm-cov JSON summary"
    );
    assert!(
        yml.contains("llvm-tools-preview"),
        "ci.yml Rust toolchain should include llvm-tools-preview for cargo-llvm-cov"
    );
}

#[test]
fn linux_ci_runs_workspace_tests_and_windows_stack_wrappers_stay_cfg_gated() {
    let ci = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/nightly.yml"
    ));
    assert!(
        ci.contains("cargo llvm-cov nextest --workspace")
            && ci.contains("cargo nextest run --workspace"),
        "Linux CI should execute the workspace test suite, including vox-cli integration tests"
    );

    let root_parsing = include_str!("vox_cli_root_parsing.rs");
    let catalog = include_str!("command_catalog_paths_baseline.rs");
    for source in [root_parsing, catalog] {
        assert!(
            source.contains("#[cfg(windows)]") && source.contains("#[cfg(not(windows))]"),
            "large-stack test helpers must remain Windows-only with direct non-Windows execution"
        );
    }
}

#[test]
fn nightly_runs_compile_suite_workspace_smoke() {
    // These smokes live in nightly.yml: three release builds do not fit the
    // 30-min cap of PR jobs.
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/nightly.yml"
    ));
    assert!(
        yml.contains("examples/compile-suite"),
        "nightly.yml should run from examples/compile-suite"
    );
    assert!(
        yml.contains("compile --workspace --target native-binary"),
        "nightly.yml should smoke `vox compile --workspace --target native-binary`"
    );
    assert!(
        yml.contains("compile --target desktop"),
        "nightly.yml should smoke desktop Tauri codegen via `vox compile --target desktop`"
    );
}

#[test]
fn command_registry_has_ci_retirement_audit() {
    let reg = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../contracts/cli/command-registry.yaml"
    ));
    assert!(
        reg.contains("retirement-audit"),
        "command-registry should list `vox ci retirement-audit`"
    );
}

#[test]
fn ci_pipeline_parity_subcommand_is_wired() {
    use clap::Subcommand;
    use vox_cli::commands::ci::CiCmd;
    assert!(
        CiCmd::has_subcommand("pipeline-parity"),
        "CiCmd should expose pipeline-parity"
    );
}

#[test]
fn packaging_ssot_matches_workspace_compile_behavior() {
    let doc = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/src/architecture/vox-application-packaging-ssot-2026.md"
    ));
    assert!(
        doc.contains("builds every member package with the requested `--target`"),
        "packaging SSOT should match compile.rs workspace behavior"
    );
    assert!(
        !doc.contains("whose `[bundle]` / inferred target matches"),
        "packaging SSOT must not promise target filtering that compile.rs does not implement"
    );
}

#[test]
fn packaging_ssot_documents_compile_matrix_locked_windows_fallback() {
    let doc = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/src/architecture/vox-application-packaging-ssot-2026.md"
    ));
    assert!(
        doc.contains("run from the built `vox.exe`") && doc.contains("cargo run fails to relink"),
        "packaging SSOT should document the locked-Windows-binary compile-matrix fallback"
    );
}

#[test]
fn ml_workflow_grammar_drift_and_eval_stay_native() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/ml_data_extraction.yml"
    ));
    assert!(
        yml.contains("ci grammar-drift") && yml.contains("--emit github"),
        "ml_data_extraction.yml should detect grammar drift via `vox ci grammar-drift`"
    );
    assert!(
        yml.contains("corpus eval") && yml.contains("--print-summary"),
        "ml_data_extraction.yml should summarize eval via `vox corpus eval --print-summary`"
    );
    assert!(
        !yml.contains("python3 -c"),
        "do not use inline Python in ml_data_extraction.yml; use Vox/Rust CLI output"
    );
}

#[test]
fn vox_ml_cli_cargo_toml_libc_is_target_gated() {
    // Regression guard for the original Linux build break: `libc` must only
    // appear under `[target.'cfg(unix)'.dependencies]`, never as a bare
    // top-level `[dependencies]` entry. If someone reverts the target-gate or
    // re-adds a bare `libc` dep, this test catches it on Linux.
    let cargo_toml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/vox-ml-cli/Cargo.toml"
    ));

    // (a) The cfg(unix)-gated section must include libc.
    assert!(
        cargo_toml.contains("[target.'cfg(unix)'.dependencies]") && {
            // Find the cfg(unix) section and verify libc appears after it.
            let after_unix = cargo_toml
                .find("[target.'cfg(unix)'.dependencies]")
                .map(|pos| &cargo_toml[pos..])
                .unwrap_or("");
            // libc must appear before the next section header (or end of file).
            let section_end = after_unix[1..]
                .find("\n[")
                .map(|p| p + 1)
                .unwrap_or(after_unix.len());
            after_unix[..section_end].contains("libc")
        },
        "vox-ml-cli Cargo.toml must declare libc under [target.'cfg(unix)'.dependencies]"
    );

    // (b) libc must NOT appear in the top-level [dependencies] section.
    let deps_section_start = cargo_toml.find("\n[dependencies]");
    if let Some(start) = deps_section_start {
        let after_deps = &cargo_toml[start..];
        // Narrow to just this section (up to the next `[` header).
        let section_end = after_deps[1..]
            .find("\n[")
            .map(|p| p + 1)
            .unwrap_or(after_deps.len());
        let deps_body = &after_deps[..section_end];
        assert!(
            !deps_body.contains("\nlibc"),
            "vox-ml-cli must NOT have a bare `libc` entry in [dependencies]; it must be target-gated"
        );
    }
}

#[test]
fn check_targets_declares_pr_scope() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../contracts/ci/check-targets.v1.yaml"
    ));
    assert!(
        yml.contains("pr_scope:"),
        "check-targets.v1.yaml must document pr_scope for selective CI"
    );
    for scope in ["affected", "merge_only", "nightly", "path"] {
        assert!(
            yml.contains(&format!("pr_scope: {scope}")),
            "check-targets must include pr_scope: {scope}"
        );
    }
}

/// Playwright ends its `webServer` by killing that process's group. `pnpm run dev`
/// starts `vite` in a *different* group, so the kill orphans it; the orphan keeps
/// the inherited stdio pipes open and Playwright then waits on them forever -- the
/// `ui` leg sat at "Terminating the WebServer" until the 30-min cap on the hosted
/// runner. Launch vite directly so it is in the group Playwright kills.
#[test]
fn playwright_web_server_is_not_started_through_pnpm() {
    let cfg = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../vox-gui/ui/playwright.config.ts"
    ));
    let command = cfg
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("command:"))
        .expect("playwright.config.ts webServer.command");
    assert!(
        !command.contains("pnpm") && !command.contains("npm ") && !command.contains("npx"),
        "webServer.command must not go through a package-manager wrapper: {command}"
    );
    assert!(
        command.contains("vite"),
        "webServer.command must run vite: {command}"
    );
}

#[test]
fn ci_gate_is_hosted_capped_and_owns_required_context() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/ci.yml"
    ));
    assert!(yml.contains("name: Check, Build, and Test (Rust)"));
    assert!(yml.contains("runs-on: ubuntu-latest"));
    assert!(yml.contains("runs-on: windows-latest"));
    assert!(yml.contains("timeout-minutes: 30"));
    assert!(!yml.contains("self-hosted"));
    assert!(
        yml.contains("sed 's/-p vox-gui//g'"),
        "affected args must never build vox-gui"
    );
    assert!(
        yml.contains("cargo deny check licenses bans sources"),
        "no date-dependent advisories in the required leg"
    );
    assert!(
        yml.contains("RUSTDOCFLAGS"),
        "toolchain bumps must run rustdoc -D warnings in the required leg"
    );
    assert!(
        yml.contains("playwright test --project=chromium"),
        "UI changes must pass Playwright before merge"
    );
}

#[test]
fn ci_gate_job_runs_unconditionally() {
    // R2: `if: ${{ !cancelled() }}` still SKIPS `gate` on a cancelled run, and a
    // skipped check-run satisfies the required-context match (see
    // crates/vox-cli-ci/src/required_context_guard.rs module doc). `if: always()`
    // is the only spelling that runs `gate` (and therefore its own explicit
    // success checks) on every outcome, including cancellation.
    // `one_build::gate_*` runs the script itself.
    let yml = include_str!("../../../.github/workflows/ci.yml");
    let doc: serde_yaml::Value = serde_yaml::from_str(yml).unwrap();
    assert_eq!(doc["jobs"]["gate"]["if"].as_str(), Some("always()"));
}

/// The quarantine (issue #569) applies to the PR gate only: the gate's shards run
/// `--profile ci-gate`, while nightly's full run keeps `--profile ci` so the
/// quarantined tests stay visible. Swapping either profile would either re-redden
/// every full-run PR or silently hide the quarantined failures everywhere.
#[test]
fn quarantine_is_gate_only_and_nightly_still_runs_everything() {
    let ci = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/ci.yml"
    ));
    let nightly = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/nightly.yml"
    ));
    let nextest = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.config/nextest.toml"
    ));
    assert!(
        ci.contains("cargo nextest run $SHARD_P_ARGS --profile ci-gate --locked --no-tests=pass"),
        "gate shards must use the ci-gate profile"
    );
    assert!(
        !nightly.contains("--profile ci-gate"),
        "nightly must not use the quarantining profile"
    );
    assert!(
        nightly.contains("cargo llvm-cov nextest --workspace --exclude vox-gui --profile ci"),
        "nightly must execute the whole suite under the ci profile (the llvm-cov run)"
    );
    assert!(
        nextest.contains("[profile.ci-gate]") && nextest.contains("issues/569"),
        "ci-gate must exist and point at its tracking issue"
    );
}

/// Tests that run a nested `cargo build` take minutes apiece: they must run one at a
/// time (the `nested-cargo` test group, with a long per-test timeout) and stay out of the
/// PR gate. The group's filter and the ci-gate exclusion are two copies of one
/// expression; a test that compiles generated crates but escapes the filter runs in the
/// gate's parallel shards and times out.
#[test]
fn nested_cargo_tests_are_grouped_and_excluded_from_the_gate() {
    let nextest = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.config/nextest.toml"
    ));
    let group_filter = nextest
        .split("test-group = 'nested-cargo'")
        .next()
        .and_then(|before| before.rsplit("filter = '").next())
        .and_then(|rest| rest.split('\'').next())
        .expect("a [[profile.default.overrides]] entry must assign the nested-cargo group");
    let gate = nextest
        .split("[profile.ci-gate]")
        .nth(1)
        .expect("ci-gate profile");
    assert!(
        gate.contains(group_filter),
        "ci-gate must exclude exactly the nested-cargo filter:\n{group_filter}"
    );
    // Drives every rust-script ladder fixture through a nested cargo compile.
    assert!(
        group_filter.contains("test(=ladder_contract_drives_each_fixture_target)"),
        "the ladder contract test compiles fixtures and must be in the nested-cargo group"
    );
    let override_block = nextest
        .split("test-group = 'nested-cargo'")
        .nth(1)
        .and_then(|after| after.split("\n\n").next())
        .unwrap_or_default();
    assert!(
        override_block.contains("slow-timeout"),
        "nested-cargo tests need their own slow-timeout; the default 60s x 3 kills a cold compile"
    );
}

/// The full-workspace suite's execution alone is ~21 min on a 4-core hosted
/// runner, so it cannot share a 30-min job with the vox build and clippy.
#[test]
fn ci_tests_are_sharded_out_of_the_linux_leg() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/ci.yml"
    ));
    assert!(
        yml.contains("shard: ${{ fromJSON(needs.build.outputs.shard_list) }}"),
        "tests job must shard over the planned groups"
    );
    assert!(
        yml.contains("--shards 5 --exclude vox-gui"),
        "build must plan crate-level shards (each shard compiles only its own crates)"
    );
    assert!(
        yml.contains("needs.build.outputs[format('shard_{0}_p_args', matrix.shard)]"),
        "each shard must run only its own group's crates"
    );
    let linux = yml
        .split("\n  tests:\n")
        .next()
        .expect("build and linux precede tests");
    assert!(
        !linux.contains("cargo nextest run"),
        "the linux leg must not also run nextest (that is what blew the 30-min cap)"
    );
}

/// A checkout whose download stalls must give up, so `actions/checkout` can retry it.
/// This does not catch every stall: see `ci_checkout_is_bounded_and_retried`.
#[test]
fn ci_checkout_gives_up_on_a_stalled_download() {
    let ci: serde_yaml::Value = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/ci.yml"
    )))
    .unwrap();
    let env = |key: &str| {
        ci["env"][key]
            .as_str()
            .unwrap_or_else(|| panic!("ci.yml must set `{key}` as a string in its top-level env"))
    };
    let limit = env("GIT_HTTP_LOW_SPEED_LIMIT");
    let secs: u64 = env("GIT_HTTP_LOW_SPEED_TIME").parse().unwrap();
    // checkout tries three times, so all three must fit well inside a job.
    assert!((30..=120).contains(&secs), "stall limit is {secs}s");

    // Real git against a server that accepts the connection and never answers.
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/x.git", server.local_addr().unwrap());
    // vox-arch-check: allow git-exec (no repository; GitExec cannot pass these variables)
    let out = std::process::Command::new("git")
        .args(["ls-remote", &url])
        .env("GIT_HTTP_LOW_SPEED_LIMIT", limit)
        .env("GIT_HTTP_LOW_SPEED_TIME", "1")
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("too slow"),
        "git did not give up on the stalled download: {err}"
    );
}

/// Every checkout that could hold a job until its own limit, or that is not retried.
fn checkout_violations(file: &str, yml: &str) -> Vec<String> {
    let doc: serde_yaml::Value =
        serde_yaml::from_str(yml).unwrap_or_else(|e| panic!("{file} must parse as YAML: {e}"));
    let is_checkout = |s: &serde_yaml::Value| {
        s["uses"]
            .as_str()
            .is_some_and(|u| u.starts_with("actions/checkout@"))
    };
    let mut out = Vec::new();
    for (job, body) in doc["jobs"].as_mapping().unwrap() {
        let job = format!("{file}/{}", job.as_str().unwrap());
        // A job that calls a reusable workflow has no steps.
        let Some(steps) = body["steps"].as_sequence() else {
            continue;
        };
        let checkouts: Vec<usize> = (0..steps.len())
            .filter(|i| is_checkout(&steps[*i]))
            .collect();
        for i in &checkouts {
            if !steps[*i]["timeout-minutes"]
                .as_u64()
                .is_some_and(|m| m <= 3)
            {
                out.push(format!(
                    "{job}: checkout must have timeout-minutes of 3 or less"
                ));
            }
        }
        // Bounded but not retried. When a `changes` job fails, the job behind it runs anyway.
        // `ml-cuda-health` may not contain `continue-on-error`, which the retry needs.
        if [
            "ci.yml/changes",
            "mobile-eas-build.yml/changes",
            "nightly.yml/ml-cuda-health",
        ]
        .contains(&job.as_str())
        {
            continue;
        }
        for pair in checkouts.chunks(2) {
            let &[first, second] = pair else {
                out.push(format!("{job}: every checkout needs a retry"));
                continue;
            };
            let (a, b) = (&steps[first], &steps[second]);
            if second != first + 1 || a["uses"] != b["uses"] || a["with"] != b["with"] {
                out.push(format!(
                    "{job}: the retry must directly repeat the checkout"
                ));
            }
            if a["continue-on-error"].as_bool() != Some(true) {
                out.push(format!(
                    "{job}: a failed first checkout must reach the retry"
                ));
            }
            let on_failure = a["id"]
                .as_str()
                .map(|id| format!("steps.{id}.outcome == 'failure'"));
            if on_failure.is_none() || b["if"].as_str() != on_failure.as_deref() {
                out.push(format!(
                    "{job}: the retry must run when the first checkout failed"
                ));
            }
            // Otherwise the job would go on without the source.
            if !b["continue-on-error"].is_null() {
                out.push(format!("{job}: a failed retry must fail the job"));
            }
        }
    }
    out
}

/// On 2026-12-29 git's own stall limit was in force and a fetch still hung for 30 minutes, so the
/// step needs a limit that does not depend on git.
#[test]
fn ci_checkout_is_bounded_and_retried() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.github/workflows");
    let mut violations = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "yml" || e == "yaml") {
            let file = path.file_name().unwrap().to_string_lossy();
            violations.extend(checkout_violations(
                &file,
                &std::fs::read_to_string(&path).unwrap(),
            ));
        }
    }
    violations.sort();
    assert!(violations.is_empty(), "{}", violations.join("\n"));

    // The check itself must be able to fail.
    let yml = include_str!("../../../.github/workflows/ci.yml");
    let at = yml.find("id: checkout").unwrap();
    let retry = at + yml[at..].find("name: Retry actions/checkout").unwrap();
    for (from, to, start) in [
        ("timeout-minutes: 3", "timeout-minutes: 30", at),
        ("timeout-minutes: 3", "timeout-minutes: 30", retry),
        ("continue-on-error: true", "continue-on-error: false", at),
        ("outcome == 'failure'", "conclusion == 'failure'", retry),
        ("fetch-depth: 0", "fetch-depth: 1", retry),
        (
            "timeout-minutes: 3",
            "timeout-minutes: 3\n        continue-on-error: true",
            retry,
        ),
    ] {
        let broken = format!("{}{}", &yml[..start], yml[start..].replacen(from, to, 1));
        let found = checkout_violations("ci.yml", &broken);
        assert_eq!(found.len(), 1, "{from} -> {to}");
    }
}

#[test]
fn ci_linux_job_load_bearing_conditionals_are_present() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/ci.yml"
    ));
    assert!(
        yml.contains("if: needs.build.outputs.toolchain == 'true'"),
        "rustdoc -D warnings step must be gated on a detected toolchain bump"
    );
    assert!(
        yml.contains(r#"if [ -n "$P_ARGS" ] && [ "$TOOLCHAIN" != "true" ]; then"#),
        "tests must be planned off when a toolchain bump already spent the budget on rustdoc"
    );
    assert!(
        yml.contains(r"^crates/vox-gui/|^crates/vox-orchestrator/src/orch_daemon/mod\.rs$"),
        "the ui job's change-detection filter must include the orch_daemon/mod.rs alternative"
    );
}

#[test]
fn harness_eval_nightly_push_failure_is_not_silently_swallowed() {
    // G3: `git push ... || echo "::warning::...push skipped (non-fast-forward)"`
    // hid every rejection (fast-forward or otherwise) behind a warning that
    // looks the same as the benign race it claimed to be. The fixed step
    // retries against a rebase and hard-fails loud (`::error::` + exit 1) if
    // that doesn't resolve it.
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/harness-eval-nightly.yml"
    ));
    assert!(
        !yml.contains("push skipped (non-fast-forward)"),
        "harness-eval-nightly must not hide a rejected push behind a warning"
    );
}

#[test]
fn ssot_drift_includes_crate_graph_check() {
    let src = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/commands/ci/run_body_helpers/docs.rs"
    ));
    assert!(
        src.contains("affected_cmd::check_graph"),
        "ssot-drift bundle must call affected_cmd::check_graph"
    );
}

#[test]
fn vox_gui_is_tested_somewhere() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/ci.yml"
    ));
    let job = workflow_jobs(yml)
        .into_iter()
        .find(|(job, _)| *job == "gui-rust")
        .expect("gui-rust job")
        .1;
    // The whole suite, not one `--test` target.
    let full = job
        .find("cargo test -p vox-gui --locked\n")
        .expect("full vox-gui test suite");
    let sidecar = job
        .find("uses: ./.github/actions/stage-tauri-sidecars")
        .expect("sidecar staging step");
    assert!(full > sidecar, "tests need the staged sidecar");
}

#[test]
fn ml_cuda_health_is_hosted_compile_only_and_fail_closed() {
    let yml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/nightly.yml"
    ));
    let rest = yml
        .split_once("\n  ml-cuda-health:")
        .expect("nightly must define the ml-cuda-health job")
        .1;
    // Only this job: stop at the next top-level job key (two-space indent), or a later
    // job's text (e.g. a `save-if: false`) trips the fail-closed markers below.
    let job = &rest[..rest
        .match_indices("\n  ")
        .map(|(i, _)| i)
        .find(|&i| {
            rest[i + 3..]
                .chars()
                .next()
                .is_some_and(|c| c != ' ' && c != '#' && c != '\n')
        })
        .unwrap_or(rest.len())];

    assert!(job.contains("    name: ML CUDA dependency health"));
    assert!(
        job.contains("    runs-on: ubuntu-24.04") || job.contains("    runs-on: ubuntu-latest"),
        "ml-cuda-health must run on a pinned hosted Ubuntu runner"
    );
    assert!(job.contains("    timeout-minutes: 180"));
    assert!(job.contains("uses: Jimver/cuda-toolkit@v0.2.36"));
    assert!(job.contains(r#"cuda: "12.6.3""#));
    assert!(job.contains(r#"sub-packages: '["toolkit"]'"#));
    assert!(job.contains(r#"CUDA_COMPUTE_CAP: "80""#));
    assert!(job.contains("nvcc --version"));
    assert!(job.contains("cargo test --no-run -p vox-plugin-mens-candle-cuda --features cuda"));
    assert!(job.contains("cargo run -q -p vox-cli -- ci cuda-features"));
    assert!(job.contains("cargo run -q -p vox-cli -- ci cuda-release-build"));
    assert!(
        job.contains("compile-only") && job.contains("does not exercise a CUDA device"),
        "the job must not be presented as runtime GPU evidence"
    );

    for forbidden in [
        "continue-on-error",
        "VOX_CI_ALLOW_CUDA_SKIP",
        "--features cpu",
        "|| true",
        "if: false",
        "self-hosted",
    ] {
        assert!(
            !job.contains(forbidden),
            "ml-cuda-health must fail closed; found forbidden marker {forbidden}"
        );
    }
}

/// `(job key, job body)` for each job under a workflow's top-level `jobs:` map.
fn workflow_jobs(yml: &str) -> Vec<(&str, &str)> {
    let Some((_, jobs)) = yml.split_once("\njobs:\n") else {
        return Vec::new();
    };
    let mut starts = Vec::new();
    let mut offset = 0;
    for line in jobs.split_inclusive('\n') {
        if let Some(key) = line
            .strip_prefix("  ")
            .filter(|rest| rest.starts_with(|c: char| c.is_ascii_alphanumeric()))
            .and_then(|rest| rest.trim_end().strip_suffix(':'))
        {
            starts.push((key, offset));
        }
        offset += line.len();
    }
    starts
        .iter()
        .enumerate()
        .map(|(i, &(key, start))| {
            let end = starts.get(i + 1).map_or(jobs.len(), |&(_, s)| s);
            (key, &jobs[start..end])
        })
        .collect()
}

/// Byte offset of the first non-comment line in `job` that compiles vox-gui —
/// directly, via the `.cargo/config.toml` `gui-*` aliases, or through the
/// Tauri CLI / tauri-action. Compiling vox-gui runs its build.rs, which needs
/// every `bundle.externalBin` sidecar staged.
fn first_vox_gui_compile(job: &str) -> Option<usize> {
    let mut offset = 0;
    for line in job.split_inclusive('\n') {
        let code = line.trim_start();
        if !code.starts_with('#')
            && (code.contains("tauri-apps/tauri-action")
                || code.contains("cargo tauri build")
                || code.contains("cargo gui-")
                || (code.contains("cargo ") && code.contains("-p vox-gui")))
        {
            return Some(offset);
        }
        offset += line.len();
    }
    None
}

/// tauri.conf.json `bundle.externalBin` is the ONLY list of GUI sidecars. Every
/// job that compiles vox-gui must stage them through
/// `./.github/actions/stage-tauri-sidecars` (which reads that list) before the
/// compile. Hand-written per-workflow lists missed vox-ml-cli when it joined
/// externalBin (44c208048), and build.rs's nested-cargo autobuild of it
/// deadlocked `cargo tauri build --target` until the 3-hour cap.
#[test]
fn every_vox_gui_compile_stages_sidecars_from_tauri_conf() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let action =
        std::fs::read_to_string(root.join(".github/actions/stage-tauri-sidecars/action.yml"))
            .expect("read stage-tauri-sidecars action");
    assert!(
        action.contains("jq -r '.bundle.externalBin[]' \"$gui/tauri.conf.json\""),
        "the staging action must read the sidecar list from tauri.conf.json"
    );
    assert!(
        action.contains("cargo metadata"),
        "the staging action must derive each sidecar's owning package, not hard-code it"
    );
    assert!(
        action.contains("profile=dist") && action.contains("--profile \"$profile\""),
        "sidecars ship inside the bundle and must build with --profile dist"
    );
    for name in ["vox-cli", "vox-ml-cli", "for bin in"] {
        assert!(
            !action.contains(name),
            "the staging action must not hand-list sidecars; found `{name}`"
        );
    }

    let mut seen = Vec::new();
    for entry in std::fs::read_dir(root.join(".github/workflows")).expect("read workflows") {
        let path = entry.expect("dir entry").path();
        if !matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("yml" | "yaml")
        ) {
            continue;
        }
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let yml = std::fs::read_to_string(&path).expect("read workflow");
        for (job, body) in workflow_jobs(&yml) {
            let Some(compile) = first_vox_gui_compile(body) else {
                continue;
            };
            let stage = body.find("uses: ./.github/actions/stage-tauri-sidecars");
            assert!(
                stage.is_some_and(|s| s < compile),
                "{file} job `{job}` compiles vox-gui without first staging its sidecars via \
                 `uses: ./.github/actions/stage-tauri-sidecars` (do not hand-copy a sidecar list)"
            );
            seen.push(format!("{file}:{job}"));
        }
    }
    // Detector self-check: the known GUI jobs must be found, or a scanner bug
    // would let this test pass vacuously.
    for known in [
        "release-gui.yml:build-tauri",
        "nightly-artifacts.yml:build-gui",
        "ci.yml:gui-rust",
        "nightly.yml:gui-orchestrator-relaunch-smoke",
    ] {
        assert!(
            seen.iter().any(|s| s == known),
            "expected {known} to be detected as a vox-gui compile; saw {seen:?}"
        );
    }
}

fn yaml_on_mapping(doc: &serde_yaml::Value) -> &serde_yaml::Mapping {
    let map = doc.as_mapping().expect("workflow root must be a mapping");
    map.get(serde_yaml::Value::String("on".into()))
        .or_else(|| map.get(serde_yaml::Value::Bool(true)))
        .and_then(serde_yaml::Value::as_mapping)
        .expect("workflow `on:` must be a mapping")
}

#[test]
fn docs_drift_refresh_opens_draft_pr_only() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let wf_path = root.join(".github/workflows/docs-drift-refresh.yml");
    let yml = std::fs::read_to_string(&wf_path)
        .unwrap_or_else(|e| panic!("read docs-drift-refresh.yml: {e}"));

    let doc: serde_yaml::Value =
        serde_yaml::from_str(&yml).expect("docs-drift-refresh.yml must parse as YAML");
    assert_eq!(
        doc["name"].as_str(),
        Some("Docs Drift Refresh"),
        "docs-drift-refresh.yml must keep stable workflow name for nightly-report.yml"
    );

    let on_map = yaml_on_mapping(&doc);
    let trigger_names: Vec<&str> = on_map
        .keys()
        .filter_map(serde_yaml::Value::as_str)
        .collect();
    assert!(
        !trigger_names.contains(&"push")
            && !trigger_names.contains(&"pull_request")
            && !trigger_names.contains(&"pull_request_target"),
        "docs-drift-refresh.yml must NEVER trigger on push, pull_request, or pull_request_target; got {trigger_names:?}"
    );
    assert_eq!(
        trigger_names.len(),
        2,
        "docs-drift-refresh.yml must trigger strictly on schedule + workflow_dispatch; got {trigger_names:?}"
    );
    let schedule = on_map
        .get(serde_yaml::Value::String("schedule".into()))
        .and_then(serde_yaml::Value::as_sequence)
        .expect("docs-drift-refresh.yml must define on.schedule");
    assert!(
        schedule
            .iter()
            .any(|item| item["cron"].as_str() == Some("23 4 * * *")),
        "docs-drift-refresh.yml must run daily at cron '23 4 * * *'"
    );
    assert!(
        on_map.contains_key(serde_yaml::Value::String("workflow_dispatch".into())),
        "docs-drift-refresh.yml must support workflow_dispatch"
    );

    assert_eq!(
        doc["concurrency"]["group"].as_str(),
        Some("docs-drift-refresh-single-writer"),
        "docs-drift-refresh.yml must use dedicated single-writer concurrency group"
    );
    assert_eq!(
        doc["concurrency"]["cancel-in-progress"].as_bool(),
        Some(true),
        "docs-drift-refresh.yml must set concurrency.cancel-in-progress: true"
    );
    assert_eq!(
        doc["permissions"]["contents"].as_str(),
        Some("read"),
        "top-level permissions.contents must be read"
    );

    let job = &doc["jobs"]["refresh-drift-reports"];
    assert_eq!(
        job["timeout-minutes"].as_u64(),
        Some(30),
        "refresh-drift-reports must set timeout-minutes: 30"
    );
    assert_eq!(
        job["concurrency"]["group"].as_str(),
        Some("openwiki-bot-draft-pr-writer"),
        "refresh-drift-reports must serialize PR writes via job-level openwiki-bot-draft-pr-writer"
    );
    assert_eq!(
        job["concurrency"]["cancel-in-progress"].as_bool(),
        Some(false),
        "refresh-drift-reports job concurrency must set cancel-in-progress: false"
    );
    assert_eq!(
        job["permissions"]["contents"].as_str(),
        Some("write"),
        "refresh-drift-reports requires contents: write"
    );
    assert_eq!(
        job["permissions"]["pull-requests"].as_str(),
        Some("write"),
        "refresh-drift-reports requires pull-requests: write"
    );

    let steps = job["steps"]
        .as_sequence()
        .expect("refresh-drift-reports steps must be a sequence");
    let checkout_steps: Vec<&serde_yaml::Value> = steps
        .iter()
        .filter(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("actions/checkout@"))
        })
        .collect();
    assert!(
        !checkout_steps.is_empty(),
        "refresh-drift-reports must have an actions/checkout step"
    );
    for step in checkout_steps {
        assert_eq!(
            step["uses"].as_str(),
            Some("actions/checkout@9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0"),
            "docs-drift-refresh.yml must pin immutable actions/checkout SHA"
        );
        assert_eq!(
            step["with"]["ref"].as_str(),
            Some("${{ github.sha }}"),
            "docs-drift-refresh.yml checkout must pin ref: ${{{{ github.sha }}}}"
        );
        assert_eq!(
            step["with"]["fetch-depth"].as_u64(),
            Some(0),
            "docs-drift-refresh.yml checkout must use fetch-depth: 0"
        );
        assert_eq!(
            step["with"]["persist-credentials"].as_bool(),
            Some(false),
            "docs-drift-refresh.yml checkout must set persist-credentials: false"
        );
    }

    // Ordering: capture PREV_LEDGER_HEAD and run wiki-sync --since-commit before --update-ledger.
    let prev_head_pos = yml
        .find("PREV_LEDGER_HEAD")
        .expect("docs-drift-refresh.yml must capture PREV_LEDGER_HEAD from ledger.v1.json");
    let update_ledger_pos = yml
        .find("audit docs --update-ledger --write-findings")
        .expect("docs-drift-refresh.yml must run audit docs --update-ledger --write-findings");
    assert!(
        prev_head_pos < update_ledger_pos,
        "docs-drift-refresh.yml must read PREV_LEDGER_HEAD before running --update-ledger"
    );
    let wiki_sync_pos = yml
        .find("ci wiki-sync --write")
        .expect("docs-drift-refresh.yml must run ci wiki-sync --write");
    assert!(
        wiki_sync_pos < update_ledger_pos,
        "docs-drift-refresh.yml must run ci wiki-sync --write before --update-ledger"
    );
    assert!(
        yml.contains("--since-commit"),
        "docs-drift-refresh.yml must pass --since-commit to ci wiki-sync --write"
    );
    assert!(
        yml.contains("ci test-inventory --output contracts/reports/test-inventory.v1.json"),
        "docs-drift-refresh.yml must refresh contracts/reports/test-inventory.v1.json"
    );
    assert!(
        yml.contains("ci llms-verified --write"),
        "docs-drift-refresh.yml must sync curated llms.txt via ci llms-verified --write"
    );
    assert!(
        !yml.contains("docs-reality"),
        "docs-drift-refresh.yml must NOT contain retired subcommand docs-reality"
    );
    assert!(
        yml.contains("scripts/lychee-triage.vox"),
        "docs-drift-refresh.yml must run scripts/lychee-triage.vox"
    );

    // Single-writer separation from docs-self-heal.yml (CI-01 / DOUBT-RECONCILIATION C4).
    for forbidden in [
        "bot-metrics.v1.json",
        "llm-verify-cache.v1.json",
        "head:bot/doc",
    ] {
        assert!(
            !yml.contains(forbidden),
            "docs-drift-refresh.yml must NOT contain `{forbidden}` (owned by docs-self-heal.yml)"
        );
    }

    // Stages .md and .mdx docs while excluding docs/src/archive/ without PCRE.
    assert!(
        yml.contains(r"\.mdx?$")
            || yml.contains(r"\.(md|mdx)$")
            || yml.contains(r"\.[mM][dD]([xX])?$"),
        "docs-drift-refresh.yml must stage both .md and .mdx docs"
    );
    assert!(
        yml.contains("docs\\/src\\/archive\\/") || yml.contains("docs/src/archive/"),
        "docs-drift-refresh.yml must explicitly exclude docs/src/archive/ from staged paths"
    );
    assert!(
        !yml.contains("(?!"),
        "docs-drift-refresh.yml must not use PCRE negative lookahead inside POSIX grep/awk"
    );

    // Deterministic merge-queue lane + isolated .lycheeignore draft PR lane + token docs.
    assert!(
        yml.contains("SSOT_AUTOREGEN_TOKEN")
            && yml.contains("HAS_PAT")
            && yml.contains("gh pr merge")
            && yml.contains("--auto --squash")
            && yml.contains("--draft"),
        "docs-drift-refresh.yml must enqueue bot/docs-drift-refresh via SSOT_AUTOREGEN_TOKEN (--auto --squash) with --draft fallback"
    );
    assert!(
        yml.contains("bot/docs-drift-refresh") && yml.contains("bot/docs-lychee-triage"),
        "docs-drift-refresh.yml must separate bot/docs-drift-refresh from bot/docs-lychee-triage"
    );
    assert!(
        !yml.contains("|| git push --force") && !yml.contains("git push --force "),
        "docs-drift-refresh.yml must NEVER fall back to blind `git push --force`"
    );
    assert!(
        !yml.contains("x-access-token:${GH_TOKEN}@"),
        "docs-drift-refresh.yml must NOT embed GH_TOKEN in git remote URL argv"
    );
    assert!(
        yml.contains("'docs/src/**/*.mdx'"),
        "docs-drift-refresh.yml lychee args must cover docs/src/**/*.mdx alongside .md"
    );
    let land_step_run = steps
        .iter()
        .find(|s| {
            s["name"].as_str()
                == Some(
                    "Land deterministic refresh via merge queue and isolate .lycheeignore draft PR",
                )
        })
        .and_then(|s| s["run"].as_str())
        .expect("docs-drift-refresh.yml must define Land deterministic refresh step");
    let (lane1_drift, lanes_2_and_3) = land_step_run
        .split_once("triage_branch=\"bot/docs-lychee-triage\"")
        .expect("land step must separate Lane 1 (bot/docs-drift-refresh) from Lane 2 (bot/docs-lychee-triage)");
    assert!(
        !lanes_2_and_3.contains("gh pr merge") && !lanes_2_and_3.contains("--auto"),
        "bot/docs-lychee-triage and bot/docs-corpus-triage lanes must NEVER call `gh pr merge` or `--auto`"
    );
    assert!(
        yml.contains("bot/docs-corpus-triage")
            && yml.contains("--triage-lifecycle --min-age-days 45 --apply")
            && yml.contains("DEFAULT_GH_TOKEN")
            && yml.contains("expected_corpus_sha")
            && lanes_2_and_3.contains("isDraft")
            && lanes_2_and_3.contains("--draft")
            && lanes_2_and_3.contains("-ge 3")
            && lanes_2_and_3.contains("chore(docs): propose aged corpus lifecycle demotions"),
        "docs-drift-refresh.yml must enforce Lane 3 (bot/docs-corpus-triage) with --min-age-days 45, DEFAULT_GH_TOKEN, --draft, isDraft non-draft refusal, and global Draft PR cap (< 3)"
    );
    let (_, after_has_pat) = lane1_drift
        .split_once("if [ \"$HAS_PAT\" = \"true\" ]; then")
        .expect("Lane 1 must branch on HAS_PAT == true");
    let (pat_branch, fallback_branch) = after_has_pat
        .split_once("\n  else\n")
        .expect("Lane 1 HAS_PAT branch must have an else fallback");
    assert!(
        pat_branch.contains("gh pr merge") && pat_branch.contains("--auto --squash"),
        "gh pr merge --auto --squash must appear inside the bot/docs-drift-refresh HAS_PAT == true branch"
    );
    assert!(
        !fallback_branch.contains("gh pr merge") && !fallback_branch.contains("--auto"),
        "Lane 1 GITHUB_TOKEN fallback branch must NOT call `gh pr merge` or `--auto`"
    );
    assert!(
        yml.contains("GITHUB_TOKEN") && yml.to_ascii_lowercase().contains("loop"),
        "docs-drift-refresh.yml must document GITHUB_TOKEN push behavior and loop prevention"
    );
    for allowed in [
        "contracts/reports/docs-freshness/ledger.v1.json",
        "contracts/reports/docs-freshness/findings.v1.json",
        "contracts/reports/docs-freshness/metrics.v1.json",
        "contracts/reports/docs-freshness/external-links.v1.json",
        "contracts/reports/test-inventory.v1.json",
        "docs/src/.well-known/llms.txt",
        ".lycheeignore",
    ] {
        assert!(
            yml.contains(allowed),
            "docs-drift-refresh.yml allowlist missing `{allowed}`"
        );
    }

    // Verify docs-deploy.yml watches ledger.v1.json specifically without wildcard churn.
    let deploy_yml = std::fs::read_to_string(root.join(".github/workflows/docs-deploy.yml"))
        .expect("read docs-deploy.yml");
    let deploy_doc: serde_yaml::Value =
        serde_yaml::from_str(&deploy_yml).expect("docs-deploy.yml must parse as YAML");
    let deploy_on = yaml_on_mapping(&deploy_doc);
    let push_paths: Vec<&str> = deploy_on
        .get(serde_yaml::Value::String("push".into()))
        .and_then(|p| p["paths"].as_sequence())
        .expect("docs-deploy.yml on.push.paths must be a sequence")
        .iter()
        .filter_map(serde_yaml::Value::as_str)
        .collect();
    assert!(
        push_paths.contains(&"contracts/reports/docs-freshness/ledger.v1.json"),
        "docs-deploy.yml on.push.paths must watch contracts/reports/docs-freshness/ledger.v1.json"
    );
    assert!(
        !push_paths.contains(&"contracts/reports/docs-freshness/**"),
        "docs-deploy.yml on.push.paths must NOT watch wildcard contracts/reports/docs-freshness/**"
    );

    // Every non-local `uses:` in docs-drift-refresh.yml and docs-deploy.yml
    // must be pinned to a 40-char lowercase hex commit SHA (T-722-10).
    for (name, wf_src) in [
        ("docs-drift-refresh.yml", &yml),
        ("docs-deploy.yml", &deploy_yml),
    ] {
        let wf_doc: serde_yaml::Value =
            serde_yaml::from_str(wf_src).unwrap_or_else(|e| panic!("parse {name}: {e}"));
        let jobs = wf_doc["jobs"].as_mapping().unwrap();
        for (job_key, job_val) in jobs {
            let Some(steps) = job_val["steps"].as_sequence() else {
                continue;
            };
            for step in steps {
                if let Some(uses) = step["uses"].as_str() {
                    if uses.starts_with("./") {
                        continue;
                    }
                    let (_, ref_part) = uses
                        .split_once('@')
                        .unwrap_or_else(|| panic!("{name}/{job_key:?} uses missing @ref: {uses}"));
                    assert!(
                        ref_part.len() == 40 && ref_part.bytes().all(|b| b.is_ascii_hexdigit()),
                        "{name}/{job_key:?} must pin full 40-char SHA, got `{uses}`"
                    );
                    if uses.starts_with("actions/checkout@") {
                        assert_eq!(
                            step["with"]["persist-credentials"].as_bool(),
                            Some(false),
                            "{name}/{job_key:?} actions/checkout must set persist-credentials: false"
                        );
                    }
                }
            }
        }
    }

    let nightly_report = std::fs::read_to_string(root.join(".github/workflows/nightly-report.yml"))
        .expect("read nightly-report.yml");
    assert!(
        nightly_report.contains("- Docs Drift Refresh"),
        "nightly-report.yml must watch Docs Drift Refresh"
    );
    assert!(
        !nightly_report.contains("- Docs Link Checker"),
        "nightly-report.yml must remove retired Docs Link Checker"
    );
}

#[test]
fn link_checker_retired() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        !root.join(".github/workflows/link_checker.yml").exists(),
        ".github/workflows/link_checker.yml was replaced by docs-drift-refresh.yml and must stay deleted"
    );
}

#[test]
fn self_heal_has_no_write_job() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let yml = std::fs::read_to_string(root.join(".github/workflows/docs-self-heal.yml"))
        .expect("read docs-self-heal.yml");
    assert!(
        !yml.contains("stage-draft-prs"),
        "docs-self-heal.yml must not contain placeholder stage-draft-prs write job"
    );
    assert!(
        !yml.contains("pr merge") && !yml.contains("--auto"),
        "docs-self-heal.yml must NEVER auto-merge or call `gh pr merge` / `--auto`"
    );

    let doc: serde_yaml::Value =
        serde_yaml::from_str(&yml).expect("docs-self-heal.yml must parse as YAML");
    assert_eq!(
        doc["name"].as_str(),
        Some("Docs Self-Heal"),
        "docs-self-heal.yml must keep stable workflow name for nightly-report.yml"
    );

    let on_map = yaml_on_mapping(&doc);
    let trigger_names: Vec<&str> = on_map
        .keys()
        .filter_map(serde_yaml::Value::as_str)
        .collect();
    assert!(
        trigger_names.contains(&"schedule") && trigger_names.contains(&"workflow_dispatch"),
        "docs-self-heal.yml must trigger on schedule and workflow_dispatch"
    );
    assert!(
        !trigger_names.contains(&"pull_request") && !trigger_names.contains(&"pull_request_target"),
        "docs-self-heal.yml must NEVER trigger on pull_request or pull_request_target"
    );
    assert_eq!(
        trigger_names.len(),
        2,
        "docs-self-heal.yml must trigger strictly on schedule + workflow_dispatch; got {trigger_names:?}"
    );
    let schedule = on_map
        .get(serde_yaml::Value::String("schedule".into()))
        .and_then(serde_yaml::Value::as_sequence)
        .expect("docs-self-heal.yml schedule must be a sequence");
    assert!(
        schedule
            .iter()
            .any(|item| item["cron"].as_str() == Some("15 5 * * *")),
        "docs-self-heal.yml must run daily at cron '15 5 * * *'"
    );

    assert_eq!(
        doc["concurrency"]["group"].as_str(),
        Some("docs-self-heal-single-writer"),
        "docs-self-heal.yml must use dedicated single-writer concurrency group"
    );
    assert_eq!(
        doc["concurrency"]["cancel-in-progress"].as_bool(),
        Some(true),
        "docs-self-heal.yml must set concurrency.cancel-in-progress: true"
    );
    assert_eq!(
        doc["permissions"]["contents"].as_str(),
        Some("read"),
        "docs-self-heal.yml top-level permissions.contents must be read"
    );

    let jobs = doc["jobs"].as_mapping().expect("jobs mapping");
    assert_eq!(
        jobs.len(),
        2,
        "docs-self-heal.yml must define exactly 2 jobs: verify-claims-readonly and open-self-heal-draft-prs"
    );

    let verify_job = jobs
        .get(serde_yaml::Value::String("verify-claims-readonly".into()))
        .expect("missing verify-claims-readonly job");
    let draft_job = jobs
        .get(serde_yaml::Value::String("open-self-heal-draft-prs".into()))
        .expect("missing open-self-heal-draft-prs job");

    for (job_name, job) in [
        ("verify-claims-readonly", verify_job),
        ("open-self-heal-draft-prs", draft_job),
    ] {
        assert_eq!(
            job["runs-on"].as_str(),
            Some("ubuntu-latest"),
            "{job_name} must run on ubuntu-latest"
        );
        assert_eq!(
            job["timeout-minutes"].as_u64(),
            Some(30),
            "{job_name} must set timeout-minutes: 30"
        );
        let steps = job["steps"]
            .as_sequence()
            .unwrap_or_else(|| panic!("{job_name} steps must be a sequence"));
        assert!(
            steps.iter().any(|s| {
                s["uses"].as_str() == Some("./.github/actions/install-linux-system-deps")
            }),
            "{job_name} must use ./.github/actions/install-linux-system-deps"
        );
        assert!(
            steps
                .iter()
                .any(|s| s["uses"].as_str() == Some("./.github/actions/setup-rust")),
            "{job_name} must use ./.github/actions/setup-rust"
        );
        let checkout_steps: Vec<&serde_yaml::Value> = steps
            .iter()
            .filter(|s| {
                s["uses"]
                    .as_str()
                    .is_some_and(|u| u.starts_with("actions/checkout@"))
            })
            .collect();
        assert!(
            !checkout_steps.is_empty(),
            "{job_name} must have an actions/checkout step"
        );
        for step in checkout_steps {
            assert_eq!(
                step["uses"].as_str(),
                Some("actions/checkout@9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0"),
                "{job_name} must pin immutable actions/checkout SHA"
            );
            assert_eq!(
                step["with"]["ref"].as_str(),
                Some("${{ github.sha }}"),
                "{job_name} checkout must pin ref: ${{{{ github.sha }}}}"
            );
            assert_eq!(
                step["with"]["persist-credentials"].as_bool(),
                Some(false),
                "{job_name} checkout must set persist-credentials: false"
            );
        }
    }

    // Job 1: strictly read-only permissions and bounded Clavis env_only verification.
    assert_eq!(
        verify_job["permissions"]["contents"].as_str(),
        Some("read"),
        "verify-claims-readonly must have permissions.contents: read"
    );
    assert_ne!(
        verify_job["permissions"]["pull-requests"].as_str(),
        Some("write"),
        "verify-claims-readonly must NOT hold pull-requests: write"
    );
    let verify_steps = verify_job["steps"].as_sequence().unwrap();
    assert!(
        verify_steps.iter().any(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("openwiki_e2e_integration"))
        }),
        "verify-claims-readonly must run openwiki_e2e_integration"
    );
    assert!(
        verify_steps.iter().any(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("audit docs --eval-golden-drift"))
        }),
        "verify-claims-readonly must run audit docs --eval-golden-drift"
    );
    let verify_llm_step = verify_steps
        .iter()
        .find(|s| {
            s["run"].as_str().is_some_and(|r| {
                r.contains("audit docs --verify-llm")
                    && r.contains("--verify-max-claims")
                    && r.contains("--verify-max-tokens")
            })
        })
        .expect("verify-claims-readonly must run bounded audit docs --verify-llm with --verify-max-claims and --verify-max-tokens");
    assert_eq!(
        verify_llm_step["env"]["VOX_SECRETS_BACKEND"].as_str(),
        Some("env_only"),
        "verify-llm step must set VOX_SECRETS_BACKEND: env_only"
    );
    assert!(
        verify_llm_step["env"]["OPENROUTER_API_KEY"]
            .as_str()
            .is_some_and(|v| v.contains("secrets.OPENROUTER_API_KEY")),
        "verify-llm step must pass secrets.OPENROUTER_API_KEY"
    );
    assert!(
        verify_llm_step["env"]["GEMINI_API_KEY"]
            .as_str()
            .is_some_and(|v| v.contains("secrets.GEMINI_API_KEY")),
        "verify-llm step must pass secrets.GEMINI_API_KEY"
    );
    let verify_llm_run = verify_llm_step["run"]
        .as_str()
        .expect("verify-llm step must define run:");
    assert!(
        verify_llm_run.contains("contracts/reports/docs-freshness/ledger.v1.json")
            && verify_llm_run.contains(".head_commit")
            && verify_llm_run.contains("git merge-base --is-ancestor")
            && verify_llm_run.contains("--verify-since-commit"),
        "verify-claims-readonly must validate ledger.v1.json head_commit ancestry for --verify-since-commit"
    );
    assert!(
        verify_steps.iter().any(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("actions/upload-artifact@"))
                && s["with"]["path"].as_str()
                    == Some("contracts/reports/docs-freshness/llm-verify-cache.v1.json")
        }),
        "verify-claims-readonly must upload contracts/reports/docs-freshness/llm-verify-cache.v1.json as an artifact"
    );

    // Job 2: gated on schedule || workflow_dispatch, needs verify-claims-readonly, Draft PRs only.
    assert_eq!(
        draft_job["needs"].as_str(),
        Some("verify-claims-readonly"),
        "open-self-heal-draft-prs must declare needs: verify-claims-readonly"
    );
    let draft_if = draft_job["if"]
        .as_str()
        .expect("open-self-heal-draft-prs must guard execution with if:");
    assert!(
        draft_if.contains("github.event_name == 'schedule'")
            && draft_if.contains("github.event_name == 'workflow_dispatch'"),
        "open-self-heal-draft-prs if: must restrict execution to schedule || workflow_dispatch; got `{draft_if}`"
    );
    assert_eq!(
        draft_job["permissions"]["contents"].as_str(),
        Some("write"),
        "open-self-heal-draft-prs requires contents: write"
    );
    assert_eq!(
        draft_job["permissions"]["pull-requests"].as_str(),
        Some("write"),
        "open-self-heal-draft-prs requires pull-requests: write"
    );
    assert_eq!(
        draft_job["concurrency"]["group"].as_str(),
        Some("openwiki-bot-draft-pr-writer"),
        "open-self-heal-draft-prs must serialize PR writes via job-level openwiki-bot-draft-pr-writer"
    );
    assert_eq!(
        draft_job["concurrency"]["cancel-in-progress"].as_bool(),
        Some(false),
        "open-self-heal-draft-prs job concurrency must set cancel-in-progress: false"
    );
    let draft_steps = draft_job["steps"].as_sequence().unwrap();
    assert!(
        draft_steps.iter().any(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("actions/download-artifact@"))
                && s["with"]["name"]
                    .as_str()
                    .is_some_and(|n| n.contains("docs-self-heal-verify-cache-"))
        }),
        "open-self-heal-draft-prs must download the refreshed llm-verify-cache.v1.json artifact from Job 1"
    );
    let hydrate_metrics_idx = draft_steps
        .iter()
        .position(|s| {
            s["run"].as_str().is_some_and(|r| {
                r.contains(
                    "origin/bot/docs-self-heal-state:contracts/reports/docs-freshness/bot-metrics.v1.json",
                ) && r.contains("1048576")
                    && r.contains(".open_draft_branches | type == \"object\"")
            })
        })
        .expect(
            "open-self-heal-draft-prs must hydrate prior bot-metrics.v1.json from bot/docs-self-heal-state (bounded <= 1048576 bytes)",
        );
    let sync_metrics_idx = draft_steps
        .iter()
        .position(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("audit docs --sync-bot-metrics"))
        })
        .expect("open-self-heal-draft-prs must run audit docs --sync-bot-metrics");
    assert!(
        hydrate_metrics_idx < sync_metrics_idx,
        "open-self-heal-draft-prs must hydrate prior bot-metrics.v1.json before running --sync-bot-metrics"
    );
    let fix_drafts_step = draft_steps
        .iter()
        .find(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("scripts/docs-fix-drafts.vox"))
        })
        .expect("open-self-heal-draft-prs must invoke scripts/docs-fix-drafts.vox");
    // CR-15: Job 2 holds write tokens and MUST hold ZERO LLM provider API keys.
    let draft_job_str = serde_yaml::to_string(draft_job).expect("serialize draft job");
    assert!(
        !draft_job_str.contains("OPENROUTER_API_KEY") && !draft_job_str.contains("GEMINI_API_KEY"),
        "open-self-heal-draft-prs must NOT hold OPENROUTER_API_KEY or GEMINI_API_KEY (CR-15)"
    );
    // The repo bars github.token from creating PRs, so the one step that opens them needs the PAT.
    assert_eq!(
        fix_drafts_step["env"]["GH_TOKEN"].as_str(),
        Some("${{ secrets.SSOT_AUTOREGEN_TOKEN }}"),
        "the draft-PR step must use SSOT_AUTOREGEN_TOKEN; github.token cannot create PRs here"
    );
    assert_eq!(
        yml.matches("secrets.SSOT_AUTOREGEN_TOKEN").count(),
        1,
        "only the draft-PR step may hold SSOT_AUTOREGEN_TOKEN; every other step uses github.token"
    );
    assert!(
        verify_steps.iter().any(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("audit docs --write-patch-plan"))
        }),
        "verify-claims-readonly must synthesize patch plan via --write-patch-plan (CR-15)"
    );
    assert!(
        verify_steps.iter().any(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("actions/upload-artifact@"))
                && s["with"]["name"]
                    .as_str()
                    .is_some_and(|n| n.contains("docs-self-heal-patch-plan-"))
        }),
        "verify-claims-readonly must upload docs-self-heal-patch-plan artifact (CR-15)"
    );
    assert!(
        draft_steps.iter().any(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("actions/download-artifact@"))
                && s["with"]["name"]
                    .as_str()
                    .is_some_and(|n| n.contains("docs-self-heal-patch-plan-"))
        }),
        "open-self-heal-draft-prs must download docs-self-heal-patch-plan artifact (CR-15)"
    );
    assert!(
        fix_drafts_step["run"]
            .as_str()
            .is_some_and(|r| r.contains("--from-patch-plan")),
        "scripts/docs-fix-drafts.vox must consume --from-patch-plan from Job 1 (CR-15)"
    );
    for (job_name, job) in [
        ("verify-claims-readonly", verify_job),
        ("open-self-heal-draft-prs", draft_job),
    ] {
        for step in job["steps"].as_sequence().unwrap() {
            if let Some(uses) = step["uses"].as_str() {
                if uses.starts_with("./") {
                    continue;
                }
                let (_, ref_part) = uses.split_once('@').unwrap();
                assert!(
                    ref_part.len() == 40 && ref_part.bytes().all(|b| b.is_ascii_hexdigit()),
                    "docs-self-heal.yml/{job_name} must pin full 40-char SHA, got `{uses}`"
                );
            }
        }
    }
    assert!(
        fix_drafts_step["env"]["PROMOTION_ELIGIBLE"]
            .as_str()
            .is_some_and(|v| v.contains("needs.verify-claims-readonly.outputs.promotion_eligible"))
            && fix_drafts_step["run"]
                .as_str()
                .is_some_and(|r| r.contains("PROMOTION_ELIGIBLE") && r.contains("true")),
        "scripts/docs-fix-drafts.vox must be gated on promotion_eligible == 'true'"
    );
    assert!(
        fix_drafts_step["run"]
            .as_str()
            .is_some_and(|r| r.contains("gh auth setup-git")),
        "Synthesize guarded Tier-2 self-heal Draft PRs step must configure git auth via gh auth setup-git"
    );
    let persist_step = draft_steps
        .iter()
        .find(|s| {
            s["name"].as_str()
                == Some("Persist verification cache and bot metrics onto draft PR branch")
        })
        .expect(
            "open-self-heal-draft-prs must have Persist verification cache and bot metrics step",
        );
    assert!(
        persist_step["if"]
            .as_str()
            .is_some_and(|cond| cond.contains("!cancelled()")),
        "Persist verification cache and bot metrics step must run even if draft-PR synthesis fails (!cancelled())"
    );
    assert!(
        !yml.contains("|| git push --force") && !yml.contains("git push --force "),
        "docs-self-heal.yml must NEVER fall back to blind `git push --force`"
    );
    assert!(
        !yml.contains("x-access-token:${GH_TOKEN}@"),
        "docs-self-heal.yml must NOT embed GH_TOKEN in git remote URL argv"
    );
    let persist_run = persist_step["run"]
        .as_str()
        .expect("persist step must define run:");
    assert!(
        yml.contains("contracts/reports/docs-freshness/llm-verify-cache.v1.json")
            && yml.contains("contracts/reports/docs-freshness/bot-metrics.v1.json")
            && persist_run.contains("bot/docs-self-heal-state")
            && persist_run.contains("--force-with-lease")
            && !persist_run.contains("gh pr create"),
        "open-self-heal-draft-prs must persist llm-verify-cache.v1.json + bot-metrics.v1.json onto branch bot/docs-self-heal-state via --force-with-lease WITHOUT opening a nightly Draft PR"
    );

    let nightly_report = std::fs::read_to_string(root.join(".github/workflows/nightly-report.yml"))
        .expect("read nightly-report.yml");
    assert!(
        nightly_report.contains("- Docs Drift Refresh")
            && nightly_report.contains("- Docs Self-Heal"),
        "nightly-report.yml must list both Docs Drift Refresh and Docs Self-Heal"
    );
}

#[test]
fn setup_rust_and_docs_quality_pin_full_shas() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let setup_rust = std::fs::read_to_string(root.join(".github/actions/setup-rust/action.yml"))
        .expect("read setup-rust/action.yml");
    let setup_doc: serde_yaml::Value =
        serde_yaml::from_str(&setup_rust).expect("setup-rust/action.yml must parse as YAML");
    for step in setup_doc["runs"]["steps"]
        .as_sequence()
        .expect("setup-rust steps")
    {
        if let Some(uses) = step["uses"].as_str() {
            if uses.starts_with("./") {
                continue;
            }
            let (_, ref_part) = uses
                .split_once('@')
                .unwrap_or_else(|| panic!("setup-rust uses missing @ref: {uses}"));
            assert!(
                ref_part.len() == 40 && ref_part.bytes().all(|b| b.is_ascii_hexdigit()),
                "setup-rust/action.yml must pin full 40-char SHA, got `{uses}`"
            );
        }
    }

    let docs_quality = std::fs::read_to_string(root.join(".github/workflows/docs-quality.yml"))
        .expect("read docs-quality.yml");
    let dq_doc: serde_yaml::Value =
        serde_yaml::from_str(&docs_quality).expect("docs-quality.yml must parse as YAML");
    assert_eq!(
        dq_doc["permissions"]["contents"].as_str(),
        Some("read"),
        "docs-quality.yml top-level permissions.contents must be read"
    );
    assert!(
        dq_doc["permissions"]["pull-requests"].is_null(),
        "docs-quality.yml must NOT grant pull-requests permission at workflow top level"
    );
    assert_eq!(
        dq_doc["jobs"]["docs-quality"]["permissions"]["contents"].as_str(),
        Some("read"),
        "docs-quality job must set permissions.contents: read"
    );
    assert_eq!(
        dq_doc["jobs"]["docs-quality"]["permissions"]["pull-requests"].as_str(),
        Some("write"),
        "docs-quality job must set permissions.pull-requests: write"
    );
    let job_keys: Vec<_> = dq_doc["jobs"]
        .as_mapping()
        .expect("docs-quality jobs")
        .keys()
        .filter_map(|k| k.as_str())
        .collect();
    assert_eq!(
        job_keys,
        ["docs-quality"],
        "a second job here builds vox again; short checks belong in the pre-push fast tier"
    );
    assert!(
        docs_quality.contains("pnpm dlx markdownlint-cli2@0.25.0"),
        "docs-quality.yml must pin markdownlint-cli2@0.25.0"
    );
    for (job_key, job_val) in dq_doc["jobs"].as_mapping().expect("docs-quality jobs") {
        let Some(steps) = job_val["steps"].as_sequence() else {
            continue;
        };
        for step in steps {
            if let Some(uses) = step["uses"].as_str() {
                if uses.starts_with("./") {
                    continue;
                }
                let (_, ref_part) = uses.split_once('@').unwrap_or_else(|| {
                    panic!("docs-quality.yml/{job_key:?} uses missing @ref: {uses}")
                });
                assert!(
                    ref_part.len() == 40 && ref_part.bytes().all(|b| b.is_ascii_hexdigit()),
                    "docs-quality.yml/{job_key:?} must pin full 40-char SHA, got `{uses}`"
                );
                if uses.starts_with("actions/checkout@") {
                    assert_eq!(
                        step["with"]["persist-credentials"].as_bool(),
                        Some(false),
                        "docs-quality.yml/{job_key:?} actions/checkout must set persist-credentials: false"
                    );
                }
            }
        }
    }
}

// ---- Shadow recording (docs/src/ci/affected-crate-selective-ci.md) ----

const SHADOW_STEPS: [(&str, &str); 5] = [
    ("build", "Shadow plan (recording only)"),
    ("build", "Upload shadow plan"),
    ("tests", "Download shadow plan"),
    ("tests", "Shadow record (recording only)"),
    ("tests", "Upload shadow record"),
];

/// Everything that would let shadow recording change a PR result, or lose a failed shard.
fn shadow_step_violations(ci_yml: &str) -> Vec<String> {
    let doc: serde_yaml::Value = serde_yaml::from_str(ci_yml).expect("ci.yml must parse as YAML");
    let steps = |job: &str| -> Vec<serde_yaml::Value> {
        doc["jobs"][job]["steps"]
            .as_sequence()
            .cloned()
            .unwrap_or_default()
    };
    let position = |job: &str, name: &str| {
        steps(job)
            .iter()
            .position(|s| s["name"].as_str() == Some(name))
    };
    let mut out = Vec::new();
    for (job, name) in SHADOW_STEPS {
        let Some(step) = position(job, name).map(|i| steps(job)[i].clone()) else {
            out.push(format!("{job}: step {name:?} is missing"));
            continue;
        };
        if step["continue-on-error"].as_bool() != Some(true) {
            out.push(format!("{name}: must have continue-on-error: true"));
        }
        if !step["timeout-minutes"].as_u64().is_some_and(|m| m <= 2) {
            out.push(format!("{name}: must have timeout-minutes of 2 or less"));
        }
        let cond = step["if"].as_str().unwrap_or_default();
        if !cond.contains("github.event_name == 'pull_request'")
            || !cond.contains("github.run_attempt == 1")
        {
            out.push(format!(
                "{name}: must run only in the first attempt of a PR run"
            ));
        }
        if job == "tests" {
            if !cond.starts_with("always() &&") {
                out.push(format!("{name}: must also run after a failed test step"));
            }
            if position(job, name)
                < position(
                    job,
                    "Red-team prompt-injection regression (vox-populi shards)",
                )
            {
                out.push(format!("{name}: must come after the red-team step"));
            }
        }
    }
    let record = position("tests", SHADOW_STEPS[3].1).map(|i| steps("tests")[i].clone());
    if let Some(record) = record {
        let run = record["run"].as_str().unwrap_or_default();
        if record["env"]["JOB_STATUS"].as_str() != Some("${{ job.status }}")
            || !run.contains("--shadow-job-status \"$JOB_STATUS\"")
        {
            out.push("shadow record: must pass the job status".into());
        }
        if !run.contains("target/nextest/ci-gate/junit.xml") {
            out.push("shadow record: must read the ci-gate JUnit file".into());
        }
    }
    let gate = serde_yaml::to_string(&doc["jobs"]["gate"]).unwrap_or_default();
    if gate.to_lowercase().contains("shadow") {
        out.push("gate: must not know about shadow recording".into());
    }
    out
}

#[test]
fn shadow_recording_cannot_change_a_pr_result() {
    let yml = include_str!("../../../.github/workflows/ci.yml");
    assert_eq!(shadow_step_violations(yml), Vec::<String>::new());

    // The check itself must be able to fail.
    let at = yml.find("name: Shadow record (recording only)").unwrap();
    for (from, to) in [
        ("continue-on-error: true", "continue-on-error: false"),
        ("timeout-minutes: 2", "timeout-minutes: 20"),
        ("always() && ", ""),
        ("github.run_attempt == 1", "true"),
        ("${{ job.status }}", "success"),
    ] {
        let broken = format!("{}{}", &yml[..at], yml[at..].replacen(from, to, 1));
        assert_eq!(shadow_step_violations(&broken).len(), 1, "{from} -> {to}");
    }

    let nextest = include_str!("../../../.config/nextest.toml");
    let junit = nextest
        .split("[profile.ci-gate.junit]")
        .nth(1)
        .expect("ci-gate writes JUnit");
    assert!(junit.trim_start().starts_with("path = \"junit.xml\""));
}

fn telemetry_step(name: &str) -> serde_yaml::Value {
    let yml = include_str!("../../../.github/workflows/ci-telemetry.yml");
    let doc: serde_yaml::Value = serde_yaml::from_str(yml).expect("ci-telemetry.yml must parse");
    let job = &doc["jobs"]["collect"];
    let permissions = serde_yaml::to_string(&job["permissions"]).unwrap();
    assert_eq!(permissions, "contents: write\nactions: read\n");
    job["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|s| s["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("no step {name:?}"))
        .clone()
}

#[test]
fn shadow_push_runs_after_a_failed_append_and_adds_only_shadow() {
    let push = telemetry_step("Push shadow records");
    assert_eq!(
        push["if"].as_str(),
        Some("always() && steps.shadow.outcome != 'skipped'")
    );
    let run = push["run"].as_str().unwrap();
    assert!(run.contains("git add shadow\n") && !run.contains("git add -A"));
    let append = telemetry_step("Append shadow records");
    assert_eq!(append["id"].as_str(), Some("shadow"));
    let script = append["run"].as_str().unwrap();
    assert!(!script.contains("${{") && !script.contains("eval"));
}

/// Runs the real "Append shadow records" script with a fake `gh` that serves files.
#[cfg(unix)]
mod shadow_collector {
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};

    const PLAN: &str = r#"{"schema_version":1,"changed_paths":["crates/a/src/lib.rs"],"narrow_full":false,"narrow_crates":["a"],"closure_full":false,"closure_crates":["a","b"],"ran_workspace":false,"ran_crates":["a","b"]}"#;
    const PART: &str = r#"{"schema_version":1,"scored":true,"reason":null,"tests_run":5,"failed_count":0,"failed_crates":[],"failed_tests":[],"misses":[],"misses_beyond_closure":[]}"#;
    // `list` is served for `gh api`, `<artifact>/` for `gh run download`; absent = gh fails.
    const FAKE_GH: &str = r#"#!/bin/sh
echo "$*" >> "$FAKE/calls"
if [ "$1" = api ]; then
  id=${2##*/runs/}; id=${id%%/*}
  exec cat "$FAKE/$id/list"
fi
id=$3
while [ $# -gt 0 ]; do
  case "$1" in -n) name=$2;; -D) dest=$2;; esac
  shift
done
[ -d "$FAKE/$id/$name" ] || exit 1
cp -RP "$FAKE/$id/$name/." "$dest/"
"#;

    struct World {
        dir: tempfile::TempDir,
        runs: Vec<Value>,
    }

    impl World {
        fn new() -> Self {
            use std::os::unix::fs::PermissionsExt;
            let dir = tempfile::tempdir().unwrap();
            for d in ["bin", "metrics/runs", "tmp", "fake"] {
                std::fs::create_dir_all(dir.path().join(d)).unwrap();
            }
            // macOS has no `timeout`; the fake only drops the limit.
            for (name, body) in [
                ("gh", FAKE_GH),
                ("timeout", "#!/bin/sh\nshift\nexec \"$@\"\n"),
            ] {
                let path = dir.path().join("bin").join(name);
                std::fs::write(&path, body).unwrap();
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            World {
                dir,
                runs: Vec::new(),
            }
        }

        fn at(&self, rel: &str) -> PathBuf {
            self.dir.path().join(rel)
        }

        /// A completed PR run that planned `shards` shards, created `age_hours` ago.
        fn run(&mut self, id: u64, shards: u64, age_hours: i64) -> &mut Value {
            let created = chrono::Utc::now() - chrono::Duration::hours(age_hours);
            let mut jobs = vec![
                json!({"name": "Linux (fmt, guards, clippy — affected)", "conclusion": "success",
                       "steps": [{"name": "Shadow plan (recording only)"}]}),
                json!({"name": "Check, Build, and Test (Rust)", "conclusion": "success", "steps": []}),
            ];
            for n in 1..=shards {
                jobs.push(json!({"name": format!("Tests (affected, shard {n})"), "conclusion": "success", "steps": []}));
            }
            self.runs.push(json!({
                "run_id": id, "run_attempt": 1, "workflow": "CI", "event": "pull_request",
                "branch": "real-branch", "head_sha": "real-sha", "conclusion": "success",
                "created_at": created.format("%Y-%m-%dT%H:%M:%SZ").to_string(), "jobs": jobs,
            }));
            self.runs.last_mut().unwrap()
        }

        fn artifact(&self, id: u64, name: &str, body: &str) -> PathBuf {
            let file = if name == "shadow-plan" {
                name
            } else {
                "shadow-shard"
            };
            let dir = self.at(&format!("fake/{id}/{name}"));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join(format!("{file}.json"));
            std::fs::write(&path, body).unwrap();
            path
        }

        fn list(&self, id: u64, artifacts: &[(&str, u64)]) {
            let artifacts: Vec<Value> = artifacts
                .iter()
                .map(|(name, size)| json!({"name": name, "size_in_bytes": size, "expired": false}))
                .collect();
            let dir = self.at(&format!("fake/{id}"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("list"),
                json!({"artifacts": artifacts}).to_string(),
            )
            .unwrap();
        }

        /// A run whose plan and shards 1 and 2 all uploaded.
        fn good_run(&mut self, id: u64, shards: u64, age_hours: i64) {
            self.run(id, shards, age_hours);
            self.list(
                id,
                &[
                    ("shadow-plan", 9),
                    ("shadow-shard-1", 9),
                    ("shadow-shard-2", 9),
                ],
            );
            self.artifact(id, "shadow-plan", PLAN);
            self.artifact(id, "shadow-shard-1", PART);
            self.artifact(id, "shadow-shard-2", PART);
        }

        /// One collector pass: exit success, its output, and every record so far.
        fn pass(&self) -> (bool, String, Vec<Value>) {
            let lines: String = self.runs.iter().map(|r| format!("{r}\n")).collect();
            std::fs::write(self.at("metrics/runs/2026-01-01.jsonl"), lines).unwrap();
            let step = super::telemetry_step("Append shadow records");
            std::fs::write(self.at("step.sh"), step["run"].as_str().unwrap()).unwrap();
            let path = format!(
                "{}:{}",
                self.at("bin").display(),
                std::env::var("PATH").unwrap()
            );
            let out = std::process::Command::new("bash")
                .arg(self.at("step.sh"))
                .current_dir(self.dir.path())
                .env("PATH", path)
                .env("FAKE", self.at("fake"))
                .env("RUNNER_TEMP", self.at("tmp"))
                .env("GITHUB_REPOSITORY", "o/r")
                .env("GITHUB_STEP_SUMMARY", self.at("summary"))
                .output()
                .expect("bash runs");
            let log = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            (out.status.success(), log, self.records())
        }

        fn records(&self) -> Vec<Value> {
            let Ok(files) = std::fs::read_dir(self.at("metrics/shadow")) else {
                return Vec::new();
            };
            files
                .flatten()
                .flat_map(|f| {
                    let text = std::fs::read_to_string(f.path()).unwrap();
                    text.lines()
                        .map(|l| serde_json::from_str(l).unwrap())
                        .collect::<Vec<Value>>()
                })
                .collect()
        }

        fn calls(&self) -> String {
            std::fs::read_to_string(self.at("fake/calls")).unwrap_or_default()
        }
    }

    fn unscored(record: &Value) -> Vec<(u64, String)> {
        record["unscored_shards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| {
                (
                    u["shard"].as_u64().unwrap(),
                    u["reason"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    fn find(records: &[Value], id: u64) -> &Value {
        records
            .iter()
            .find(|r| r["run_id"] == id)
            .unwrap_or_else(|| panic!("no record for run {id}"))
    }

    #[test]
    fn shadow_run_is_recorded_once_with_its_missing_shard() {
        let mut w = World::new();
        w.good_run(7, 3, 1);
        // Not a planned shard, so it must not even be downloaded.
        w.list(
            7,
            &[
                ("shadow-plan", 9),
                ("shadow-shard-1", 9),
                ("shadow-shard-2", 9),
                ("shadow-shard-9", 9),
            ],
        );
        w.artifact(7, "shadow-shard-9", PART);
        let (ok, log, records) = w.pass();
        assert!(ok, "{log}");
        assert_eq!(records.len(), 1, "{log}");
        let r = &records[0];
        assert_eq!(r["schema_version"], 1);
        assert_eq!(r["plan"]["narrow_crates"], json!(["a"]));
        assert_eq!(r["reason"], Value::Null);
        assert_eq!(r["parts"].as_array().unwrap().len(), 2);
        assert_eq!(r["parts"][0]["shard"], 1);
        assert_eq!(r["parts"][0]["tests_run"], 5);
        assert_eq!(
            r["jobs"].as_array().unwrap().len(),
            4,
            "linux and tests only"
        );
        assert_eq!(unscored(r), [(3, "no artifact".to_string())]);
        assert!(!w.calls().contains("shadow-shard-9"));

        let before = w.calls();
        assert_eq!(w.pass().2.len(), 1, "a second pass adds no line");
        assert_eq!(w.calls(), before, "and asks GitHub nothing");
    }

    #[test]
    fn shadow_unscored_part_and_missing_plan_are_recorded_as_such() {
        let mut w = World::new();
        w.run(1, 1, 1);
        w.list(1, &[("shadow-shard-1", 9)]);
        let part = r#"{"scored":false,"reason":"no JUnit file","tests_run":0}"#;
        w.artifact(1, "shadow-shard-1", part);
        let (ok, log, records) = w.pass();
        assert!(ok, "{log}");
        assert_eq!(records[0]["plan"], Value::Null);
        assert_eq!(records[0]["reason"], "no artifact");
        assert_eq!(unscored(&records[0]), [(1, "no JUnit file".to_string())]);
        assert_eq!(w.pass().2.len(), 1, "final: not asked for again");
    }

    #[test]
    fn shadow_uses_the_lowest_attempt() {
        let mut w = World::new();
        w.good_run(1, 2, 1);
        w.good_run(1, 2, 1);
        w.runs[0]["conclusion"] = json!("failure");
        w.runs[1]["run_attempt"] = json!(2);
        // Only attempt 2 is known here, and shard 2 left no first-attempt part.
        w.good_run(2, 2, 1);
        w.runs[2]["run_attempt"] = json!(2);
        w.list(2, &[("shadow-plan", 9), ("shadow-shard-1", 9)]);
        let (ok, log, records) = w.pass();
        assert!(ok, "{log}");
        assert_eq!(records.len(), 2);
        assert_eq!(find(&records, 1)["run_attempt"], 1);
        assert_eq!(find(&records, 1)["conclusion"], "failure");
        assert_eq!(
            unscored(find(&records, 2)),
            [(2, "no artifact".to_string())]
        );
    }

    #[test]
    fn shadow_one_unreachable_run_does_not_stop_the_others() {
        let mut w = World::new();
        w.good_run(1, 2, 5);
        w.good_run(2, 2, 4);
        w.good_run(3, 2, 1); // newest, so it is tried first
        std::fs::remove_dir_all(w.at("fake/3/shadow-shard-2")).unwrap();
        let (ok, log, records) = w.pass();
        assert!(ok, "{log}");
        assert_eq!(records.len(), 2, "{log}");
        assert!(
            log.contains("::warning::no shadow record for run 3"),
            "{log}"
        );
        w.artifact(3, "shadow-shard-2", PART);
        assert_eq!(w.pass().2.len(), 3, "tried again on the next pass");
    }

    #[test]
    fn shadow_unreachable_run_older_than_three_days_is_closed() {
        let mut w = World::new();
        w.run(1, 1, 80); // no artifact list at all
        w.good_run(2, 2, 80);
        std::fs::remove_dir_all(w.at("fake/2/shadow-shard-1")).unwrap();
        let (ok, log, records) = w.pass();
        assert!(ok, "{log}");
        assert_eq!(find(&records, 1)["plan"], Value::Null);
        assert_eq!(unscored(find(&records, 1)).len(), 1);
        assert_eq!(
            unscored(find(&records, 2)),
            [(1, "artifact could not be downloaded".to_string())]
        );
    }

    #[test]
    fn shadow_collector_that_records_nothing_goes_red() {
        let mut w = World::new();
        for id in 1..=3 {
            w.run(id, 1, 1);
        }
        let (ok, log, records) = w.pass();
        assert!(!ok && records.is_empty(), "{log}");
    }

    #[test]
    fn shadow_skips_runs_that_are_not_pr_results() {
        let mut w = World::new();
        w.run(1, 1, 1)["conclusion"] = json!("cancelled");
        w.run(2, 1, 1)["event"] = json!("merge_group");
        w.run(3, 1, 1)["jobs"][0]["steps"] = json!([]);
        w.run(4, 1, 1)["workflow"] = json!("Other");
        let (ok, log, records) = w.pass();
        assert!(ok && records.is_empty(), "{log}");
        assert_eq!(w.calls(), "");
    }

    #[test]
    fn shadow_bad_files_are_unscored_and_never_read() {
        let mut w = World::new();
        w.good_run(1, 5, 1);
        w.list(
            1,
            &[
                ("shadow-plan", 9),
                ("shadow-shard-1", 2_000_000),
                ("shadow-shard-2", 9),
                ("shadow-shard-3", 9),
                ("shadow-shard-4", 9),
                ("shadow-shard-5", 9),
            ],
        );
        // 2: a symlink to a valid file outside the artifact. 3: a folder. 4: not JSON. 5: too big.
        std::fs::write(w.at("secret.json"), PART).unwrap();
        let link = w.artifact(1, "shadow-shard-2", "");
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(w.at("secret.json"), &link).unwrap();
        let folder = w.artifact(1, "shadow-shard-3", "");
        std::fs::remove_file(&folder).unwrap();
        std::fs::create_dir(&folder).unwrap();
        w.artifact(1, "shadow-shard-4", "{\"scored\": true");
        w.artifact(1, "shadow-shard-5", &" ".repeat(5 * 1024 * 1024 + 1));
        w.good_run(2, 2, 2);

        let (ok, log, records) = w.pass();
        assert!(ok, "{log}");
        let bad = find(&records, 1);
        assert_eq!(bad["parts"], json!([]));
        let reasons: Vec<String> = unscored(bad).into_iter().map(|(_, why)| why).collect();
        assert_eq!(
            reasons,
            [
                "artifact is over 1 MB",
                "not a regular file",
                "not a regular file",
                "not valid JSON",
                "file is over 5 MB"
            ]
        );
        assert!(
            !w.calls().contains("download 1 -R o/r -n shadow-shard-1 "),
            "never downloaded: {}",
            w.calls()
        );
        assert!(w.calls().contains("download 1 -R o/r -n shadow-shard-2 "));
        assert_eq!(find(&records, 2)["parts"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn shadow_artifact_text_is_data_and_never_identity() {
        let mut w = World::new();
        w.good_run(1, 1, 1);
        let pwned = w.at("pwned");
        let hostile = format!("$(touch {0})`touch {0}`; touch {0}", pwned.display());
        let mut plan: Value = serde_json::from_str(PLAN).unwrap();
        plan["changed_paths"] = json!([hostile, 7]);
        plan["narrow_full"] = json!("yes");
        plan["run_id"] = json!(999);
        plan["head_sha"] = json!("forged");
        w.artifact(1, "shadow-plan", &plan.to_string());
        let mut part: Value = serde_json::from_str(PART).unwrap();
        part["branch"] = json!("forged");
        part["shard"] = json!(42);
        w.artifact(1, "shadow-shard-1", &part.to_string());

        let (ok, log, records) = w.pass();
        assert!(ok, "{log}");
        let r = &records[0];
        assert_eq!(r["run_id"], 1);
        assert_eq!(r["head_sha"], "real-sha");
        assert_eq!(r["branch"], "real-branch");
        assert_eq!(r["plan"]["changed_paths"], json!([hostile]));
        assert_eq!(r["plan"]["narrow_full"], Value::Null);
        assert_eq!(r["parts"][0]["shard"], 1);
        assert!(!r.to_string().contains("forged"));
        assert!(!Path::new(&pwned).exists());
    }
}

/// Puts a fake `cargo` in `dir` and returns a PATH that finds it first.
#[cfg(unix)]
fn path_with_fake_cargo(dir: &std::path::Path, script: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let cargo = dir.join("cargo");
    std::fs::write(&cargo, script).unwrap();
    std::fs::set_permissions(&cargo, std::fs::Permissions::from_mode(0o755)).unwrap();
    format!("{}:{}", dir.display(), std::env::var("PATH").unwrap())
}

/// Runs the real corpus-feedback gate scripts from the workflow, the way GitHub runs them.
#[cfg(unix)]
mod corpus_feedback_gate {
    use std::process::Command;

    fn script(name: &str) -> String {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.github/workflows/cr-l8-corpus-feedback.yml"
        );
        let doc: serde_yaml::Value =
            serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        doc["jobs"]
            .as_mapping()
            .unwrap()
            .values()
            .filter_map(|job| job["steps"].as_sequence())
            .flatten()
            .find(|step| step["name"].as_str() == Some(name))
            .and_then(|step| step["run"].as_str())
            .unwrap_or_else(|| panic!("no script in step {name:?}"))
            .to_string()
    }

    fn gate_passes(name: &str, output: &str, recorded: &str) -> bool {
        let script = script(name).replace(&format!("${{{{ {output} }}}}"), recorded);
        // Any other expression is irrelevant here, but bash cannot parse it.
        let script = regex::Regex::new(r"\$\{\{.*?\}\}")
            .unwrap()
            .replace_all(&script, "")
            .into_owned();
        Command::new("bash")
            .args(["-e", "-c", &script])
            .output()
            .unwrap()
            .status
            .success()
    }

    /// The exit code the aggregate step records when its `cargo` command exits with `code`.
    fn recorded_exit(code: i32) -> String {
        let dir = tempfile::tempdir().unwrap();
        let path = super::path_with_fake_cargo(dir.path(), &format!("#!/bin/sh\nexit {code}\n"));
        let output = dir.path().join("output");
        std::fs::write(&output, "").unwrap();
        Command::new("bash")
            .args(["-e", "-c", &script("Aggregate corpus-feedback report")])
            .current_dir(dir.path())
            .env("PATH", path)
            .env("GITHUB_OUTPUT", &output)
            .output()
            .unwrap();
        std::fs::read_to_string(&output)
            .unwrap()
            .lines()
            .find_map(|line| line.strip_prefix("EXIT="))
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn corpus_feedback_gate_follows_the_exit_code_of_its_command() {
        for (code, passes) in [(0, true), (2, true), (1, false), (3, false), (101, false)] {
            let recorded = recorded_exit(code);
            assert_eq!(recorded, code.to_string(), "exit code must be recorded");
            assert_eq!(
                gate_passes(
                    "Gate on substantive failure modes",
                    "steps.aggregate.outputs.EXIT",
                    &recorded
                ),
                passes,
                "cargo exit {code}"
            );
        }
    }

    #[test]
    fn corpus_feedback_gates_fail_without_a_recorded_exit_code() {
        for (name, output) in [
            (
                "Gate on substantive failure modes",
                "steps.aggregate.outputs.EXIT",
            ),
            ("Gate on substantive drift", "steps.parity.outputs.EXIT"),
        ] {
            assert!(gate_passes(name, output, "0"), "{name}: 0 is a pass");
            assert!(
                !gate_passes(name, output, ""),
                "{name}: empty is not a pass"
            );
        }
    }
}

const ARCH_STEP: &str = "Architecture check";

/// Everything that would let the architecture check pass, or not run, on a violation.
fn arch_step_violations(ci_yml: &str) -> Vec<String> {
    let doc: serde_yaml::Value = serde_yaml::from_str(ci_yml).expect("ci.yml must parse as YAML");
    let steps = doc["jobs"]["linux"]["steps"].as_sequence().unwrap();
    let position = |name: &str| steps.iter().position(|s| s["name"].as_str() == Some(name));
    let Some(at) = position(ARCH_STEP) else {
        return vec!["step is missing".into()];
    };
    let step = &steps[at];
    let mut out = Vec::new();
    for key in ["if", "continue-on-error"] {
        if step.get(key).is_some() {
            out.push(format!("must not have `{key}`"));
        }
    }
    let run = step["run"].as_str().unwrap_or_default();
    if run.lines().last().map(str::trim) != Some("cargo run -p vox-arch-check --locked") {
        out.push("must end with the plain strict command".into());
    }
    let before = "Job-matrix change flags (ci-changes)";
    if position(before).is_none_or(|i| i > at) {
        out.push(format!("must come after {before:?}, which writes its list"));
    }
    out
}

#[test]
fn architecture_check_blocks_the_required_job() {
    let yml = include_str!("../../../.github/workflows/ci.yml");
    assert_eq!(arch_step_violations(yml), Vec::<String>::new());

    // The check itself must be able to fail.
    let name = format!("- name: {ARCH_STEP}\n");
    let command = "cargo run -p vox-arch-check --locked";
    for (from, to) in [
        (
            name.as_str(),
            format!("{name}        continue-on-error: true\n"),
        ),
        (
            name.as_str(),
            format!("{name}        if: github.event_name == 'push'\n"),
        ),
        (name.as_str(), "- name: Something else\n".to_string()),
        (command, format!("{command} -- --warn-only")),
        (command, format!("{command} || true")),
    ] {
        assert_eq!(yml.matches(from).count(), 1, "{from}");
        let broken = yml.replacen(from, &to, 1);
        assert_eq!(arch_step_violations(&broken).len(), 1, "{to}");
    }
}

/// Runs the real step script: what it skips, and that a failing check fails the step.
#[cfg(unix)]
#[test]
fn architecture_check_skips_only_planning_changes() {
    let yml = include_str!("../../../.github/workflows/ci.yml");
    let doc: serde_yaml::Value = serde_yaml::from_str(yml).unwrap();
    let script = doc["jobs"]["linux"]["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|s| s["name"].as_str() == Some(ARCH_STEP))
        .and_then(|s| s["run"].as_str())
        .unwrap()
        .replace("/tmp/changed-for-matrix.txt", "changed.txt");
    // (cargo was called, step passed)
    let run = |changed: Option<&str>, cargo_exit: i32| {
        let dir = tempfile::tempdir().unwrap();
        let fake = format!("#!/bin/sh\ntouch called\nexit {cargo_exit}\n");
        let path = path_with_fake_cargo(dir.path(), &fake);
        if let Some(text) = changed {
            std::fs::write(dir.path().join("changed.txt"), text).unwrap();
        }
        let status = std::process::Command::new("bash")
            .args(["-eo", "pipefail", "-c", &script])
            .current_dir(dir.path())
            .env("PATH", path)
            .output()
            .unwrap()
            .status;
        (dir.path().join("called").exists(), status.success())
    };
    let planning = ".planning/ROADMAP.md\n.planning/a/b.md\n";
    assert_eq!(run(Some(planning), 1), (false, true));
    for changed in [
        Some(".planning/ROADMAP.md\ndocs/src/a.md\n"),
        Some("docs/.planning/a.md\n"),
        Some(""),
        None,
    ] {
        assert_eq!(run(changed, 0), (true, true), "{changed:?}");
        assert_eq!(run(changed, 1), (true, false), "{changed:?}");
    }
}

/// What is wrong with a workflow's `on:` block, given the triggers it may have and
/// example files that must (`hits`) and must not (`misses`) start it on a PR or push.
fn trigger_violations(yml: &str, allowed: &[&str], hits: &[&str], misses: &[&str]) -> Vec<String> {
    let doc: serde_yaml::Value = serde_yaml::from_str(yml).unwrap();
    let on = yaml_on_mapping(&doc);
    let names: Vec<&str> = on.keys().filter_map(serde_yaml::Value::as_str).collect();
    let mut bad: Vec<String> = Vec::new();
    for name in &names {
        if !allowed.contains(name) {
            bad.push(format!("unexpected trigger `{name}`"));
        }
    }
    for name in allowed {
        if !names.contains(name) {
            bad.push(format!("missing trigger `{name}`"));
        }
    }
    // GitHub's `*` stops at a slash.
    let options = glob::MatchOptions {
        require_literal_separator: true,
        ..Default::default()
    };
    for event in ["pull_request", "push"] {
        let Some(filters) = on.get(event) else {
            continue;
        };
        let starts = |file: &str| match filters["paths"].as_sequence() {
            None => true,
            Some(paths) => paths.iter().any(|p| {
                glob::Pattern::new(p.as_str().unwrap())
                    .unwrap()
                    .matches_with(file, options)
            }),
        };
        bad.extend(
            hits.iter()
                .filter(|f| !starts(f))
                .map(|f| format!("{event} ignores {f}")),
        );
        bad.extend(
            misses
                .iter()
                .filter(|f| starts(f))
                .map(|f| format!("{event} runs for {f}")),
        );
    }
    bad
}

/// These four are not required checks. On every push to `main` they held runners that
/// PRs were waiting for.
#[test]
fn advisory_workflows_do_not_run_on_ordinary_pushes() {
    let read = |file: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.github/workflows")
            .join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
    };
    let ordinary = "crates/vox-db/src/lib.rs";
    let table: [(&str, &[&str], &[&str], &[&str]); 4] = [
        (
            "cr-l8-corpus-feedback.yml",
            &["pull_request", "schedule", "workflow_dispatch"],
            &[
                "crates/vox-audit/src/lib.rs",
                "contracts/reports/scripts-pass-baseline.txt",
            ],
            &[ordinary, "Cargo.lock", "scripts/foo.vox"],
        ),
        (
            "cr-l-gates.yml",
            &["pull_request", "schedule", "workflow_dispatch"],
            &["crates/vox-audit/src/lib.rs"],
            &[ordinary, "Cargo.lock"],
        ),
        (
            "distribution-parity.yml",
            &["pull_request", "push"],
            &[
                "crates/vox-gui/tauri.conf.json",
                "crates/_public.toml",
                "crates/vox-db/Cargo.toml",
                "contracts/distribution/x.yaml",
                "contracts/toolchain/workspace-toolchain.v1.yaml",
            ],
            &[ordinary, "Cargo.lock"],
        ),
        (
            "deploy-hetzner.yml",
            &["workflow_dispatch"],
            &[],
            &[ordinary],
        ),
    ];
    for (file, allowed, hits, misses) in table {
        let yml = read(file);
        let bad = trigger_violations(&yml, allowed, hits, misses);
        assert!(bad.is_empty(), "{file}: {bad:#?}");

        // The check itself must notice an unfiltered push trigger.
        let mut doc: serde_yaml::Value = serde_yaml::from_str(&yml).unwrap();
        doc["on"]["push"] = serde_yaml::from_str("{branches: [main]}").unwrap();
        let changed = serde_yaml::to_string(&doc).unwrap();
        let bad = trigger_violations(&changed, allowed, hits, misses);
        assert!(!bad.is_empty(), "{file}: a push trigger went unnoticed");
    }

    let cron = |file: &str| {
        let doc: serde_yaml::Value = serde_yaml::from_str(&read(file)).unwrap();
        let cron = doc["on"]["schedule"][0]["cron"].as_str().unwrap();
        let days: Vec<String> = cron.split(' ').skip(2).map(str::to_string).collect();
        days.join(" ")
    };
    assert_eq!(cron("cr-l8-corpus-feedback.yml"), "* * *", "must be daily");
    assert_eq!(cron("cr-l-gates.yml"), "* * 1", "must be weekly");

    let deploy: serde_yaml::Value = serde_yaml::from_str(&read("deploy-hetzner.yml")).unwrap();
    for input in ["skip_tests", "skip_public_health_probe"] {
        assert!(
            !deploy["on"]["workflow_dispatch"]["inputs"][input].is_null(),
            "deploy-hetzner.yml lost its `{input}` input"
        );
    }
}

/// The merge queue jobs that run only when a change can affect them. `changes` decides.
mod queue_scope {
    const CI: &str = include_str!("../../../.github/workflows/ci.yml");
    const MOBILE: &str = include_str!("../../../.github/workflows/mobile-eas-build.yml");
    const NIGHTLY: &str = include_str!("../../../.github/workflows/nightly.yml");

    fn parse(yml: &str) -> serde_yaml::Value {
        serde_yaml::from_str(yml).unwrap()
    }

    fn needs(job: &serde_yaml::Value) -> Vec<&str> {
        match &job["needs"] {
            serde_yaml::Value::Sequence(all) => all.iter().filter_map(|n| n.as_str()).collect(),
            one => one.as_str().into_iter().collect(),
        }
    }

    /// `changes` is skipped outside the merge queue. GitHub then also skips every job behind
    /// it, even an indirect one, unless its `if:` calls a status function. `always()` would
    /// keep the job running in a cancelled run.
    fn jobs_a_skipped_changes_job_would_stop(yml: &str) -> Vec<String> {
        fn behind(jobs: &serde_yaml::Value, job: &serde_yaml::Value) -> bool {
            needs(job)
                .iter()
                .any(|n| *n == "changes" || behind(jobs, &jobs[*n]))
        }
        let doc = parse(yml);
        let jobs = &doc["jobs"];
        jobs.as_mapping()
            .unwrap()
            .iter()
            .filter(|(_, job)| behind(jobs, job))
            .filter(|(_, job)| {
                let cond = job["if"].as_str().unwrap_or("");
                cond.contains("always()")
                    || !["success()", "failure()", "cancelled()"]
                        .iter()
                        .any(|f| cond.contains(f))
            })
            .map(|(name, _)| name.as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn queue_scope_jobs_survive_a_skipped_changes_job() {
        for yml in [CI, MOBILE] {
            assert!(!parse(yml)["jobs"]["changes"].is_null());
            assert_eq!(
                jobs_a_skipped_changes_job_would_stop(yml),
                Vec::<String>::new()
            );
        }
        let mut old = parse(MOBILE);
        old["jobs"]["eas-build"]["if"] = "${{ github.event_name == 'workflow_dispatch' }}".into();
        let old = serde_yaml::to_string(&old).unwrap();
        assert_eq!(jobs_a_skipped_changes_job_would_stop(&old), ["eas-build"]);
    }

    #[test]
    fn queue_scope_wiring() {
        let (ci, mobile, nightly) = (parse(CI), parse(MOBILE), parse(NIGHTLY));
        for doc in [&ci, &mobile] {
            let changes = &doc["jobs"]["changes"];
            assert_eq!(
                changes["if"].as_str(),
                Some("github.event_name == 'merge_group'")
            );
            // A job that hits its own limit counts as cancelled, and the job behind it would
            // be skipped. So a step must hit its limit first.
            let limits: Vec<u64> = changes["steps"]
                .as_sequence()
                .unwrap()
                .iter()
                .map(|s| s["timeout-minutes"].as_u64().expect("step without a limit"))
                .collect();
            assert!(limits.iter().sum::<u64>() < changes["timeout-minutes"].as_u64().unwrap());
        }

        let windows = &ci["jobs"]["windows"];
        assert_eq!(needs(windows), ["changes"]);
        assert_eq!(
            windows["if"].as_str(),
            Some(
                "(success() || failure()) && github.event_name == 'merge_group' \
                 && needs.changes.outputs.windows != 'false'"
            )
        );
        assert_eq!(
            needs(&ci["jobs"]["gate"]),
            ["build", "linux", "tests", "ui", "gui-rust", "metal"]
        );

        // The nightly run covers what the queue skips.
        let check = windows["steps"]
            .as_sequence()
            .unwrap()
            .iter()
            .find_map(|s| s["run"].as_str())
            .unwrap();
        assert!(check.starts_with("cargo check --workspace"));
        assert!(
            nightly["jobs"].as_mapping().unwrap().values().any(|job| {
                job["runs-on"].as_str() == Some("windows-latest")
                    && job["steps"]
                        .as_sequence()
                        .is_some_and(|s| s.iter().any(|s| s["run"].as_str() == Some(check)))
            }),
            "no nightly Windows job runs `{check}`"
        );

        let bundle = &mobile["jobs"]["bundle"];
        assert_eq!(needs(bundle), ["changes"]);
        assert_eq!(
            bundle["if"].as_str(),
            Some(
                "${{ !cancelled() && (github.event_name != 'pull_request' \
                 || contains(github.event.pull_request.labels.*.name, 'full-ci')) \
                 && needs.changes.outputs.mobile != 'false' }}"
            )
        );
        let eas = &mobile["jobs"]["eas-build"];
        assert_eq!(needs(eas), ["bundle"]);
        assert_eq!(
            eas["if"].as_str(),
            Some(
                "${{ !cancelled() && needs.bundle.result == 'success' \
                 && github.event_name == 'workflow_dispatch' }}"
            )
        );
    }

    const MOBILE_FILES: [&str; 14] = [
        "apps/vox-mental-tracker/a.vox",
        "crates/vox-codegen/src/lib.rs",
        "crates/vox-codegen-ts/src/lib.rs",
        "crates/vox-rn-codegen/src/lib.rs",
        "crates/vox-compiler/src/lib.rs",
        "crates/vox-ast/src/lib.rs",
        "contracts/tokens/a.json",
        "crates/vox-cli/src/commands/build.rs",
        "crates/vox-cli/src/pipeline.rs",
        "crates/vox-runtime-rn/src/lib.rs",
        "clients/runtime-rn/index.ts",
        "ci/expo-bundle-shim/a/index.js",
        ".github/actions/setup-rust/action.yml",
        ".github/workflows/mobile-eas-build.yml",
    ];
    const NOT_MOBILE_FILES: [&str; 3] = [
        "crates/vox-db/src/lib.rs",
        "crates/vox-cli/src/main.rs",
        "docs/a.md",
    ];

    #[test]
    fn queue_scope_mobile_pr_paths_match_the_script() {
        let doc = parse(MOBILE);
        let paths = &super::yaml_on_mapping(&doc)["pull_request"]["paths"];
        let starts = |file: &str| {
            paths.as_sequence().unwrap().iter().any(|p| {
                glob::Pattern::new(p.as_str().unwrap())
                    .unwrap()
                    .matches(file)
            })
        };
        for file in MOBILE_FILES {
            assert!(starts(file), "{file}");
        }
        for file in NOT_MOBILE_FILES {
            assert!(!starts(file), "{file}");
        }
    }

    fn step<'a>(job: &'a serde_yaml::Value, name: &str) -> &'a serde_yaml::Value {
        let steps = job["steps"].as_sequence().unwrap();
        steps
            .iter()
            .find(|s| s["name"].as_str() == Some(name))
            .unwrap_or_else(|| panic!("no step {name}"))
    }

    /// The filter in a step that decides if its job has work to do.
    fn job_filter(job: &str, step_name: &str) -> regex::Regex {
        let doc = parse(CI);
        let run = step(&doc["jobs"][job], step_name)["run"].as_str().unwrap();
        let pattern = run.split("grep -qE '").nth(1).unwrap();
        regex::Regex::new(pattern.split('\'').next().unwrap()).unwrap()
    }

    #[test]
    fn gui_rust_filter_accepts_every_path_that_vox_gui_reads() {
        let filter = job_filter("gui-rust", "vox-gui inputs changed?");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files: Vec<String> = vox_cli_ci::reader_map::ROWS
            .iter()
            .filter(|(_, readers, _)| readers.contains(&"vox-gui"))
            .map(|(key, _, _)| match root.join(key).is_dir() {
                true => format!("{key}/x"),
                false => key.to_string(),
            })
            .collect();
        assert!(files.len() > 5, "{files:?}");
        files.extend([".github/actions/x/action.yml".into(), "Cargo.lock".into()]);
        files.push("crates/vox-gui/src/lib.rs".into());
        for file in &files {
            assert!(filter.is_match(file), "{file}");
        }
        for file in ["docs/src/a.md", "Vox.toml.md", "crates/vox-db/src/lib.rs"] {
            assert!(!filter.is_match(file), "{file}");
        }
    }

    const METAL_PLUGIN: &str = "vox-plugin-mens-candle-metal";

    /// The Metal plugin's own crate, or a patched folder that it builds with, starts the macOS job.
    #[test]
    fn metal_is_due_for_every_patch_the_plugin_builds_with() {
        let doc = parse(CI);
        let step = step(&doc["jobs"]["build"], "Metal inputs changed?");
        assert_eq!(step["id"].as_str(), Some("metal"));
        let script = step["run"].as_str().unwrap();
        assert!(script.contains("/tmp/changed.txt"));
        let answer = |changed: Option<&str>| {
            let dir = tempfile::tempdir().unwrap();
            let (list, out) = (dir.path().join("changed"), dir.path().join("out"));
            if let Some(text) = changed {
                std::fs::write(&list, text).unwrap();
            }
            let script = script.replace("/tmp/changed.txt", list.to_str().unwrap());
            let status = std::process::Command::new("bash")
                .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", &script])
                .env("GITHUB_OUTPUT", &out)
                .status()
                .unwrap();
            assert!(status.success(), "{changed:?}");
            std::fs::read_to_string(out).unwrap()
        };

        let patches: Vec<String> = vox_cli_ci::reader_map::ROWS
            .iter()
            .filter(|(key, readers, _)| {
                key.starts_with("patches/") && readers.contains(&METAL_PLUGIN)
            })
            .map(|(key, _, _)| format!("{key}/src/lib.rs"))
            .collect();
        assert!(patches.len() >= 4, "{patches:?}");
        let own = [
            "crates/vox-plugin-mens-candle-metal/src/lib.rs",
            ".github/workflows/ci.yml",
            ".github/actions/setup-rust/action.yml",
        ];
        for file in patches.iter().map(String::as_str).chain(own) {
            let list = format!("docs/a.md\n{file}\n");
            assert_eq!(answer(Some(&list)), "metal=true\n", "{file}");
        }
        for file in [
            "patches/aegis-0.9.8/src/lib.rs",
            "docs/a.md",
            ".github/actions/install-linux-system-deps/action.yml",
            "crates/vox-db/src/lib.rs",
        ] {
            let list = format!("{file}\n");
            assert_eq!(answer(Some(&list)), "metal=false\n", "{file}");
        }
        // Without a list nobody knows, so the job runs.
        assert_eq!(answer(None), "metal=true\n");
        assert_eq!(answer(Some("")), "metal=true\n");
    }

    #[test]
    fn metal_job_compiles_the_plugin_on_macos_when_due() {
        let doc = parse(CI);
        assert_eq!(
            doc["jobs"]["build"]["outputs"]["metal"].as_str(),
            Some("${{ steps.metal.outputs.metal }}")
        );
        let job = &doc["jobs"]["metal"];
        assert_eq!(needs(job), ["build"]);
        assert_eq!(
            job["if"].as_str(),
            Some("needs.build.outputs.metal != 'false'")
        );
        assert_eq!(job["runs-on"].as_str(), Some("macos-latest"));
        assert!(job["continue-on-error"].is_null());
        let runs: Vec<&str> = job["steps"]
            .as_sequence()
            .unwrap()
            .iter()
            .filter_map(|s| s["run"].as_str())
            .collect();
        let check = format!("cargo check --all-targets -p {METAL_PLUGIN} --locked");
        assert_eq!(runs, [check]);
    }

    #[test]
    fn ui_filter_accepts_the_gate_and_the_actions_it_uses() {
        let filter = job_filter("ui", "UI changed?");
        for file in [
            ".github/workflows/ci.yml",
            ".github/actions/x/action.yml",
            "crates/vox-gui/ui/src/main.tsx",
            "crates/vox-orchestrator/src/orch_daemon/mod.rs",
        ] {
            assert!(filter.is_match(file), "{file}");
        }
        assert!(!filter.is_match(".github/workflows/nightly.yml"));
    }

    /// A rename must list both names, and git must not quote a name.
    #[test]
    fn diffs_that_feed_a_decision_list_plain_names_without_renames() {
        for (name, yml, count) in [("ci", CI, 7), ("nightly", NIGHTLY, 1)] {
            let diffs: Vec<&str> = yml
                .lines()
                .filter(|l| l.contains("--name-only") && l.contains("HEAD"))
                .collect();
            assert_eq!(diffs.len(), count, "{name}: {diffs:#?}");
            for diff in diffs {
                assert!(
                    diff.contains("git -c core.quotepath=off diff --no-renames --name-only"),
                    "{name}: {diff}"
                );
            }
        }
    }

    /// A status function is needed because `ssot-autoregen` is skipped on most PRs. `always()`
    /// would start shards in a run that the bot's push has just cancelled.
    #[test]
    fn tests_job_waits_for_the_build_and_the_bot_only() {
        let doc = parse(CI);
        let tests = &doc["jobs"]["tests"];
        assert_eq!(needs(tests), ["build", "ssot-autoregen"]);
        assert_eq!(
            tests["if"].as_str(),
            Some(
                "!cancelled() && needs.build.result == 'success' \
                 && needs.build.outputs.run_tests == 'true' \
                 && needs.ssot-autoregen.outputs.pushed != 'true'"
            )
        );
        assert_eq!(needs(&doc["jobs"]["linux"]), ["build"]);
        // Without a status function this also needs `build` to succeed.
        assert_eq!(
            doc["jobs"]["linux"]["if"].as_str(),
            Some("needs.build.outputs.compile != 'false'")
        );
    }

    #[test]
    fn vox_is_built_once_and_shared() {
        let builds = |yml: &str| yml.matches("cargo build -p vox-cli").count();
        assert_eq!(builds(CI), 1);
        let doc = parse(CI);
        let jobs = &doc["jobs"];
        let build = step(&jobs["build"], "Build vox CLI and the tools CI runs");
        assert!(
            build["run"].as_str().unwrap().contains(
                "cargo build -p vox-cli -p vox-drift-check -p vox-doc-pipeline --locked\n"
            )
        );

        let artifact = "vox-cli-bin-${{ github.sha }}";
        let upload = &step(&jobs["build"], "Upload vox CLI and tools")["with"];
        assert_eq!(upload["name"].as_str(), Some(artifact));
        for tool in ["vox", "vox-drift-check", "vox-doc-pipeline"] {
            let path = format!("target/debug/{tool}");
            let paths = upload["path"].as_str().unwrap();
            assert!(paths.lines().any(|l| l == path), "{path}");
        }
        for job in ["linux", "tests", "ssot-autoregen"] {
            // Only `name` and `path`: a run id or a repository would fetch a foreign binary.
            let with = &step(&jobs[job], "Download vox CLI and tools")["with"];
            assert_eq!(with.as_mapping().unwrap().len(), 2, "{job}");
            assert_eq!(with["name"].as_str(), Some(artifact), "{job}");
            assert_eq!(with["path"].as_str(), Some("target/debug"), "{job}");
        }
    }

    #[test]
    fn build_plans_the_tests_and_linux_keeps_the_checks() {
        let doc = parse(CI);
        let names = |job: &str| -> Vec<String> {
            let steps = doc["jobs"][job]["steps"].as_sequence().unwrap().iter();
            steps
                .filter_map(|s| s["name"].as_str().map(String::from))
                .collect()
        };
        let (build, linux) = (names("build"), names("linux"));
        for name in [
            "Affected crates",
            "Shadow plan (recording only)",
            "Upload shadow plan",
            "Toolchain bump?",
            "Plan tests",
            "cargo-deny licenses/bans/sources (dependency changes only)",
        ] {
            assert!(build.iter().any(|n| n == name), "{name}");
            assert!(!linux.iter().any(|n| n == name), "{name}");
        }
        for name in [
            "Fast tier (same checks as local `vox ci pre-push`)",
            "Test health & Hourglass gate",
            "Cross-harness scope hook unit tests",
            "Job-matrix change flags (ci-changes)",
            "Transfer budget (live measure + ratchet)",
            "DOM test-env ban (strict)",
            "Architecture check",
            "Clippy (affected)",
            "Rustdoc -D warnings (toolchain bump)",
        ] {
            assert!(linux.iter().any(|n| n == name), "{name}");
        }
        // The later jobs read these names; a missing output is an empty string there.
        let outputs = &doc["jobs"]["build"]["outputs"];
        for (name, value) in [
            ("p_args", "affected.outputs.p_args"),
            ("shard_list", "affected.outputs.shard_list"),
            ("shard_1_p_args", "affected.outputs.shard_1_p_args"),
            ("shard_2_p_args", "affected.outputs.shard_2_p_args"),
            ("shard_3_p_args", "affected.outputs.shard_3_p_args"),
            ("shard_4_p_args", "affected.outputs.shard_4_p_args"),
            ("shard_5_p_args", "affected.outputs.shard_5_p_args"),
            ("run_tests", "plan.outputs.run_tests"),
            ("toolchain", "bump.outputs.toolchain"),
            ("drift", "drift.outputs.drift"),
            ("compile", "scope.outputs.compile"),
        ] {
            let value = format!("${{{{ steps.{value} }}}}");
            assert_eq!(outputs[name].as_str(), Some(value.as_str()), "{name}");
        }
        let wanted = regex::Regex::new(r"needs\.build\.outputs\.(\w+)").unwrap();
        for name in wanted.captures_iter(CI) {
            assert!(!outputs[&name[1]].is_null(), "{}", &name[1]);
        }
    }

    /// The bot job runs the binary that `build` made. A hijacked action in either job could
    /// reach the token with write access.
    #[test]
    fn only_the_bot_job_can_write_and_actions_before_it_are_pinned() {
        let doc = parse(CI);
        assert_eq!(doc["permissions"]["contents"].as_str(), Some("read"));
        assert_eq!(doc["permissions"].as_mapping().unwrap().len(), 1);
        for (name, job) in doc["jobs"].as_mapping().unwrap() {
            let bot = name.as_str() == Some("ssot-autoregen");
            assert_eq!(job["permissions"].is_null(), !bot, "{name:?}");
        }
        let bot = &doc["jobs"]["ssot-autoregen"];
        assert_eq!(needs(bot), ["build"]);
        assert_eq!(
            bot["if"].as_str(),
            Some(
                "github.event_name == 'pull_request' \
                 && github.event.pull_request.head.repo.full_name == github.repository \
                 && needs.build.outputs.drift == 'true'"
            )
        );
        assert_eq!(
            bot["outputs"]["pushed"].as_str(),
            Some("${{ steps.commit.outputs.pushed }}")
        );
        let sha = regex::Regex::new(r"^[^@]+@[0-9a-f]{40}$").unwrap();
        for job in [bot, &doc["jobs"]["build"]] {
            for step in job["steps"].as_sequence().unwrap() {
                if let Some(uses) = step["uses"].as_str() {
                    assert!(uses.starts_with("./") || sha.is_match(uses), "{uses}");
                }
            }
        }
        // A step that hangs must fail the step, before the job's own limit cancels the job.
        let limit = |v: &serde_yaml::Value| v["timeout-minutes"].as_u64().unwrap();
        let steps: u64 = [
            "Download vox CLI and tools",
            "Regenerate committed SSOT artifacts",
            "Commit regenerated artifacts to the PR branch (only if drift)",
        ]
        .iter()
        .map(|name| limit(step(bot, name)))
        .sum();
        assert!(steps < limit(bot));
    }

    /// It rewrites files that the crate selection reads, and it must never cost a test run.
    #[test]
    fn drift_probe_is_last_and_cannot_fail_the_build() {
        let doc = parse(CI);
        let steps = doc["jobs"]["build"]["steps"].as_sequence().unwrap();
        let probe = steps.last().unwrap();
        assert_eq!(probe["id"].as_str(), Some("drift"));
        assert_eq!(probe["continue-on-error"].as_bool(), Some(true));
        assert!(probe["timeout-minutes"].as_u64().unwrap() <= 3);
        assert_eq!(
            probe["if"].as_str(),
            Some(
                "github.event_name == 'pull_request' \
                 && github.event.pull_request.head.repo.full_name == github.repository \
                 && steps.scope.outputs.compile != 'false'"
            )
        );
        // The bot must regenerate what the probe looked at.
        let regen = step(
            &doc["jobs"]["ssot-autoregen"],
            "Regenerate committed SSOT artifacts",
        );
        for command in ["vox run scripts/ssot-regen.vox", "git checkout -- "] {
            let lines = |s: &serde_yaml::Value| -> Vec<String> {
                let run = s["run"].as_str().unwrap().replace("\\\n", " ");
                let words = |l: &str| l.split_whitespace().collect::<Vec<_>>().join(" ");
                let hits = run.lines().filter(|l| l.contains(command)).map(words);
                hits.map(|l| l.split(" || ").next().unwrap().to_string())
                    .collect()
            };
            assert_eq!(lines(probe).len(), 1, "{command}");
            assert_eq!(lines(probe), lines(regen), "{command}");
        }
    }

    /// Runs the real `changes` script in a repository with two commits.
    #[cfg(unix)]
    mod script {
        use super::*;
        use std::path::Path;
        use std::process::Command;

        fn bash(dir: &Path, script: &str, env: &[(&str, &str)]) -> String {
            let out = Command::new("bash")
                .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script])
                .current_dir(dir)
                // Set inside a git hook; they would point git at the real repository.
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE")
                .envs(env.iter().copied())
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
            String::from_utf8(out.stdout).unwrap()
        }

        /// `before` and `after` are shell commands that make the two commits.
        struct Repo(tempfile::TempDir);
        impl Repo {
            fn new(before: &str, after: &str) -> Self {
                let dir = tempfile::tempdir().unwrap();
                let script = format!(
                    "git init -q repo; cd repo\n\
                     git config user.email t@example.com; git config user.name t\n\
                     git config commit.gpgsign false; git config core.hooksPath /dev/null\n\
                     put() {{ mkdir -p \"$(dirname \"$1\")\"; printf '%s\\n' \"$2\" > \"$1\"; }}\n\
                     put README x\n{before}\ngit add -A; git commit -qm a\n\
                     put README y\n{after}\ngit add -A; git commit -qm b\n"
                );
                bash(dir.path(), &script, &[]);
                Self(dir)
            }

            fn answer_for(&self, yml: &str, base: &str, path: &str) -> String {
                let doc = parse(yml);
                let step = doc["jobs"]["changes"]["steps"]
                    .as_sequence()
                    .unwrap()
                    .iter()
                    .find(|s| s["id"].as_str() == Some("scope"))
                    .unwrap();
                assert_eq!(step["shell"].as_str(), Some("bash"));
                let output = self.0.path().join("output");
                std::fs::write(&output, "").unwrap();
                let env = [
                    ("BASE_SHA", base),
                    ("GITHUB_OUTPUT", output.to_str().unwrap()),
                    ("PATH", path),
                ];
                bash(
                    &self.0.path().join("repo"),
                    step["run"].as_str().unwrap(),
                    &env,
                );
                std::fs::read_to_string(output).unwrap().trim().to_string()
            }

            fn base(&self) -> String {
                let out = bash(&self.0.path().join("repo"), "git rev-parse HEAD~1", &[]);
                out.trim().to_string()
            }

            fn answer(&self, yml: &str) -> String {
                self.answer_for(yml, &self.base(), &std::env::var("PATH").unwrap())
            }
        }

        /// The path list of `gui-rust` names few of the crates that `vox-gui` depends on, so it
        /// may only skip the tests of a PR. The merge queue always runs them.
        #[test]
        fn gui_rust_tests_are_skipped_on_pull_requests_only() {
            let doc = parse(CI);
            let script = step(&doc["jobs"]["gui-rust"], "vox-gui inputs changed?")["run"]
                .as_str()
                .unwrap();
            let docs = Repo::new("", "put docs/a.md x");
            let gui = Repo::new("", "put crates/vox-gui/src/lib.rs x");
            for (repo, event, wanted) in [
                (&docs, "pull_request", "run=false"),
                (&docs, "merge_group", "run=true"),
                (&docs, "", "run=true"),
                (&gui, "pull_request", "run=true"),
                (&gui, "merge_group", "run=true"),
            ] {
                let tmp = repo.0.path();
                let script = script.replace("/tmp/", &format!("{}/", tmp.display()));
                let output = tmp.join("output");
                std::fs::write(&output, "").unwrap();
                let env = [
                    ("BASE_SHA", &*repo.base()),
                    ("GITHUB_EVENT_NAME", event),
                    ("GITHUB_OUTPUT", output.to_str().unwrap()),
                ];
                bash(&tmp.join("repo"), &script, &env);
                let got = std::fs::read_to_string(&output).unwrap();
                assert!(got.lines().any(|l| l == wanted), "{event}: {got}");
            }
        }

        /// What the real "Affected crates" step does with a given answer of `vox`.
        mod affected_step {
            use super::*;

            struct Outcome {
                passed: bool,
                /// `vox` was called with `--narrow`.
                narrow: bool,
                /// `p_args` as the later steps see it.
                p_args: Option<String>,
                shard_list: Option<String>,
                /// The changed paths that `vox` got, if it was called.
                asked: Option<Vec<String>>,
            }

            /// Runs the step in `repo` with a fake `vox` that writes `answer` and exits `code`.
            fn run(repo: &Repo, base: &str, answer: &str, code: i32) -> Outcome {
                run_for("merge_group", repo, base, answer, code)
            }

            /// An `answer` of [`REAL`] calls the real `vox` instead.
            const REAL: &str = "real";

            fn run_for(event: &str, repo: &Repo, base: &str, answer: &str, code: i32) -> Outcome {
                let tmp = repo.0.path();
                let doc = parse(CI);
                let step = step(&doc["jobs"]["build"], "Affected crates");
                assert_eq!(step["shell"].as_str(), Some("bash"));
                let step = step["run"].as_str().unwrap();
                let step = step.replace("/tmp/", &format!("{}/", tmp.display()));
                // `answer` is a file, and the step gets its exit code as text.
                let script = format!(
                    "rm -f ../asked ../narrow ../affected.out ../output; touch ../output\n\
                     mkdir -p target/debug\n\
                     cat > target/debug/vox <<'EOF'\n\
                     #!/bin/bash\n\
                     [ \"$ANSWER\" != real ] || exec \"$REAL_VOX\" \"$@\"\n\
                     while [ $# -gt 0 ]; do\n\
                     case \"$1\" in\n\
                     --narrow) touch ../narrow ;;\n\
                     --changed) cp \"$2\" ../asked ;;\n\
                     --github-output) printf '%s' \"$ANSWER\" > \"$2\" ;;\n\
                     esac; shift; done\n\
                     exit {code}\n\
                     EOF\n\
                     chmod +x target/debug/vox\n\
                     (bash --noprofile --norc -eo pipefail -c \"$STEP\") >&2 && echo passed || echo failed\n"
                );
                let at = |name: &str| tmp.join(name).to_str().unwrap().to_string();
                let env = [
                    ("ANSWER", answer),
                    ("REAL_VOX", env!("CARGO_BIN_EXE_vox")),
                    // Always set: these tests run inside GitHub Actions and would inherit it.
                    ("GITHUB_EVENT_NAME", event),
                    ("STEP", &step),
                    ("BASE_SHA", base),
                    ("GITHUB_OUTPUT", &at("output")),
                    ("GITHUB_STEP_SUMMARY", &at("summary")),
                ];
                let passed = bash(&tmp.join("repo"), &script, &env).trim() == "passed";
                let output = std::fs::read_to_string(at("output")).unwrap();
                let value = |name: &str| {
                    let line = output.lines().find_map(|l| l.strip_prefix(name));
                    line.map(String::from)
                };
                Outcome {
                    passed,
                    narrow: tmp.join("narrow").exists(),
                    p_args: value("p_args="),
                    shard_list: value("shard_list="),
                    asked: std::fs::read_to_string(at("asked"))
                        .ok()
                        .map(|t| t.lines().map(String::from).collect()),
                }
            }

            const WHOLE: &str = "--workspace --exclude vox-gui";

            #[test]
            fn affected_step_follows_the_answer_and_widens_without_one() {
                let repo = Repo::new("", "");
                let base = repo.base();
                for (answer, p_args) in [
                    ("full=false\naffected_p_args=\nshard_list=[]\n", ""),
                    ("full=true\naffected_p_args=\nshard_list=[1]\n", WHOLE),
                    (
                        "full=false\naffected_p_args=-p vox-gui -p vox-db\nshard_list=[1]\n",
                        "-p vox-db",
                    ),
                    ("affected_p_args=-p vox-db\nshard_list=[1]\n", WHOLE),
                    ("affected_p_args=\nshard_list=[]\n", WHOLE),
                    ("full=false\nshard_list=[1]\n", WHOLE),
                ] {
                    let got = run(&repo, &base, answer, 0);
                    assert!(got.passed, "{answer}");
                    assert_eq!(got.p_args.as_deref(), Some(p_args), "{answer}");
                    let shards = answer.lines().find_map(|l| l.strip_prefix("shard_list="));
                    assert_eq!(got.shard_list.as_deref(), shards, "{answer}");
                }
            }

            #[test]
            fn affected_step_narrows_pull_requests_and_nothing_else() {
                let repo = Repo::new("", "");
                let good = "full=false\naffected_p_args=\nshard_list=[]\n";
                for (event, narrow) in [
                    ("pull_request", true),
                    ("merge_group", false),
                    ("pull_request_target", false),
                    ("push", false),
                    ("", false),
                ] {
                    let got = run_for(event, &repo, &repo.base(), good, 0);
                    assert!(got.passed, "{event}");
                    assert_eq!(got.narrow, narrow, "{event}");
                }
            }

            /// A break that only an indirect dependent shows: the PR run leaves that crate out,
            /// the merge queue tests it.
            #[test]
            fn affected_step_tests_an_indirect_dependent_in_the_queue_only() {
                let graph =
                    r#"{"schema_version":1,"crates":{"leaf":[],"mid":["leaf"],"top":["mid"]}}"#;
                let repo = Repo::new(
                    &format!("put contracts/ci/crate-graph.v1.json '{graph}'"),
                    // Only the crate changes: nobody knows who reads a file named README.
                    "put README x; put crates/leaf/src/lib.rs x",
                );
                for (event, p_args) in [
                    ("pull_request", "-p leaf -p mid"),
                    ("merge_group", "-p leaf -p mid -p top"),
                ] {
                    let got = run_for(event, &repo, &repo.base(), REAL, 0);
                    assert!(got.passed, "{event}");
                    assert_eq!(got.p_args.as_deref(), Some(p_args), "{event}");
                    assert!(got.shard_list.is_some(), "{event}");
                }
            }

            #[test]
            fn affected_step_fails_when_it_cannot_know() {
                let repo = Repo::new("", "");
                let good = "full=false\naffected_p_args=\nshard_list=[]\n";
                assert!(run(&repo, &repo.base(), good, 0).passed);
                assert!(!run(&repo, &repo.base(), good, 1).passed, "vox failed");
                for base in ["", &"1".repeat(40)] {
                    let got = run(&repo, base, good, 0);
                    assert!(!got.passed && got.asked.is_none(), "base {base:?}");
                }
            }

            #[test]
            fn affected_step_asks_about_every_change() {
                let good = "full=false\naffected_p_args=\nshard_list=[]\n";
                // Every `Repo` changes README; a filter before `vox` would skip it.
                let readme = Repo::new("", "");
                let got = run(&readme, &readme.base(), good, 0);
                assert_eq!(got.asked.unwrap(), ["README"]);

                // Both names of a moved file, and a name git would quote.
                let repo = Repo::new(
                    "put mens/a 'the same long line in both commits'",
                    "mkdir scripts; mv mens/a scripts/a; put docs/é.md x",
                );
                let got = run(&repo, &repo.base(), good, 0);
                assert_eq!(
                    got.asked.unwrap(),
                    ["README", "docs/é.md", "mens/a", "scripts/a"]
                );
            }
        }

        /// The docs job takes the `vox` that CI built for the same commit, or builds it.
        mod docs_build {
            use super::*;

            const DOCS: &str = include_str!("../../../.github/workflows/docs-quality.yml");
            const SHA: &str = "1111111111111111111111111111111111111111";
            const HEAD: &str = "2222222222222222222222222222222222222222";

            /// `gh api` prints `RUNS`; `gh run download` leaves `FILES`, except for the run `BAD`.
            const GH: &str = r#"#!/bin/bash
echo "gh $*" >> "$LOG"
if [ "$1" = api ]; then
  [ "$RUNS" != fail ] || exit 1
  [ -z "$RUNS" ] || printf '%s\n' $RUNS
  exit 0
fi
run=$3
while [ "$1" != -D ]; do shift; done
for f in $FILES; do echo built > "$2/$f"; done
[ "$run" != "$BAD" ] || exit 124
"#;

            struct Outcome {
                passed: bool,
                /// The line that says which build was used.
                said: String,
                /// Every call of `gh`, `timeout` and `cargo`.
                calls: Vec<String>,
                /// Both tools are in `target/debug` and executable.
                ready: bool,
            }

            fn run(event: &str, runs: &str, files: &str, bad: &str, cargo: &str) -> Outcome {
                use std::os::unix::fs::PermissionsExt;
                let doc = parse(DOCS);
                let step = step(&doc["jobs"]["docs-quality"], "Build docs tooling");
                assert_eq!(step["id"].as_str(), Some("build_tools"));
                assert_eq!(step["shell"].as_str(), Some("bash"));
                let env = &step["env"];
                assert_eq!(env["GH_TOKEN"].as_str(), Some("${{ github.token }}"));
                assert_eq!(
                    env["HEAD_SHA"].as_str(),
                    Some("${{ github.event.pull_request.head.sha || github.sha }}")
                );

                let dir = tempfile::tempdir().unwrap();
                let bin = dir.path().join("bin");
                std::fs::create_dir(&bin).unwrap();
                for (name, text) in [
                    ("gh", GH),
                    (
                        "timeout",
                        "#!/bin/bash\necho \"timeout $1\" >> \"$LOG\"; shift; exec \"$@\"\n",
                    ),
                    (
                        "cargo",
                        "#!/bin/bash\necho \"cargo $*\" >> \"$LOG\"; exit $CARGO\n",
                    ),
                ] {
                    std::fs::write(bin.join(name), text).unwrap();
                    let mode = std::fs::Permissions::from_mode(0o755);
                    std::fs::set_permissions(bin.join(name), mode).unwrap();
                }
                let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
                let log = dir.path().join("log");
                let out = Command::new("bash")
                    .args(["--noprofile", "--norc", "-eo", "pipefail", "-c"])
                    .arg(step["run"].as_str().unwrap())
                    .current_dir(dir.path())
                    .env("PATH", path)
                    .env("LOG", &log)
                    .env("GITHUB_EVENT_NAME", event)
                    .env("GITHUB_REPOSITORY", "o/r")
                    .env("GITHUB_SHA", SHA)
                    .env("HEAD_SHA", if event == "push" { SHA } else { HEAD })
                    .envs([
                        ("RUNS", runs),
                        ("FILES", files),
                        ("BAD", bad),
                        ("CARGO", cargo),
                    ])
                    .output()
                    .unwrap();
                let text = String::from_utf8(out.stdout).unwrap();
                let said: Vec<&str> = text.lines().filter(|l| l.starts_with("vox: ")).collect();
                assert_eq!(said.len(), 1, "{text}");
                let calls = std::fs::read_to_string(log).unwrap();
                Outcome {
                    passed: out.status.success(),
                    said: said[0].to_string(),
                    calls: calls.lines().map(String::from).collect(),
                    ready: ["vox", "vox-doc-pipeline"].iter().all(|name| {
                        std::fs::metadata(dir.path().join("target/debug").join(name))
                            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                    }),
                }
            }

            const ALL: &str = "vox vox-doc-pipeline vox-drift-check";
            const BUILD: &str = "cargo build -p vox-cli -p vox-doc-pipeline";

            #[test]
            fn docs_build_takes_the_ci_build_of_the_same_commit() {
                for (event, ci_event, head) in [
                    ("push", "merge_group", SHA),
                    ("pull_request", "pull_request", HEAD),
                ] {
                    // The first run has no build, the second one has.
                    let got = run(event, "7 8", ALL, "7", "1");
                    assert!(got.passed && got.ready, "{event}");
                    assert_eq!(got.said, format!("vox: from CI run 8 for {SHA}"));
                    let query = format!(
                        "repos/o/r/actions/workflows/ci.yml/runs?event={ci_event}&head_sha={head}&"
                    );
                    assert!(got.calls[1].contains(&query), "{:?}", got.calls);
                    let gh = |c: &&String| c.starts_with("gh run download ");
                    let downloads: Vec<_> = got.calls.iter().filter(gh).collect();
                    assert_eq!(downloads.len(), 2, "{:?}", got.calls);
                    for call in downloads {
                        assert!(call.contains(&format!("-n vox-cli-bin-{SHA} ")), "{call}");
                    }
                    // Each call to GitHub has a limit of two minutes.
                    let limits = got.calls.iter().filter(|c| *c == "timeout 120").count();
                    assert_eq!(limits, 3, "{:?}", got.calls);
                }
            }

            #[test]
            fn docs_build_builds_when_there_is_no_usable_build() {
                for (runs, files, bad, why) in [
                    ("fail", ALL, "", "lookup failed"),
                    ("", ALL, "", "no CI run"),
                    ("7", ALL, "7", "no build in CI run 7"),
                    ("7", "vox", "", "incomplete build in CI run 7"),
                    ("7", "vox-doc-pipeline", "", "incomplete build in CI run 7"),
                ] {
                    for event in ["push", "pull_request"] {
                        let got = run(event, runs, files, bad, "0");
                        assert!(got.passed && !got.ready, "{why}");
                        assert_eq!(got.said, format!("vox: built here ({why})"));
                        assert_eq!(got.calls.last().unwrap(), BUILD);
                        let builds = got.calls.iter().filter(|c| c.starts_with("cargo"));
                        assert_eq!(builds.count(), 1, "{:?}", got.calls);
                        assert!(!run(event, runs, files, bad, "1").passed, "failed build");
                    }
                }
            }

            #[test]
            fn docs_build_wiring() {
                let doc = parse(DOCS);
                let rights = |v: &serde_yaml::Value| -> Vec<String> {
                    let all = v["permissions"].as_mapping().unwrap().iter();
                    all.map(|(k, v)| format!("{}: {}", k.as_str().unwrap(), v.as_str().unwrap()))
                        .collect()
                };
                assert_eq!(rights(&doc), ["contents: read"]);
                assert_eq!(
                    rights(&doc["jobs"]["docs-quality"]),
                    ["contents: read", "pull-requests: write", "actions: read"]
                );
                let ci = parse(CI);
                let upload = step(&ci["jobs"]["build"], "Upload vox CLI and tools");
                let with = &upload["with"];
                assert_eq!(with["name"].as_str(), Some("vox-cli-bin-${{ github.sha }}"));
                let paths: Vec<_> = with["path"].as_str().unwrap().lines().collect();
                for tool in ["target/debug/vox", "target/debug/vox-doc-pipeline"] {
                    assert!(paths.contains(&tool), "{tool}");
                }
            }
        }

        /// The real scripts behind the split into `build`, `linux` and `tests`.
        mod one_build {
            use super::*;

            /// Runs a step script the way GitHub does: did it pass, and what did it output?
            fn run(dir: &Path, script: &str, env: &[(&str, &str)]) -> (bool, String) {
                let output = tempfile::NamedTempFile::new().unwrap();
                let status = Command::new("bash")
                    .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script])
                    .current_dir(dir)
                    .env_remove("GIT_DIR")
                    .env_remove("GIT_WORK_TREE")
                    .env_remove("GIT_INDEX_FILE")
                    .env("GITHUB_OUTPUT", output.path())
                    .envs(env.iter().copied())
                    .output()
                    .unwrap()
                    .status;
                let text = std::fs::read_to_string(output.path()).unwrap();
                (status.success(), text.trim().to_string())
            }

            const NAMES: [&str; 7] = [
                "BUILD",
                "COMPILE",
                "LINUX",
                "TESTS",
                "RUN_TESTS",
                "UI",
                "GUI_RUST",
            ];
            /// (values for `NAMES`, may the PR merge?)
            const GATE_CASES: [([&str; 7], bool); 33] = {
                const OK: &str = "success";
                [
                    ([OK, "true", OK, OK, "true", OK, OK], true),
                    ([OK, "true", OK, "skipped", "false", OK, OK], true),
                    (["failure", "true", OK, OK, "true", OK, OK], false),
                    (["cancelled", "true", OK, OK, "true", OK, OK], false),
                    (["skipped", "true", OK, "skipped", "false", OK, OK], false),
                    (["", "true", OK, "skipped", "false", OK, OK], false),
                    ([OK, "true", "failure", OK, "true", OK, OK], false),
                    ([OK, "true", "cancelled", OK, "true", OK, OK], false),
                    ([OK, "true", "skipped", OK, "true", OK, OK], false),
                    ([OK, "true", OK, "skipped", "true", OK, OK], false),
                    ([OK, "true", OK, "failure", "true", OK, OK], false),
                    ([OK, "true", OK, "cancelled", "true", OK, OK], false),
                    ([OK, "true", OK, OK, "false", OK, OK], false),
                    ([OK, "true", OK, "failure", "false", OK, OK], false),
                    ([OK, "true", OK, OK, "", OK, OK], false),
                    ([OK, "true", OK, "skipped", "", OK, OK], false),
                    ([OK, "true", OK, "skipped", "no", OK, OK], false),
                    ([OK, "true", OK, OK, "true", "failure", OK], false),
                    ([OK, "true", OK, OK, "true", "skipped", OK], false),
                    ([OK, "true", OK, OK, "true", OK, "failure"], false),
                    ([OK, "true", OK, OK, "true", OK, "cancelled"], false),
                    ([OK, "true", OK, OK, "true", OK, "skipped"], false),
                    // Nothing to compile: `linux` and the tests must both be skipped.
                    ([OK, "false", "skipped", "skipped", "false", OK, OK], true),
                    ([OK, "false", OK, "skipped", "false", OK, OK], false),
                    ([OK, "false", "failure", "skipped", "false", OK, OK], false),
                    (
                        [OK, "false", "cancelled", "skipped", "false", OK, OK],
                        false,
                    ),
                    ([OK, "false", "skipped", OK, "true", OK, OK], false),
                    ([OK, "false", "skipped", "skipped", "true", OK, OK], false),
                    ([OK, "", OK, OK, "true", OK, OK], false),
                    ([OK, "", "skipped", "skipped", "false", OK, OK], false),
                    ([OK, "no", OK, OK, "true", OK, OK], false),
                    ([OK, "no", "skipped", "skipped", "false", OK, OK], false),
                    ([OK, "true", "skipped", "skipped", "false", OK, OK], false),
                ]
            };

            /// (result of `metal`, is it due?, may the PR merge?), with every other job green.
            const METAL_CASES: [(&str, &str, bool); 8] = [
                ("skipped", "false", true),
                ("success", "true", true),
                ("skipped", "true", false),
                ("failure", "true", false),
                ("cancelled", "true", false),
                ("failure", "false", false),
                ("skipped", "", false),
                ("", "", false),
            ];

            fn wrong_gate_answers(script: &str) -> Vec<Vec<&'static str>> {
                let dir = tempfile::tempdir().unwrap();
                let (green, _) = GATE_CASES[0];
                let not_due = GATE_CASES.map(|(values, merge)| (values, "skipped", "false", merge));
                let metal = METAL_CASES.map(|(result, due, merge)| (green, result, due, merge));
                not_due
                    .into_iter()
                    .chain(metal)
                    .filter(|(values, result, due, merge)| {
                        let mut env: Vec<_> = NAMES.into_iter().zip(*values).collect();
                        env.extend([("METAL", *result), ("METAL_DUE", *due)]);
                        run(dir.path(), script, &env).0 != *merge
                    })
                    .map(|(values, result, due, _)| [&values[..], &[result, due]].concat())
                    .collect()
            }

            #[test]
            fn gate_passes_only_when_every_job_did_its_work() {
                let doc = parse(CI);
                let step = &doc["jobs"]["gate"]["steps"][0];
                let env = step["env"].as_mapping().unwrap();
                let names = NAMES.into_iter().chain(["METAL", "METAL_DUE"]);
                assert_eq!(env.len(), NAMES.len() + 2);
                for (name, value) in names.zip([
                    "build.result",
                    "build.outputs.compile",
                    "linux.result",
                    "tests.result",
                    "build.outputs.run_tests",
                    "ui.result",
                    "gui-rust.result",
                    "metal.result",
                    "build.outputs.metal",
                ]) {
                    let value = format!("${{{{ needs.{value} }}}}");
                    assert_eq!(env[name].as_str(), Some(value.as_str()));
                }
                let script = step["run"].as_str().unwrap();
                assert!(wrong_gate_answers(script).is_empty());

                // Every line that can fail the gate is needed.
                let checks: Vec<&str> = script.lines().filter(|l| l.contains("exit 1")).collect();
                assert_eq!(checks.len(), 8);
                for check in checks {
                    let without = script.replacen(check, "", 1);
                    assert!(!wrong_gate_answers(&without).is_empty(), "{check}");
                }
            }

            const SCOPE: &str = "Does a crate read the changed files?";
            const MAP: &str = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../vox-cli-ci/src/reader_map.rs"
            );
            const MAP_IN_REPO: &str = "crates/vox-cli-ci/src/reader_map.rs";

            /// A step script of `build` that keeps its files in `tmp`.
            fn build_script(name: &str, tmp: &Path) -> String {
                let doc = parse(CI);
                let step = step(&doc["jobs"]["build"], name);
                assert_eq!(step["shell"].as_str(), Some("bash"));
                let script = step["run"].as_str().unwrap();
                script.replace("/tmp/", &format!("{}/", tmp.display()))
            }

            /// The answer of the real script when `git diff` prints `changed` and exits `code`.
            fn scope(dir: &Path, changed: &[&str], code: i32, event: &str) -> String {
                use std::os::unix::fs::PermissionsExt;
                let bin = dir.join("bin");
                std::fs::create_dir_all(&bin).unwrap();
                let list: String = changed.iter().map(|c| format!("{c}\n")).collect();
                std::fs::write(dir.join("list"), list).unwrap();
                let fake = format!("#!/bin/bash\ncat '{}/list'\nexit {code}\n", dir.display());
                std::fs::write(bin.join("git"), fake).unwrap();
                let mode = std::fs::Permissions::from_mode(0o755);
                std::fs::set_permissions(bin.join("git"), mode).unwrap();
                let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
                let env = [("PATH", &*path), ("BASE_SHA", "base"), ("EVENT", event)];
                let (passed, output) = run(dir, &build_script(SCOPE, dir), &env);
                assert!(passed, "{changed:?}");
                output
            }

            fn dir_with_map() -> tempfile::TempDir {
                let dir = tempfile::tempdir().unwrap();
                let map = dir.path().join(MAP_IN_REPO);
                std::fs::create_dir_all(map.parent().unwrap()).unwrap();
                std::fs::copy(MAP, map).unwrap();
                dir
            }

            fn names_without_readers() -> Vec<&'static str> {
                let rows = vox_cli_ci::reader_map::ROWS.iter();
                rows.filter(|(key, readers, _)| readers.is_empty() && !key.contains('/'))
                    .map(|(key, _, _)| *key)
                    .collect()
            }

            /// The script reads `reader_map.rs` as text, before `vox` exists.
            #[test]
            fn scope_step_agrees_with_the_reader_map() {
                use std::collections::BTreeMap;
                let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
                let mut names: BTreeMap<String, BTreeMap<bool, String>> = BTreeMap::new();
                for file in bash(&root, "git -c core.quotepath=off ls-files", &[]).lines() {
                    let unread = vox_cli_ci::reader_map::row_for(file)
                        .is_some_and(|(key, readers, _)| readers.is_empty() && !key.contains('/'));
                    let name = file.split('/').next().unwrap().to_string();
                    names.entry(name).or_default().insert(unread, file.into());
                }
                let dir = dir_with_map();
                let mut skipped = 0;
                for (name, files) in &names {
                    // The script sees only the first part of a path.
                    assert_eq!(files.len(), 1, "{name}: some files have readers: {files:?}");
                    let (unread, file) = files.first_key_value().unwrap();
                    let wanted = format!("compile={}", !unread);
                    assert_eq!(
                        scope(dir.path(), &[file], 0, "pull_request"),
                        wanted,
                        "{file}"
                    );
                    skipped += usize::from(*unread);
                }
                assert!(skipped > 5 && skipped < names.len(), "{skipped}");
            }

            #[test]
            fn scope_step_compiles_unless_it_is_certain() {
                let dir = dir_with_map();
                let dir = dir.path();
                let (yes, no, pr) = ("compile=true", "compile=false", "pull_request");
                let planning = ".planning/a.md";
                let all = names_without_readers();
                assert_eq!(scope(dir, &all, 0, pr), no);
                assert_eq!(scope(dir, &[planning, ".planning/b/c.md"], 0, pr), no);
                for changed in [
                    &[planning, "docs/a.md"][..],
                    &["docs/a.md", planning],
                    &["never-listed/a.md"],
                    &["docs/.planning/a.md"],
                    &[".planning2/a.md"],
                    &["*"],
                    &["\".planning/a\\nb\""], // git quotes a name with a line break
                    &[],
                ] {
                    assert_eq!(scope(dir, changed, 0, pr), yes, "{changed:?}");
                }
                // A long list whose first name decides.
                let mut long = vec!["docs/a.md"];
                long.resize(20_000, planning);
                assert_eq!(scope(dir, &long, 0, pr), yes);

                assert_eq!(scope(dir, &[planning], 1, pr), yes, "git failed");
                assert_eq!(scope(dir, &[planning], 0, "merge_group"), yes);
                std::fs::write(dir.join(MAP_IN_REPO), "pub const ROWS: &[Row] = &[];\n").unwrap();
                assert_eq!(scope(dir, &[planning], 0, pr), yes, "no row");
                std::fs::remove_file(dir.join(MAP_IN_REPO)).unwrap();
                assert_eq!(scope(dir, &[planning], 0, pr), yes, "no map");
            }

            /// With real git: both names of a moved file count, and an unknown base compiles.
            #[test]
            fn scope_step_reads_the_real_diff() {
                let answer = |before: &str, after: &str, base: Option<&str>| {
                    let copy = format!(
                        "mkdir -p crates/vox-cli-ci/src; cp '{MAP}' {MAP_IN_REPO}\n{before}"
                    );
                    // `Repo` changes README in both commits; undo that.
                    let repo = Repo::new(&copy, &format!("put README x\n{after}"));
                    let real = repo.base();
                    let env = [
                        ("BASE_SHA", base.unwrap_or(&real)),
                        ("EVENT", "pull_request"),
                    ];
                    let script = build_script(SCOPE, repo.0.path());
                    run(&repo.0.path().join("repo"), &script, &env)
                };
                let is = |compile: bool| (true, format!("compile={compile}"));
                let planning = "put .planning/a.md x";
                assert_eq!(answer("", planning, None), is(false));
                assert_eq!(answer("", planning, Some("")), is(true));
                assert_eq!(answer("", planning, Some(&"1".repeat(40))), is(true));
                let text = "'the same long line in both commits'";
                assert_eq!(
                    answer(
                        &format!("put crates/a.rs {text}"),
                        "mkdir .planning; mv crates/a.rs .planning/a.rs",
                        None
                    ),
                    is(true)
                );
            }

            #[test]
            fn build_skips_only_what_compiles_when_nothing_reads_the_change() {
                let doc = parse(CI);
                let steps = doc["jobs"]["build"]["steps"].as_sequence().unwrap();
                let label = |s: &serde_yaml::Value| -> String {
                    let text = s["name"].as_str().or(s["uses"].as_str()).unwrap();
                    text.split('@').next().unwrap().to_string()
                };
                let at = |name: &str| steps.iter().position(|s| label(s) == name).unwrap();
                assert_eq!(at(SCOPE), at("Retry actions/checkout") + 1);
                assert_eq!(steps[at(SCOPE)]["id"].as_str(), Some("scope"));
                assert!(steps[at(SCOPE)]["if"].is_null());
                let skipped: Vec<String> = steps
                    .iter()
                    .filter(|s| {
                        let cond = s["if"].as_str().unwrap_or_default();
                        cond.ends_with("steps.scope.outputs.compile != 'false'")
                    })
                    .map(label)
                    .collect();
                assert_eq!(
                    skipped,
                    [
                        "./.github/actions/install-linux-system-deps",
                        "Swatinem/rust-cache",
                        "Build vox CLI and the tools CI runs",
                        "Upload vox CLI and tools",
                        "Affected crates",
                        "Shadow plan (recording only)",
                        "Upload shadow plan",
                        "Generated files out of date?",
                    ]
                );
            }

            /// The licence rules have no reader in Rust, but cargo-deny reads them.
            #[test]
            fn cargo_deny_still_runs_when_nothing_is_compiled() {
                let dir = dir_with_map();
                let fake = "#!/bin/sh\n[ \"$1\" = deny ] && touch called\n";
                let path = crate::path_with_fake_cargo(dir.path(), fake);
                let name = "cargo-deny licenses/bans/sources (dependency changes only)";
                let script = build_script(name, dir.path());
                for (changed, called) in [
                    (vec![".planning/a.md"], false),
                    (names_without_readers(), true),
                ] {
                    let answer = scope(dir.path(), &changed, 0, "pull_request");
                    assert_eq!(answer, "compile=false");
                    assert!(run(dir.path(), &script, &[("PATH", &path)]).0);
                    assert_eq!(dir.path().join("called").exists(), called, "{changed:?}");
                }
            }

            /// These packages are not in the workspace, and no other PR check runs them.
            #[test]
            fn packages_outside_the_workspace_are_checked_when_they_change() {
                const SHIM: &str = "--manifest-path crates/vox-cargo-shim/Cargo.toml";
                let doc = parse(CI);
                let (clippy, test) = (
                    format!("cargo clippy {SHIM} --all-targets -- -D warnings"),
                    format!("cargo test {SHIM}"),
                );
                let ui = ["pnpm/action-setup@", "actions/setup-node@"];
                for (job, filter, output, name, folder, setup, commands, files) in [
                    (
                        "ui",
                        "UI changed?",
                        "vscode",
                        "VS Code extension",
                        Some("apps/editor/vox-vscode"),
                        &ui[..],
                        &["npm ci", "npm run compile", "npm run lint"][..],
                        &[
                            "apps/editor/vox-vscode/src/a.ts",
                            "contracts/mcp/tool-registry.canonical.yaml",
                            "crates/vox-orchestrator-mcp/src/tool_aliases.rs",
                            ".github/workflows/ci.yml",
                        ][..],
                    ),
                    (
                        "ui",
                        "UI changed?",
                        "visualizer",
                        "Visualizer",
                        Some("apps/experimental/visualizer"),
                        &ui[..],
                        &[
                            "pnpm install --frozen-lockfile",
                            "pnpm run build",
                            "pnpm run test:ingest",
                        ][..],
                        &[
                            "apps/experimental/visualizer/src/a.ts",
                            ".github/workflows/ci.yml",
                        ][..],
                    ),
                    (
                        "gui-rust",
                        "vox-gui inputs changed?",
                        "shim",
                        "Cargo shim",
                        None,
                        &["./.github/actions/setup-rust"][..],
                        &[&*clippy, &*test][..],
                        &[
                            "crates/vox-cargo-shim/src/main.rs",
                            "crates/vox-build-queue/src/lib.rs",
                            "rust-toolchain.toml",
                        ][..],
                    ),
                ] {
                    assert!(needs(&doc["jobs"]["gate"]).contains(&job));
                    let job = &doc["jobs"][job];
                    let filter = step(job, filter);
                    let wanted = format!(
                        "steps.{}.outputs.{output} == 'true'",
                        filter["id"].as_str().unwrap()
                    );

                    let check = step(job, name);
                    assert_eq!(check["if"].as_str(), Some(&*wanted));
                    assert_eq!(check["working-directory"].as_str(), folder, "{name}");
                    assert!(check["continue-on-error"].is_null(), "{name}");
                    assert!(check["timeout-minutes"].as_u64().unwrap() <= 8, "{name}");
                    let lines: Vec<&str> = check["run"].as_str().unwrap().lines().collect();
                    assert_eq!(lines, commands, "{name}");
                    let before = job["steps"].as_sequence().unwrap().iter();
                    let before: Vec<_> = before.take_while(|s| *s != check).collect();
                    for tool in setup {
                        let uses = |s: &&&serde_yaml::Value| {
                            s["uses"].as_str().is_some_and(|u| u.starts_with(tool))
                        };
                        let tool_step = before.iter().find(uses).unwrap();
                        assert!(
                            tool_step["if"].as_str().unwrap().contains(&wanted),
                            "{tool}"
                        );
                    }

                    // The real filter script. Every `Repo` changes README.
                    let script = filter["run"].as_str().unwrap();
                    let answer = |after: &str, base: Option<&str>| {
                        let repo = Repo::new("", after);
                        let real = repo.base();
                        let script =
                            script.replace("/tmp/", &format!("{}/", repo.0.path().display()));
                        let env = [("BASE_SHA", base.unwrap_or(&real))];
                        let (passed, out) = run(&repo.0.path().join("repo"), &script, &env);
                        assert!(passed);
                        let line = out
                            .lines()
                            .find_map(|l| l.strip_prefix(&*format!("{output}=")));
                        line.unwrap().to_string()
                    };
                    for file in files {
                        assert_eq!(answer(&format!("put {file} x"), None), "true", "{file}");
                    }
                    assert_eq!(answer("put docs/a.md x", None), "false", "{name}");
                    assert_eq!(answer("", Some("HEAD")), "false", "{name}: no change");
                    assert_eq!(answer("", Some("")), "true", "{name}: no base");
                    assert_eq!(
                        answer("", Some(&"1".repeat(40))),
                        "true",
                        "{name}: unknown base"
                    );
                }
            }

            const INVENTORY: &str = "contracts/reports/test-inventory.v1.json";

            fn repo_with_reports() -> Repo {
                Repo::new(&format!("put {INVENTORY} old; put generated old"), "")
            }

            #[test]
            fn drift_probe_reports_only_what_the_bot_would_commit() {
                let doc = parse(CI);
                let steps = doc["jobs"]["build"]["steps"].as_sequence().unwrap();
                let script = steps.last().unwrap()["run"].as_str().unwrap();
                let inventory = format!("echo new > {INVENTORY}");
                for (regen, drift) in [
                    ("true", ""),
                    ("echo new > generated", "drift=true"),
                    (inventory.as_str(), ""),
                    ("exit 1", ""),
                    ("echo new > generated; exit 1", "drift=true"),
                ] {
                    let repo = repo_with_reports();
                    let dir = repo.0.path().join("repo");
                    let fake = format!(
                        "mkdir -p target/debug\n\
                         cat > target/debug/vox <<'EOF'\n#!/bin/bash\n\
                         [ \"$*\" = 'run scripts/ssot-regen.vox' ] || exit 9\n{regen}\nEOF\n\
                         chmod +x target/debug/vox\n"
                    );
                    bash(&dir, &fake, &[]);
                    assert_eq!(run(&dir, script, &[]), (true, drift.into()), "{regen}");
                }
            }

            /// `pushed=true` stops this run's tests, so a new run must be certain: only a push
            /// with the personal token starts one.
            #[test]
            fn bot_reports_a_push_only_when_it_starts_a_new_run() {
                use std::os::unix::fs::PermissionsExt;
                let doc = parse(CI);
                let name = "Commit regenerated artifacts to the PR branch (only if drift)";
                let step = step(&doc["jobs"]["ssot-autoregen"], name);
                assert_eq!(step["id"].as_str(), Some("commit"));
                assert_eq!(
                    step["env"]["HAS_PAT"].as_str(),
                    Some("${{ secrets.SSOT_AUTOREGEN_TOKEN != '' }}")
                );
                let script = step["run"].as_str().unwrap();
                let path = std::env::var("PATH").unwrap();
                let answer = |script: &str, drift: bool, push_exit: i32, has_pat: &str| {
                    let repo = repo_with_reports();
                    let dir = repo.0.path().join("repo");
                    if drift {
                        std::fs::write(dir.join("generated"), "new").unwrap();
                    }
                    let bin = repo.0.path().join("bin");
                    std::fs::create_dir(&bin).unwrap();
                    let fake = format!(
                        "#!/bin/bash\n[ \"$1\" = push ] && exit {push_exit}\n\
                         PATH='{path}' exec git \"$@\"\n"
                    );
                    std::fs::write(bin.join("git"), fake).unwrap();
                    let mode = std::fs::Permissions::from_mode(0o755);
                    std::fs::set_permissions(bin.join("git"), mode).unwrap();
                    let env = [
                        ("PATH", &*format!("{}:{path}", bin.display())),
                        ("HAS_PAT", has_pat),
                        ("PUSH_TOKEN", "x"),
                        ("PR_HEAD_REF", "branch"),
                        ("GITHUB_REPOSITORY", "o/r"),
                    ];
                    run(&dir, script, &env)
                };
                assert_eq!(
                    answer(script, true, 0, "true"),
                    (true, "pushed=true".into())
                );
                assert_eq!(answer(script, true, 0, "false"), (true, "".into()));
                assert_eq!(answer(script, true, 1, "true"), (false, "".into()));
                assert_eq!(answer(script, false, 0, "true"), (true, "".into()));

                let condition = r#"[ "$HAS_PAT" = true ]"#;
                assert_eq!(script.matches(condition).count(), 1);
                let without = script.replace(condition, "true");
                assert_ne!(answer(&without, true, 0, "false"), (true, "".into()));
            }
        }

        fn change(file: &str, text: &str) -> Repo {
            Repo::new("", &format!("put '{file}' '{text}'"))
        }

        /// No base, an unknown base and a failing git command must all start the job.
        fn runs_when_unsure(yml: &str, yes: &str, no: &str, git_commands: &[&str]) {
            use std::os::unix::fs::PermissionsExt;
            let repo = change("docs/a.md", "x");
            let path = std::env::var("PATH").unwrap();
            assert_eq!(repo.answer(yml), no);
            assert_eq!(repo.answer_for(yml, "", &path), yes);
            assert_eq!(repo.answer_for(yml, &"1".repeat(40), &path), yes);
            let base = repo.base();
            for broken in git_commands {
                let bin = tempfile::tempdir().unwrap();
                let git = bin.path().join("git");
                let fake = format!(
                    "#!/bin/bash\nfor a in \"$@\"; do [ \"$a\" = {broken} ] && exit 128; done\n\
                     PATH='{path}' exec git \"$@\"\n"
                );
                std::fs::write(&git, fake).unwrap();
                std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
                let path = format!("{}:{path}", bin.path().display());
                assert_eq!(repo.answer_for(yml, &base, &path), yes, "git {broken}");
            }
        }

        #[test]
        fn queue_scope_windows_script() {
            let (yes, no) = ("windows=true", "windows=false");
            runs_when_unsure(CI, yes, no, &["diff", "grep"]);

            let lib = "crates/a/src/lib.rs";
            assert_eq!(change(lib, "fn a() {}").answer(CI), no);
            for code in [
                "#[cfg(windows)]",
                "#[cfg(unix)]",
                "#[cfg(target_os = \"macos\")]",
                "use std::os::fd::AsFd;",
            ] {
                assert_eq!(change(lib, code).answer(CI), yes, "{code}");
            }
            for file in [
                "Cargo.lock",
                "Cargo.toml",
                "rust-toolchain.toml",
                ".cargo/config.toml",
                "patches/x",
                "crates/workspace-hack/Cargo.toml",
                "crates/a/build.rs",
                ".github/actions/setup-rust/action.yml",
                ".github/workflows/ci.yml",
            ] {
                assert_eq!(change(file, "x").answer(CI), yes, "{file}");
            }
            let manifest = "crates/a/Cargo.toml";
            assert_eq!(change(manifest, "[package]").answer(CI), no);
            let target = "[target.\"cfg(windows)\".dependencies]";
            assert_eq!(change(manifest, target).answer(CI), yes);

            // Platform code that exists but did not change does not count. Code that was
            // deleted or moved away does.
            let put = format!("put {lib} '#[cfg(windows)]'");
            assert_eq!(Repo::new(&put, "").answer(CI), no);
            assert_eq!(Repo::new(&put, &format!("rm {lib}")).answer(CI), yes);
            let moved = format!("mkdir docs; mv {lib} docs/lib.txt");
            assert_eq!(Repo::new(&put, &moved).answer(CI), yes);
        }

        #[test]
        fn queue_scope_mobile_script() {
            let (yes, no) = ("mobile=true", "mobile=false");
            runs_when_unsure(MOBILE, yes, no, &["diff"]);
            for file in MOBILE_FILES {
                assert_eq!(change(file, "x").answer(MOBILE), yes, "{file}");
            }
            for file in NOT_MOBILE_FILES {
                assert_eq!(change(file, "x").answer(MOBILE), no, "{file}");
            }
            let codegen = "crates/vox-codegen/src/a.rs";
            let moved = format!("mkdir docs; mv {codegen} docs/a.rs");
            let repo = Repo::new(&format!("put {codegen} x"), &moved);
            assert_eq!(repo.answer(MOBILE), yes);
        }
    }
}
