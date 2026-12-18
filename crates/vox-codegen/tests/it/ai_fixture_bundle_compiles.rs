//! Writes a minimal generated backend crate at `<workspace>/_bundle_ai_fixture_<id>/gen_pkg`
//! so generated `Cargo.toml` path deps (`../../crates/...`) resolve, then runs `cargo check`.
//!
//! `generate()` always emits `public/index.html` so `rust_embed` in `main.rs` compiles.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use vox_codegen::codegen_rust::RustAppShell;
use vox_codegen::codegen_rust::emit::generate;
use vox_compiler::hir::lower_module;
use vox_compiler::lexer::cursor::lex;
use vox_compiler::parser::parse;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct CleanupScratch(PathBuf);

impl Drop for CleanupScratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Slow: generates a Rust crate bundle from a Vox AI fixture and runs `cargo check`
/// against it in a scratch directory (~25s). Excluded from default local
/// `vox ci pre-push --full`; use `--include-slow` or rely on CI.
#[test]
#[ignore = "slow; runs nested cargo check (~25s); owner: codegen sunset: never; use --include-slow or CI"]
fn generated_ai_fixture_bundle_passes_cargo_check() {
    let src = r#"
        @ai(model = "openrouter/auto")
        @uses(net)
        fn hello(x: str) to str {
            return x
        }
    "#;
    assert_bundle_passes_cargo_check(src, "ai_fixture_bundle_gen", "ai_fixture");
}

/// Slow: an endpoint that reaches an `@ai` fn through a helper must compile — the
/// `.await`s on the lowered `llm_chat` dispatch are inserted by the HIR pass.
#[test]
#[ignore = "slow; runs nested cargo check; owner: codegen sunset: never; use --include-slow or CI"]
fn generated_ai_caller_bundle_passes_cargo_check() {
    let src = r#"
        @ai(model = "openrouter/auto")
        @uses(net)
        fn summarize(text: str) to str

        pub fn tidy(text: str) to str {
            return summarize(text)
        }

        server ask(q: str) to str {
            let s = tidy(q)
            return s
        }
    "#;
    assert_bundle_passes_cargo_check(src, "ai_caller_bundle_gen", "ai_caller");
}

/// Slow: an app with workflows of every return shape must compile — `main.rs` calls the
/// generated `__vox_run_workflow` dispatcher and every workflow fn returns a `Result`
/// its `?`-propagating body matches.
#[test]
#[ignore = "slow; runs nested cargo check; owner: codegen sunset: never; use --include-slow or CI"]
fn generated_workflow_bundle_passes_cargo_check() {
    let src = r#"
        activity charge_card(amount: int) to Result[str] {
            if amount > 1000 {
                return Error("amount too large")
            }
            return Ok("tx_" + str(amount))
        }

        workflow checkout(amount: int) to Result[str] {
            let tx = charge_card(amount)?
            return Ok(tx)
        }

        workflow label(amount: int) to str {
            let result = charge_card(amount)
            match result {
                Ok(tx) => "Success: " + tx
                Error(msg) => "Failed: " + msg
            }
        }

        type PayError =
            | Declined(reason: str)
            | OverLimit

        workflow pay(amount: int) to Result[str, PayError] {
            if amount > 1000 {
                return Error(OverLimit)
            }
            return Ok("paid")
        }

        workflow count() to int {
            return 7
        }

        workflow ping() {
            ret
        }
    "#;
    assert_bundle_passes_cargo_check(src, "workflow_bundle_gen", "workflow");
}

fn assert_bundle_passes_cargo_check(src: &str, pkg_name: &str, scratch_tag: &str) {
    let ast = parse(lex(src)).expect("parse");
    let hir = lower_module(&ast);

    let out = generate(&hir, pkg_name, RustAppShell::AxumLocalServer).expect("generate");
    let uniq = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let scratch = workspace_root().join(format!("_bundle_{scratch_tag}_{uniq}"));
    let pkg = scratch.join("gen_pkg");
    fs::create_dir_all(pkg.join("src")).expect("mkdir");

    let _cleanup = CleanupScratch(scratch.clone());

    for (rel, contents) in &out.files {
        let path = pkg.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("mkdir parent");
        }
        fs::write(path, contents).expect("write");
    }

    let cargo_bin = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo_bin)
        .current_dir(&pkg)
        .args(["check", "-q"])
        .output()
        .expect("spawn cargo check");

    assert!(
        output.status.success(),
        "cargo check failed for generated {scratch_tag} bundle under {}:\n{}",
        pkg.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}
