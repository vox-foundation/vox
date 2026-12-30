//! Smoke test of a built `vox`: the commands users are told to run really run.
//!
//! One function for both callers: the PR test (debug binary) and
//! `vox ci release-build` (the program unpacked from the finished archive).

use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::Value;

const REPLY_TIMEOUT: Duration = Duration::from_secs(60);
/// Generous for a slow runner; it exists so that no command can hang a release job.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(120);

/// `initialize` (id 1), `notifications/initialized`, `tools/list` (id 2).
const HANDSHAKE: [&str; 3] = [
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"release-smoke","version":"0"}}}"#,
    r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
];

/// The skill the smoke adds from a local folder, and what Vox must show for it.
/// The description is used nowhere else, so seeing it means the skill was read.
const FIXTURE_DIR: &str = "crates/vox-cli/tests/fixtures/smoke-skill";
const SKILL_NAME: &str = "smoke-skill";
const SKILL_DESCRIPTION: &str =
    "Proves a built vox can add and then show a skill (lantern-quartz).";

/// The other documented read-only commands; each must exit 0 (PROOF-03).
///
/// A documented command is read-only when it only reports. It changes no project
/// file, no setting and no installed skill, runs no skill or task, opens no
/// network listener, leaves no process behind, and ends by itself or when its
/// client disconnects. Rows Vox writes to its own database on the way do not
/// count, because `skill list` writes them too. So `skill add`, `install`,
/// `uninstall`, `create`, `promote`, `run`, `eval-task` and `vox serve` are not
/// read-only; `add` runs below only because the smoke needs a skill to show.
/// `skill list`, `search`, `info` and the MCP handshakes are checked apart,
/// because their output is checked too.
const READ_ONLY_COMMANDS: &[&[&str]] = &[
    &["skill", "discover"],
    &["skill", "suggest"],
    &["skill", "context-assemble", "shallow"],
    &["mcp", "--help"],
];

/// Run the smoke on the `vox` program at `vox`, in an empty throwaway home.
/// `repo_root` is the Vox source tree that holds the fixtures.
pub fn smoke_vox_binary(vox: &Path, repo_root: &Path) -> Result<()> {
    // Absolute: every child runs inside the temp dir.
    let vox = std::path::absolute(vox)?;
    let fixture = std::path::absolute(repo_root)?.join(FIXTURE_DIR);
    let fixture = fixture.to_str().context("fixture path is not UTF-8")?;
    let temp = tempfile::tempdir().context("temp dir for the smoke")?;
    let temp = temp.path();
    std::fs::create_dir_all(temp.join("home"))?;

    run_command(&vox, temp, &["skill", "add", fixture])?;
    // The output is the check: `search` and `info` exit 0 when they find nothing.
    for args in [
        &["skill", "list"][..],
        &["skill", "search", "smoke"],
        &["skill", "info", SKILL_NAME],
    ] {
        let stdout = run_command(&vox, temp, args)?;
        require_skill_shown(&format!("`vox {}`", args.join(" ")), &stdout)?;
    }
    for args in READ_ONLY_COMMANDS {
        run_command(&vox, temp, args)?;
    }
    handshake(&vox, temp, &["mcp"])?;
    handshake(&vox, temp, &["mcp", "--profile", "skills"])?;
    Ok(())
}

/// Both the name and the description: a "not installed" message repeats the name.
fn require_skill_shown(step: &str, stdout: &str) -> Result<()> {
    if stdout.contains(SKILL_NAME) && stdout.contains(SKILL_DESCRIPTION) {
        Ok(())
    } else {
        bail!(
            "{step} does not show the added skill:\n{}",
            last_lines(stdout)
        )
    }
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
        .env("APPDATA", home.join("appdata"))
        .env("LOCALAPPDATA", home.join("localappdata"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("share"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("VOX_HOME", home.join(".vox"))
        .env("VOX_DATA_DIR", temp.join("data"))
        // On Windows the default ignores the profile variables above.
        .env("VOX_PLUGINS_DIR", temp.join("plugins"))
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
    // Files, not pipes: nothing to drain while waiting.
    let stdout_path = temp.join("command-stdout.log");
    let stderr_path = temp.join("command-stderr.log");
    let mut child = smoke_command(vox, temp)
        .args(args)
        .stdin(Stdio::null())
        .stdout(File::create(&stdout_path)?)
        .stderr(File::create(&stderr_path)?)
        .spawn()
        .with_context(|| format!("{step}: could not run {}", vox.display()))?;
    let status = wait_with_deadline(&mut child, COMMAND_TIMEOUT);
    let stderr = std::fs::read(&stderr_path).unwrap_or_default();
    let stderr = last_lines(&String::from_utf8_lossy(&stderr));
    let status = status.with_context(|| format!("{step} failed:\n{stderr}"))?;
    if !status.success() {
        bail!("{step} failed with {status}:\n{stderr}");
    }
    Ok(String::from_utf8_lossy(&std::fs::read(&stdout_path)?).into_owned())
}

/// Wait for `child` to end by itself; after `timeout`, stop it and fail.
fn wait_with_deadline(child: &mut Child, timeout: Duration) -> Result<ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            stop(child)?;
            bail!("still running after {} seconds", timeout.as_secs());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Kill and reap `child`. Not an error when it has already ended.
fn stop(child: &mut Child) -> Result<()> {
    child.kill().context("could not stop the process")?;
    child.wait().context("could not reap the process")?;
    Ok(())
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
    let stopped = stop(&mut child);
    outcome.with_context(|| {
        let stderr = std::fs::read(&stderr_path).unwrap_or_default();
        format!(
            "{step} failed; last stderr lines:\n{}",
            last_lines(&String::from_utf8_lossy(&stderr))
        )
    })?;
    stopped.with_context(|| format!("{step}: the server was left running"))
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
        .with_context(|| format!("the tools/list reply is not JSON: {line}"))?;
    if let Some(error) = reply.get("error") {
        bail!("the tools/list request failed: {error}");
    }
    match reply.pointer("/result/tools").and_then(Value::as_array) {
        Some(tools) if !tools.is_empty() => Ok(tools.len()),
        _ => bail!("the server listed no tools: {line}"),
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
    fn a_miss_message_does_not_count_as_the_skill_shown() {
        let shown = format!("  {SKILL_NAME}  0.1.0  ({SKILL_DESCRIPTION})");
        assert!(require_skill_shown("list", &shown).is_ok());
        for miss in [
            "No skills installed.",
            "No skills matching 'smoke'",
            "Skill 'smoke-skill' is not installed",
        ] {
            assert!(require_skill_shown("step", miss).is_err(), "{miss}");
        }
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

    #[cfg(unix)]
    #[test]
    fn a_command_that_does_not_end_is_stopped_and_reported() {
        let mut child = Command::new("sleep").arg("60").spawn().expect("sleep");
        let err = wait_with_deadline(&mut child, Duration::from_millis(100))
            .expect_err("must not wait for the end");
        assert!(err.to_string().contains("still running"), "{err}");
        assert!(child.try_wait().expect("status").is_some(), "left running");
    }

    #[test]
    fn profile_folders_are_inside_the_temp_dir() {
        let temp = Path::new("smoke-temp");
        let cmd = smoke_command(Path::new("vox"), temp);
        for name in [
            "HOME",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
            "XDG_STATE_HOME",
        ] {
            let value = cmd.get_envs().find(|(k, _)| *k == name).and_then(|e| e.1);
            assert!(
                value.is_some_and(|v| Path::new(v).starts_with(temp)),
                "{name}"
            );
        }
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
