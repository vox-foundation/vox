//! Audited read-only `git` invocations for callers that need output gix cannot
//! produce (unified diffs, numstat). This is the SINGLE sanctioned raw-git
//! location for read-only commands outside the GitExec write-gateway; it is
//! listed in layers.toml `raw-git-exec` exempt_files. WRITE commands are not
//! permitted here (use GitExec at the MCP layer for those).

use std::path::Path;
use std::process::Command;

/// Read-only git subcommands this helper will run. Anything else is rejected.
const READ_ONLY: &[&str] = &[
    "show",
    "diff",
    "log",
    "rev-parse",
    "status",
    "cat-file",
    "ls-files",
    "ls-tree",
    "remote",
    "worktree",
    "branch",
    "merge-base",
];

/// Failure modes for [`read_only`].
#[derive(Debug, thiserror::Error)]
pub enum GitReadError {
    /// The requested subcommand is not on the read-only allowlist.
    #[error("non-read-only or disallowed git subcommand: {0}")]
    Disallowed(String),
    /// `git` could not be spawned (missing binary, permissions, etc).
    #[error("git spawn failed: {0}")]
    Spawn(#[from] std::io::Error),
    /// `git` ran but exited non-zero.
    #[error("git exited {code}: {stderr}")]
    NonZero {
        /// Process exit code (`-1` if terminated by signal / unknown).
        code: i32,
        /// Captured stderr (lossy UTF-8, trimmed).
        stderr: String,
    },
}

/// Output captured from [`read_only_raw`], including non-zero exit statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitReadOutput {
    /// Process exit code (`-1` if terminated by signal / unknown).
    pub code: i32,
    /// Captured stdout (lossy UTF-8).
    pub stdout: String,
    /// Captured stderr (lossy UTF-8).
    pub stderr: String,
}

/// Run `git -C <repo> <args...>` for a read-only subcommand, returning raw
/// exit code, stdout, and stderr for both zero and non-zero exits.
///
/// Leading `-c <key=val>` pairs are skipped when validating the subcommand
/// against `READ_ONLY`, while the full `args` slice is passed to `git`.
pub fn read_only_raw(repo: &Path, args: &[&str]) -> Result<GitReadOutput, GitReadError> {
    let mut idx = 0;
    while idx + 1 < args.len() && args[idx] == "-c" {
        idx += 2;
    }
    let sub = args.get(idx).copied().unwrap_or("");
    if !READ_ONLY.contains(&sub) {
        return Err(GitReadError::Disallowed(sub.to_string()));
    }
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()?;
    Ok(GitReadOutput {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Run `git -C <repo> <args...>` for a read-only subcommand, returning stdout
/// (lossy UTF-8).
///
/// Rejects any subcommand not in `READ_ONLY` (defense against accidental
/// writes). The output is byte-for-byte the stdout of the underlying `git`
/// process, so callers feeding diffs to an LLM judge/router see identical
/// context to a direct invocation.
pub fn read_only(repo: &Path, args: &[&str]) -> Result<String, GitReadError> {
    let out = read_only_raw(repo, args)?;
    if out.code != 0 {
        return Err(GitReadError::NonZero {
            code: out.code,
            stderr: out.stderr.trim().to_owned(),
        });
    }
    Ok(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// Build a throwaway repo with one commit. Uses raw `git` write commands,
    /// but the dir is an isolated per-test tempdir (no shared-repo concurrency
    /// risk), so this is fixture setup, not production git access.
    fn init_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        let run = |args: &[&str]| {
            let st = Command::new("git")
                .arg("-C")
                .arg(p)
                .args(args)
                .output()
                .unwrap();
            assert!(
                st.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&st.stderr)
            );
        };
        run(&["init", "--initial-branch=main"]);
        run(&["config", "user.email", "test@example.com"]);
        run(&["config", "user.name", "Test"]);
        std::fs::write(p.join("a.txt"), "hello\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-m", "init"]);
        dir
    }

    #[test]
    fn allowed_subcommand_returns_output() {
        let dir = init_repo();
        let out = read_only(dir.path(), &["log", "--format=%s"]).unwrap();
        assert!(out.contains("init"), "unexpected log output: {out:?}");
    }

    #[test]
    fn show_returns_diff_body() {
        let dir = init_repo();
        let out = read_only(dir.path(), &["show", "--no-color", "--format=", "HEAD"]).unwrap();
        assert!(
            out.contains("a.txt"),
            "expected diff to mention file: {out:?}"
        );
        assert!(out.contains("+hello"), "expected added line: {out:?}");
    }

    #[test]
    fn disallowed_write_subcommand_is_rejected() {
        let dir = init_repo();
        for bad in ["commit", "push", "init", "add"] {
            let err = read_only(dir.path(), &[bad]).unwrap_err();
            assert!(
                matches!(err, GitReadError::Disallowed(ref s) if s == bad),
                "expected Disallowed({bad}), got {err:?}"
            );
        }
    }

    #[test]
    fn leading_config_flags_are_skipped_for_allowlist_check() {
        let dir = init_repo();
        let out = read_only(
            dir.path(),
            &[
                "-c",
                "core.autocrlf=false",
                "-c",
                "core.quotepath=off",
                "log",
                "--format=%s",
            ],
        )
        .unwrap();
        assert!(out.contains("init"), "unexpected log output: {out:?}");
    }

    #[test]
    fn merge_base_is_allowed() {
        let dir = init_repo();
        let head = read_only(dir.path(), &["rev-parse", "HEAD"]).unwrap();
        let mb = read_only(
            dir.path(),
            &["-c", "core.autocrlf=false", "merge-base", "HEAD", "HEAD"],
        )
        .unwrap();
        assert_eq!(mb.trim(), head.trim());
    }

    #[test]
    fn disallowed_subcommand_after_config_flag_is_rejected() {
        let dir = init_repo();
        let err = read_only(dir.path(), &["-c", "foo=bar", "commit"]).unwrap_err();
        assert!(
            matches!(err, GitReadError::Disallowed(ref s) if s == "commit"),
            "expected Disallowed(commit), got {err:?}"
        );
    }

    #[test]
    fn read_only_raw_captures_output_on_nonzero_exit() {
        let dir = init_repo();
        let missing = read_only_raw(dir.path(), &["rev-parse", "--verify", "refs/heads/nope"])
            .expect("nonzero exit should still return Ok");
        assert_ne!(missing.code, 0);
        assert!(
            !missing.stderr.trim().is_empty(),
            "expected stderr on nonzero rev-parse: {missing:?}"
        );

        std::fs::write(dir.path().join("b.txt"), "world\n").unwrap();
        let diff = read_only_raw(dir.path(), &["diff", "--no-index", "a.txt", "b.txt"])
            .expect("diff --no-index exits 1 with stdout");
        assert_eq!(diff.code, 1);
        assert!(
            diff.stdout.contains("-hello") && diff.stdout.contains("+world"),
            "expected diff stdout on exit 1: {diff:?}"
        );
    }
}
