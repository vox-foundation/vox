//! The smokes that `vox ci release-build` runs on the shipped programs, run here
//! on the debug build of the same default features.

use std::path::{Path, PathBuf};

use vox_cli::commands::ci::release_smoke::{smoke_daemon_tool_call, smoke_vox_binary};

#[test]
fn release_smoke_passes_on_the_default_build() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if let Err(e) = smoke_vox_binary(Path::new(env!("CARGO_BIN_EXE_vox")), &repo_root) {
        panic!("{e:#}");
    }
}

/// `program` in `dir` under the name an archive gives it. Away from the build
/// directory, where `vox` would find any daemon that was ever built.
fn place(program: &Path, dir: &Path, name: &str) -> PathBuf {
    let placed = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if std::fs::hard_link(program, &placed).is_err() {
        std::fs::copy(program, &placed).expect("copy the program");
    }
    placed
}

/// What a release without the daemon does: tools are listed, the first call fails.
#[test]
fn release_smoke_reports_a_missing_daemon() {
    let dir = tempfile::tempdir().expect("tmp");
    let vox = place(Path::new(env!("CARGO_BIN_EXE_vox")), dir.path(), "vox");
    let err = smoke_daemon_tool_call(&vox).expect_err("no daemon to answer");
    let err = format!("{err:#}");
    assert!(err.contains("failed to spawn vox-orchestrator-d"), "{err}");
}

/// The smoke itself fails when anything still listens on the daemon's port.
#[test]
#[ignore = "needs a built daemon: set VOX_ORCHESTRATOR_D_BIN to its path"]
fn release_smoke_daemon_answers_a_tool_call() {
    let daemon = std::env::var_os("VOX_ORCHESTRATOR_D_BIN")
        .map(PathBuf::from)
        .expect("VOX_ORCHESTRATOR_D_BIN is not set");
    assert!(daemon.is_file(), "no daemon at {}", daemon.display());
    let dir = tempfile::tempdir().expect("tmp");
    let vox = place(Path::new(env!("CARGO_BIN_EXE_vox")), dir.path(), "vox");
    place(&daemon, dir.path(), "vox-orchestrator-d");
    if let Err(e) = smoke_daemon_tool_call(&vox) {
        panic!("{e:#}");
    }
}
