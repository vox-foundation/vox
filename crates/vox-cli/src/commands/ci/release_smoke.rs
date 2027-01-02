//! Smoke test of a built `vox`: the commands users are told to run really run.
//!
//! Two smokes, each with the same two callers: the PR test (debug binary) and
//! `vox ci release-build` (the programs unpacked from the finished archive).
//! `smoke_vox_binary` needs only `vox`; `smoke_daemon_tool_call` also needs the daemon.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::Value;

/// Longer than `vox` waits for its daemon, so that its own error is the one shown.
const REPLY_TIMEOUT: Duration = Duration::from_secs(90);
/// Generous for a slow runner; it exists so that no command can hang a release job.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(120);
/// How long the daemon may take to end after it was told to.
const DAEMON_STOP_TIMEOUT: Duration = Duration::from_secs(10);

/// `initialize` (id 1), `notifications/initialized`, `tools/list` (id 2).
const HANDSHAKE: [&str; 3] = [
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"release-smoke","version":"0"}}}"#,
    r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
];

/// `tools/call` (id 3): the tool the how-to page names. It reads no files.
const TOOL_CALL: &str = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"vox_validate_source","arguments":{"source":"fn main() {}\n"}}}"#;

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

/// Start `vox mcp` and require an answer to one real tool call.
///
/// `vox` sends every tool call to `vox-orchestrator-d`, which it looks for next to
/// itself, in the home folder and on `PATH`. Home and `PATH` are empty here, so only
/// a daemon next to `vox` can answer. The daemon is started once before (see
/// `start_daemon_once`). The call itself is not retried: a daemon that misses the
/// start limit of `vox` is then a failure a user would see.
///
/// The daemon outlives `vox mcp`, so it is stopped here on every path.
pub fn smoke_daemon_tool_call(vox: &Path) -> Result<()> {
    let vox = std::path::absolute(vox)?;
    let temp = tempfile::tempdir().context("temp dir for the smoke")?;
    let temp = temp.path();
    std::fs::create_dir_all(temp.join("home"))?;
    let empty_path = temp.join("empty-path");
    std::fs::create_dir_all(&empty_path)?;
    start_daemon_once(&vox, temp)?;
    // Taken and released, so the daemon can have it.
    let daemon = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?;

    let mut cmd = smoke_command(&vox, temp);
    cmd.arg("mcp")
        .env("VOX_ORCHESTRATOR_DAEMON_SOCKET", daemon.to_string())
        .env("PATH", &empty_path);
    // Its own group, so that the daemon it starts can be stopped with it.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    mcp_session(cmd, temp, "`vox mcp` tool call", Some(TOOL_CALL), |child| {
        stop_with_daemon(child, daemon, DAEMON_STOP_TIMEOUT)
    })
}

/// Start the daemon beside `vox` once and let it end, before anything is timed.
///
/// A new program's first launch can be slow (an Intel build on Apple Silicon is
/// translated first). `vox` also discards the daemon's stderr, so a daemon that
/// cannot start is only explained here.
fn start_daemon_once(vox: &Path, temp: &Path) -> Result<()> {
    let name = format!("vox-orchestrator-d{}", std::env::consts::EXE_SUFFIX);
    let daemon = vox.with_file_name(name);
    // A missing daemon is for the tool call to report, as a user would meet it.
    if !daemon.is_file() {
        return Ok(());
    }
    // `stdio`: no port and no token file, and it ends when its stdin closes.
    let mut cmd = smoke_command(&daemon, temp);
    cmd.env("VOX_ORCHESTRATOR_DAEMON_SOCKET", "stdio");
    run_to_end(cmd, temp, "first start of `vox-orchestrator-d`")?;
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
        // A smoke is not a user: the daemon must not report it.
        .env("VOX_TELEMETRY", "off")
        // The OS keychain ignores HOME: stay out of the developer's.
        .env("VOX_SECRETS_KEYRING", "off")
        // A developer's running daemon must not change the answer.
        .env("VOX_ORCHESTRATOR_DAEMON_SOCKET", "127.0.0.1:1");
    cmd
}

/// Run `vox <args>`, require exit 0, and return its stdout.
fn run_command(vox: &Path, temp: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = smoke_command(vox, temp);
    cmd.args(args);
    run_to_end(cmd, temp, &format!("`vox {}`", args.join(" ")))
}

/// Run `cmd` with a closed stdin, require exit 0, and return its stdout.
fn run_to_end(mut cmd: Command, temp: &Path, step: &str) -> Result<String> {
    // Files, not pipes: nothing to drain while waiting.
    let stdout_path = temp.join("command-stdout.log");
    let stderr_path = temp.join("command-stderr.log");
    let program = cmd.get_program().to_owned();
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(File::create(&stdout_path)?)
        .stderr(File::create(&stderr_path)?)
        .spawn()
        .with_context(|| format!("{step}: could not run {}", program.display()))?;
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

/// Stop `vox mcp` and the daemon it started, then require that nothing listens on
/// the daemon's address any more. By process id, never by name.
fn stop_with_daemon(child: &mut Child, daemon: SocketAddr, timeout: Duration) -> Result<()> {
    // No early return: whatever goes wrong, everything below is still tried.
    let signalled = signal_group(child.id(), false);
    let ended = wait_with_deadline(child, timeout);
    // The port and not the group: in a container without an init process, a stopped
    // daemon stays in its group as a zombie.
    let deadline = Instant::now() + timeout;
    while TcpStream::connect_timeout(&daemon, Duration::from_millis(200)).is_ok() {
        if Instant::now() >= deadline {
            let killed = signal_group(child.id(), true);
            bail!(
                "vox-orchestrator-d still answered on {daemon} {} seconds after it was told to \
                 stop; forced stop: {killed:?}",
                timeout.as_secs()
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    signalled?;
    ended.map(|_| ())
}

/// Tell the process group that `leader` was started in to stop, or force it to.
/// A system call: on Ubuntu, `kill -TERM -<group>` stops the group but still exits with 1.
#[cfg(unix)]
#[allow(unsafe_code)]
fn signal_group(leader: u32, force: bool) -> Result<()> {
    let group = i32::try_from(leader).context("process id")?;
    let signal = if force { libc::SIGKILL } else { libc::SIGTERM };
    // SAFETY: takes two integers and touches no memory of this process.
    if unsafe { libc::killpg(group, signal) } != 0 {
        let error = std::io::Error::last_os_error();
        bail!("could not signal process group {leader}: {error}");
    }
    Ok(())
}

/// Windows has no such signals: end the process tree while its root still runs.
#[cfg(not(unix))]
fn signal_group(leader: u32, _force: bool) -> Result<()> {
    vox_cli_core::daemon_ipc::process_supervision::terminate_process_tree(leader)
}

/// Start `vox <args>` as an MCP server, do the handshake, and require a tool list.
fn handshake(vox: &Path, temp: &Path, args: &[&str]) -> Result<()> {
    let step = format!("`vox {}` handshake", args.join(" "));
    let mut cmd = smoke_command(vox, temp);
    cmd.args(args);
    mcp_session(cmd, temp, &step, None, stop)
}

/// Run `cmd` as an MCP server: handshake, then `tool_call` if given, then `stop`,
/// which runs whether or not the exchange went well.
fn mcp_session(
    mut cmd: Command,
    temp: &Path,
    step: &str,
    tool_call: Option<&str>,
    stop: impl FnOnce(&mut Child) -> Result<()>,
) -> Result<()> {
    let stderr_path = temp.join("mcp-stderr.log");
    let program = cmd.get_program().to_owned();
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // A file, not a pipe: nothing to drain while the replies are awaited.
        .stderr(File::create(&stderr_path)?)
        .spawn()
        .with_context(|| format!("{step}: could not run {}", program.display()))?;
    let outcome = exchange(&mut child, tool_call);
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

/// Send the handshake and `tool_call`, and check every reply. Leaves stdin open:
/// closing it ends the server, and Windows needs it alive to stop its daemon.
fn exchange(child: &mut Child, tool_call: Option<&str>) -> Result<()> {
    let stdin = child.stdin.as_mut().context("no stdin pipe")?;
    let stdout = child.stdout.take().context("no stdout pipe")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    for message in HANDSHAKE.into_iter().chain(tool_call) {
        writeln!(stdin, "{message}").context("write to the server's stdin")?;
    }

    let deadline = Instant::now() + REPLY_TIMEOUT;
    let mut lines = Vec::new();
    let last_id = if tool_call.is_some() { 3 } else { 2 };
    while (1..=last_id).any(|id| reply_with_id(&lines, id).is_none()) {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(line) => lines.push(line),
            Err(RecvTimeoutError::Timeout) => {
                bail!("no reply within {} seconds", REPLY_TIMEOUT.as_secs())
            }
            Err(RecvTimeoutError::Disconnected) => bail!("the server ended before replying"),
        }
    }
    let reply = |id| reply_with_id(&lines, id).unwrap_or_default();
    let initialize: Value = serde_json::from_str(reply(1))?;
    if initialize.get("result").is_none() {
        bail!("initialize failed: {initialize}");
    }
    tools_in_reply(reply(2))?;
    if tool_call.is_some() {
        require_tool_succeeded(reply(3))?;
    }
    Ok(())
}

/// A failed tool call is an ordinary reply that carries `isError`, so both kinds of
/// failure are looked for, and then the tool's own success flag.
fn require_tool_succeeded(line: &str) -> Result<()> {
    let reply: Value = serde_json::from_str(line)
        .with_context(|| format!("the tools/call reply is not JSON: {line}"))?;
    let succeeded = reply.get("error").is_none()
        && reply.pointer("/result/isError") != Some(&Value::Bool(true))
        && reply
            .pointer("/result/content/0/text")
            .and_then(Value::as_str)
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .is_some_and(|answer| answer["success"] == true);
    if succeeded {
        Ok(())
    } else {
        bail!("the tool call failed: {line}")
    }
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

    #[test]
    fn the_tool_call_smoke_names_a_missing_program() {
        let missing = std::env::temp_dir().join("vox-smoke-no-such-program");
        let err = smoke_daemon_tool_call(&missing).expect_err("nothing to run");
        assert!(
            format!("{err:#}").contains("vox-smoke-no-such-program"),
            "{err:#}"
        );
    }

    #[test]
    fn only_a_successful_tool_answer_is_accepted() {
        let ok = r#"{"id":3,"result":{"content":[{"type":"text","text":"{\"success\":true}"}],"isError":false}}"#;
        assert!(require_tool_succeeded(ok).is_ok());
        for bad in [
            r#"{"id":3,"error":{"code":-32603,"message":"no"}}"#,
            r#"{"id":3,"result":{"content":[{"type":"text","text":"{\"success\":true}"}],"isError":true}}"#,
            r#"{"id":3,"result":{"content":[{"type":"text","text":"{\"success\":false}"}]}}"#,
            r#"{"id":3,"result":{"content":[]}}"#,
            "not json",
        ] {
            assert!(require_tool_succeeded(bad).is_err(), "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_daemon_that_cannot_start_is_explained() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tmp");
        let daemon = dir.path().join("vox-orchestrator-d");
        std::fs::write(&daemon, "#!/bin/sh\necho lantern-broke >&2\nexit 3\n").expect("write");
        std::fs::set_permissions(&daemon, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let err = smoke_daemon_tool_call(&dir.path().join("vox")).expect_err("broken daemon");
        assert!(format!("{err:#}").contains("lantern-broke"), "{err:#}");
    }

    /// A stand-in for `vox mcp` that leaves a process behind, as the daemon would be.
    #[cfg(unix)]
    #[test]
    fn stopping_the_server_also_stops_what_it_started() {
        use std::os::unix::process::CommandExt;
        let free = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
        let daemon = free.local_addr().expect("addr");
        drop(free);
        let mut child = Command::new("sh")
            .args(["-c", "sleep 60 & echo started; wait"])
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn()
            .expect("sh");
        let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
        stdout.read_line(&mut String::new()).expect("started");
        let begun = Instant::now();
        stop_with_daemon(&mut child, daemon, Duration::from_secs(10)).expect("stopped");
        // `sleep` holds the pipe open for as long as it lives.
        std::io::copy(&mut stdout, &mut std::io::sink()).expect("end of output");
        assert!(begun.elapsed() < Duration::from_secs(30), "sleep was left");
    }

    /// Something still answering on the daemon's address must fail the smoke.
    #[cfg(unix)]
    #[test]
    fn a_daemon_that_survives_fails_the_smoke() {
        use std::os::unix::process::CommandExt;
        let survivor = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
        let daemon = survivor.local_addr().expect("addr");
        let mut child = Command::new("sleep")
            .arg("60")
            .process_group(0)
            .spawn()
            .expect("sleep");
        let err = stop_with_daemon(&mut child, daemon, Duration::from_secs(2))
            .expect_err("still answering");
        assert!(err.to_string().contains("still answered"), "{err}");
        assert!(child.try_wait().expect("status").is_some(), "left running");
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
