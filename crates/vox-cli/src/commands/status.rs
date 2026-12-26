//! `vox status` — ergonomic top-level alias for `vox repo status` (+ optional VCS summary).

use anyhow::Result;

pub async fn run(json: bool) -> Result<()> {
    crate::commands::repo::run(crate::commands::repo::RepoCmd::Status {
        json,
        active: false,
        wiki: None,
        write: false,
    })
    .await
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    #[test]
    fn root_parses_top_level_status_and_mesh() {
        let parsed = crate::VoxCliRoot::try_parse_from(["vox", "status", "--json"]);
        assert!(parsed.is_ok(), "expected `vox status --json` to parse");
        let mesh = crate::VoxCliRoot::try_parse_from(["vox", "mesh", "list"]);
        assert!(mesh.is_ok(), "expected `vox mesh list` to parse");
    }
}
