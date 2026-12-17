//! Binary CLI smoke tests for `vox-lsp` (`--version`, `--help`).

use std::process::{Command, Stdio};

#[test]
fn vox_lsp_version_exits_zero_immediately_with_open_stdin() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vox-lsp"))
        .arg("--version")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn vox-lsp --version");

    // Hold stdin open across the process run so a regression back into the stdio
    // JSON-RPC loop would block instead of exiting cleanly.
    let _stdin = child.stdin.take();
    let out = child.wait_with_output().expect("wait on vox-lsp --version");
    assert!(
        out.status.success(),
        "vox-lsp --version failed: status={:?}, stderr={}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        stdout.trim(),
        format!("vox-lsp {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn vox_lsp_short_version_and_help_exit_zero() {
    for flag in ["-V", "--help", "-h"] {
        let out = Command::new(env!("CARGO_BIN_EXE_vox-lsp"))
            .arg(flag)
            .stdin(Stdio::piped())
            .output()
            .unwrap_or_else(|e| panic!("spawn vox-lsp {flag}: {e}"));
        assert!(out.status.success(), "vox-lsp {flag} failed");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains("vox-lsp"),
            "vox-lsp {flag} stdout missing binary name: {stdout}"
        );
    }
}
