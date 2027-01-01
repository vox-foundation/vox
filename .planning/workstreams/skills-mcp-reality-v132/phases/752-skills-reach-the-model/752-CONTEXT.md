# Phase 752: Skills reach the model — Context

## Decisions

- **D-01 (user, 2027-01-01):** `vox_skill_use`, `_search`, `_list` and `_info` stop counting as untrusted
  input for the Rule of Two. This lands only with or after project-skill trust (SKILL-07), never before it.
- **D-02:** Execution waits for vox-foundation/vox#1041 to merge or be dropped. It edits the same files.
  Only the `vox-plugin-host`, `vox-plugin-types`, `skills_hydrate.rs` and `chat_tools/mod.rs` changes may start earlier.
- **D-03:** Where 752 and 754 share a file (`dispatch.rs`, `agent_loop.rs`, `profiles.rs`, `server_state.rs`),
  752 lands first.
