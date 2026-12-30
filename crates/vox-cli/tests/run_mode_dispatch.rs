//! `vox run --mode script` smoke (needs `script-execution` in the `vox` binary).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn workspace_root() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("Cargo.toml");
        if candidate.exists() {
            let content = fs::read_to_string(&candidate).unwrap_or_default();
            if content.contains("[workspace]") {
                return dir;
            }
        }
        assert!(dir.pop(), "workspace root not found");
    }
}

#[test]
#[ignore = "slow: `--mode script` compiles a native crate (hundreds of dependencies on a cold cache); the nightly setup-e2e.yml runs that mode. Run: cargo test -p vox-cli --test run_mode_dispatch -- --ignored — owner: vox-cli sunset: 2027-06-30"]
fn run_mode_script_executes_minimal_main() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let vox_file = tmp.path().join("smoke_run_mode.vox");
    fs::write(
        &vox_file,
        "fn main() {\n    print(str(\"run_mode_ok\"))\n}\n",
    )
    .expect("write vox");

    let repo = workspace_root();
    let st = Command::new(env!("CARGO_BIN_EXE_vox"))
        .current_dir(&repo)
        .args([
            "run",
            "--mode",
            "script",
            vox_file.to_str().expect("utf8 path"),
        ])
        .status()
        .expect("spawn vox run");
    assert!(
        st.success(),
        "vox run --mode script should succeed for fn main()"
    );
}

#[test]
fn auto_mode_runs_script_shaped_files_under_the_interpreter() {
    let f = std::env::temp_dir().join(format!("vox-auto-{}.vox", std::process::id()));
    std::fs::write(&f, r#"pub fn main() { print("AUTO_INTERP_OK") }"#).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_vox"))
        .env("PATH", "")
        .args(["run"])
        .arg(&f)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("AUTO_INTERP_OK"));
}

#[test]
#[ignore = "slow: `--mode script` compiles a native crate (hundreds of dependencies on a cold cache); the nightly setup-e2e.yml runs that mode. Run: cargo test -p vox-cli --test run_mode_dispatch -- --ignored — owner: vox-cli sunset: 2027-06-30"]
fn run_mode_script_passes_trailing_args_to_std_args() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let vox_file = tmp.path().join("smoke_argv.vox");
    fs::write(
        &vox_file,
        "fn main() {\n    for a in std.args {\n        print(a)\n    }\n}\n",
    )
    .expect("write vox");

    let repo = workspace_root();
    let out = Command::new(env!("CARGO_BIN_EXE_vox"))
        .current_dir(&repo)
        .args([
            "run",
            "--mode",
            "script",
            vox_file.to_str().expect("utf8 path"),
            "hello",
            "world",
        ])
        .output()
        .expect("spawn vox run");
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("hello") && stdout.contains("world"),
        "expected argv pass-through on stdout, got {stdout:?}"
    );
}

#[test]
fn script_shaped_predicate_keeps_service_surfaces_on_the_native_lane() {
    use vox_cli::commands::runtime::run::run::is_script_shaped;
    for src in [
        "table T { id: Id[T] }\npub fn main() {}",
        "routes { }\npub fn main() {}",
        "server hello() to str { return \"x\" }\npub fn main() {}",
        "workflow w() { }\npub fn main() {}",
        "actor A { }\npub fn main() {}",
        "@page fn home() {}",
    ] {
        assert!(
            !is_script_shaped(src),
            "must keep the native/app lane: {src:?}"
        );
    }
    assert!(is_script_shaped("pub fn main() { print(1) }"));
}

#[test]
fn three_escape_hatches_still_name_the_native_lane() {
    let help = std::process::Command::new(env!("CARGO_BIN_EXE_vox"))
        .args(["run", "--help"])
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&help.stdout);
    assert!(s.contains("--mode"), "{s}");
}
