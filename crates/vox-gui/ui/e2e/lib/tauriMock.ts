/**
 * Reusable Tauri-invoke mock for vox-gui e2e screenshot sweeps.
 *
 * `installTauriMock(viewKey)` is injected via `addMockInitScript` (e2e/lib/tauriMockShared.ts),
 * not raw `page.addInitScript`. It forces the target surface (localStorage `vox_workbench_tabs.v1`
 * + the `get_initial_view` command) and installs a rich `window.__TAURI_INTERNALS__.invoke` mock
 * so every panel renders with representative data in a bare browser (no Tauri host). The body is
 * the verbatim mock previously inlined in `screenshots.spec.ts` — keep EVERY command case in sync.
 */
export function installTauriMock(viewKey: string): void {
  const shared = (window as any).__VOX_MOCK_SHARED__;
  if (!shared) {
    throw new Error(
      'installTauriMock must be injected via addMockInitScript (e2e/lib/tauriMockShared.ts)',
    );
  }
  shared.seedMockEnvironment(viewKey);

  const modelIds = ['mens-8b', 'anthropic/claude-opus', 'anthropic/claude-sonnet', 'anthropic/claude-haiku', 'qwen-coder-7b', 'local-llama'];
  const modelNames = ['Mens 8B', 'Claude Opus', 'Claude Sonnet', 'Claude Haiku', 'Qwen Coder 7B', 'Local Llama'];
  const models = Array.from({ length: 6 }, (_, i) => ({
    id: modelIds[i],
    // ModelsView reads `id`; harness route is HarnessRedirect (composer parity). Provide all model keys.
    model_id: modelIds[i],
    display_name: modelNames[i],
    provider: ['mens', 'anthropic', 'anthropic', 'anthropic', 'local', 'ollama'][i],
    tier: ['Local', 'Elite', 'Pro', 'Fast', 'Free', 'Local'][i],
    cost_per_1k: [0, 0.015, 0.003, 0.0008, 0, 0][i],
    max_tokens: 200000,
    is_free: [true, false, false, false, true, true][i],
    latency_p50_ms: [120, 900, 600, 300, 200, 150][i],
    success_rate: [0.98, 0.99, 0.985, 0.97, 0.95, 0.93][i],
    quality_score: [0.78, 0.95, 0.9, 0.82, 0.7, 0.65][i],
  }));
  models.push({
    id: 'mens/e2e-smoke-metal',
    model_id: 'mens/e2e-smoke-metal',
    display_name: 'E2E Smoke Metal',
    provider: 'mens',
    tier: 'Local',
    cost_per_1k: 0,
    max_tokens: 200000,
    is_free: true,
    latency_p50_ms: 110,
    success_rate: 0.97,
    quality_score: 0.76,
  });

  const queueSnapshot = {
    candidates: {
      total: 14,
      by_class: { algorithmic_improvement: 5, reproducibility_infra: 4, telemetry_trust: 3, policy_governance: 2 },
      top_5_by_confidence: Array.from({ length: 5 }, (_, i) => ({
        candidate_id: `cand-${100 + i}`, candidate_class: ['algorithmic_improvement', 'reproducibility_infra', 'telemetry_trust', 'algorithmic_improvement', 'policy_governance'][i],
        confidence: 0.9 - i * 0.07, state: ['evidence_ready', 'evidence_incomplete', 'evidence_ready', 'draft', 'evidence_incomplete'][i],
        created_at_ms: Date.now() - 86_400_000 * (i + 1), updated_at_ms: Date.now() - 3600_000 * (i + 1),
      })),
    },
    claims_pending: { verifiable: 23, abstained: 6, extraction_running: 2 },
    manifests_in_reply_window: ['pub-7', 'pub-9'],
    retraction_queue: ['pub-3'],
    stalls: [{ candidate_id: 'cand-77', class: 'telemetry_trust', stuck_for_ms: 3200000000 }],
  };

  const searchResponse = {
    hits: Array.from({ length: 8 }, (_, i) => ({
      source: ['memory', 'chunk', 'repo', 'web', 'knowledge', 'memory', 'chunk', 'repo'][i],
      kind: ['memory', 'doc', 'code', 'web', 'knowledge', 'memory', 'doc', 'code'][i],
      path: ['MEMORY.md', 'docs/architecture/search.md', 'crates/vox-search/src/execution.rs',
             'https://example.com/hybrid-search', 'node:retrieval', 'feedback_no_stubs.md',
             'docs/spec.md', 'crates/vox-gui/src/commands/search.rs'][i],
      title: ['Memory index', 'Search design', 'execute_search_plan', 'Hybrid Search', 'retrieval node', null, null, null][i],
      snippet: 'the hybrid search engine fuses bm25 and vector recall with rrf over the candidate set',
      score: 0.95 - i * 0.08,
      provenance: ['bm25', 'vector'],
      locator: { kind: ['memory', 'file', 'file', 'web', 'memory', 'memory', 'file', 'file'][i], value: 'x' },
    })),
    facets_by_source: [{ value: 'memory', count: 3 }, { value: 'chunk', count: 2 }, { value: 'repo', count: 2 }, { value: 'web', count: 1 }],
    facets_by_kind: [{ value: 'doc', count: 2 }, { value: 'code', count: 2 }, { value: 'memory', count: 3 }, { value: 'web', count: 1 }],
    total: 23, next_cursor: 8, corpora: ['memory', 'documentchunks', 'repoinventory', 'webresearch'],
  };

  const ludusProfile = {
    user_id: 'local', level: 27, xp: 4200, xp_to_next_level: 800, xp_progress: 0.62,
    total_xp_earned: 91000, crystals: 1840, lumens: 320, energy: 80, max_energy: 120,
    current_streak: 9, prestige_level: 1, title: 'Centurio', full_title: 'Ascendant Centurio', trust_tier: 'Proven',
  };

  const manifests = Array.from({ length: 10 }, (_, i) => ({
    publication_id: `pub-${i + 1}`, content_type: 'paper',
    state: ['draft', 'draft', 'doi_reserved', 'approved', 'approved', 'submitted', 'submitted', 'published', 'published', 'failed'][i],
    created_at_ms: Date.now() - 86_400_000 * (i + 2), updated_at_ms: Date.now() - 3600_000 * (i + 1),
  }));

  const sessions = Array.from({ length: 6 }, (_, i) => ({
    id: i + 1, status: ['completed', 'completed', 'failed', 'active', 'completed', 'orphaned'][i],
    query_text: ['vector db tradeoffs', 'rrf fusion weights', 'tantivy vs qdrant', 'embedding drift', 'crag routing', 'eval harness'][i],
    started_at_ms: Date.now() - 7200_000 * (i + 1), finished_at_ms: Date.now() - 1800_000 * (i + 1),
  }));

  (window as any).__MOCK_APPROVALS__ = [
    {
      approval_id: 'AP-000001',
      tool: 'vox_run_shell',
      summary: 'rm -rf build',
      requested_at_ms: Date.now() - 120_000,
      resolved: false,
    },
  ];

  (window as any).__MOCK_HOPPER__ = [] as any[];

  (window as any).__MOCK_SESSIONS__ = [
    { session_id: 'mock-session-1', title: 'Mock chat', updated_at: 'now', message_count: 2, conversation_id: 1 },
  ] as any[];

  (window as any).__MOCK_GSD_STATE__ = {
    active_milestone: {
      milestone_id: 'v7.0',
      title: 'GSD Deep Suite Integration',
      status: 'active',
      start_phase: 407,
      end_phase: 412,
    },
    phases: [
      { milestone_id: 'v7.0', phase_number: 407, title: 'GSD Base Skills', status: 'completed', wave_count: 2 },
      { milestone_id: 'v7.0', phase_number: 408, title: 'Orchestrator & VoxDb v98', status: 'completed', wave_count: 2 },
      { milestone_id: 'v7.0', phase_number: 409, title: 'CLI & MCP Surface', status: 'completed', wave_count: 1 },
      { milestone_id: 'v7.0', phase_number: 410, title: 'GSD Wave Scheduler', status: 'planned', wave_count: 2, plan_session_id: 'gsd-410' },
      { milestone_id: 'v7.0', phase_number: 411, title: 'GSD Axis GUI Studio', status: 'planned', wave_count: 2, plan_session_id: 'gsd-411' },
      { milestone_id: 'v7.0', phase_number: 412, title: 'MENS GSD Corpus & E2E', status: 'pending', wave_count: 1 },
    ],
    requirements: [
      { req_id: 'GSD-GUI-01', phase_number: 411, description: 'Axis GUI GSD view + CAS viewer', satisfied: true },
    ],
    documents: [
      { doc_id: 'v7.0:.planning/PROJECT.md', milestone_id: 'v7.0', kind: 'project', rel_path: '.planning/PROJECT.md', cas_hash: 'blake3_project_v70', byte_len: 128, updated_at_ms: Date.now() },
      { doc_id: 'v7.0:.planning/ROADMAP.md', milestone_id: 'v7.0', kind: 'roadmap', rel_path: '.planning/ROADMAP.md', cas_hash: 'blake3_roadmap_v70', byte_len: 256, updated_at_ms: Date.now() },
      { doc_id: 'v7.0:.planning/STATE.md', milestone_id: 'v7.0', kind: 'state', rel_path: '.planning/STATE.md', cas_hash: 'blake3_state_v70', byte_len: 96, updated_at_ms: Date.now() },
    ],
    doc_bodies: {
      '.planning/PROJECT.md': '# Vox\n\nMilestone v7.0: GSD Deep Suite Integration',
      '.planning/ROADMAP.md': '# Roadmap\n\n- Phase 407: GSD Base Skills\n- Phase 411: GSD Axis GUI Studio',
      '.planning/STATE.md': '# State\n\nCurrent Phase: 411',
    } as Record<string, string>,
    next_recommended_skill: '/gsd-execute-phase 410',
  };

  (window as any).__MOCK_VCS_ISOLATION__ = {
    strategy_default: 'shared_branch',
    per_agent: { '1': 'shared_branch', '3': 'separate_branches' },
    active_conflicts: [
      { id: 'C-101', path: 'acme/payments-service/src/webhooks/retry.rs', sides: ['1', '3'], created_ms: Date.now() - 300_000 },
    ],
  };

  const mcpResult = (tool: string, targs?: any) => {
    if (tool.includes('mesh_nodes')) {
      const lifecycleOverrides = ((window as any).__MOCK_MESH_LIFECYCLE__ ??= {}) as Record<string, any>;
      const applyOv = (n: any) => {
        const ov = lifecycleOverrides[n.id];
        if (!ov) return n;
        if (ov === 'removed') return null;
        return {
          ...n,
          status: ov === 'pause' ? 'paused' : ov === 'drain' ? 'maintenance' : 'online',
          paused: ov === 'pause',
          maintenance: ov === 'drain',
        };
      };
      const baseNodes = [
        {
          id: 'node-a',
          status: 'online',
          vram_gb: 24,
          host_triple: 'aarch64-apple-darwin',
          gpu_summary: 'Apple M3 Max · 24 GB Unified',
          gpu_model_name: 'Apple M3 Max',
          gpu_vram_total_mb: 24576,
          accelerator_free_mb: 12288,
          cpu_usage_pct: 28,
          memory_free_bytes: 18 * 1024 * 1024 * 1024,
          disk_free_mb: 240 * 1024,
          packet_loss_pct: 0,
          paused: false,
          maintenance: false,
          quarantined: false,
          loaded_llm_models: ['mens-8b'],
          pool_id: 'local',
          rtt_ms: 2,
          is_local_host: true,
          trust_tier: 'verified',
          advertised_models: ['mens-8b', 'mens/e2e-smoke-metal'],
          last_seen_unix_ms: Date.now() - 12_000,
          version: '0.6.0',
        },
        {
          id: 'node-b',
          status: 'online',
          vram_gb: 12,
          host_triple: 'x86_64-unknown-linux-gnu',
          gpu_summary: 'NVIDIA RTX 4070 Ti · 12 GB VRAM',
          gpu_model_name: 'NVIDIA RTX 4070 Ti',
          gpu_vram_total_mb: 12288,
          accelerator_free_mb: 6144,
          cpu_usage_pct: 41,
          memory_free_bytes: 22 * 1024 * 1024 * 1024,
          disk_free_mb: 512 * 1024,
          packet_loss_pct: 0.2,
          paused: false,
          maintenance: false,
          quarantined: false,
          loaded_llm_models: ['qwen-coder-7b'],
          pool_id: 'lan',
          rtt_ms: 9,
          is_local_host: false,
          trust_tier: 'trusted',
          advertised_models: ['qwen-coder-7b', 'deepseek/deepseek-flash'],
          last_seen_unix_ms: Date.now() - 28_000,
          version: '0.6.0',
        },
      ];
      const nodes = baseNodes.map(applyOv).filter(Boolean);
      return {
        source: 'local_registry',
        queue_depth: 2,
        node_count: nodes.length,
        nodes,
        edges: [],
      };
    }
    if (tool === 'vox_mesh_mint_token') {
      const ttlSecs = Number(targs?.ttl_secs ?? 900);
      const tokenId = `tok-${Date.now().toString(36)}`;
      return {
        token_id: tokenId,
        token: `vox_enr_${tokenId}_demo`,
        expires_at_ms: Date.now() + ttlSecs * 1000,
        label: targs?.label ? String(targs.label) : null,
      };
    }
    if (tool === 'vox_mesh_revoke_token') {
      return {
        token_id: String(targs?.token_id ?? 'tok-unknown'),
        revoked: true,
      };
    }
    if (tool === 'vox_mesh_discover_peers') {
      return {
        tailscale_available: true,
        peers: [
          {
            id: 'ts-studio-1',
            host_name: 'studio-linux.tailnet',
            address: '100.64.0.14:8765',
            source: 'tailscale',
            needs_ticket: true,
            os_label: 'Linux x86_64',
          },
          {
            id: 'lan-mini-2',
            host_name: 'mac-mini.local',
            address: '192.168.1.42:8765',
            source: 'lan',
            needs_ticket: true,
            os_label: 'macOS arm64',
          },
        ],
        error: null,
      };
    }
    if (tool === 'vox_mesh_node_lifecycle') {
      const nodeId = String(targs?.node_id ?? '');
      const action = String(targs?.action ?? 'pause');
      const overrides = ((window as any).__MOCK_MESH_LIFECYCLE__ ??= {}) as Record<string, any>;
      overrides[nodeId] = action === 'remove' ? 'removed' : action;
      return {
        node_id: nodeId,
        action,
        override_persisted: true,
        control_plane_applied: true,
        control_plane_error: null,
      };
    }
    if (tool === 'vox_scheduler_queue_status') {
      return {
        active_local_model: 'mens-8b',
        foreground_share_pct: 68,
        entries: [
          {
            task_id: 'mesh-job-101',
            agent_source: 'ui_tab',
            breakdown: {
              task_id: 'mesh-job-101',
              project_id: 'proj-alpha',
              tier: 'foreground_interactive',
              base_weight: 100,
              wait_ms: 850,
              grace_remaining_ms: 1150,
              pity_bonus: 0,
              ceiling_remaining_ms: 14150,
              ceiling_override: false,
              affinity_bonus: 25,
              swap_penalty: 0,
              total_score: 125,
              queue_position: 1,
              dispatch_target: 'local_gpu',
              model_resident: 'mens-8b',
            },
          },
          {
            task_id: 'mesh-job-102',
            agent_source: 'cli',
            breakdown: {
              task_id: 'mesh-job-102',
              project_id: 'proj-beta',
              tier: 'active_background',
              base_weight: 40,
              wait_ms: 9400,
              grace_remaining_ms: 0,
              pity_bonus: 36,
              ceiling_remaining_ms: 5600,
              ceiling_override: false,
              affinity_bonus: 0,
              swap_penalty: 10,
              total_score: 66,
              queue_position: 2,
              dispatch_target: 'lan_mesh_peer',
              model_resident: 'qwen-coder-7b',
            },
          },
        ],
      };
    }
    if (tool.includes('mesh_queue_stats')) {
      return {
        pending_count: 2,
        pending_by_kind: { inference: 1, eval_sweep: 1 },
      };
    }
    if (tool.includes('resolve_approval')) {
      const id = String(targs?.approval_id ?? '');
      const hit = ((window as any).__MOCK_APPROVALS__ as any[]).find(a => a.approval_id === id);
      if (hit) hit.resolved = true;
      return { success: true, data: { resolved: !!hit } };
    }
    if (tool.includes('pending_approval')) {
      const pending = ((window as any).__MOCK_APPROVALS__ as any[])
        .filter(a => !a.resolved)
        .map(({ resolved: _r, ...a }) => a);
      return { success: true, data: { approvals: pending } };
    }
    if (tool.includes('feedback_list')) {
      return {
        success: true,
        data: {
          needs_you: [
            {
              id: 'FB-204',
              feedback_id: 'FB-204',
              kind: 'clarification',
              prompt: 'Confirm target crate boundary for transport-provider lockfile verification?',
              options: ['vox-arch-check (Recommended)', 'vox-code-audit'],
              gates: [101],
              doubted_task_id: null,
              surface: 'needs_you',
              info_gain_bits: 0.84,
            },
            {
              id: 'FB-205',
              feedback_id: 'FB-205',
              kind: 'doubt',
              prompt: 'Agent-3 flagged potential non-idempotent migration in schema_v4 — overrule or verify?',
              options: [],
              gates: [102],
              doubted_task_id: 102,
              surface: 'needs_you',
              info_gain_bits: 0.91,
            },
          ],
          withheld: [
            {
              id: 'FB-201',
              feedback_id: 'FB-201',
              kind: 'clarification',
              prompt: 'Prefer compact or verbose log timestamps in local test output?',
              options: ['Compact', 'ISO-8601'],
              gates: [],
              doubted_task_id: null,
              surface: 'withheld',
              info_gain_bits: 0.08,
            },
          ],
        },
      };
    }
    if (tool.includes('git_diff')) return { success: true, data: 'diff --git a/README.md b/README.md\n' };
    if (tool === 'vox_skill_list') {
      return {
        success: true,
        data: [
          {
            id: 'brainstorming',
            name: 'brainstorming',
            version: '1.0.0',
            category: 'gsd-planning',
            description: 'Explores user intent, requirements and design before GSD planning.',
            tools: ['vox_gsd_get_status', 'vox_gsd_new_milestone'],
            source: 'assets/skills/brainstorming',
            permissions: ['fs:read'],
            tags: ['brainstorming', 'gsd'],
          },
          {
            id: 'gsd-new-milestone',
            name: 'gsd-new-milestone',
            version: '1.0.0',
            category: 'gsd-lifecycle',
            description: 'Initialize a new GSD milestone, requirements, and phased roadmap.',
            tools: ['vox_gsd_new_milestone', 'vox_gsd_store_document'],
            source: 'assets/skills/gsd-new-milestone',
            permissions: ['fs:read', 'fs:write'],
            tags: ['gsd', 'milestone'],
          },
          {
            id: 'gsd-execute-phase',
            name: 'gsd-execute-phase',
            version: '1.0.0',
            category: 'gsd-execution',
            description: 'Execute all plans in a GSD phase with wave-aware parallelization.',
            tools: ['vox_gsd_execute_phase', 'vox_gsd_verify_work'],
            source: 'assets/skills/gsd-execute-phase',
            permissions: ['fs:read', 'exec:test'],
            tags: ['gsd', 'waves'],
          },
          {
            id: 'vox:cv-flywheel-audit',
            name: 'cv-flywheel-audit',
            version: '1.9.0',
            category: 'gui-quality',
            description: 'Sobel/RMS pixel contrast + axe-core WCAG 2.2 AA & layout bounds convergence.',
            tools: ['browser_snapshot', 'browser_validate_playwright'],
            source: '.vox/skills/cv-flywheel-audit',
            permissions: ['browser:control'],
            tags: ['cv', 'playwright', 'wcag'],
          },
        ],
      };
    }
    if (tool === 'vox_plugin_list') {
      return {
        success: true,
        data: [
          {
            id: 'vox-plugin-gsd',
            version: '1.0.0',
            payload_kind: 'skill-bundle',
            install_dir: 'crates/vox-skills/skills/gsd',
          },
          {
            id: 'vox-plugin-browser-songhand',
            version: '1.2.0',
            payload_kind: 'mcp-bridge',
            install_dir: 'crates/vox-browser',
          },
        ],
      };
    }
    if (tool.includes('skill') || tool.includes('plugin')) return { skills: [{ id: 'gsd-new-milestone', name: 'GSD Suite', enabled: true }], plugins: [{ id: 'design', name: 'Design' }] };
    if (tool.includes('vox_search_status')) {
      return {
        success: true,
        data: {
          default_corpus_id: 'workspace-code',
          ttl_days: 7,
          ttl_days_contract: 7,
          ttl_days_env_forced: false,
          corpora: [
            {
              corpus_id: 'workspace-code',
              title: 'Workspace Code & AST Graph',
              is_fresh: true,
              node_count: 14820,
              edge_count: 42310,
              built_at: new Date(Date.now() - 3600_000).toISOString(),
              stale_reasons: [],
            },
            {
              corpus_id: 'architecture-ssot',
              title: 'Architecture & KB Docs',
              is_fresh: true,
              node_count: 3420,
              edge_count: 8910,
              built_at: new Date(Date.now() - 7200_000).toISOString(),
              stale_reasons: [],
            },
          ],
        },
      };
    }
    if (tool === 'vox_gsd_get_status') {
      const g = (window as any).__MOCK_GSD_STATE__;
      return { success: true, data: { health: { healthy: true }, snapshot: { active_milestone: g.active_milestone, phases: g.phases, requirements: g.requirements, documents: g.documents, next_recommended_skill: g.next_recommended_skill } } };
    }
    if (tool === 'vox_gsd_get_progress') {
      const g = (window as any).__MOCK_GSD_STATE__;
      return { success: true, data: { active_milestone: g.active_milestone, phases: g.phases, requirements: g.requirements, documents: g.documents, next_recommended_skill: g.next_recommended_skill } };
    }
    if (tool === 'vox_gsd_new_milestone') {
      const g = (window as any).__MOCK_GSD_STATE__;
      const version = String(targs?.version ?? 'v7.1');
      const title = String(targs?.title ?? `Milestone ${version}`);
      const startPhase = Number(targs?.start_phase ?? 1);
      const count = Number(targs?.phases ?? 3);
      g.active_milestone = { milestone_id: version, title, status: 'active', start_phase: startPhase, end_phase: startPhase + count - 1 };
      g.phases = Array.from({ length: count }, (_, i) => ({ milestone_id: version, phase_number: startPhase + i, title: `Phase ${startPhase + i}`, status: 'pending', wave_count: 1 }));
      return { success: true, data: { active_milestone: g.active_milestone, phases: g.phases, requirements: g.requirements, documents: g.documents, next_recommended_skill: `/gsd-discuss-phase ${startPhase}` } };
    }
    if (tool === 'vox_gsd_plan_phase' || tool === 'vox_gsd_execute_phase' || tool === 'vox_gsd_verify_work') {
      const g = (window as any).__MOCK_GSD_STATE__;
      const pnum = Number(targs?.phase ?? 1);
      const nextStatus = tool === 'vox_gsd_plan_phase' ? 'planned' : tool === 'vox_gsd_execute_phase' ? 'executing' : 'completed';
      const target = g.phases.find((p: any) => p.phase_number === pnum);
      if (target) target.status = nextStatus;
      return { success: true, data: { milestone_id: g.active_milestone.milestone_id, phase: pnum, nodes: [] } };
    }
    if (tool === 'vox_gsd_complete_milestone') {
      const g = (window as any).__MOCK_GSD_STATE__;
      g.active_milestone.status = 'completed';
      return { success: true, data: { active_milestone: g.active_milestone, phases: g.phases, requirements: g.requirements, documents: g.documents, next_recommended_skill: '/gsd-new-milestone' } };
    }
    if (tool === 'vox_gsd_list_documents') {
      return { success: true, data: (window as any).__MOCK_GSD_STATE__.documents };
    }
    if (tool === 'vox_gsd_store_document') {
      const g = (window as any).__MOCK_GSD_STATE__;
      const rel = String(targs?.rel_path ?? '.planning/NOTES.md');
      const content = String(targs?.content ?? '');
      const hash = `blake3_mock_${rel.replace(/[^a-z0-9]/gi, '_')}`;
      g.doc_bodies[rel] = content;
      const existing = g.documents.find((d: any) => d.rel_path === rel);
      const doc = { doc_id: `${g.active_milestone.milestone_id}:${rel}`, milestone_id: g.active_milestone.milestone_id, kind: targs?.kind ?? 'state', rel_path: rel, cas_hash: hash, byte_len: content.length, updated_at_ms: Date.now() };
      if (existing) Object.assign(existing, doc);
      else g.documents.push(doc);
      return { success: true, data: doc };
    }
    if (tool === 'vox_gsd_get_document') {
      const g = (window as any).__MOCK_GSD_STATE__;
      const key = String(targs?.doc_id_or_path ?? '');
      const rel = key.includes(':') ? key.split(':').slice(1).join(':') : key;
      const doc = g.documents.find((d: any) => d.doc_id === key || d.rel_path === rel) ?? { rel_path: rel, cas_hash: 'blake3_mock' };
      return { success: true, data: { document: doc, content: g.doc_bodies[rel] ?? '# Empty mock doc' } };
    }
    switch (tool) {
      case 'vox_battery_status':
        return {
          success: true,
          data: {
            session_id: String(targs?.session_id ?? 'default'),
            remaining_bu: 487.5,
            four_hour_spent_bu: 12.5,
            four_hour_limit_bu: 500,
            four_hour_pct: 2.5,
            monthly_spent_bu: 45,
            monthly_limit_bu: 5000,
            monthly_pct: 0.9,
            total_cache_read_tokens: 1024,
            fallback_to_local: false,
          },
        };
      case 'vox_checkpoint_list': {
        const tid = String(targs?.thread_id ?? 'default');
        const store = ((window as any).__MOCK_CHECKPOINTS__ ??= {});
        const list = (store[tid] ??= [
          {
            thread_id: tid,
            turn_count: 1,
            ref_name: `refs/vox/checkpoints/${tid}/turn/1`,
            commit_oid: 'a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4',
            is_restore_point: false,
          },
        ]);
        return { success: true, data: { thread_id: tid, checkpoints: list.map((c: any) => ({ ...c })) } };
      }
      case 'vox_checkpoint_capture': {
        const tid = String(targs?.thread_id ?? 'default');
        const store = ((window as any).__MOCK_CHECKPOINTS__ ??= {});
        const list = (store[tid] ??= [
          {
            thread_id: tid,
            turn_count: 1,
            ref_name: `refs/vox/checkpoints/${tid}/turn/1`,
            commit_oid: 'a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4',
            is_restore_point: false,
          },
        ]);
        const nextTurn = Number(targs?.turn_count ?? list.length + 1);
        const label = targs?.restore_label ? String(targs.restore_label) : null;
        const rec = {
          thread_id: tid,
          turn_count: nextTurn,
          ref_name: label
            ? `refs/vox/checkpoints/${tid}/restore-point/${label}`
            : `refs/vox/checkpoints/${tid}/turn/${nextTurn}`,
          commit_oid: `${nextTurn.toString(16).padStart(8, '0')}9f8e7d6c5b4a3210fedcba9876543210`,
          is_restore_point: Boolean(label),
        };
        list.push(rec);
        return { success: true, data: rec };
      }
      case 'vox_checkpoint_restore': {
        const tid = String(targs?.thread_id ?? 'default');
        const targetTurn = Number(targs?.target_turn ?? 1);
        const store = ((window as any).__MOCK_CHECKPOINTS__ ??= {});
        if (Array.isArray(store[tid])) {
          store[tid] = store[tid].filter((c: any) => c.turn_count <= targetTurn);
        }
        return {
          success: true,
          data: {
            thread_id: tid,
            restored_turn: targetTurn,
            ref_name: `refs/vox/checkpoints/${tid}/turn/${targetTurn}`,
          },
        };
      }
      case 'vox_vcs_checkpoint_diff_summary': {
        const tid = String(targs?.thread_id ?? 'default');
        const targetTurn = Number(targs?.target_turn ?? 1);
        return {
          success: true,
          data: {
            thread_id: tid,
            target_turn: targetTurn,
            ref_name: `refs/vox/checkpoints/${tid}/turn/${targetTurn}`,
            files: [
              { file_path: 'crates/vox-gui/src/main.rs', added_lines: 12, deleted_lines: 3 },
            ],
          },
        };
      }
      case 'vox_file_diff_and_diagnostics': {
        const fp = String(targs?.file_path ?? 'crates/vox-gui/src/main.rs');
        return {
          success: true,
          data: {
            file_path: fp,
            added_lines: 8,
            deleted_lines: 2,
            unified_diff: `--- a/${fp}\n+++ b/${fp}\n@@ -18,4 +18,10 @@\n+pub fn verified_contract() -> bool { true }`,
            diagnostics: [],
          },
        };
      }
      case 'vox_stage_file':
        return { success: true, data: { file_path: String(targs?.file_path ?? ''), staged: true } };
      case 'vox_revert_file':
        return { success: true, data: { file_path: String(targs?.file_path ?? ''), reverted: true } };
      case 'vox_quarantine_list': {
        const list: string[] = ((window as any).__MOCK_QUARANTINES__ ??= []);
        return { success: true, data: { quarantined_paths: [...list] } };
      }
      case 'vox_quarantine_set': {
        const prefix = String(targs?.path_prefix ?? '').replace(/\\/g, '/').replace(/^\/+|\/+$/g, '');
        const quarantined = Boolean(targs?.quarantined ?? true);
        const set = new Set<string>(((window as any).__MOCK_QUARANTINES__ ??= []));
        if (quarantined) set.add(prefix);
        else set.delete(prefix);
        const next = Array.from(set);
        (window as any).__MOCK_QUARANTINES__ = next;
        return {
          success: true,
          data: { path_prefix: prefix, quarantined, quarantined_paths: next },
        };
      }
      case 'vox_muse_pool_spawn': {
        const runId = String(targs?.run_id ?? 'muse-run-1');
        const mids = Array.isArray(targs?.model_ids) ? targs.model_ids : ['anthropic/claude-sonnet', 'mens-8b'];
        return {
          success: true,
          data: {
            run_id: runId,
            variant_count: mids.length,
            variants: mids.map((m: string, idx: number) => ({
              variant_index: idx + 1,
              model_id: m,
              branch_name: `vox/muse/${runId}/v${idx + 1}`,
            })),
          },
        };
      }
      case 'vox_muse_pool_adopt': {
        const runId = String(targs?.run_id ?? 'muse-run-1');
        const wid = String(targs?.winning_variant_id ?? 'variant-1');
        return {
          success: true,
          data: {
            run_id: runId,
            adopted_variant_id: wid,
            adopted_branch_name: `vox/muse/${runId}/${wid}`,
            pruned_variant_ids: [],
          },
        };
      }
      case 'vox_guest_share_list': {
        const gs = ((window as any).__MOCK_GUEST_SHARE__ ??= { invites: [], submissions: [] });
        const sid = targs?.session_id ? String(targs.session_id) : null;
        return {
          success: true,
          data: {
            invites: sid ? gs.invites.filter((i: any) => i.session_id === sid) : [...gs.invites],
            submissions: sid ? gs.submissions.filter((s: any) => s.session_id === sid) : [...gs.submissions],
          },
        };
      }
      case 'vox_guest_share_mint': {
        const gs = ((window as any).__MOCK_GUEST_SHARE__ ??= { invites: [], submissions: [] });
        const sid = String(targs?.session_id ?? targs?.thread_id ?? 'default');
        const perm = String(targs?.permission ?? 'suggest_prompt');
        const ttl = Number(targs?.ttl_ms ?? 3_600_000);
        const invId = `inv-${gs.invites.length + 1}`;
        const sig = 'ed25519_mock_sig_a1b2c3d4';
        const invite = {
          invite_id: invId,
          signature_hex: sig,
          token: `${invId}:${sig}`,
          session_id: sid,
          permission: perm,
          expires_at_ms: Date.now() + ttl,
          revoked: false,
        };
        gs.invites.push(invite);
        return { success: true, data: invite };
      }
      case 'vox_guest_share_redeem':
        return {
          success: true,
          data: {
            session_id: 'default',
            permission: 'suggest_prompt',
            expires_at_ms: Date.now() + 3_600_000,
            valid: true,
          },
        };
      case 'vox_guest_share_submit': {
        const gs = ((window as any).__MOCK_GUEST_SHARE__ ??= { invites: [], submissions: [] });
        const sub = {
          submission_id: `gsub-${gs.submissions.length + 1}`,
          session_id: 'default',
          guest_name: String(targs?.guest_name ?? 'Guest Reviewer'),
          prompt: String(targs?.prompt ?? ''),
          status: 'pending',
          submitted_at_ms: Date.now(),
        };
        gs.submissions.push(sub);
        return { success: true, data: sub };
      }
      case 'vox_guest_share_moderate': {
        const gs = ((window as any).__MOCK_GUEST_SHARE__ ??= { invites: [], submissions: [] });
        const subId = String(targs?.submission_id ?? 'gsub-1');
        const status = targs?.approve === false ? 'rejected' : 'approved';
        const hit = gs.submissions.find((s: any) => s.submission_id === subId);
        if (hit) hit.status = status;
        return {
          success: true,
          data: { submission_id: subId, session_id: hit?.session_id ?? 'default', status },
        };
      }
      case 'vox_consensus_run': {
        const prompt = String(targs?.prompt ?? '');
        const cModels = Array.isArray(targs?.models) && targs.models.length >= 2
          ? targs.models
          : ['anthropic/claude-sonnet', 'openai/gpt', 'mens/qwen3-8b'];
        return {
          success: true,
          data: {
            prompt,
            models: cModels,
            synthesis: `Consensus across ${cModels.length} legs converged on deterministic checkpoints.`,
            total_elapsed_ms: 240,
            rich_results: cModels.map((m: string, idx: number) => ({
              model_id: m,
              status: 'completed',
              content: `Leg ${idx + 1} (${m}) verified "${prompt}".`,
              reasoning: `Evaluated leg #${idx + 1}.`,
              response_time_ms: 180 + idx * 40,
              quality: { quality_score: 90 - idx * 2 },
            })),
          },
        };
      }
      case 'vox_context_handoff': {
        const turns = Array.isArray(targs?.turns) ? targs.turns : [];
        return {
          success: true,
          data: {
            formatted_prompt: `<context_handoff>\n${turns.map((t: any) => `[${t.role}]: ${t.content}`).join('\n')}\n</context_handoff>`,
            truncated: false,
          },
        };
      }
      case 'vox_session_list_external': {
        const h = String(targs?.source_harness ?? 'claude');
        return {
          success: true,
          data: [
            {
              source_harness: h,
              external_session_id: `${h}-session-1`,
              file_path: `~/.${h}/projects/vox-session-1.jsonl`,
              size_bytes: 2048,
            },
          ],
        };
      }
      case 'vox_session_import_external': {
        const h = String(targs?.source_harness ?? 'claude');
        const eid = String(targs?.external_session_id ?? `${h}-session-1`);
        return {
          success: true,
          data: {
            source_harness: h,
            external_session_id: eid,
            title: `Imported ${h} session`,
            messages: [
              { role: 'user', content: 'Imported CLI prompt from external harness' },
              { role: 'assistant', content: 'Imported assistant response with full context' },
            ],
          },
        };
      }
      case 'vox_session_export_bundle':
        return {
          success: true,
          data: {
            schema_version: 1,
            session_id: String(targs?.session_id ?? 'default'),
            title: String(targs?.title ?? 'Exported Session'),
            messages: Array.isArray(targs?.messages) ? targs.messages : [],
          },
        };
      case 'vox_session_import_bundle': {
        let parsed: any = { session_id: 'imported-1', title: 'Imported Bundle', messages: [] };
        if (typeof targs?.bundle_json === 'string') {
          try {
            parsed = JSON.parse(targs.bundle_json);
          } catch {
            // keep default mock bundle
          }
        }
        return {
          success: true,
          data: {
            imported: true,
            session_id: String(parsed?.session_id ?? 'imported-1'),
            title: String(parsed?.title ?? 'Imported Bundle'),
            message_count: Array.isArray(parsed?.messages) ? parsed.messages.length : 0,
          },
        };
      }
      case 'vox_chat_edit_message_in_place':
        return {
          success: true,
          data: {
            session_id: String(targs?.session_id ?? 'default'),
            edited_message: {
              id: String(targs?.message_id ?? 'msg-1'),
              role: 'assistant',
              content: String(targs?.new_content ?? ''),
              edited_at: 1729363200,
            },
          },
        };
      case 'vox_chat_regenerate':
        return {
          success: true,
          data: {
            session_id: String(targs?.session_id ?? 'default'),
            replay_prompt: String(targs?.prompt_override ?? ''),
            removed_turns: 1,
          },
        };
      case 'vox_chat_compact_up_to':
        return {
          success: true,
          data: {
            session_id: String(targs?.session_id ?? 'default'),
            compact_message_index: Number(targs?.index ?? 1),
            preserved_thought_signatures: [],
          },
        };
      case 'vox_chat_stream_resume': {
        const off = Number(targs?.char_offset ?? 0);
        return {
          success: true,
          data: {
            session_id: String(targs?.session_id ?? 'default'),
            catch_up_delta: '',
            char_offset: off,
            next_char_offset: off,
            last_seq: Number(targs?.after_seq ?? 0),
            chunks: [],
            cancelled: false,
            completed: true,
          },
        };
      }
      case 'vox_chat_stream_cancel':
        return {
          success: true,
          data: { session_id: String(targs?.session_id ?? 'default'), cancelled: true },
        };
      case 'vox_chat_queue_steer': {
        const sid = String(targs?.session_id ?? 'default');
        const prompt = String(targs?.prompt ?? '');
        return {
          success: true,
          data: {
            session_id: sid,
            entry_id: String(targs?.entry_id ?? `q:${sid}`),
            promoted_to_steer: Boolean(targs?.promote_to_steer ?? true),
            steered_intervention: `[MID-TURN STEER INTERVENTION]: ${prompt}`,
          },
        };
      }
      default:
        break;
    }
    return { ok: true };
  };

  (window as any).__TAURI_INTERNALS__ = {
    ...((window as any).__TAURI_INTERNALS__ || {}),
    invoke: async (cmd: string, args?: any) => {
      (window as any).__VOX_IPC_ACTIVE_COUNT__ = ((window as any).__VOX_IPC_ACTIVE_COUNT__ || 0) + 1;
      (window as any).__TAURI_CALLS__.push({ cmd, args: args ?? null });
      try {
        switch (cmd) {
        case 'gsd_get_status':
          return mcpResult('vox_gsd_get_status', args).data;
        case 'gsd_get_progress':
          return mcpResult('vox_gsd_get_progress', args).data;
        case 'gsd_new_milestone':
          return mcpResult('vox_gsd_new_milestone', args?.input ?? args).data;
        case 'gsd_discuss_phase':
          return mcpResult('vox_gsd_discuss_phase', args).data;
        case 'gsd_plan_phase':
          return mcpResult('vox_gsd_plan_phase', args).data;
        case 'gsd_execute_phase':
          return mcpResult('vox_gsd_execute_phase', args).data;
        case 'gsd_verify_work':
          return mcpResult('vox_gsd_verify_work', args).data;
        case 'gsd_complete_milestone':
          return mcpResult('vox_gsd_complete_milestone', args).data;
        case 'gsd_list_documents':
          return mcpResult('vox_gsd_list_documents', args).data;
        case 'gsd_store_document':
          return mcpResult('vox_gsd_store_document', args).data;
        case 'gsd_get_document':
          return mcpResult('vox_gsd_get_document', args).data;
        case 'get_models_snapshot': {
          // Composed from the per-command fixtures so tauriMockRich's overrides flow through.
          const inv = (window as any).__TAURI_INTERNALS__.invoke;
          const [cards, routing, active_model, providers] = await Promise.all([
            inv('list_model_cards'), inv('get_routing_summary_live'), inv('get_active_model'), inv('inference_provider_status'),
          ]);
          return { cards, routing, active_model, providers };
        }
        case 'list_model_cards': return models;
        case 'get_active_model': return 'anthropic/claude-sonnet';
        case 'get_auto_model_recommendation':
          return {
            selected_model_id: 'mens/runs/qwen3_27b_metal_check/quant_q6_k',
            detected_vram_gb: 27.0,
            tier_reason: 'High-fidelity 6-bit quantized 27B',
          };
        case 'get_routing_summary_live':
          // Family keys from the bootstrap catalog (see e2e/lib/tauriMock.families.test.ts); no live catalog in e2e.
          return {
            active_model: 'anthropic/claude-sonnet', exploration_spent_usd: 2.4, exploration_budget_usd: 50,
            arm_count: 6, model_count: 7,
            family: 'anthropic/claude-sonnet', resolved_from: 'bootstrap', reason: 'lowest cost that fits the mode',
            decision_preview: { selected_model: 'anthropic/claude-sonnet', discovery_state: 'confirmed',
              alternatives: ['anthropic/claude-haiku', 'deepseek/deepseek-flash'], rejection_reasons: ['budget cap'],
              intelligence_score: 0.92, efficiency_score: 0.7, latency_score: 0.6 },
          };
        case 'explain_routing':
          return {
            mode: args?.mode ?? 'efficiency',
            task: args?.task ?? 'codegen',
            complexity: args?.complexity ?? 7,
            chosen: 'acme/widget-5.5',
            only_candidate: false,
            total_models: 120,
            candidates: [
              {
                id: 'acme/widget-5.5',
                provider: 'acme',
                tier: 'Fast',
                is_free: false,
                price_out_per_m: 0.9,
                score: 0.65,
                quality: { value: 0.6, source: 'inherited', index: 38.2, inherited_from: 'acme/widget-5.0' },
                parts: { quality: 0.3, efficiency: 0.2, latency: 0.1, other: 0.05, bonuses: 0 },
              },
              {
                id: 'acme/widget-9',
                provider: 'acme',
                tier: 'Pro',
                is_free: false,
                price_out_per_m: null,
                score: 0.61,
                quality: { value: 0.8, source: 'benchmark', index: 46.3, inherited_from: null },
                parts: { quality: 0.3, efficiency: 0.2, latency: 0.1, other: 0.05, bonuses: 0 },
              },
            ],
            excluded: [
              { reason: 'flagship_excluded_by_mode', count: 4, examples: ['acme/widget-flagship-9', 'acme/widget-flagship-8'] },
              { reason: 'superseded', count: 1, examples: ['acme/widget-4.8'] },
            ],
          };
        case 'get_free_pool_budgets':
          return {
            source: 'usage_tracker',
            freeOnlyRefusesPaid: true,
            pools: [
              {
                provider: 'openrouter',
                model: ':free',
                label: 'OpenRouter :free',
                tier: 'free',
                callsUsed: 8,
                dailyLimit: 50,
                remaining: 42,
                unlimited: false,
                costToday: 0,
                rateLimited: false,
              },
              {
                provider: 'ollama',
                model: '*',
                label: 'Local/MENS',
                tier: 'local',
                callsUsed: 0,
                dailyLimit: 4294967295,
                remaining: 4294967295,
                unlimited: true,
                costToday: 0,
                rateLimited: false,
              },
            ],
          };
        case 'get_routing_health':
          return {
            schema_version: 1,
            checked_at_unix: 0,
            models: 120,
            cloud_models: 100,
            benchmarked: 40,
            inherited: 7,
            unknown_tier_cloud: 0,
            quality_scale: 'derived',
            price_bands: 'derived',
            efficient_pick: 'acme/widget-5.5',
            violations: [],
          };
        case 'provision_parallel_worktrees': {
          const list = Array.isArray(args?.children) ? args.children : [];
          return list.map((c: any) => ({
            name: String(c?.name ?? ''),
            worktreePath: String(c?.worktreePath ?? ''),
            branch: String(c?.branch ?? ''),
            created: true,
            status: 'created',
          }));
        }
        case 'get_selection_policy': return { chain: ['anthropic/claude-opus', 'anthropic/claude-sonnet', 'anthropic/claude-haiku'], free_tier: true };
        case 'get_routing_intentions': return [
          { id: 'axis-quality', parent: 'Quality', branch: 'Opus', phase: 'Validated', conf: 0.92, note: 'Highest reasoning tier' },
          { id: 'axis-speed', parent: 'Latency', branch: 'Haiku', phase: 'Active', conf: 0.74, note: 'Fast path for chat' },
          { id: 'axis-cost', parent: 'Budget', branch: 'Local', phase: 'Speculative', conf: 0.58, note: 'Free local tier' },
        ];
        case 'policy_list': return [
          { id: 'pol-1', domain: 'security', group: 'crypto', title: 'No weak AEAD', severity: 'error', blocking: true, protected: false },
          { id: 'pol-2', domain: 'ci', group: 'runner', title: 'Self-hosted default', severity: 'warn', blocking: false, protected: false },
        ];
        case 'list_branches': return [{ branch: 'main', path: '.', isCurrent: true }];
        case 'mercatus_save_config':
          (window as any).__MOCK_MERCATUS_CONFIG__ = args?.config ?? null;
          return null;
        case 'mercatus_load_config': return (window as any).__MOCK_MERCATUS_CONFIG__ ?? {
          _meta: {
            sources: {
              openrouter: { enabled: true, costUsd: 0.002, cadenceHours: 6, tier: 'live' },
              vast_ai: { enabled: true, costUsd: 0.005, cadenceHours: 12, tier: 'spot' },
              runpod: { enabled: true, costUsd: 0.004, cadenceHours: 12, tier: 'spot' },
            },
          },
          watchlist: [
            {
              id: 'rtx-4090-24gb',
              role: 'MENS QLoRA trainer',
              model: 'NVIDIA RTX 4090 24GB',
              sources: ['vast_ai', 'runpod'],
              ids: { vast_ai: 'gpu-4090', runpod: 'rtx4090' },
              target_usd: 0.39,
            },
            {
              id: 'anthropic/claude-sonnet',
              role: 'Frontier verifier',
              model: 'anthropic/claude-sonnet',
              sources: ['openrouter'],
              ids: { openrouter: 'anthropic/claude-sonnet' },
              target_usd: 3.0,
            },
          ],
        };
        case 'list_subagent_tree': return [
          { task_id: 101, agent_id: 1, parent_agent_id: null, reason: 'Coordinate CV Flywheel & Chat Dock audit' },
          { task_id: 102, agent_id: 2, parent_agent_id: 1, reason: 'Verify WCAG 2.2 AA contrast & DOM bounds' },
        ];
        case 'policy_status': return [
          { id: 'pol-1', branch: 'main', status: 'pass', hits: 0 },
          { id: 'pol-2', branch: 'main', status: 'warn', hits: 2 },
        ];
        case 'policy_show': return {
          id: args?.id ?? 'pol-1',
          domain: 'security',
          group: 'crypto',
          title: 'No weak AEAD',
          description: 'Use vox-crypto AEAD only.',
          severity: 'error',
          blocking: true,
          protected: false,
          runsOn: ['main'],
          origin: 'vox-rule-pack',
          docs: 'docs/src/reference/secrets-ssot.md',
          sourceKind: 'rule-pack',
          sourceRef: 'crypto/no-weak-aead',
          sourceDetail: null,
        };
        case 'get_model_scoreboard': return models.map((m, i) => ({
          model_id: m.id,
          task_category: ['code', 'research', 'chat', 'plan', 'code', 'chat', 'eval'][i] ?? 'code',
          strength_tag: ['speed', 'quality', 'balanced', 'quality', 'speed', 'balanced', 'local'][i] ?? 'balanced',
          n_calls: [120, 80, 60, 40, 30, 20, 15][i] ?? 10,
          success_rate: m.success_rate,
          p50_latency_ms: m.latency_p50_ms,
          cost_per_success_usd: [0.0, 0.02, 0.004, 0.001, 0.0, 0.0, 0.0][i] ?? 0.0,
          quality_score: m.quality_score,
        }));
        case 'explain_model_selection': return { chosen: 'anthropic/claude-sonnet', reason: 'lowest cost that fits the mode' };
        case 'suggest_model_for_task': return 'anthropic/claude-sonnet';
        case 'get_ludus_profile': return ludusProfile;
        case 'list_ludus_notifications': return [
          { id: 'n1', level: 'ok', title: 'Level up! → 27', message: 'Reached Centurio', created_at: 1717400000000, kind: 'LevelUp' },
          { id: 'n2', level: 'ok', title: 'Achievement: Bug Slayer', message: 'Fixed 10 bugs', created_at: 1717400000000, kind: 'AchievementUnlocked' },
          { id: 'n3', level: 'warn', title: 'Streak at risk', message: 'Code today to keep your 9-day streak', created_at: 1717400000000, kind: 'StreakLost' },
        ];
        case 'get_gamify_settings': return { enabled: true, mode: 'balanced' };
        case 'list_gamify_leaderboard': return Array.from({ length: 6 }, (_, i) => ({
          rank: i + 1, user_id: ['archon', 'nova', 'cipher', 'quill', 'atlas', 'echo'][i],
          level: [27, 25, 22, 19, 17, 14][i], score: [91000, 84000, 72000, 60000, 51000, 42000][i],
        }));
        case 'list_gamify_companions': return Array.from({ length: 3 }, (_, i) => ({
          id: `comp-${i + 1}`, name: ['Byte', 'Quill', 'Sprocket'][i], description: null,
          language: ['rust', 'typescript', 'python'][i], mood: ['happy', 'focused', 'sleepy'][i],
          health: [80, 65, 40][i], max_health: 100, energy: [70, 50, 30][i], max_energy: 100,
          code_quality: [0.9, 0.8, 0.7][i], last_active: 1717400000000,
          svg: '<svg viewBox="0 0 32 32"><circle cx="16" cy="16" r="14" fill="#d4af37"/></svg>',
        }));
        case 'list_gamify_quests': return Array.from({ length: 3 }, (_, i) => ({
          id: `quest-${i + 1}`, quest_type: ['daily', 'weekly', 'epic'][i],
          description: ['Fix 3 failing tests', 'Land a refactor PR', 'Ship a new surface'][i],
          hint: ['run vox test', 'keep diffs small', 'register it in the surface registry'][i],
          target: [3, 1, 1][i], progress: [2, 0, 1][i], xp_reward: [150, 400, 1000][i],
          crystal_reward: [10, 40, 120][i], completed: [false, false, true][i],
          status: ['active', 'active', 'completed'][i], expires_at: 1717999999999,
        }));
        case 'vox_search_query': return searchResponse;
        case 'probe_search_provider':
          return {
            provider: args?.provider ?? 'searxng',
            http_status: 200,
            latency_ms: 85,
            success: true,
            hit_count: 3,
            sample_titles: ['Title 1', 'Title 2', 'Title 3'],
            error_message: null,
            remediation_tip: null,
          };
        case 'probe_all_search_providers':
          return ['searxng', 'tavily', 'openalex', 'arxiv', 'wikipedia'].map(p => ({
            provider: p,
            http_status: 200,
            latency_ms: 85,
            success: true,
            hit_count: 3,
            sample_titles: [`${p} hit 1`, `${p} hit 2`],
            error_message: null,
            remediation_tip: null,
          }));
        case 'get_research_engine_status':
          return {
            active_lane: 'fast',
            fast_timeout_ms: 2500,
            deep_timeout_ms: 15000,
            providers: [
              { id: 'wikipedia', name: 'Wikipedia', is_keyless: true, is_enabled: true, has_key: false },
              { id: 'openalex', name: 'OpenAlex', is_keyless: true, is_enabled: true, has_key: false },
              { id: 'arxiv', name: 'arXiv', is_keyless: true, is_enabled: true, has_key: false },
              { id: 'searxng', name: 'SearXNG', is_keyless: true, is_enabled: true, has_key: false },
              { id: 'tavily', name: 'Tavily', is_keyless: false, is_enabled: true, has_key: true, quota_usage: { units_spent: 160, units_limit: 1000, last_synced_at: '2026-09-18' } },
            ],
            free_key_offers: [
              {
                provider_id: 'tavily',
                name: 'Tavily Search',
                signup_url: 'https://app.tavily.com/sign-up',
                free_tier_description: '1,000 queries/month free web search for AI agents and LLMs.',
                quota_summary: '1,000 searches/mo',
                requires_credit_card: false,
                secret_id: 'tavily_api_key',
              },
            ],
          };
        case 'save_research_engine_config':
          return null;
        case 'open_locator': return { action: 'opened' };
        case 'list_research_sessions': return sessions;
        case 'get_research_session_detail': return {
          session: sessions[0],
          report_markdown: '# Findings: Hybrid Retrieval & Vector DB Tradeoffs\n\nVector DBs trade exact recall for sub-millisecond retrieval latency at scale.\n\n- Qdrant: fast HNSW indexing with scalar quantization\n- Tantivy: inverted BM25 index with block-WAND dynamic pruning',
          artifact_json: '{}',
          confidence_tier: 'DeepResearch',
          source_count: 3,
          citation_precision: 1.0,
          claims: [
            {
              claim_id: 'c1',
              text: 'Vector DBs trade exact recall for sub-millisecond retrieval latency at scale.',
              verdict: 'Supported',
              confidence: 0.95,
              resample_stability: 0.92,
              citation_urls: ['https://example.com/vector-db-ann', 'https://example.com/latency-tradeoffs'],
              corroboration_count: 2,
            },
            {
              claim_id: 'c2',
              text: 'Reciprocal Rank Fusion (RRF) with k=60 outperforms naive linear combination of BM25 and dense scores.',
              verdict: 'Supported',
              confidence: 0.92,
              resample_stability: 0.88,
              citation_urls: ['https://example.com/rrf-fusion-benchmark'],
              corroboration_count: 2,
            },
            {
              claim_id: 'c3',
              text: 'Single-source retrieval without corroboration exhibits higher epistemic variance.',
              verdict: 'Contested',
              confidence: 0.65,
              resample_stability: 0.54,
              citation_urls: ['https://example.com/variance-analysis'],
              corroboration_count: 1,
            },
          ],
        };
        case 'list_publication_manifests': return manifests;
        case 'scientia_dashboard_snapshot': return queueSnapshot;
        case 'scientia_cost_rollup':
          return {
            this_quarter: {
              extraction_usd: 1.42,
              critic_usd: 0.88,
              novelty_retrieval_usd: 0.54,
              scholarly_submission_usd: 0.36,
              total_usd: 3.20,
            },
            per_finding_average_usd: 0.23,
            by_provider: [
              { provider: 'anthropic', usd: 2.10 },
              { provider: 'openrouter', usd: 1.10 },
            ],
          };
        case 'coderabbit_token_present':
          return true;
        case 'coderabbit_report':
          return {
            run_state: { chunks: [{ name: 'crate_vox_db', pr_number: 7, status: 'completed' }] },
            db_status: { findings: 3 },
          };
        case 'coderabbit_plan':
          return {
            baseline_branch: 'cr-baseline',
            total_files: 3,
            chunks: [
              { order: 1, name: 'crate_vox_db', files: ['a.rs', 'b.rs'] },
              { order: 2, name: '06_docs_src', files: ['x.md'] },
            ],
          };
        case 'coderabbit_run_async':
          return { status: 'running' };
        case 'get_memory_status': return {
          corpus_counts: { proj: 1280, docs: 540, chats: 96, rules: 210, web: 60 },
          shards: [
            { id: 'proj', depth: 3, entries: 1280, hot: true, dirty: false, spark: [2, 5, 3, 8, 6, 9, 7] },
            { id: 'docs', depth: 2, entries: 540, hot: false, dirty: true, spark: [1, 2, 1, 3, 2, 4, 3] },
            { id: 'chats', depth: 1, entries: 96, hot: false, dirty: false, spark: [0, 1, 0, 2, 1, 1, 2] },
            { id: 'rules', depth: 2, entries: 210, hot: true, dirty: false, spark: [1, 1, 2, 2, 3, 2, 3] },
          ],
        };
        case 'chat_list_sessions':
          return ((window as any).__MOCK_SESSIONS__ as any[]).map(s => ({ ...s }));
        case 'chat_create_session': return { session_id: 'mock-session-new', title: 'New chat', updated_at: 'now', message_count: 0, conversation_id: 2 };
        case 'chat_get_messages': return [
          {
            id: 1,
            role: 'user',
            content: 'hello — audit the progressive-disclosure Loquela composer and unify the Session Inspector rail with live task checkmarks.',
            created_at: 'now',
            task_id: null,
          },
          {
            id: 2,
            role: 'assistant',
            content: [
              'I audited `Loquela.tsx` and `ChatExecutionRail.tsx` against the Axis v4.0 progressive-disclosure blueprint:',
              '',
              '- **Single-Row Composer Bar:** Consolidated Model selector, `@kb` context chip, `Posture: Balanced · Lv3` popover trigger, and the antique-gold **Send** CTA.',
              '- **Unified Session Inspector Rail:** Replaced duplicated status cards with a single `Plan & Execution Steps` checklist and circular SVG progress ring.',
              '',
              '```rust',
              'pub fn route_turn(intent: &SelectionIntent) -> RouteDecision {',
              '    let score = intent.efficiency_score_with_cache(0.85);',
              '    RouteDecision::selected("anthropic/claude-sonnet", score)',
              '}',
              '```',
            ].join('\n'),
            created_at: 'now',
            task_id: '201',
            model_id: 'anthropic/claude-sonnet',
            latency_ms: 1840,
            selection_reason: 'Spoke: GuiSurface · Precision 0.94',
            events: [
              { id: 'ev-1', ts: 1, kind: 'thinking', summary: 'Thought for 1.8s — inspected Loquela.tsx and ChatExecutionRail.tsx' },
              { id: 'ev-2', ts: 2, kind: 'tool_start', tool: 'vox_read_slice', summary: 'crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx' },
              { id: 'ev-3', ts: 3, kind: 'tool_end', tool: 'vox_read_slice', ok: true, summary: 'Read 140 lines (single-row toolbar)' },
              { id: 'ev-4', ts: 4, kind: 'tool_start', tool: 'vox_read_slice', summary: 'crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx' },
              { id: 'ev-5', ts: 5, kind: 'tool_end', tool: 'vox_read_slice', ok: true, summary: 'Read 180 lines (Session Inspector checklist)' },
              { id: 'ev-6', ts: 6, kind: 'tool_start', tool: 'vox_check_workspace', summary: 'tsc --noEmit && vitest run' },
              { id: 'ev-7', ts: 7, kind: 'tool_end', tool: 'vox_check_workspace', ok: true, summary: '0 errors · 82/82 tests passing' },
            ],
          },
        ];
        case 'chat_append_message': return 1;
        case 'chat_rename_session': {
          const hit = ((window as any).__MOCK_SESSIONS__ as any[]).find(
            s => s.session_id === String(args?.sessionId),
          );
          if (hit) hit.title = String(args?.title ?? hit.title);
          return null;
        }
        case 'chat_archive_session': {
          (window as any).__MOCK_SESSIONS__ = ((window as any).__MOCK_SESSIONS__ as any[]).filter(
            s => s.session_id !== String(args?.sessionId),
          );
          return null;
        }
        case 'get_command_catalog': {
          const makeEntry = (
            path: string[],
            about: string,
            sourceGroup: string,
            tier: 'recommended' | 'advanced' | 'feature_gated' = 'recommended',
            extraArgs: Array<Record<string, unknown>> = [],
          ) => ({
            path,
            command: `vox ${path.join(' ')}`,
            about,
            aliases: [],
            has_subcommands: path.length > 1,
            compiled_in: true,
            source_group: sourceGroup,
            feature_gate: null,
            tier,
            arguments: [
              ...(extraArgs.length > 0
                ? extraArgs
                : [
                    {
                      name: 'path',
                      short: null,
                      long: 'path',
                      help: 'Target workspace path',
                      required: false,
                      takes_value: true,
                      value_kind: 'value',
                      possible_values: [],
                      default_values: [],
                    },
                  ]),
            ],
          });
          const baseCore = ['check', 'build', 'test', 'run', 'fmt', 'audit', 'research', 'scientia'].map((n) =>
            makeEntry([n], `Run vox ${n}`, 'core', 'recommended'),
          );
          const extraEntries = [
            makeEntry(['ci', 'ssot-drift'], 'Verify docs and generated contract parity', 'ci', 'recommended', [
              { name: 'write', short: null, long: 'write', help: 'Regenerate drifted artifacts in place', required: false, takes_value: false, value_kind: 'flag', possible_values: [], default_values: [] },
              { name: 'strict', short: null, long: 'strict', help: 'Fail on any warning', required: false, takes_value: false, value_kind: 'flag', possible_values: [], default_values: [] },
            ]),
            makeEntry(['ci', 'pre-push'], 'Run full pre-push lint, typecheck, and test gates', 'ci', 'recommended'),
            makeEntry(['ci', 'command-sync'], 'Synchronize CLI command catalog and reference docs', 'ci', 'recommended', [
              { name: 'write', short: null, long: 'write', help: 'Write updated docs', required: false, takes_value: false, value_kind: 'flag', possible_values: [], default_values: [] },
            ]),
            makeEntry(['ci', 'capability-index'], 'Rebuild unified capability index across CLI, MCP, and GUI', 'ci', 'recommended'),
            makeEntry(['doctor'], 'Diagnose workspace configuration, build environment, and health', 'core', 'recommended'),
            makeEntry(['audit', 'code'], 'Run source-policy static detectors on workspace crates', 'audit', 'recommended', [
              { name: 'crate', short: 'p', long: 'package', help: 'Filter detector scan to a crate', required: false, takes_value: true, value_kind: 'value', possible_values: ['vox-cli', 'vox-gui', 'vox-orchestrator'], default_values: [] },
              { name: 'json', short: null, long: 'json', help: 'Emit machine-readable findings', required: false, takes_value: false, value_kind: 'flag', possible_values: [], default_values: [] },
            ]),
            makeEntry(['audit', 'arch'], 'Check crate layer boundaries and fan-in budgets', 'audit', 'recommended'),
            makeEntry(['mens', 'train'], 'Launch model training or fine-tuning job', 'mens', 'recommended', [
              { name: 'profile', short: null, long: 'profile', help: 'Domain training profile', required: false, takes_value: true, value_kind: 'value', possible_values: ['vox-core', 'vox-gui', 'vox-ci'], default_values: ['vox-core'] },
              { name: 'dry_run', short: null, long: 'dry-run', help: 'Validate config without training', required: false, takes_value: false, value_kind: 'flag', possible_values: [], default_values: [] },
            ]),
            makeEntry(['learner', 'run'], 'Compact session trajectories and seal a local snapshot', 'mens', 'recommended', [
              { name: 'repo_root', short: null, long: 'repo-root', help: 'Workspace root', required: false, takes_value: true, value_kind: 'value', possible_values: [], default_values: ['.'] },
              { name: 'snapshot_id', short: null, long: 'snapshot-id', help: 'Snapshot identifier', required: false, takes_value: true, value_kind: 'value', possible_values: [], default_values: [] },
            ]),
            makeEntry(['lock'], 'Verify or update deterministic Vox.lock manifest', 'workspace', 'recommended'),
            makeEntry(['sync'], 'Synchronize workspace dependencies and generated manifests', 'workspace', 'recommended'),
            makeEntry(['pm'], 'Inspect package dependencies and workspace targets', 'workspace', 'advanced'),
            makeEntry(['py'], 'Inspect or validate managed Python environment', 'workspace', 'advanced'),
            makeEntry(['graph'], 'Inspect module and crate dependency graph', 'workspace', 'advanced'),
            makeEntry(['repair'], 'Repair stale workspace caches and hook registrations', 'workspace', 'advanced'),
            makeEntry(['telemetry'], 'Inspect local telemetry status and privacy settings', 'workspace', 'advanced'),
            makeEntry(['db', 'status'], 'Inspect local database schema and migration status', 'data', 'advanced'),
            makeEntry(['container', 'build'], 'Build an OCI container image from the current directory', 'deploy', 'advanced'),
            makeEntry(['deploy'], 'Preview or push deployment bundle', 'deploy', 'recommended', [
              { name: 'target', short: null, long: 'target', help: 'Deployment target environment', required: false, takes_value: true, value_kind: 'value', possible_values: ['local', 'staging', 'production'], default_values: ['local'] },
              { name: 'dry_run', short: null, long: 'dry-run', help: 'Plan deployment without applying changes', required: false, takes_value: false, value_kind: 'flag', possible_values: [], default_values: ['true'] },
            ]),
            makeEntry(['skill', 'list'], 'List discovered and installed SKILL.md manifests', 'skills', 'recommended'),
            makeEntry(['secrets', 'doctor'], 'Audit configured API keys and secret storage readiness', 'secrets', 'recommended'),
            makeEntry(['ars', 'status'], 'Alias mirror for skill registry status (hidden by default)', 'ars', 'advanced'),
            makeEntry(['ext', 'list'], 'Alias mirror for extension packages (hidden by default)', 'ext', 'advanced'),
          ];
          return {
            generated_from: 'mock',
            entries: [...baseCore, ...extraEntries],
          };
        }
        case 'get_full_registry': return { commands: [] };
        case 'vox_docs_index':
          return [
            {
              title: 'CLI Reference',
              description: 'Vox command-line interface',
              path: 'docs/src/reference/cli.md',
            },
          ];
        case 'read_doc_markdown':
          return [
            '---',
            `title: "CLI & Documentation Workspace (${String(args?.path ?? 'docs/src/reference/cli.md')})"`,
            'category: "reference"',
            'status: "current"',
            'domain: "documentation"',
            '---',
            '',
            `# ${String(args?.path ?? 'docs/src/reference/cli.md')}`,
            '',
            '<!-- kb:summary -->',
            'Interactive non-modal workspace document supporting GitHub Flavored Markdown tables, callouts, checklists, frontmatter cards, AsciiDoc headings, JSON/YAML/TOML configs, CSV grids, and direct workspace persistence.',
            '<!-- /kb:summary -->',
            '',
            '> [!NOTE]',
            '> Non-modal dock keeps navigation, Research, Memory, and Agent harness controls usable alongside open docs.',
            '',
            '| Subcommand | Layer | Purpose |',
            '|---|---|---|',
            '| `vox check` | `vox-compiler` | Typecheck `.vox` sources & scripts |',
            '| `vox scientia` | `vox-scientia` | Discover claims & publish manuscripts |',
            '| `vox search` | `vox-search` | Hybrid BM25 + HNSW RRF recall |',
            '',
            '- [x] Non-modal docked layout without backdrop dimmer',
            '- [x] Full Markdown + structured data parser & live Split Editor',
            '',
            '```vox',
            'fn verify_workspace() -> bool { true }',
            '```',
          ].join('\n');
        case 'write_doc_markdown':
          return null;
        case 'get_command_metadata': return { safety_class: 'read_only', confirmation_policy: 'none' };
        case 'list_gui_runs': return Array.from({ length: 5 }, (_, i) => ({
          run_id: `gui-run-${i + 1}`, workflow_name: ['gui.harness.submit', 'gui.policy.doubt', 'gui.search', 'gui.research', 'gui.repo'][i],
          status: ['success', 'success', 'running', 'failed', 'success'][i], planned_steps: 3, completed_steps: [3, 3, 1, 2, 3][i],
          updated_at_ms: Date.now() - 900_000 * (i + 1), last_error: i === 3 ? 'exit code 1' : null,
        }));
        case 'get_gui_run': return { run_id: 'gui-run-1', workflow_name: 'gui.harness.submit', status: 'success', steps: [] };
        case 'list_secret_status': return [
          { id: 'ANTHROPIC_API_KEY', present: true, preview: 'sk-...abcd' },
          { id: 'OPENROUTER_API_KEY', present: false, preview: null },
          { id: 'TAVILY_API_KEY', present: true, preview: 'tvly-...wxyz' },
        ];
        case 'get_orchestrator_config': return {};
        case 'secrets_backend_status':
          return { backendMode: 'vault', profile: 'dev', strict: false, available: true, detail: null };
        case 'signing_key_status':
          return { nodeId: 'node-abc', algorithm: 'ed25519', fingerprint: 'fp-deadbeef', pubkeyHex: '00', present: true };
        case 'get_user_config': return null;
        case 'get_llm_config': return {};
        case 'get_llm_spend':
          return { sessionUsd: 0.18, dayUsd: 1.42, totalUsd: 12.34, dailyBudgetUsd: 50, perSessionBudgetUsd: 10 };
        case 'get_context_budget':
          return {
            max_context_tokens: 128000,
            reserved_tokens: 8000,
            threshold_tokens: 102400,
            usable_tokens: 120000,
            strategy: (window as any).__MOCK_CONTEXT_STRATEGY__ ?? 'balanced',
            used_tokens: 24800,
          };
        case 'set_context_budget_strategy': {
          const next = String(args?.strategy ?? 'balanced').toLowerCase();
          (window as any).__MOCK_CONTEXT_STRATEGY__ = next;
          return {
            max_context_tokens: 128000,
            reserved_tokens: 8000,
            threshold_tokens: 102400,
            usable_tokens: 120000,
            strategy: next,
            used_tokens: 24800,
          };
        }
        case 'get_session_context_pins': {
          const sid = String(args?.sessionId ?? 'default');
          const store = ((window as any).__MOCK_CONTEXT_PINS__ ??= {});
          return (
            store[sid] ?? [
              { id: 'ctx-1', label: '@kb:where-things-live.md', scope: 'RRF 0.98' },
              { id: 'ctx-2', label: '@kb:agentos-ssot-2026.md', scope: 'RRF 0.94' },
            ]
          );
        }
        case 'set_session_context_pins': {
          const sid = String(args?.sessionId ?? 'default');
          const store = ((window as any).__MOCK_CONTEXT_PINS__ ??= {});
          store[sid] = Array.isArray(args?.pins) ? args.pins : [];
          return store[sid];
        }
        case 'get_session_chat_posture': {
          const sid = String(args?.sessionId ?? 'default');
          const store = ((window as any).__MOCK_CHAT_POSTURE__ ??= {});
          return store[sid] ?? store.default ?? {};
        }
        case 'set_session_chat_posture': {
          const sid = String(args?.sessionId ?? 'default');
          const store = ((window as any).__MOCK_CHAT_POSTURE__ ??= {});
          const next = args?.posture ?? {};
          store[sid] = next;
          store.default = next;
          return next;
        }
        case 'pty_spawn':
        case 'pty_write':
        case 'pty_resize':
        case 'pty_close':
        case 'term_session_input':
        case 'term_session_resize':
        case 'term_session_close':
        case 'term_history_record':
          return null;
        case 'term_session_open':
        case 'term_session_list':
        case 'term_session_attach':
        case 'term_session_set_security':
        case 'term_session_set_control':
        case 'term_session_pin':
        case 'term_session_submit':
        case 'term_agent_prompt':
        case 'term_slash_exec': {
          const w = window as any;
          const store = (w.__MOCK_TERM_SESSIONS__ ??= {
            's-1': {
              id: 's-1',
              blocks: [
                {
                  id: 1,
                  kind: 'Shell',
                  status: 'Ok',
                  origin: { kind: 'user' },
                  input: 'vox run',
                  output: [{ stream: 'Stdout', text: 'Ready.\n', ts_ms: 1 }],
                  exit_code: 0,
                  started_ms: 1,
                  ended_ms: 5,
                },
              ],
              replay_utf8: '~/workspace/vox $ vox run\r\nReady.\r\n',
              seq: 1,
              control_mode: 'manual',
            },
          });
          const emitEvent = (sid: string, sess: any, event: Record<string, unknown>) => {
            sess.seq = Number(sess.seq ?? 0) + 1;
            w.__TAURI_EMIT__?.('vox://term-event', { session_id: sid, seq: sess.seq, event });
          };
          const emitNewBlock = (sid: string, sess: any, block: any, rawDisplay: string, outText: string) => {
            sess.blocks.push(block);
            sess.replay_utf8 += `~/workspace/vox $ ${rawDisplay}\r\n${outText.replace(/\n/g, '\r\n')}`;
            emitEvent(sid, sess, {
              BlockOpened: { id: block.id, kind: block.kind, origin: block.origin, input: block.input },
            });
            for (const chunk of block.output) {
              emitEvent(sid, sess, { OutputAppended: { id: block.id, chunk } });
            }
            emitEvent(sid, sess, {
              BlockClosed: { id: block.id, exit_code: block.exit_code, status: block.status },
            });
          };
          const routePrompt = (prompt: string) => {
            const p = prompt.toLowerCase();
            if (p.includes('fix') || p.includes('bug') || p.includes('error') || p.includes('fail')) {
              return { task: 'Debugging', model: 'anthropic/claude-sonnet', tier: 'Pro', axes: 'eff:15/prec:70/lat:15' };
            }
            if (p.includes('plan') || p.includes('architect') || p.includes('design') || p.includes('roadmap')) {
              return { task: 'Planning', model: 'anthropic/claude-opus', tier: 'Elite', axes: 'eff:15/prec:70/lat:15' };
            }
            if (p.includes('why') || p.includes('explain') || p.includes('research') || p.includes('compare')) {
              return { task: 'Research', model: 'anthropic/claude-opus', tier: 'Elite', axes: 'eff:15/prec:70/lat:15' };
            }
            if (p.includes('summarize') || p.includes('classify') || p.includes('parse')) {
              return { task: 'Parsing', model: 'mens-8b', tier: 'Local', axes: 'eff:70/prec:15/lat:15' };
            }
            return { task: 'CodeGen', model: 'anthropic/claude-sonnet', tier: 'Pro', axes: 'eff:33/prec:34/lat:33' };
          };

          if (cmd === 'term_session_open') {
            const nextIdx = ((w.__MOCK_TERM_NEXT_SESSION__ ??= 1) as number) + 1;
            w.__MOCK_TERM_NEXT_SESSION__ = nextIdx;
            const sid = `s-${nextIdx}`;
            store[sid] = {
              id: sid,
              blocks: [],
              replay_utf8: `~/workspace/vox (${sid}) $ \r\n`,
              seq: 1,
            };
            return sid;
          }
          if (cmd === 'term_session_list') {
            return Object.values(store).map((s: any) => ({
              id: s.id,
              blocks: s.blocks.length,
              ...(s.security_level ? { security_level: s.security_level } : {}),
              ...(s.control_mode ? { control_mode: s.control_mode } : {}),
            }));
          }
          const sid = String(args?.sessionId ?? 's-1');
          const sess = (store[sid] ??= { id: sid, blocks: [], replay_utf8: '', seq: 0 });
          if (cmd === 'term_session_attach') {
            return {
              session_id: sid,
              blocks: sess.blocks.map((b: any) => ({ ...b })),
              replay_utf8: sess.replay_utf8,
              seq: sess.seq,
              ...(sess.security_level ? { security_level: sess.security_level } : {}),
              ...(sess.control_mode ? { control_mode: sess.control_mode } : {}),
            };
          }
          if (cmd === 'term_session_set_security') {
            sess.security_level = String(args?.securityLevel ?? 'l3_structured_default');
            emitEvent(sid, sess, { SecurityLevelChanged: { security_level: sess.security_level } });
            return null;
          }
          if (cmd === 'term_session_set_control') {
            sess.control_mode = String(args?.controlMode ?? 'co_pilot');
            emitEvent(sid, sess, { ControlModeChanged: { control_mode: sess.control_mode } });
            return null;
          }
          if (cmd === 'term_session_pin') {
            const blockId = Number(args?.blockId);
            const pinned = Boolean(args?.pinned);
            for (const b of sess.blocks) {
              if (b.id === blockId) b.pinned = pinned;
            }
            emitEvent(sid, sess, { BlockPinned: { id: blockId, pinned } });
            return null;
          }

          const bid = ((w.__MOCK_TERM_NEXT_BLOCK__ ??= 1) as number) + 1;
          w.__MOCK_TERM_NEXT_BLOCK__ = bid;

          if (cmd === 'term_agent_prompt') {
            const prompt = String(args?.prompt ?? '').trim();
            const r = routePrompt(prompt);
            const outText = `[routed model=${r.model} task=${r.task} tier=${r.tier} axes=${r.axes}] ${prompt}\n`;
            const newBlock = {
              id: bid,
              kind: 'AgentTurn',
              status: 'Ok',
              origin: { kind: 'agent', agent_id: 'terminal-agent' },
              input: `?${prompt}`,
              output: [{ stream: 'Agent', text: outText, ts_ms: Date.now() }],
              exit_code: 0,
              started_ms: Date.now() - 5,
              ended_ms: Date.now(),
            };
            emitNewBlock(sid, sess, newBlock, `?${prompt}`, outText);
            return { block_id: bid, status: 'ok', proposed_command: null, provider: 'anthropic', model: r.model };
          }
          if (cmd === 'term_slash_exec') {
            const rawLine = String(args?.rawLine ?? args?.command ?? '').trim();
            const lower = rawLine.toLowerCase();
            const headCmd = rawLine.split(/\s+/)[0] ?? '/';
            let outText = `Slash command executed: ${rawLine}\n`;
            if (lower.startsWith('/model route ') || lower.startsWith('/model explain ')) {
              const prompt = rawLine.replace(/^\/model\s+(route|explain)\s+/i, '').trim();
              const r = routePrompt(prompt);
              outText = `[model]\nactive_model: ${r.model}\n[routed model=${r.model} task=${r.task} tier=${r.tier} axes=${r.axes}] ${prompt}\n`;
            } else if (lower === '/help') {
              outText = '[help]\nAvailable commands: /help /model /budget /skills /memory /context /sh /ai\n';
            } else if (lower.startsWith('/model ')) {
              const m = rawLine.slice(7).trim();
              outText = `[model]\nactive_model: ${m}\nstatus: updated\nModel set to: ${m}\n`;
            }
            const newBlock = {
              id: bid,
              kind: 'SlashCommand',
              status: 'Ok',
              origin: { kind: 'user' },
              input: rawLine,
              output: [{ stream: 'Meta', text: outText, ts_ms: Date.now() }],
              exit_code: 0,
              started_ms: Date.now() - 5,
              ended_ms: Date.now(),
            };
            emitNewBlock(sid, sess, newBlock, rawLine, outText);
            return { command: headCmd.startsWith('/') ? headCmd : `/${headCmd}`, block_id: bid, delegated_to: null, output: outText };
          }

          const rawLine = String(args?.line ?? '').trim();
          const lower = rawLine.toLowerCase();
          let kind = 'Shell';
          let inputText = rawLine;
          let stream = 'Stdout';
          let outText = `Executed: ${rawLine}\n`;
          const exitCode = 0;

          if (rawLine.startsWith('?') || lower.startsWith('/ai ') || lower.startsWith('/agent ')) {
            kind = 'AgentTurn';
            const prompt = rawLine.startsWith('?')
              ? rawLine.slice(1).trim()
              : rawLine.replace(/^\/(ai|agent)\s+/i, '').trim();
            inputText = prompt;
            stream = 'Agent';
            const r = routePrompt(prompt);
            outText = `[routed model=${r.model} task=${r.task} tier=${r.tier} axes=${r.axes}] ${prompt}\n`;
          } else if (rawLine.startsWith('/')) {
            kind = 'SlashCommand';
            if (lower.startsWith('/model route ') || lower.startsWith('/model explain ')) {
              const prompt = rawLine.replace(/^\/model\s+(route|explain)\s+/i, '').trim();
              const r = routePrompt(prompt);
              outText = `[model]\nactive_model: ${r.model}\n[routed model=${r.model} task=${r.task} tier=${r.tier} axes=${r.axes}] ${prompt}\n`;
            } else if (lower === '/help') {
              outText = '[help]\nAvailable commands: /help /model /budget /skills /memory /context /sh /ai\n';
            } else if (lower.startsWith('/model ')) {
              const m = rawLine.slice(7).trim();
              outText = `[model]\nactive_model: ${m}\nstatus: updated\nModel set to: ${m}\n`;
            } else {
              outText = `Slash command executed: ${rawLine}\n`;
            }
          } else if (rawLine.startsWith('!nu') || rawLine.startsWith('/nu')) {
            kind = 'Shell';
            inputText = rawLine;
            outText = '[{"name":"vox-terminal-core","status":"ok"}]\n';
          } else if (rawLine === '40 + 2' || rawLine.startsWith('fn ') || rawLine.startsWith('let ')) {
            kind = 'VoxNative';
            outText = 'Int(42)\n';
          } else {
            kind = 'Shell';
            inputText = rawLine.startsWith('!') ? rawLine.slice(1).trim() : rawLine;
            outText = `[ok] ${inputText}\n`;
          }

          const newBlock = {
            id: bid,
            kind,
            status: exitCode === 0 ? 'Ok' : 'Failed',
            origin: { kind: 'user' },
            input: inputText,
            output: [{ stream, text: outText, ts_ms: Date.now() }],
            exit_code: exitCode,
            started_ms: Date.now() - 5,
            ended_ms: Date.now(),
          };
          emitNewBlock(sid, sess, newBlock, rawLine, outText);
          return bid;
        }
        case 'invoke_mcp_tool': return { tool: args?.tool ?? 'unknown', is_error: false, result: mcpResult(args?.tool ?? '', args?.args) };
        case 'execute_command': {
          const path: string[] = args?.path ?? [];
          const p = path.join(' ');
          if (p === 'scientia dashboard') return { exit_code: 0, stdout: JSON.stringify(queueSnapshot), stderr: '' };
          if (p === 'scientia claims' || p === 'scientia publication-extract-claims')
            return { exit_code: 0, stdout: JSON.stringify({ claims: Array.from({ length: 5 }, (_, i) => ({ claim_id: `c${i}`, text: 'Provider X shows 3% regression under load', verdict: ['Supported', 'Contested', 'Abstain', 'Supported', 'Contradicted'][i], confidence: 0.8 - i * 0.1, verifiability_score: 0.7, numeric: true, verifier_model: 'minicheck' })) }), stderr: '' };
          if (path[0] === 'research') return { exit_code: 0, stdout: 'SearXNG: ok\nDDG: ok\nTavily: ok', stderr: '' };
          if (p === 'mens models') return { exit_code: 0, stdout: 'mens-8b (Q6_K · 6.4 GB) | mens/e2e-smoke-metal (FP16 · 1.2 GB)', stderr: '' };
          if (p === 'mens probe') return { exit_code: 0, stdout: 'GPU backend: Metal/CUDA ready | VRAM: 24.0 GB free | Candle kernel: ok', stderr: '' };
          if (path[0] === 'mens') return { exit_code: 0, stdout: 'training idle | 2 local models | GPU: RTX 4090 (24GB)', stderr: '' };
          if (p === 'populi registry-snapshot') return { exit_code: 0, stdout: 'node-a (online · 24GB VRAM) | node-b (online · 12GB VRAM) | quorum: 2/2', stderr: '' };
          if (path[0] === 'populi') return { exit_code: 0, stdout: 'mesh: 2 nodes online | overlay healthy', stderr: '' };
          if (p === 'oratio status') return { exit_code: 0, stdout: 'session: idle | sample_rate: 16kHz | VAD: silero-v5 ready', stderr: '' };
          if (path[0] === 'oratio') return { exit_code: 0, stdout: 'oratio runtime ok | backend: whisper-local', stderr: '' };
          if (p === 'status' || p === 'repo status') return { exit_code: 0, stdout: 'branch: main (ahead 2) | workspace: 54 crates | clean working tree (0 conflicts)', stderr: '' };
          if (p === 'check workspace' || p === 'check' || p === 'audit core') return { exit_code: 0, stdout: 'vox check: 0 errors, 0 warnings across 54 workspace crates (412ms)', stderr: '' };
          if (p === 'vcs status') return { exit_code: 0, stdout: 'branch: main | clean working tree', stderr: '' };
          if (p === 'diff') return { exit_code: 0, stdout: 'crates/vox-gui/ui/src/App.tsx | +12 -3\ncrates/vox-gui/ui/src/lib/cvFlywheel.ts | +48 -0', stderr: '' };
          return { exit_code: 0, stdout: 'ok', stderr: '' };
        }
        case 'oratio_transcribe':
          return {
            text: 'vox check --workspace',
            raw_text: 'vox check workspace',
            refined_text: 'vox check --workspace',
          };
        case 'submit_orchestrator_task': return { ok: true, task_id: '101', message: 'submitted' };
        // Single composer dispatch (dfb707f38): background turns return a task id to
        // correlate the agent-event stream against; sync turns return the reply itself.
        case 'chat_turn': {
          const background = args?.input?.execution !== 'sync';
          const promptText = String(args?.input?.content ?? args?.input?.prompt ?? '');
          const isLegacySummaryPrompt = promptText.trim() === 'Summarize the repository layout';
          const replyContent = isLegacySummaryPrompt
            ? 'Mock quick-chat reply.'
            : promptText.toLowerCase().includes('mens')
              ? 'Local MENS routing inspects `mens/runs/*` adapters and Qwen3.5 checkpoints on Metal/Candle (`vox-ml-cli mens serve --port 11435`), while `research_intent` falls back to direct LLM inference whenever web search returns zero hits.'
              : promptText.toLowerCase().includes('compiler')
                ? '`crates/vox-compiler` keeps lexer, parser, HIR lowering, typechecker, and Rust/TS codegen cleanly layered behind `vox check`. Verified `cargo check -p vox-compiler` and AST/typeck unit checks stay green.'
                : 'Sanctuary Orchestrator ready — routing verified across local MENS Inference (`qwen3.5-2b`), `vox-search`, and Axis dockable panels.';
          return {
            id: 9001,
            role: 'assistant',
            content: background ? '' : replyContent,
            created_at: new Date().toISOString(),
            task_id: background ? '101' : null,
            model_id: args?.input?.model_override ?? 'mens/qwen3.5-2b (local)',
            events: [],
          };
        }
        case 'get_task_diff': return 'diff --git a/README.md b/README.md\n';
        case 'list_repo_files': {
          const mockFiles = [
            'README.md',
            'crates/vox-gui/src/main.rs',
            'crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx',
            'docs/src/reference/cli.md',
          ];
          const q = String(args?.query ?? '').toLowerCase();
          const lim = typeof args?.limit === 'number' ? args.limit : 20;
          const filtered = q
            ? mockFiles.filter(p => p.toLowerCase().includes(q))
            : mockFiles;
          return filtered.slice(0, lim);
        }
        case 'list_orchestrator_tasks': return [];
        case 'workspace_town_scan':
          return {
            root: '/workspace/vox',
            scanned_at_ms: 1729360000000,
            truncated: false,
            repo_name: 'vox',
            primary_language: 'Rust / TypeScript',
            crates: [
              {
                name: 'vox-compiler',
                root: 'crates/vox-compiler',
                deps: ['vox-crypto'],
                dirty_file_count: 2,
                total_churn_lines: 69,
                files: [
                  { path: 'crates/vox-compiler/src/lib.rs', lines: 5100 },
                  {
                    path: 'crates/vox-compiler/src/parser.rs',
                    lines: 6400,
                    git_status: 'M',
                    diff_added_lines: 42,
                    diff_deleted_lines: 11,
                  },
                  {
                    path: 'crates/vox-compiler/src/typeck/mod.rs',
                    lines: 6800,
                    git_status: 'M',
                    diff_added_lines: 14,
                    diff_deleted_lines: 2,
                  },
                  { path: 'crates/vox-compiler/src/codegen/rust.rs', lines: 5900 },
                  { path: 'crates/vox-compiler/src/codegen/ts.rs', lines: 4100 },
                  { path: 'crates/vox-compiler/src/hir/lower.rs', lines: 4600 },
                  { path: 'crates/vox-compiler/src/lexer/cursor.rs', lines: 4400 },
                  { path: 'crates/vox-compiler/src/ast/decl.rs', lines: 4700 },
                ],
              },
              {
                name: 'vox-orchestrator',
                root: 'crates/vox-orchestrator',
                deps: ['vox-compiler', 'vox-db', 'vox-mens'],
                dirty_file_count: 1,
                total_churn_lines: 35,
                files: [
                  { path: 'crates/vox-orchestrator/src/lib.rs', lines: 5200 },
                  { path: 'crates/vox-orchestrator/src/models/registry.rs', lines: 6400 },
                  {
                    path: 'crates/vox-orchestrator/src/models/select.rs',
                    lines: 5600,
                    git_status: 'M',
                    diff_added_lines: 28,
                    diff_deleted_lines: 7,
                  },
                  { path: 'crates/vox-orchestrator/src/mcp_tools/agent_loop.rs', lines: 7200 },
                  { path: 'crates/vox-orchestrator/src/mcp_tools/chat_tools.rs', lines: 4800 },
                  { path: 'crates/vox-orchestrator/src/compaction/engine.rs', lines: 4900 },
                  { path: 'crates/vox-orchestrator/src/hopper/queue.rs', lines: 3900 },
                ],
              },
              {
                name: 'vox-gui',
                root: 'crates/vox-gui',
                deps: ['vox-orchestrator', 'vox-compiler', 'vox-db'],
                dirty_file_count: 1,
                total_churn_lines: 67,
                files: [
                  { path: 'crates/vox-gui/src/main.rs', lines: 3600 },
                  { path: 'crates/vox-gui/src/commands/chat_turn.rs', lines: 4100 },
                  { path: 'crates/vox-gui/src/commands/workspace_town.rs', lines: 3900 },
                  { path: 'crates/vox-gui/ui/src/App.tsx', lines: 5800 },
                  { path: 'crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx', lines: 5200 },
                  {
                    path: 'crates/vox-gui/ui/src/components/gamify/LudusSandbox.tsx',
                    lines: 5400,
                    git_status: 'M',
                    diff_added_lines: 54,
                    diff_deleted_lines: 13,
                  },
                ],
              },
              {
                name: 'vox-db',
                root: 'crates/vox-db',
                deps: ['vox-crypto'],
                files: [
                  { path: 'crates/vox-db/src/lib.rs', lines: 3900 },
                  { path: 'crates/vox-db/src/schema/migrations.rs', lines: 4700 },
                  { path: 'crates/vox-db/src/telemetry/research.rs', lines: 3300 },
                  { path: 'crates/vox-db/src/cas/store.rs', lines: 3800 },
                  { path: 'crates/vox-db/src/sessions/context.rs', lines: 2300 },
                ],
              },
              {
                name: 'vox-mens',
                root: 'crates/vox-mens',
                deps: ['vox-db', 'vox-compiler'],
                files: [
                  { path: 'crates/vox-mens/src/lib.rs', lines: 2500 },
                  { path: 'crates/vox-mens/src/qlora/trainer.rs', lines: 3800 },
                  { path: 'crates/vox-mens/src/eval/spoke_scorecard.rs', lines: 3300 },
                  { path: 'crates/vox-mens/src/dpo/flywheel.rs', lines: 2100 },
                  { path: 'crates/vox-mens/src/serve/engine.rs', lines: 2300 },
                ],
              },
              {
                name: 'vox-populi',
                root: 'crates/vox-populi',
                deps: ['vox-crypto', 'vox-db'],
                files: [
                  { path: 'crates/vox-populi/src/lib.rs', lines: 1800 },
                  { path: 'crates/vox-populi/src/mesh/iroh_node.rs', lines: 2400 },
                  { path: 'crates/vox-populi/src/leaderboard/verify.rs', lines: 1900 },
                  { path: 'crates/vox-populi/src/a2a/lease.rs', lines: 1700 },
                ],
              },
              {
                name: 'vox-crypto',
                root: 'crates/vox-crypto',
                deps: [],
                files: [
                  { path: 'crates/vox-crypto/src/lib.rs', lines: 580 },
                  { path: 'crates/vox-crypto/src/aead/chacha.rs', lines: 620 },
                  { path: 'crates/vox-crypto/src/sign/ed25519.rs', lines: 510 },
                  { path: 'crates/vox-crypto/src/hash/blake3.rs', lines: 390 },
                ],
              },
              {
                name: 'vox-dotenv',
                root: 'crates/vox-dotenv',
                deps: [],
                files: [
                  { path: 'crates/vox-dotenv/src/lib.rs', lines: 240 },
                  { path: 'crates/vox-dotenv/src/parse.rs', lines: 160 },
                ],
              },
            ],
          };
        case 'harness_ci_fleet_status':
          return {
            runners: [
              { name: 'legio-mac-01', online: true, busy: true },
              { name: 'legio-linux-02', online: true, busy: false },
              { name: 'legio-win-03', online: true, busy: false },
            ],
            queued: 1,
          };
        case 'vcs_town_status':
          return {
            branches: [
              { name: 'main', is_head: true, track: '[ahead 2]' },
              { name: 'feat/cv-flywheel', is_head: false, track: '[ahead 1]' },
            ],
            prs: [{ number: 108, title: 'Unify Loquela knobs & Urbs Civilization HUD', head_ref: 'feat/cv-flywheel' }],
            prs_available: true,
          };
        case 'mcp_servers_status':
          return [
            { name: 'vox-mcp-core', ok: true },
            { name: 'lean-ctx', ok: true },
            { name: 'gemini-api-docs', ok: true },
          ];
        case 'predict_complete': {
          const kind = String(args?.kind ?? 'next_prompt');
          const base = { status: 'ok', kind, source: 'local', tier: 'local-live', latency_ms: 120 };
          return kind === 'reply_chips'
            ? { ...base, chips: ['Yes, go ahead', 'Show me the diff first', 'Not now'] }
            : { ...base, text: kind === 'live_ghost' ? 'the next word' : 'Run the tests and show me what failed.' };
        }
        case 'predict_status':
          // Rates are the recorded Metal results of the real 0.8B base (n = 30 each, LLM-authored sets).
          return {
            tier: 'local-live',
            tier_reason: 'measured',
            measurement: { live_p95_ms: 224, turn_end_p95_ms: 1110, n: 20, measured_at_unix_ms: 1 },
            budgets: { live_p95_ttft_ms: 280, turn_end_p95_ttft_ms: 1388 },
            benchmark: 'idle',
            cloud_fallback: false,
            sharing_verdict: 'dedicated',
            endpoint_source: 'dedicated_default',
            model: { served_model: 'qwen3.5-0.8b', verified_by: 'served_model_id', revision_verified: false },
            kinds: [
              { kind: 'next_prompt', enabled: true, gate_open: true, quality_floor: 'record_only', refusal: null, offline: { n: 30, passed: 3, pass_rate: 0.1, echo_pass_rate: 0.033, beats_echo: true } },
              { kind: 'live_ghost', enabled: true, gate_open: true, quality_floor: 'record_only', refusal: null, offline: { n: 30, passed: 2, pass_rate: 0.067, echo_pass_rate: 0, beats_echo: true } },
              { kind: 'reply_chips', enabled: true, gate_open: true, quality_floor: 'record_only', refusal: null, offline: { n: 30, passed: 13, pass_rate: 0.433, echo_pass_rate: 0.167, beats_echo: true } },
            ],
          };
        case 'predict_feedback':
          return null;
        case 'hopper_list':
          return ((window as any).__MOCK_HOPPER__ as any[]).map(t => ({ ...t }));
        case 'hopper_submit': {
          const items = (window as any).__MOCK_HOPPER__ as any[];
          const n = items.length + 1;
          items.push({
            item_id: `hop-${n}`,
            intent: String(args?.intent ?? ''),
            priority: 1,
            state: 'inbox',
            task_id: 9000 + n,
          });
          return { item_id: `hop-${n}` };
        }
        case 'hopper_cancel': {
          const items = (window as any).__MOCK_HOPPER__ as any[];
          (window as any).__MOCK_HOPPER__ = items.filter(t => t.item_id !== String(args?.itemId));
          return null;
        }
        case 'hopper_reprioritize': {
          const items = (window as any).__MOCK_HOPPER__ as any[];
          const hit = items.find(t => t.item_id === String(args?.itemId));
          if (hit) hit.priority = Number(args?.priority ?? 1);
          return null;
        }
        case 'hopper_rename': {
          const items = (window as any).__MOCK_HOPPER__ as any[];
          const hit = items.find(t => t.item_id === String(args?.itemId));
          if (hit) hit.intent = String(args?.intent ?? hit.intent);
          return hit ? { ...hit } : null;
        }
        case 'hopper_mark_done': {
          const items = (window as any).__MOCK_HOPPER__ as any[];
          const hit = items.find(t => t.item_id === String(args?.itemId));
          if (hit) hit.state = 'done';
          return hit ? { ...hit } : null;
        }
        case 'inference_provider_status': return [{ provider: 'OpenRouter', key_present: true, is_local: false, local_reachable: null, local_models: [] }, { provider: 'Ollama', key_present: true, is_local: true, local_reachable: true, local_models: ['local-llama-small'] }, { provider: 'Mens', key_present: true, is_local: true, local_reachable: true, local_models: ['mens-8b', 'mens/e2e-smoke-metal'] }];
        case 'set_active_model': return null;
        case 'get_vcs_isolation':
          return { ...((window as any).__MOCK_VCS_ISOLATION__ ?? { strategy_default: 'shared_branch', per_agent: {}, active_conflicts: [] }) };
        case 'set_vcs_isolation_strategy': {
          const cur = (window as any).__MOCK_VCS_ISOLATION__ ?? { strategy_default: 'shared_branch', per_agent: {}, active_conflicts: [] };
          if (args?.default) cur.strategy_default = String(args.default);
          (window as any).__MOCK_VCS_ISOLATION__ = cur;
          return { ...cur };
        }
        case 'get_archive_status': return { swhid: null, swh_task_id: null, swh_task_status: null, zenodo_doi: null, zenodo_state: null };
        case 'get_completion_report': return { score: 100, warnings: [], is_complete: true };
        case 'harness_eval_history':
          return [
            {
              run_id: 'eval-2026-1019-nightly',
              git_sha: '9f4a21c',
              triggered_by: 'ci-nightly',
              pass_count: 24,
              fail_count: 1,
              skip_count: 0,
              total_cost_usd: 0.0842,
              started_at_ms: 1729360000000,
              category_breakdown: [
                { category: 'chat', pass_count: 8, fail_count: 0 },
                { category: 'privacy', pass_count: 5, fail_count: 0 },
                { category: 'tool-calling', pass_count: 6, fail_count: 1 },
                { category: 'compaction', pass_count: 5, fail_count: 0 },
              ],
            },
            {
              run_id: 'eval-2026-1018-smoke',
              git_sha: '7c3e10b',
              triggered_by: 'local-cli',
              pass_count: 25,
              fail_count: 0,
              skip_count: 0,
              total_cost_usd: 0.0615,
              started_at_ms: 1729273600000,
              category_breakdown: [
                { category: 'chat', pass_count: 8, fail_count: 0 },
                { category: 'privacy', pass_count: 5, fail_count: 0 },
                { category: 'tool-calling', pass_count: 7, fail_count: 0 },
                { category: 'compaction', pass_count: 5, fail_count: 0 },
              ],
            },
            {
              run_id: 'eval-2026-1017-mens',
              git_sha: '4d91a0e',
              triggered_by: 'mens-gate',
              pass_count: 22,
              fail_count: 2,
              skip_count: 1,
              total_cost_usd: 0.0,
              started_at_ms: 1729187200000,
              category_breakdown: [
                { category: 'chat', pass_count: 7, fail_count: 1 },
                { category: 'privacy', pass_count: 5, fail_count: 0 },
                { category: 'tool-calling', pass_count: 5, fail_count: 1 },
                { category: 'compaction', pass_count: 5, fail_count: 0 },
              ],
            },
          ];
        case 'harness_eval_regressions':
          return [
            {
              kind: 'CategoryFlip',
              previous_run_id: 'eval-2026-1018-smoke',
              current_run_id: 'eval-2026-1019-nightly',
              previous_git_sha: '7c3e10b',
              current_git_sha: '9f4a21c',
              changed_files: ['crates/vox-orchestrator-mcp/src/dispatch.rs'],
              flipped_task_ids: ['tool-schema-strict-04'],
              detail: 'tool-calling pass rate shifted 7/7 -> 6/7 (+1 schema retry)',
            },
          ];
        case 'activity_query':
          return [
            {
              id: 501,
              ts_ms: 1729363200000,
              kind: 'WorkflowStarted',
              agent_id: 'agent-1 (Aquila)',
              summary: 'Started CV Flywheel 32-surface visual & DOM convergence pass',
              detail_json: '{}',
            },
            {
              id: 502,
              ts_ms: 1729363215000,
              kind: 'TaskCompleted',
              agent_id: 'agent-2 (Bellona)',
              summary: 'Verified WCAG 2.2 AA contrast & 0px overflow across Chat Dock',
              detail_json: '{}',
            },
            {
              id: 503,
              ts_ms: 1729363230000,
              kind: 'CostIncurred',
              agent_id: 'agent-1 (Aquila)',
              summary: 'Cost incurred: $0.0142 (anthropic/claude-sonnet · 4.1k tok)',
              detail_json: '{"CostIncurred":{"cost_usd":0.0142}}',
            },
            {
              id: 504,
              ts_ms: 1729363245000,
              kind: 'BudgetAlert',
              agent_id: 'agent-4 (Drusus)',
              summary: 'Attention budget batching active: 2 low-entropy questions withheld by policy',
              detail_json: '{}',
            },
          ];
        case 'discovery_suggest': {
          const raw = String(args?.typed ?? '').trim();
          const query = raw.replace(/^vox\s*/, '').toLowerCase();
          const catalog = [
            { action_id: 'vox.run', completion: 'run', about: 'Run a Vox script or tool' },
            { action_id: 'vox.check', completion: 'check', about: 'Check a Vox script for type/syntax errors' },
            { action_id: 'vox.build', completion: 'build', about: 'Compile a Vox package to binary' },
            { action_id: 'vox.test', completion: 'test', about: 'Execute unit and doc tests' },
            { action_id: 'vox.config.show', completion: 'config show', about: 'Display resolved configuration values' },
          ];
          return catalog.filter((c) => !query || c.completion.toLowerCase().includes(query));
        }
        case 'discovery_help': {
          const actionId = String(args?.actionId ?? '');
          return {
            action_id: actionId,
            about: `Documentation and options for ${actionId}`,
            args: [{ name: 'target', help: 'Path or package name', required: false }],
            example: actionId.replace(/^vox\./, 'vox '),
          };
        }
        case 'discovery_record': return null;
        case 'browser_session_status':
          return {
            connected: true,
            url: 'http://127.0.0.1:1420',
            title: 'Vox Workbench · Playwright & Songhand Harness',
            viewport: { width: 1280, height: 800 },
            page_id: 'page-vox-1',
            page_count: 1,
          };
        case 'browser_list_pages':
          return [
            {
              page_id: 'page-vox-1',
              url: 'http://127.0.0.1:1420',
              title: 'Vox Workbench · Playwright & Songhand Harness',
            },
          ];
        case 'browser_page_info':
          return {
            page_id: 'page-vox-1',
            url: 'http://127.0.0.1:1420',
            title: 'Vox Workbench · Playwright & Songhand Harness',
            viewport_width: 1280,
            viewport_height: 800,
          };
        case 'browser_snapshot':
          return {
            page_id: 'page-vox-1',
            url: 'http://127.0.0.1:1420',
            title: 'Vox Workbench · Playwright & Songhand Harness',
            tree_text: '[e1] button "Run Songhand"\n[e2] textbox "Instruction"',
            refs: [
              {
                ref_id: 'e1',
                role: 'button',
                name: 'Run Songhand',
                tag: 'button',
                bbox: { x: 120, y: 180, width: 140, height: 32 },
              },
              {
                ref_id: 'e2',
                role: 'textbox',
                name: 'Instruction',
                tag: 'input',
                bbox: { x: 280, y: 180, width: 360, height: 32 },
              },
            ],
          };
        case 'browser_act':
          return {
            ok: true,
            steps_taken: 2,
            final_note: `Executed Songhand instruction: ${String(args?.instruction ?? '')}`,
            transcript: ['snapshot(1) -> [e1] button', 'click_ref(e1) -> ok'],
          };
        case 'browser_extract':
          return {
            ok: true,
            result: `Extracted summary for: ${String(args?.instruction ?? '')}`,
          };
        case 'browser_extract_json':
          return {
            ok: true,
            valid_json: true,
            schema_satisfied: true,
            data: { title: 'Vox Workbench', status: 'healthy', refs: 2 },
          };
        case 'browser_click_ref':
        case 'browser_fill_ref':
        case 'browser_wait_for':
          return { ok: true, ref_id: args?.refId ?? 'e1' };
        case 'browser_read_dom':
          return {
            mode: args?.mode ?? 'text',
            target: args?.target ?? 'body',
            content: 'Vox Workbench Playwright & Songhand Harness Ready',
          };
        case 'browser_validate_playwright':
          return {
            passed: 6,
            failed: 0,
            skipped: 0,
            duration_ms: 1420,
            tests: [
              { title: 'cv-flywheel: 32 surfaces pass WCAG 2.2 AA & layout bounds', file: 'e2e/review/cv-flywheel.spec.ts', status: 'passed', duration_ms: 820, error: null },
              { title: 'browser-harness: Songhand act & extract_json roundtrip', file: 'e2e/review/capture.spec.ts', status: 'passed', duration_ms: 600, error: null },
            ],
            raw_error: null,
          };
        case 'mens_run_reports':
          return {
            eval_local: {
              anti_stub_task_success: 1.0,
              pass_rate_at_k: 1.0,
              placeholder_event_rate: 0.0,
            },
            gate_receipt: {
              overall_passed: true,
              substantive_gate_count: 5,
              failed_gates: [],
              gates: [
                { name: 'pass_at_k', passed: true, message: '1.00 >= 0.85' },
                { name: 'rust_compile_rate', passed: true, message: '1.00 >= 0.95' },
                { name: 'organic_search_recall_at_5', passed: true, message: '1.00 >= 1.00' },
                { name: 'organic_mrr', passed: true, message: '1.00 >= 0.95' },
                { name: 'organic_compilation_pass_rate', passed: true, message: '1.00 >= 1.00' },
              ],
            },
            gate_flag: { state: 'passed', spoke: 'harness', reason: '' },
            collateral_damage: {
              status: 'pass',
              failed_on: null,
            },
            spoke_scorecard: {
              schema_version: 'mens_before_after_comparison_v1',
              total_cases: 25,
              before_overall_pass_at_1: 0.24,
              mid_overall_pass_at_1: 0.72,
              overall_pass_at_1: 1.0,
              overall_pass_at_k: 1.0,
              overall_delta_pass_at_1: 0.76,
              monotonic_improvement_verified: true,
              promotion_gate_passed: true,
              promoted_model_id: 'mens/bench25-cycle-2',
              promoted_adapter_uri: 'trusty://mens-adapter/2c9a68b2f0b7',
              spokes: [
                { spoke: 'vox_lang', total_cases: 5, before_pass_at_1: 0.4, mid_pass_at_1: 0.8, pass_at_1: 1.0, pass_at_k: 1.0, delta_pass_at_1: 0.6, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, execution_success_rate: 1.0, curriculum_weight: 0.2 },
                { spoke: 'rust_workspace', total_cases: 5, before_pass_at_1: 0.2, mid_pass_at_1: 0.8, pass_at_1: 1.0, pass_at_k: 1.0, delta_pass_at_1: 0.8, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, execution_success_rate: 1.0, curriculum_weight: 0.2 },
                { spoke: 'structured_shell', total_cases: 5, before_pass_at_1: 0.2, mid_pass_at_1: 0.6, pass_at_1: 1.0, pass_at_k: 1.0, delta_pass_at_1: 0.8, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, execution_success_rate: 1.0, curriculum_weight: 0.2 },
                { spoke: 'mcp_tool_chain', total_cases: 5, before_pass_at_1: 0.2, mid_pass_at_1: 0.8, pass_at_1: 1.0, pass_at_k: 1.0, delta_pass_at_1: 0.8, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, execution_success_rate: 1.0, curriculum_weight: 0.2 },
                { spoke: 'agent_harness', total_cases: 5, before_pass_at_1: 0.2, mid_pass_at_1: 0.6, pass_at_1: 1.0, pass_at_k: 1.0, delta_pass_at_1: 0.8, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, execution_success_rate: 1.0, curriculum_weight: 0.2 },
              ],
            },
            organic_scorecard: {
              schema_version: 'mens_organic_search_spoke_scorecard_v1',
              total_cases: 15,
              overall_search_recall_at_5: 1.0,
              overall_mrr: 1.0,
              overall_grounding_ratio: 1.0,
              overall_compilation_pass_rate: 1.0,
              overall_end_to_end_pass_at_1: 1.0,
              spokes: [
                { spoke: 'vox_lang', total_cases: 3, search_recall_at_5: 1.0, mean_reciprocal_rank: 1.0, mean_grounding_ratio: 1.0, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, compilation_pass_rate: 1.0, end_to_end_pass_at_1: 1.0 },
                { spoke: 'rust_workspace', total_cases: 2, search_recall_at_5: 1.0, mean_reciprocal_rank: 1.0, mean_grounding_ratio: 1.0, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, compilation_pass_rate: 1.0, end_to_end_pass_at_1: 1.0 },
                { spoke: 'structured_shell', total_cases: 2, search_recall_at_5: 1.0, mean_reciprocal_rank: 1.0, mean_grounding_ratio: 1.0, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, compilation_pass_rate: 1.0, end_to_end_pass_at_1: 1.0 },
                { spoke: 'mcp_tool_chain', total_cases: 2, search_recall_at_5: 1.0, mean_reciprocal_rank: 1.0, mean_grounding_ratio: 1.0, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, compilation_pass_rate: 1.0, end_to_end_pass_at_1: 1.0 },
                { spoke: 'agent_harness', total_cases: 2, search_recall_at_5: 1.0, mean_reciprocal_rank: 1.0, mean_grounding_ratio: 1.0, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, compilation_pass_rate: 1.0, end_to_end_pass_at_1: 1.0 },
                { spoke: 'speech_to_code', total_cases: 1, search_recall_at_5: 1.0, mean_reciprocal_rank: 1.0, mean_grounding_ratio: 1.0, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, compilation_pass_rate: 1.0, end_to_end_pass_at_1: 1.0 },
                { spoke: 'populi_mesh', total_cases: 1, search_recall_at_5: 1.0, mean_reciprocal_rank: 1.0, mean_grounding_ratio: 1.0, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, compilation_pass_rate: 1.0, end_to_end_pass_at_1: 1.0 },
                { spoke: 'skill_creation', total_cases: 2, search_recall_at_5: 1.0, mean_reciprocal_rank: 1.0, mean_grounding_ratio: 1.0, syntax_validity_rate: 1.0, semantic_validity_rate: 1.0, compilation_pass_rate: 1.0, end_to_end_pass_at_1: 1.0 },
              ],
            },
          };
        case 'mens_cell_scorecard': {
          // Safe default: nothing is trained. Specs override this per state.
          const spokes = ['harness', 'rust', 'vox-lang'];
          const sizes = ['0.8B', '2B', '4B', '9B', '27B'];
          return {
            schema: 'vox_mens_cell_scorecard_v1',
            spokes,
            sizes,
            rows: sizes.flatMap((size) =>
              spokes.map((spoke) => ({
                spoke,
                size,
                verdict: 'not_trained',
                reason: null,
                attempts: { counted: 0, cap: 3, logged: 0 },
                ended: false,
                exhausted: false,
                diagnosis: null,
                latest_kind: null,
                provisional: null,
                gate_flag: null,
              })),
            ),
          };
        }
        case 'mens_ladder_status':
          return {
            rungs: [
              { size: '0.6B', hf_id: 'Qwen/Qwen3-0.6B@c1899de289a04d12100db370d81485cdf75e47ca', local_sha: '@c1899de', repo_master_sha: '@c1899de', sync_status: 'synced', floor_mb: 1800, floor_measured: true, cells: {} },
              { size: '1.7B', hf_id: 'Qwen/Qwen3-1.7B@70d244cc86ccca08cf5af4e1e306ecf908b1ad5e', local_sha: '@70d244c', repo_master_sha: '@70d244c', sync_status: 'synced', floor_mb: 3600, floor_measured: false, cells: {} },
              { size: '4B', hf_id: 'Qwen/Qwen3-4B@1cfa9a7208912126459214e8b04321603b3df60c', local_sha: '@e08a11b2', repo_master_sha: '@1cfa9a72', sync_status: 'stale', floor_mb: 7400, floor_measured: false, cells: {} },
              { size: '8B', hf_id: 'Qwen/Qwen3-8B@b968826d9c46dd6066d109eabc6255188de91218', local_sha: '@b968826d', repo_master_sha: '@b968826d', sync_status: 'synced', floor_mb: 12000, floor_measured: true, cells: {} },
              { size: '14B', hf_id: 'Qwen/Qwen3-14B@40c069824f4251a91eefaf281ebe4c544efd3e18', local_sha: 'not pulled', repo_master_sha: '@40c06982', sync_status: 'missing', floor_mb: 20000, floor_measured: true, cells: {} },
              { size: '32B', hf_id: 'Qwen/Qwen3-32B@9216db5781bf21249d130ec9da846c4624c16137', local_sha: 'not pulled', repo_master_sha: '@9216db57', sync_status: 'missing', floor_mb: 60000, floor_measured: true, cells: {} },
            ],
            custom_spokes: [],
            crucible_config: null,
          };
        case 'mens_save_custom_spoke':
          return [args?.spoke];
        case 'mens_save_crucible_config':
          return args?.config ?? null;
        case 'mens_live_telemetry':
          return {
            gpu_pct: 94.0,
            vram_used_gb: 13.8,
            vram_max_gb: 16.0,
            cpu_pct: 42.0,
            ram_used_gb: 22.4,
            ram_max_gb: 64.0,
            loss: 0.142,
            step: 600,
            gpu_series: [86.0, 91.0, 95.0, 92.0, 96.0, 94.0],
            vram_series: [11.8, 12.6, 13.4, 13.7, 13.9, 13.8],
            cpu_series: [34.0, 39.0, 44.0, 41.0, 43.0, 42.0],
            ram_series: [20.8, 21.4, 21.9, 22.1, 22.3, 22.4],
            loss_series: [1.68, 1.12, 0.74, 0.42, 0.24, 0.142],
          };
        case 'mens_corpus_studio_snapshot':
        case 'mens_corpus_rebuild_mix':
          return {
            active_config_path: args?.configPath ?? 'mens/config/mix.yaml',
            available_configs: [
              'mens/config/mix.yaml',
              'mens/config/mix-spoke-vox-lang.yaml',
              'mens/config/mix-spoke-rust.yaml',
              'mens/config/mix-spoke-agents.yaml',
              'mens/config/mix-spoke-harness.yaml',
              'mens/config/mix-full-multi-domain.yaml',
            ],
            config_fingerprint: '9f84c2a1e70d3b14',
            mix_fresh: true,
            output_path: 'target/dogfood/train_mixed.jsonl',
            output_exists: true,
            output_records: 1286,
            supervised_ratio_pct: 74.2,
            system_prompt_tokens: 21,
            sources: [
              {
                path: 'mens/data/mix_sources/vox_reasoning_traces.jsonl',
                label: 'vox_reasoning_traces.jsonl',
                spoke: 'vox-lang',
                weight: 4.0,
                required: false,
                exists: true,
                record_count: 120,
                estimated_weighted_rows: 480,
                share_pct: 37.3,
                fingerprint: '120:84210:1794152000:a81c04f2',
                status_badge: 'AUTO-SYNTH · FRESH',
                auto_synthesizable: true,
                has_think_traces: true,
                ast_verified: true,
                min_val_jaccard_max: 0.25,
              },
              {
                path: 'mens/data/mix_sources/golden_examples.jsonl',
                label: 'golden_examples.jsonl',
                spoke: 'vox-lang',
                weight: 3.0,
                required: false,
                exists: true,
                record_count: 164,
                estimated_weighted_rows: 492,
                share_pct: 38.3,
                fingerprint: '164:91400:1794151000:7b29d1e0',
                status_badge: 'FRESH',
                auto_synthesizable: false,
                has_think_traces: true,
                ast_verified: true,
                min_val_jaccard_max: 0.25,
              },
              {
                path: 'target/dogfood/extracted.jsonl',
                label: 'extracted.jsonl',
                spoke: 'vox-lang',
                weight: 2.0,
                required: false,
                exists: true,
                record_count: 98,
                estimated_weighted_rows: 196,
                share_pct: 15.2,
                fingerprint: '98:51200:1794150000:3c91a44b',
                status_badge: 'FRESH',
                auto_synthesizable: false,
                has_think_traces: false,
                ast_verified: true,
                min_val_jaccard_max: null,
              },
              {
                path: 'target/dogfood/synthetic.jsonl',
                label: 'synthetic.jsonl',
                spoke: 'agents',
                weight: 1.0,
                required: false,
                exists: true,
                record_count: 118,
                estimated_weighted_rows: 118,
                share_pct: 9.2,
                fingerprint: '118:64120:1794150000:5d12e88a',
                status_badge: 'FRESH',
                auto_synthesizable: false,
                has_think_traces: true,
                ast_verified: true,
                min_val_jaccard_max: null,
              },
            ],
            ladder_checkpoints: [
              {
                size: '0.6B',
                label: 'Qwen3-0.6B',
                status: 'GATED & SYNCED',
                vox_think_done: 128,
                vox_think_total: 128,
                vox_think_acc_pct: 59.38,
                vox_think_delta_pct: 2.34,
                gsm8k_think_done: 128,
                gsm8k_think_total: 128,
                gsm8k_think_acc_pct: 58.59,
                mcnemar_p_value: 0.289,
                gate_passed: true,
              },
              {
                size: '1.7B',
                label: 'Qwen3-1.7B',
                status: 'CHECKPOINT CACHED',
                vox_think_done: 128,
                vox_think_total: 128,
                vox_think_acc_pct: 71.09,
                vox_think_delta_pct: 3.12,
                gsm8k_think_done: 128,
                gsm8k_think_total: 128,
                gsm8k_think_acc_pct: 75.78,
                mcnemar_p_value: 0.412,
                gate_passed: true,
              },
              {
                size: '4B',
                label: 'Qwen3-4B',
                status: 'CHECKPOINT CACHED',
                vox_think_done: 128,
                vox_think_total: 128,
                vox_think_acc_pct: 88.28,
                vox_think_delta_pct: 3.13,
                gsm8k_think_done: 128,
                gsm8k_think_total: 128,
                gsm8k_think_acc_pct: 83.59,
                mcnemar_p_value: 1.0,
                gate_passed: true,
              },
              {
                size: '8B',
                label: 'Qwen3-8B',
                status: 'QUEUED',
                vox_think_done: 0,
                vox_think_total: 128,
                vox_think_acc_pct: null,
                vox_think_delta_pct: null,
                gsm8k_think_done: 0,
                gsm8k_think_total: 128,
                gsm8k_think_acc_pct: null,
                mcnemar_p_value: null,
                gate_passed: false,
              },
              {
                size: '14B',
                label: 'Qwen3-14B',
                status: 'QUEUED',
                vox_think_done: 0,
                vox_think_total: 128,
                vox_think_acc_pct: null,
                vox_think_delta_pct: null,
                gsm8k_think_done: 0,
                gsm8k_think_total: 128,
                gsm8k_think_acc_pct: null,
                mcnemar_p_value: null,
                gate_passed: false,
              },
            ],
            leakage_overlaps: 0,
          };
        case 'mens_corpus_read_jsonl':
          return {
            source_path: args?.path ?? 'mens/data/mix_sources/vox_reasoning_traces.jsonl',
            total_records: 120,
            total_matching: 3,
            offset: 0,
            limit: 30,
            records: [
              {
                line_number: 1,
                prompt: 'Trace this Vox function and identify the off-by-one literal defect in clamp_score(val: int).',
                response: '<think>\n1. Inspect clamp_score bounds: upper bound checks val > 100.\n2. Lower bound checks val < 1 instead of val < 0.\n3. Replace literal 1 with 0.\n</think>\n```vox\nfn clamp_score(val: int) to int {\n    if val < 0 { ret 0 }\n    if val > 100 { ret 100 }\n    ret val\n}\n```',
                think_block: '1. Inspect clamp_score bounds: upper bound checks val > 100.\n2. Lower bound checks val < 1 instead of val < 0.\n3. Replace literal 1 with 0.',
                answer_block: '```vox\nfn clamp_score(val: int) to int {\n    if val < 0 { ret 0 }\n    if val > 100 { ret 100 }\n    ret val\n}\n```',
                category: 'vox_reasoning',
                task_family: 'literal_debug',
                difficulty: 4,
                has_think: true,
                think_steps: 3,
                ast_valid: true,
                ast_diagnostic: null,
              },
              {
                line_number: 2,
                prompt: 'Step through actor state transitions for a 3-event deposit/withdraw sequence.',
                response: '<think>\n1. Initial balance = 50.\n2. Deposit(30) -> 80.\n3. Withdraw(90) -> guard rejects, stays 80.\n4. Withdraw(25) -> 55.\n</think>\n```vox\nfn final_balance() to int {\n    ret 55\n}\n```',
                think_block: '1. Initial balance = 50.\n2. Deposit(30) -> 80.\n3. Withdraw(90) -> guard rejects, stays 80.\n4. Withdraw(25) -> 55.',
                answer_block: '```vox\nfn final_balance() to int {\n    ret 55\n}\n```',
                category: 'vox_reasoning',
                task_family: 'state_trace',
                difficulty: 5,
                has_think: true,
                think_steps: 4,
                ast_valid: true,
                ast_diagnostic: null,
              },
              {
                line_number: 3,
                prompt: 'Verify whether retry_delay_ms(attempt: int) preserves the monotonic backoff invariant.',
                response: '<think>\n1. Check attempt=1 -> 100ms, attempt=2 -> 200ms.\n2. For attempt=0, 100 * 0 = 0ms violates min_delay_ms >= 100.\n3. Clamp attempt <= 1 to 100.\n</think>\n```vox\nfn retry_delay_ms(attempt: int) to int {\n    if attempt <= 1 { ret 100 }\n    ret 100 * attempt\n}\n```',
                think_block: '1. Check attempt=1 -> 100ms, attempt=2 -> 200ms.\n2. For attempt=0, 100 * 0 = 0ms violates min_delay_ms >= 100.\n3. Clamp attempt <= 1 to 100.',
                answer_block: '```vox\nfn retry_delay_ms(attempt: int) to int {\n    if attempt <= 1 { ret 100 }\n    ret 100 * attempt\n}\n```',
                category: 'vox_reasoning',
                task_family: 'invariant_check',
                difficulty: 5,
                has_think: true,
                think_steps: 3,
                ast_valid: true,
                ast_diagnostic: null,
              },
            ],
          };
        case 'mens_corpus_save_jsonl_row':
          return {
            saved_line: args?.request?.line_number ?? 4,
            source_path: args?.request?.source_path ?? 'mens/data/mix_sources/vox_reasoning_traces.jsonl',
            ast_valid: true,
            ast_diagnostic: null,
            mix_rebuilt: Boolean(args?.request?.auto_sync ?? true),
            snapshot: null,
          };
        case 'concilium_placement':
          return {
            generated_at_ms: Date.now(),
            head_seq: 122,
            gossip_cadence_ms: 250,
            source: 'local_registry',
            queue_depth: 2,
            nodes: [
              {
                node_id: 'node-a',
                display_name: 'Local Host MENS GPU',
                tier: 'local_mens_gpu',
                status: 'online',
                host_triple: 'aarch64-apple-darwin',
                gpu_summary: 'Apple M3 Max · 24 GB Unified',
                vram_used_mb: 12288,
                vram_total_mb: 24576,
                kv_cache_warm_prefixes: 4,
                advertised_models: ['mens-8b', 'mens/e2e-smoke-metal'],
                docked_workers: [
                  {
                    agent_id: 'agent-1',
                    roster_name: 'aquila',
                    status: 'working',
                    tok_per_sec: 48.2,
                    workspace_mode: 'share',
                    file_lock_prefix: 'crates/vox-gui/ui/src/components/surfaces/Populi/',
                  },
                ],
              },
              {
                node_id: 'node-b',
                display_name: 'Populi Peer Beta',
                tier: 'populi_quic_peer',
                status: 'online',
                host_triple: 'x86_64-unknown-linux-gnu',
                gpu_summary: 'NVIDIA RTX 4070 Ti · 12 GB VRAM',
                vram_used_mb: 6144,
                vram_total_mb: 12288,
                rtt_ms: 9,
                advertised_models: ['qwen-coder-7b'],
                docked_workers: [
                  {
                    agent_id: 'agent-2',
                    roster_name: 'verifier',
                    status: 'parked',
                    tok_per_sec: 0,
                    workspace_mode: 'inherit',
                    file_lock_prefix: null,
                  },
                ],
              },
            ],
            lock_matrix: [
              {
                prefix: 'crates/vox-gui/ui/src/components/surfaces/Populi/',
                holder_agent: 'aquila',
                exclusive: true,
                compute_tier: 'local_mens_gpu',
                workspace_mode: 'share',
                waiters: ['verifier'],
                contended: true,
                acquired_seq: 122,
              },
            ],
          };
        case 'list_trusted_nodes': {
          const store = ((window as any).__MOCK_TRUSTED_NODES__ ??= [
            { node_id: 'node-a', trust_tier: 'verified', label: 'Local M3 Max' },
            { node_id: 'node-b', trust_tier: 'trusted', label: 'LAN RTX 4070 Ti' },
          ]);
          return store.map((n: any) => ({ ...n }));
        }
        case 'trust_mesh_node': {
          const nid = String(args?.node_id ?? args?.nodeId ?? '');
          const store = ((window as any).__MOCK_TRUSTED_NODES__ ??= []);
          if (nid && !store.some((n: any) => n.node_id === nid)) {
            store.push({ node_id: nid, trust_tier: 'trusted', label: nid });
          }
          return { ok: true, node_id: nid, trusted: true };
        }
        case 'untrust_mesh_node': {
          const nid = String(args?.node_id ?? args?.nodeId ?? '');
          const store = ((window as any).__MOCK_TRUSTED_NODES__ ??= []);
          (window as any).__MOCK_TRUSTED_NODES__ = store.filter((n: any) => n.node_id !== nid);
          return { ok: true, node_id: nid, trusted: false };
        }
        default: {
          const ev = shared.eventPluginResponse(cmd, args);
          if (ev !== undefined) return ev;
          return shared.bootstrapResponse(cmd, viewKey, args);
        }
      }
    } finally {
      (window as any).__VOX_IPC_ACTIVE_COUNT__ = Math.max(
        0,
        ((window as any).__VOX_IPC_ACTIVE_COUNT__ || 1) - 1,
      );
    }
  },
};
}
