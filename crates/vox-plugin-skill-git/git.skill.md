---
name: skill-git
description: "Look at a git repository (status, diff, log, blame) and reserve files among several agents."
metadata:
  vox-id: vox.git
  vox-version: "0.1.0"
  vox-author: vox-team
  vox-category: git
  vox-tools:
    - vox_git_status
    - vox_git_diff
    - vox_git_log
    - vox_git_blame
    - vox_my_files
    - vox_claim_file
    - vox_transfer_file
    - vox_check_file_owner
  vox-tags:
    - git
    - version-control
    - diff
    - file-ownership
  vox-permissions:
    - read_files
    - write_files
    - shell_exec
---

# Vox Git Skill

Shows the state and history of the repository, and tracks which agent may edit which file.

## Tools

- `vox_git_status` — list changed files
- `vox_git_diff` — show uncommitted changes, of one file with `path`
- `vox_git_log` — show recent commits, 10 unless `max_commits` says otherwise
- `vox_git_blame` — show who last changed each line of the file `path`
- `vox_my_files` — list all files owned by the current agent
- `vox_claim_file` — claim ownership of a file for exclusive editing
- `vox_transfer_file` — transfer ownership to another agent
- `vox_check_file_owner` — check which agent owns a file

## Workflow

1. Before editing a file, call `vox_claim_file` to prevent conflicts.
2. After completing edits, either keep ownership or call `vox_transfer_file` to hand off.
3. Use `vox_my_files` to audit what you currently own.
4. Always check `vox_check_file_owner` before modifying a file another agent may be using.
5. Look at `vox_git_status` and `vox_git_diff` before you report your work, so that you describe what really changed.
