//! Smoke test of a built `vox`: the commands users are told to run really run.
//!
//! One function for both callers: the PR test (debug binary) and
//! `vox ci release-build` (the program unpacked from the finished archive).

use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::Value;

const REPLY_TIMEOUT: Duration = Duration::from_secs(60);

/// `initialize` (id 1), `notifications/initialized`, `tools/list` (id 2).
const HANDSHAKE: [&str; 3] = [
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"release-smoke","version":"0"}}}"#,
    r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
];

/// Run the smoke on the `vox` program at `vox`, in an empty throwaway home.
/// `repo_root` is the Vox source tree that holds the fixtures.
pub fn smoke_vox_binary(vox: &Path, _repo_root: &Path) -> Result<()> {
    // Absolute: every child runs inside the temp dir.
    let vox = std::path::absolute(vox)?;
    let temp = tempfile::tempdir().context("temp dir for the smoke")?;
    let temp = temp.path();
    std::fs::create_dir_all(temp.join("home"))?;

    run_command(&vox, temp, &["mcp", "--help"])?;
    handshake(&vox, temp, &["mcp"])?;
    Ok(())
}

/// Inherited variables that could point the child at the developer's real data:
/// removed by prefix, because a remote database can be selected in several ways.
fn is_scrubbed(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_uppercase();
    name.starts_with("VOX_") || name.starts_with("TURSO_")
}

fn smoke_command(vox: &Path, temp: &Path) -> Command {
    let home = temp.join("home");
    let mut cmd = Command::new(vox);
    for (name, _) in std::env::vars_os() {
        if is_scrubbed(&name) {
            cmd.env_remove(name);
        }
    }
    cmd.current_dir(temp)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("VOX_HOME", home.join(".vox"))
        .env("VOX_DATA_DIR", temp.join("data"))
        .env("VOX_DB_PATH", temp.join("vox.db"))
        // The OS keychain ignores HOME: stay out of the developer's.
        .env("VOX_SECRETS_KEYRING", "off")
        // A developer's running daemon must not change the answer.
        .env("VOX_ORCHESTRATOR_DAEMON_SOCKET", "127.0.0.1:1");
    cmd
}

/// Run `vox <args>`, require exit 0, and return its stdout.
fn run_command(vox: &Path, temp: &Path, args: &[&str]) -> Result<String> {
    let step = format!("`vox {}`", args.join(" "));
    let out = smoke_command(vox, temp)
        .args(args)
        .output()
        .with_context(|| format!("{step}: could not run {}", vox.display()))?;
    if !out.status.success() {
        bail!(
            "{step} failed with {}:\n{}",
            out.status,
            last_lines(&String::from_utf8_lossy(&out.stderr))
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Start `vox <args>` as an MCP server, do the handshake, and require a tool list.
fn handshake(vox: &Path, temp: &Path, args: &[&str]) -> Result<()> {
    let step = format!("`vox {}` handshake", args.join(" "));
    let stderr_path = temp.join("mcp-stderr.log");
    let mut child = smoke_command(vox, temp)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // A file, not a pipe: nothing to drain while the replies are awaited.
        .stderr(File::create(&stderr_path)?)
        .spawn()
        .with_context(|| format!("{step}: could not run {}", vox.display()))?;
    let outcome = exchange(&mut child);
    let _ = child.kill();
    let _ = child.wait();
    outcome.with_context(|| {
        let stderr = std::fs::read(&stderr_path).unwrap_or_default();
        format!(
            "{step} failed; last stderr lines:\n{}",
            last_lines(&String::from_utf8_lossy(&stderr))
        )
    })
}

/// Send the three messages and check both replies. Closes stdin on return.
fn exchange(child: &mut Child) -> Result<()> {
    let mut stdin = child.stdin.take().context("no stdin pipe")?;
    let stdout = child.stdout.take().context("no stdout pipe")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    for message in HANDSHAKE {
        writeln!(stdin, "{message}").context("write to the server's stdin")?;
    }

    let deadline = Instant::now() + REPLY_TIMEOUT;
    let mut lines = Vec::new();
    let (initialize, tools) = loop {
        if let (Some(a), Some(b)) = (reply_with_id(&lines, 1), reply_with_id(&lines, 2)) {
            break (a, b);
        }
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(line) => lines.push(line),
            Err(RecvTimeoutError::Timeout) => {
                bail!("no reply within {} seconds", REPLY_TIMEOUT.as_secs())
            }
            Err(RecvTimeoutError::Disconnected) => bail!("the server ended before replying"),
        }
    };
    let initialize: Value = serde_json::from_str(initialize)?;
    if initialize.get("result").is_none() {
        bail!("initialize failed: {initialize}");
    }
    tools_in_reply(tools)?;
    Ok(())
}

/// The line that answers request `id`. Matched by id, never by position: a
/// notification or the other reply may come first.
fn reply_with_id(lines: &[String], id: u64) -> Option<&str> {
    lines.iter().map(String::as_str).find(|line| {
        serde_json::from_str::<Value>(line)
            .is_ok_and(|v| v["id"] == id && v.get("method").is_none())
    })
}

/// Number of tools in a `tools/list` reply; an empty list is an error.
fn tools_in_reply(line: &str) -> Result<usize> {
    let reply: Value = serde_json::from_str(line)
        .with_context(|| format!("tools/list reply is not JSON: {line}"))?;
    if let Some(error) = reply.get("error") {
        bail!("tools/list failed: {error}");
    }
    match reply["result"]["tools"].as_array() {
        Some(tools) if !tools.is_empty() => Ok(tools.len()),
        _ => bail!("tools/list returned no tools: {line}"),
    }
}

fn last_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(20)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_in_reply_requires_a_non_empty_list() {
        let ok = r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"a"},{"name":"b"}]}}"#;
        assert_eq!(tools_in_reply(ok).expect("two tools"), 2);
        for bad in [
            r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#,
            r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32601,"message":"no"}}"#,
            "not json",
        ] {
            assert!(tools_in_reply(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reply_with_id_ignores_order_and_notifications() {
        let lines: Vec<String> = [
            r#"{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}"#,
            r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":2,"result":{"second":true}}"#,
            r#"{"jsonrpc":"2.0","id":1,"result":{"first":true}}"#,
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(reply_with_id(&lines, 1), Some(lines[3].as_str()));
        assert_eq!(reply_with_id(&lines, 2), Some(lines[2].as_str()));
        assert_eq!(reply_with_id(&lines, 3), None);
    }

    #[test]
    fn a_missing_program_is_named() {
        let missing = std::env::temp_dir().join("vox-smoke-no-such-program");
        let err = smoke_vox_binary(&missing, Path::new(".")).expect_err("nothing to run");
        assert!(
            format!("{err:#}").contains("vox-smoke-no-such-program"),
            "{err:#}"
        );
    }

    #[test]
    fn inherited_vox_and_turso_variables_are_removed() {
        for name in ["VOX_DB_URL", "TURSO_URL", "VOX_SECRETS_BACKEND", "vox_home"] {
            assert!(is_scrubbed(OsStr::new(name)), "{name}");
        }
        for name in ["SystemRoot", "PATH", "HOME"] {
            assert!(!is_scrubbed(OsStr::new(name)), "{name}");
        }
    }
}
