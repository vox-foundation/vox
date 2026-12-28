//! File checkpoints for chat rewind: a snapshot before and after each file-changing tool
//! call, so a rewind reverses only what the rewound turns changed.
//!
//! Refs under `refs/vox/turns/<session>/`: `live/<anchor>-<time>/{before,after}` (anchor =
//! newest chat message id when the call started), `rewound/<stamp>/…` once rewound, and
//! `undo/<stamp>/{before,after}` around the rewind itself. Snapshots hold tracked and
//! untracked files, never ignored ones. The index, HEAD and branches are never written.

use super::checkpoint_engine::GitPlumbingCheckpointStore as Git;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// What a rewind (or its undo) did to the workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRestore {
    pub restored: Vec<String>,
    /// Changed again since the rewound turns, or locked, so left as they are.
    pub skipped: Vec<String>,
}

/// An open `before` snapshot; pass it to [`finish`] after the tool call.
pub struct Segment {
    name: String,
}

fn session_refs(session_id: &str) -> String {
    let safe: String = session_id
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' => c,
            _ => '_',
        })
        .collect();
    format!("refs/vox/turns/{safe}")
}

fn toplevel(dir: &Path) -> Result<PathBuf, String> {
    Git::run_git(dir, None, &["rev-parse", "--show-toplevel"]).map(PathBuf::from)
}

fn snapshot(root: &Path, session_id: &str, ref_name: &str) -> Result<(), String> {
    Git::capture_ref(root, session_id, 0, ref_name, false).map(|_| ())
}

fn refs_under(root: &Path, prefix: &str) -> Result<Vec<String>, String> {
    let out = Git::run_git(root, None, &["for-each-ref", "--format=%(refname)", prefix])?;
    Ok(out.lines().map(str::to_string).collect())
}

fn delete_ref(root: &Path, name: &str) -> Result<(), String> {
    Git::run_git(root, None, &["update-ref", "-d", name]).map(|_| ())
}

fn move_refs(root: &Path, from: &str, to: &str) -> Result<(), String> {
    for old in refs_under(root, from)? {
        let new = old.replacen(from, to, 1);
        Git::run_git(root, None, &["update-ref", &new, &old])?;
        delete_ref(root, &old)?;
    }
    Ok(())
}

/// Snapshot the workspace before a tool call. `None` outside a git repository.
pub fn begin(dir: &Path, session_id: &str, anchor: i64) -> Option<Segment> {
    let root = toplevel(dir).ok()?;
    let time = std::time::UNIX_EPOCH.elapsed().ok()?.as_nanos();
    let name = format!("{}/live/{anchor:020}-{time}", session_refs(session_id));
    snapshot(&root, session_id, &format!("{name}/before")).ok()?;
    Some(Segment { name })
}

/// Snapshot again after the call. A call that changed nothing leaves no refs.
pub fn finish(dir: &Path, session_id: &str, segment: Segment) -> Result<(), String> {
    let root = toplevel(dir)?;
    let (before, after) = (
        format!("{}/before", segment.name),
        format!("{}/after", segment.name),
    );
    snapshot(&root, session_id, &after)?;
    if changed_paths(&root, &before, &after)?.is_empty() {
        delete_ref(&root, &before)?;
        delete_ref(&root, &after)?;
    }
    Ok(())
}

fn changed_paths(root: &Path, before: &str, after: &str) -> Result<Vec<String>, String> {
    let out = Git::run_git(
        root,
        None,
        &["diff", "--name-only", "--no-renames", "-z", before, after],
    )?;
    Ok(out
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect())
}

/// Move the files under `dir` to the snapshot `target`, saving the replaced state as
/// `{undo}/after` first.
pub(super) fn restore_snapshot(
    dir: &Path,
    thread_id: &str,
    target: &str,
    undo: &str,
) -> Result<FileRestore, String> {
    let root = toplevel(dir)?;
    let prefix = Git::run_git(dir, None, &["rev-parse", "--show-prefix"])?;
    let target = format!("{target}^{{commit}}");
    Git::run_git(&root, None, &["rev-parse", "--verify", &target])?;
    let after = format!("{undo}/after");
    snapshot(&root, thread_id, &after)?;
    // `reverse` walks one before → after change backwards: target → now.
    Git::run_git(
        &root,
        None,
        &["update-ref", &format!("{undo}/before"), &target],
    )?;
    let outside = |path: &str| !path.starts_with(&prefix);
    let mut outcome = reverse(&root, &after, &[undo.to_string()], &outside)?;
    outcome.skipped.retain(|path| !outside(path));
    Ok(outcome)
}

/// `"<mode> <type> <oid>"` of the file at `path` in a snapshot; `None` when there is
/// none. A directory or submodule is `None`, so it is never restored or removed as a whole.
fn entry(root: &Path, rev: &str, path: &str) -> Result<Option<String>, String> {
    let out = Git::run_git(
        root,
        None,
        &["--literal-pathspecs", "ls-tree", "-z", rev, "--", path],
    )?;
    Ok(out
        .split_once('\t')
        .map(|(meta, _)| meta.to_string())
        .filter(|meta| !meta.starts_with("040000 ") && !meta.starts_with("160000 ")))
}

/// Walk `segments` (newest first) back over the snapshot `now`: a path moves to its
/// `before` only while it still matches that segment's `after`. `locked` paths are
/// never written or removed.
fn reverse(
    root: &Path,
    now: &str,
    segments: &[String],
    locked: &dyn Fn(&str) -> bool,
) -> Result<FileRestore, String> {
    let mut state: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut source: BTreeMap<String, String> = BTreeMap::new();
    let mut skipped = BTreeSet::new();
    for segment in segments {
        let (before, after) = (format!("{segment}/before"), format!("{segment}/after"));
        for path in changed_paths(root, &before, &after)? {
            if skipped.contains(&path) {
                continue;
            }
            let current = match state.get(&path) {
                Some(current) => current.clone(),
                None => entry(root, now, &path)?,
            };
            if current == entry(root, &after, &path)? {
                state.insert(path.clone(), entry(root, &before, &path)?);
                source.insert(path, before.clone());
            } else {
                skipped.insert(path);
            }
        }
    }

    // Edited outside the rewound turns at any point: leave the whole file alone.
    source.retain(|path, _| !skipped.contains(path));
    let mut steps = Vec::new();
    for (path, rev) in source {
        let target = entry(root, &rev, &path)?;
        let current = entry(root, now, &path)?;
        if target != current {
            steps.push((path, rev, target.is_some(), current.is_some()));
        }
    }
    // Removals first, so a directory that replaced a file is empty before the file returns.
    steps.sort_by_key(|step| step.2);

    let mut restored = Vec::new();
    for (path, rev, writes, tracked) in steps {
        let file = root.join(&path);
        // A file or symlink where a parent directory should be: writing through it would
        // replace it, or reach outside the workspace.
        let blocked = file
            .ancestors()
            .skip(1)
            .take_while(|dir| *dir != root)
            .any(|dir| dir.symlink_metadata().is_ok_and(|meta| !meta.is_dir()));
        // On disk but not a file in `now`: ignored (no copy exists) or a non-empty
        // directory.
        let uncaptured = !tracked && file.symlink_metadata().is_ok();
        if locked(&path) || blocked || uncaptured {
            skipped.insert(path);
            continue;
        }
        if writes {
            let from = format!("--source={rev}");
            Git::run_git(
                root,
                None,
                &[
                    "--literal-pathspecs",
                    "restore",
                    &from,
                    "--worktree",
                    "--",
                    &path,
                ],
            )?;
        } else {
            std::fs::remove_file(&file).map_err(|e| format!("remove {path}: {e}"))?;
            // `remove_dir` only removes empty directories.
            let mut parent = file.parent();
            while let Some(dir) = parent.filter(|dir| *dir != root) {
                if std::fs::remove_dir(dir).is_err() {
                    break;
                }
                parent = dir.parent();
            }
        }
        restored.push(path);
    }
    restored.sort();
    Ok(FileRestore {
        restored,
        skipped: skipped.into_iter().collect(),
    })
}

/// Reverse the file changes of every turn that started at or after `message_id`.
/// `None` when none of those turns left a checkpoint.
pub fn rewind_files(
    dir: &Path,
    session_id: &str,
    message_id: i64,
    stamp: u128,
    locked: &dyn Fn(&str) -> bool,
) -> Result<Option<FileRestore>, String> {
    let Ok(root) = toplevel(dir) else {
        return Ok(None);
    };
    let refs = session_refs(session_id);
    let live = format!("{refs}/live/");
    let mut segments: Vec<String> = refs_under(&root, &live)?
        .iter()
        .filter_map(|r| r.strip_suffix("/after"))
        .filter(|name| {
            name.strip_prefix(&live)
                .and_then(|s| s.split_once('-'))
                .and_then(|(anchor, _)| anchor.parse::<i64>().ok())
                .is_some_and(|anchor| anchor >= message_id)
        })
        .map(str::to_string)
        .collect();
    if segments.is_empty() {
        return Ok(None);
    }
    segments.sort_by(|a, b| b.cmp(a));

    let undo = format!("{refs}/undo/{stamp}");
    let before = format!("{undo}/before");
    snapshot(&root, session_id, &before)?;
    let outcome = reverse(&root, &before, &segments, locked)?;
    snapshot(&root, session_id, &format!("{undo}/after"))?;
    for segment in segments {
        let retired = segment.replacen("/live/", &format!("/rewound/{stamp}/"), 1);
        move_refs(&root, &format!("{segment}/"), &format!("{retired}/"))?;
    }
    Ok(Some(outcome))
}

/// Put back what [`rewind_files`] with the same `stamp` changed.
pub fn undo_rewind_files(
    dir: &Path,
    session_id: &str,
    stamp: u128,
    locked: &dyn Fn(&str) -> bool,
) -> Result<Option<FileRestore>, String> {
    let Ok(root) = toplevel(dir) else {
        return Ok(None);
    };
    let refs = session_refs(session_id);
    let undo = format!("{refs}/undo/{stamp}");
    if refs_under(&root, &format!("{undo}/"))?.is_empty() {
        return Ok(None);
    }
    let now = format!("{refs}/undo-now");
    snapshot(&root, session_id, &now)?;
    let outcome = reverse(&root, &now, std::slice::from_ref(&undo), locked)?;
    delete_ref(&root, &now)?;
    move_refs(
        &root,
        &format!("{refs}/rewound/{stamp}/"),
        &format!("{refs}/live/"),
    )?;
    delete_ref(&root, &format!("{undo}/before"))?;
    delete_ref(&root, &format!("{undo}/after"))?;
    Ok(Some(outcome))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(_: &str) -> bool {
        false
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for args in [
            &["init", "-q"][..],
            &["config", "user.name", "Vox Test"],
            &["config", "user.email", "test@example.invalid"],
            &["config", "core.autocrlf", "false"],
        ] {
            Git::run_git(dir.path(), None, args).unwrap();
        }
        dir
    }

    fn turn(dir: &Path, anchor: i64, edit: impl FnOnce()) {
        let segment = begin(dir, "s1", anchor).expect("checkpoint");
        edit();
        finish(dir, "s1", segment).unwrap();
    }

    #[test]
    fn rewind_reverses_only_the_rewound_turns_and_can_be_undone() {
        let tmp = repo();
        let dir = tmp.path();
        let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        write(".gitignore", "ignored.txt\n");
        write("a.txt", "a0\n");
        write("mine.txt", "mine0\n");
        Git::run_git(dir, None, &["add", "-A"]).unwrap();
        Git::run_git(dir, None, &["commit", "-qm", "base"]).unwrap();
        write("gone.txt", "untracked\n");
        let head = Git::run_git(dir, None, &["rev-parse", "HEAD"]).unwrap();
        let status = || Git::run_git(dir, None, &["diff", "--cached", "--name-only"]).unwrap();

        turn(dir, 1, || write("a.txt", "a1\n"));
        turn(dir, 3, || {
            write("a.txt", "a2\n");
            write("new.txt", "new\n");
            write("edited.txt", "turn\n");
            std::fs::remove_file(dir.join("gone.txt")).unwrap();
        });
        // Edits no turn made.
        write("mine.txt", "mine1\n");
        write("edited.txt", "by hand\n");
        write("ignored.txt", "secret\n");

        let out = rewind_files(dir, "s1", 2, 7, &open)
            .unwrap()
            .expect("checkpoints");
        assert_eq!(out.restored, ["a.txt", "gone.txt", "new.txt"]);
        assert_eq!(out.skipped, ["edited.txt"]);
        assert_eq!(read("a.txt").as_deref(), Some("a1\n"), "turn 1 is kept");
        assert_eq!(read("gone.txt").as_deref(), Some("untracked\n"));
        assert_eq!(read("new.txt"), None);
        assert_eq!(read("edited.txt").as_deref(), Some("by hand\n"));
        assert_eq!(read("mine.txt").as_deref(), Some("mine1\n"));
        assert_eq!(read("ignored.txt").as_deref(), Some("secret\n"));
        assert_eq!(
            Git::run_git(dir, None, &["rev-parse", "HEAD"]).unwrap(),
            head
        );
        assert_eq!(status(), "", "the index is untouched");

        let undone = undo_rewind_files(dir, "s1", 7, &open)
            .unwrap()
            .expect("undo");
        assert_eq!(undone.restored, ["a.txt", "gone.txt", "new.txt"]);
        assert_eq!(read("a.txt").as_deref(), Some("a2\n"));
        assert_eq!(read("new.txt").as_deref(), Some("new\n"));
        assert_eq!(read("gone.txt"), None);

        // Undo made the turns rewindable again, all the way back.
        rewind_files(dir, "s1", 0, 8, &|p: &str| p == "new.txt")
            .unwrap()
            .expect("checkpoints");
        assert_eq!(read("a.txt").as_deref(), Some("a0\n"));
        assert_eq!(read("new.txt").as_deref(), Some("new\n"), "locked path");
    }

    #[test]
    fn a_folder_that_replaced_a_file_keeps_what_it_cannot_restore() {
        let tmp = repo();
        let dir = tmp.path();
        std::fs::write(dir.join(".gitignore"), "*.secret\n").unwrap();
        std::fs::write(dir.join("d"), "file\n").unwrap();
        Git::run_git(dir, None, &["add", "-A"]).unwrap();
        Git::run_git(dir, None, &["commit", "-qm", "base"]).unwrap();
        turn(dir, 1, || {
            std::fs::remove_file(dir.join("d")).unwrap();
            std::fs::create_dir_all(dir.join("d/sub")).unwrap();
            std::fs::write(dir.join("d/sub/x"), "x\n").unwrap();
        });

        // A locked child stays, so the folder stays and the file cannot return.
        let locked = |p: &str| p == "d/sub/x";
        let out = rewind_files(dir, "s1", 0, 1, &locked).unwrap().unwrap();
        assert_eq!(out.skipped, ["d", "d/sub/x"]);
        assert!(dir.join("d/sub/x").exists());
        undo_rewind_files(dir, "s1", 1, &open).unwrap().unwrap();

        std::fs::write(dir.join("d/keep.secret"), "ignored\n").unwrap();
        let out = rewind_files(dir, "s1", 0, 2, &open).unwrap().unwrap();
        assert_eq!(out.skipped, ["d"]);
        assert!(dir.join("d/keep.secret").exists());
        undo_rewind_files(dir, "s1", 2, &open).unwrap().unwrap();

        // With nothing to protect, the file comes back.
        std::fs::remove_file(dir.join("d/keep.secret")).unwrap();
        let out = rewind_files(dir, "s1", 0, 3, &open).unwrap().unwrap();
        assert_eq!(out.restored, ["d", "d/sub/x"]);
        assert_eq!(std::fs::read_to_string(dir.join("d")).unwrap(), "file\n");
        let out = undo_rewind_files(dir, "s1", 3, &open).unwrap().unwrap();
        assert_eq!(out.restored, ["d", "d/sub/x"]);
        assert!(dir.join("d/sub/x").exists());
    }

    #[test]
    fn a_hand_edit_between_two_rewound_turns_leaves_the_file_alone() {
        let tmp = repo();
        let dir = tmp.path();
        let write = |text: &str| std::fs::write(dir.join("a.txt"), text).unwrap();
        write("a0\n");
        Git::run_git(dir, None, &["add", "-A"]).unwrap();
        Git::run_git(dir, None, &["commit", "-qm", "base"]).unwrap();
        turn(dir, 1, || write("turn one\n"));
        write("by hand\n");
        turn(dir, 3, || write("turn two\n"));

        let out = rewind_files(dir, "s1", 0, 1, &open).unwrap().unwrap();
        assert!(out.restored.is_empty(), "{out:?}");
        assert_eq!(out.skipped, ["a.txt"]);
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "turn two\n"
        );
    }

    #[test]
    fn no_checkpoint_means_no_file_changes() {
        let tmp = repo();
        turn(tmp.path(), 1, || {});
        assert_eq!(rewind_files(tmp.path(), "s1", 0, 1, &open).unwrap(), None);
        let plain = tempfile::tempdir().unwrap();
        assert!(begin(plain.path(), "s1", 1).is_none());
        assert_eq!(rewind_files(plain.path(), "s1", 0, 1, &open).unwrap(), None);
    }
}
