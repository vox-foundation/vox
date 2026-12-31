use crate::server_state::ServerState;

pub(crate) fn memory_config_for_state(state: &ServerState) -> vox_orchestrator::MemoryConfig {
    let mut cfg = state.orchestrator_config.memory.clone();
    let eff = crate::effective_repo::active_effective_repo(state);
    if eff
        .project_id
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
    {
        let mem_root = eff.repo_root.join(".vox").join("memory");
        cfg.log_dir = mem_root.join("logs");
        cfg.memory_md_path = mem_root.join("MEMORY.md");
    }
    cfg
}
