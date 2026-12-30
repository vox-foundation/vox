//! `vox mcp` — runs the Model Context Protocol server over stdio, in this process.

use anyhow::Result;

/// Run the native in-process MCP server (stdio).
pub async fn run(profile: Option<String>) -> Result<()> {
    let profile = crate::commands::profile_arg::resolve_cli_profile(profile.as_deref())?;
    crate::commands::mcp_server::run_stdio_server_blocking_with_profile(profile).await?;
    Ok(())
}

#[cfg(test)]
mod profile_tests {
    #[tokio::test]
    async fn unknown_profile_fails_before_starting_the_server() {
        let err = super::run(Some("nope".to_string()))
            .await
            .expect_err("unknown profile");
        assert_eq!(err.to_string(), "profile_unknown: nope");
    }
}
