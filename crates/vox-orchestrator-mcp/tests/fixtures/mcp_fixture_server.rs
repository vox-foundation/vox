//! Test-only stdio MCP server: `--log <file>` appends every line received, verbatim.
//!
//! It reads and writes raw lines instead of using the `rmcp` server handler, because what arrived
//! on the wire is the thing the tests measure.

use std::io::{BufRead, Write};

#[path = "mcp_fixture_replies.rs"]
mod mcp_fixture_replies;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some("--log"), Some(log_path)) = (args.next().as_deref(), args.next()) else {
        anyhow::bail!("usage: vox-mcp-fixture-server --log <file>");
    };
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    let mut stdout = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        // Logged and flushed before the reply, so the client cannot get ahead of the record.
        writeln!(log, "{line}")?;
        log.flush()?;
        if let Some(reply) = mcp_fixture_replies::fixture_reply(&serde_json::from_str(&line)?) {
            writeln!(stdout, "{reply}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}
