/**
 * Stateful in-memory Tauri mock for Axis DDD isolation & persistence E2E specs.
 *
 * Backs project capsules, repo bindings, chat sessions, persisted messages
 * (with honest `compaction_audit` and `posture_audit` receipts), context pins,
 * compaction strategy, hopper tasks, approvals, and agent pause/resume state
 * in real in-memory `Map` stores persisted across reloads in `sessionStorage`
 * (per-tab isolation). Rejects invalid inputs with real error messages rather
 * than returning blind `{ ok: true }`.
 */
import type { Page } from '@playwright/test';
import { mockInitScript } from './tauriMockShared';
import { installTauriMock } from './tauriMock';

export interface StatefulAxisMockOptions {
  initialView?: string;
}

/**
 * Self-contained browser-side layer installed on top of `installTauriMock`.
 * Must NOT capture any module-scope identifiers (serialized via `.toString()`).
 */
function installStatefulAxisLayer(): void {
  const STORAGE_KEY = '__vox_stateful_axis_mock_v1__';
  const VALID_STRATEGIES = new Set(['balanced', 'aggressive', 'conservative']);
  const VALID_ACCESS_MODES = new Set(['workspace_isolated', 'read_only']);
  const VALID_TIERS = new Set([
    'foreground_interactive',
    'active_background',
    'scheduled_batch',
  ]);
  const VALID_PRIORITIES = new Set([0, 1, 2]);

  const origInvoke = (window as any).__TAURI_INTERNALS__?.invoke;
  if (typeof origInvoke !== 'function') {
    throw new Error('installStatefulAxisMock requires installTauriMock base invoke');
  }

  const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));

  interface PersistedState {
    nextSessionSeq: number;
    nextMsgSeq: number;
    nextHopperSeq: number;
    capsules: Array<[string, any]>;
    sessions: Array<[string, any]>;
    messages: Array<[string, any[]]>;
    pins: Array<[string, any[]]>;
    strategies: Array<[string, string]>;
    hopper: Array<[string, any]>;
    approvals: Array<[string, any]>;
    agents: Array<[number, any]>;
  }

  const defaultState = (): PersistedState => ({
    nextSessionSeq: 2,
    nextMsgSeq: 2,
    nextHopperSeq: 1,
    capsules: [
      [
        'proj-alpha',
        {
          project_id: 'proj-alpha',
          slug: 'alpha',
          display_name: 'Alpha Platform',
          priority_tier: 'foreground_interactive',
          repo_bindings: [
            {
              repository_id: 'vox-api',
              root_path: '/workspace/vox-api',
              access_mode: 'workspace_isolated',
              integration_bookmark: 'proj/alpha/integration',
              verification_cmd: null,
            },
          ],
          scoped_instructions: 'Alpha capsule instructions.',
          pinned_kb_shards: ['kb:alpha/architecture'],
          protected_bookmarks: ['main', 'proj/alpha/integration'],
          created_at_ms: 1_766_600_000_000,
          archived: false,
        },
      ],
    ],
    sessions: [
      [
        'sess-alpha-1',
        {
          session_id: 'sess-alpha-1',
          title: 'Alpha Main Thread',
          updated_at: '2026-12-30T00:00:00Z',
          message_count: 1,
          conversation_id: 1,
          project_id: 'proj-alpha',
          repository_id: 'vox-api',
          repo_root: '/workspace/vox-api',
          archived: false,
        },
      ],
    ],
    messages: [
      [
        'sess-alpha-1',
        [
          {
            id: 1,
            session_id: 'sess-alpha-1',
            role: 'assistant',
            content: 'Alpha session initialized.',
            created_at: '2026-12-30T00:00:00Z',
            metadata_json: JSON.stringify({
              compaction_audit: {
                compacted: false,
                summarizer_model: null,
                summarizer_fallback: false,
                prefix_stable: true,
                kept_messages: 1,
                total_loaded: 1,
              },
              posture_audit: {
                tier: 'local',
                mode: 'verify',
                strategy: 'balanced',
                oversight_level: 'cautious',
              },
            }),
          },
        ],
      ],
    ],
    pins: [
      [
        'sess-alpha-1',
        [
          {
            id: 'pin-alpha-1',
            label: '@kb:alpha-ssot.md',
            kind: 'kb',
            value: 'alpha-ssot.md',
            scope: 'pinned',
          },
        ],
      ],
    ],
    strategies: [['sess-alpha-1', 'balanced']],
    hopper: [],
    approvals: [
      [
        'AP-STATE-1',
        {
          approval_id: 'AP-STATE-1',
          tool: 'vox_run_shell',
          summary: 'Inspect git status before merge',
          requested_at_ms: Date.now() - 30_000,
          resolved: false,
          outcome: null,
        },
      ],
    ],
    agents: [
      [
        1,
        {
          id: 1,
          codename: 'Aquila',
          paused: false,
          in_progress: true,
          current_phase: 'editing',
          project_id: 'proj-alpha',
          repository_id: 'vox-api',
          session_id: 'sess-alpha-1',
          task_id: null,
        },
      ],
    ],
  });

  const loadState = (): PersistedState => {
    try {
      const raw = window.sessionStorage.getItem(STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (parsed && Array.isArray(parsed.capsules) && Array.isArray(parsed.sessions)) {
          return parsed as PersistedState;
        }
      }
    } catch {
      // fall through to fresh state
    }
    return defaultState();
  };

  const initial = loadState();
  let nextSessionSeq = initial.nextSessionSeq;
  let nextMsgSeq = initial.nextMsgSeq;
  let nextHopperSeq = initial.nextHopperSeq;

  const capsules = new Map<string, any>(initial.capsules);
  const sessions = new Map<string, any>(initial.sessions);
  const messages = new Map<string, any[]>(initial.messages);
  const pins = new Map<string, any[]>(initial.pins);
  const strategies = new Map<string, string>(initial.strategies);
  const hopper = new Map<string, any>(initial.hopper);
  const approvals = new Map<string, any>(initial.approvals);
  const agents = new Map<number, any>(initial.agents);

  const persist = () => {
    try {
      const snapshot: PersistedState = {
        nextSessionSeq,
        nextMsgSeq,
        nextHopperSeq,
        capsules: Array.from(capsules.entries()),
        sessions: Array.from(sessions.entries()),
        messages: Array.from(messages.entries()),
        pins: Array.from(pins.entries()),
        strategies: Array.from(strategies.entries()),
        hopper: Array.from(hopper.entries()),
        approvals: Array.from(approvals.entries()),
        agents: Array.from(agents.entries()),
      };
      window.sessionStorage.setItem(STORAGE_KEY, JSON.stringify(snapshot));
    } catch {
      // ignore storage quota errors in restricted frames
    }
  };

  const requireNonEmpty = (value: unknown, field: string): string => {
    if (typeof value !== 'string' || !value.trim()) {
      throw new Error(`${field} must not be empty`);
    }
    return value.trim();
  };

  const mcpOk = (data: unknown) => ({ is_error: false, result: { success: true, data } });
  const mcpErr = (message: string) => ({ is_error: true, result: { success: false, error: message } });

  const validateCapsule = (raw: any): any => {
    const project_id = requireNonEmpty(raw?.project_id, 'project_id');
    const slug = requireNonEmpty(raw?.slug, 'slug').toLowerCase();
    const display_name = requireNonEmpty(raw?.display_name, 'display_name');
    const priority_tier = String(raw?.priority_tier ?? 'foreground_interactive');
    if (!VALID_TIERS.has(priority_tier)) {
      throw new Error(`Invalid priority_tier: ${priority_tier}`);
    }
    const repoBindings = raw?.repo_bindings;
    if (!Array.isArray(repoBindings) || repoBindings.length < 1) {
      throw new Error('Cannot save a project capsule with zero repository bindings.');
    }
    const seenRepos = new Set<string>();
    const normalizedBindings = repoBindings.map((b: any) => {
      const repository_id = requireNonEmpty(b?.repository_id, 'repository_id');
      if (seenRepos.has(repository_id)) {
        throw new Error(`Duplicate repository binding: ${repository_id}`);
      }
      seenRepos.add(repository_id);
      const root_path = requireNonEmpty(b?.root_path, 'root_path');
      const integration_bookmark = requireNonEmpty(
        b?.integration_bookmark,
        'integration_bookmark',
      );
      const access_mode = String(b?.access_mode ?? 'workspace_isolated');
      if (!VALID_ACCESS_MODES.has(access_mode)) {
        throw new Error(`Invalid access_mode: ${access_mode}`);
      }
      return {
        repository_id,
        root_path,
        access_mode,
        integration_bookmark,
        verification_cmd: b?.verification_cmd ?? null,
      };
    });
    for (const existing of capsules.values()) {
      if (existing.slug === slug && existing.project_id !== project_id) {
        throw new Error(`A project with slug "${slug}" already exists.`);
      }
    }
    return {
      project_id,
      slug,
      display_name,
      priority_tier,
      repo_bindings: normalizedBindings,
      scoped_instructions: typeof raw?.scoped_instructions === 'string' ? raw.scoped_instructions : '',
      pinned_kb_shards: Array.isArray(raw?.pinned_kb_shards)
        ? raw.pinned_kb_shards.filter((s: unknown) => typeof s === 'string' && s.trim())
        : [],
      protected_bookmarks: Array.isArray(raw?.protected_bookmarks)
        ? raw.protected_bookmarks
        : ['main'],
      created_at_ms: typeof raw?.created_at_ms === 'number' ? raw.created_at_ms : Date.now(),
      archived: Boolean(raw?.archived),
    };
  };

  const computeUsedTokens = (sessionId: string): number => {
    const rows = messages.get(sessionId) ?? [];
    let chars = 0;
    for (const r of rows) {
      chars += String(r?.content ?? '').length;
    }
    return Math.ceil(chars / 4);
  };

  const handleMcp = (tool: string, targs: any) => {
    if (tool === 'vox_project_capsule_list') {
      return mcpOk(Array.from(capsules.values()).map(clone));
    }
    if (tool === 'vox_project_capsule_upsert') {
      try {
        const validated = validateCapsule(targs);
        capsules.set(validated.project_id, validated);
        persist();
        return mcpOk(clone(validated));
      } catch (err) {
        return mcpErr(err instanceof Error ? err.message : String(err));
      }
    }
    if (tool === 'vox_jj_workspace_status') {
      const pid = typeof targs?.project_id === 'string' ? targs.project_id.trim() : '';
      const targetCapsules = pid
        ? [capsules.get(pid)].filter(Boolean)
        : Array.from(capsules.values());
      const slots: any[] = [];
      for (const cap of targetCapsules) {
        for (const repo of cap.repo_bindings) {
          slots.push({
            project_id: cap.project_id,
            repository_id: repo.repository_id,
            workspace_name: `ws-${cap.slug}-${repo.repository_id}`,
            agent_slot: 's1',
            change_id: `${cap.slug.slice(0, 4)}chng`,
            commit_id: 'a1b2c3d4',
            op_id: `op-${cap.slug}-${repo.repository_id}`,
            freshness: 'fresh',
            conflict_count: 0,
            preview_port: null,
            target_slot: null,
            dag_nodes: [],
          });
        }
      }
      return mcpOk(slots);
    }
    if (tool === 'vox_pending_approvals' || tool.includes('pending_approval')) {
      const pending = Array.from(approvals.values())
        .filter((a) => !a.resolved)
        .map(({ resolved: _r, ...rest }) => clone(rest));
      return mcpOk({ approvals: pending });
    }
    if (tool === 'vox_resolve_approval' || tool.includes('resolve_approval')) {
      const id = typeof targs?.approval_id === 'string' ? targs.approval_id.trim() : '';
      if (!id) return mcpErr('approval_id must not be empty');
      const hit = approvals.get(id);
      if (!hit) return mcpErr(`Approval "${id}" not found`);
      if (hit.resolved) return mcpErr(`Approval "${id}" is already resolved`);
      const rawOutcome = targs?.outcome ?? targs?.decision;
      const outcome = typeof rawOutcome === 'string' && rawOutcome.trim()
        ? rawOutcome.trim()
        : targs?.approved === false
          ? 'rejected'
          : 'approved';
      hit.resolved = true;
      hit.outcome = outcome;
      persist();
      return mcpOk({ approval_id: id, resolved: true, outcome });
    }
    return undefined;
  };

  (window as any).__STATEFUL_AXIS_MOCK__ = {
    reset() {
      try {
        window.sessionStorage.removeItem(STORAGE_KEY);
      } catch {
        // ignore
      }
      const fresh = defaultState();
      nextSessionSeq = fresh.nextSessionSeq;
      nextMsgSeq = fresh.nextMsgSeq;
      nextHopperSeq = fresh.nextHopperSeq;
      capsules.clear();
      fresh.capsules.forEach(([k, v]) => capsules.set(k, v));
      sessions.clear();
      fresh.sessions.forEach(([k, v]) => sessions.set(k, v));
      messages.clear();
      fresh.messages.forEach(([k, v]) => messages.set(k, v));
      pins.clear();
      fresh.pins.forEach(([k, v]) => pins.set(k, v));
      strategies.clear();
      fresh.strategies.forEach(([k, v]) => strategies.set(k, v));
      hopper.clear();
      fresh.hopper.forEach(([k, v]) => hopper.set(k, v));
      approvals.clear();
      fresh.approvals.forEach(([k, v]) => approvals.set(k, v));
      agents.clear();
      fresh.agents.forEach(([k, v]) => agents.set(k, v));
    },
    snapshot() {
      return {
        capsules: Array.from(capsules.values()).map(clone),
        sessions: Array.from(sessions.values()).map(clone),
        messages: Object.fromEntries(Array.from(messages.entries()).map(([k, v]) => [k, clone(v)])),
        pins: Object.fromEntries(Array.from(pins.entries()).map(([k, v]) => [k, clone(v)])),
        strategies: Object.fromEntries(strategies.entries()),
        hopper: Array.from(hopper.values()).map(clone),
        approvals: Array.from(approvals.values()).map(clone),
        agents: Array.from(agents.values()).map(clone),
      };
    },
  };

  const buildOrchestratorStatus = () => {
    const list = Array.from(agents.values()).map(clone);
    return {
      agent_count: list.length,
      total_queued: 0,
      total_in_progress: list.filter((a) => !a.paused && a.in_progress).length,
      total_completed: 0,
      total_doubted: 0,
      total_weighted_load: 0,
      predicted_load: 0,
      agents: list,
      recent_events: [],
      alerts: [],
      peers: [],
      total_cost: 0,
      budget_cap: 0,
      mesh_throughput: 0,
      total_vram_gb: 0,
      file_locks: [
        {
          repository_id: 'vox-api',
          path: 'src/lib.rs',
          agent_id: 1,
        },
      ],
      resource_locks: [
        {
          resource_id: 'db://alpha/session',
          holder: 'Aquila',
        },
      ],
      transport_mode: 'local_daemon',
    };
  };

  const encodeMsgpack = (root: unknown): Uint8Array => {
    const bytes: number[] = [];
    const textEncoder = new TextEncoder();
    const pushU16 = (v: number) => bytes.push((v >>> 8) & 0xff, v & 0xff);
    const pushU32 = (v: number) =>
      bytes.push((v >>> 24) & 0xff, (v >>> 16) & 0xff, (v >>> 8) & 0xff, v & 0xff);
    const write = (val: unknown) => {
      if (val === null || val === undefined) {
        bytes.push(0xc0);
        return;
      }
      if (typeof val === 'boolean') {
        bytes.push(val ? 0xc3 : 0xc2);
        return;
      }
      if (typeof val === 'number') {
        if (!Number.isFinite(val)) {
          bytes.push(0xc0);
          return;
        }
        if (Number.isInteger(val) && val >= 0 && val <= 0xffffffff) {
          if (val <= 0x7f) bytes.push(val);
          else if (val <= 0xff) bytes.push(0xcc, val);
          else if (val <= 0xffff) {
            bytes.push(0xcd);
            pushU16(val);
          } else {
            bytes.push(0xce);
            pushU32(val);
          }
          return;
        }
        if (Number.isInteger(val) && val < 0 && val >= -0x80000000) {
          if (val >= -32) bytes.push(val & 0xff);
          else if (val >= -128) bytes.push(0xd0, val & 0xff);
          else if (val >= -32768) {
            bytes.push(0xd1);
            pushU16(val & 0xffff);
          } else {
            bytes.push(0xd2);
            pushU32(val >>> 0);
          }
          return;
        }
        const buf = new ArrayBuffer(8);
        new DataView(buf).setFloat64(0, val, false);
        bytes.push(0xcb, ...new Uint8Array(buf));
        return;
      }
      if (typeof val === 'string') {
        const enc = textEncoder.encode(val);
        const len = enc.length;
        if (len <= 31) bytes.push(0xa0 | len);
        else if (len <= 0xff) bytes.push(0xd9, len);
        else if (len <= 0xffff) {
          bytes.push(0xda);
          pushU16(len);
        } else {
          bytes.push(0xdb);
          pushU32(len);
        }
        for (let i = 0; i < len; i += 1) bytes.push(enc[i]!);
        return;
      }
      if (Array.isArray(val)) {
        const len = val.length;
        if (len <= 15) bytes.push(0x90 | len);
        else if (len <= 0xffff) {
          bytes.push(0xdc);
          pushU16(len);
        } else {
          bytes.push(0xdd);
          pushU32(len);
        }
        for (let i = 0; i < len; i += 1) write(val[i]);
        return;
      }
      if (typeof val === 'object') {
        const entries = Object.entries(val as Record<string, unknown>).filter(
          ([, v]) => v !== undefined,
        );
        const len = entries.length;
        if (len <= 15) bytes.push(0x80 | len);
        else if (len <= 0xffff) {
          bytes.push(0xde);
          pushU16(len);
        } else {
          bytes.push(0xdf);
          pushU32(len);
        }
        for (const [k, v] of entries) {
          write(k);
          write(v);
        }
        return;
      }
      bytes.push(0xc0);
    };
    write(root);
    return new Uint8Array(bytes);
  };

  (window as any).__TAURI_INTERNALS__.invoke = async (cmd: string, args: any = {}) => {
    if (cmd === 'invoke_mcp_tool') {
      const handled = handleMcp(String(args?.tool ?? ''), args?.args ?? {});
      if (handled !== undefined) return handled;
      return origInvoke(cmd, args);
    }

    switch (cmd) {
      case 'get_orchestrator_status_bin': {
        return encodeMsgpack(buildOrchestratorStatus());
      }
      case 'get_orchestrator_status': {
        return buildOrchestratorStatus();
      }
      case 'pause_orchestrator_agent':
      case 'pause_agent': {
        const agentId = Number(args?.agentId ?? args?.agent_id);
        const agent = agents.get(agentId);
        if (!agent) throw new Error(`Agent ${agentId} not found`);
        agent.paused = true;
        agent.in_progress = false;
        agent.current_phase = 'paused';
        persist();
        return clone(agent);
      }
      case 'resume_orchestrator_agent':
      case 'resume_agent': {
        const agentId = Number(args?.agentId ?? args?.agent_id);
        const agent = agents.get(agentId);
        if (!agent) throw new Error(`Agent ${agentId} not found`);
        agent.paused = false;
        agent.in_progress = true;
        agent.current_phase = 'editing';
        persist();
        return clone(agent);
      }

      case 'chat_list_sessions': {
        const includeArchived = Boolean(args?.includeArchived ?? args?.include_archived);
        const projectId = typeof (args?.projectId ?? args?.project_id) === 'string'
          ? String(args?.projectId ?? args?.project_id).trim()
          : '';
        const repositoryId = typeof (args?.repositoryId ?? args?.repository_id) === 'string'
          ? String(args?.repositoryId ?? args?.repository_id).trim()
          : '';
        return Array.from(sessions.values())
          .filter((s) => (includeArchived ? true : !s.archived))
          .filter((s) => (projectId ? s.project_id === projectId : true))
          .filter((s) => (repositoryId ? s.repository_id === repositoryId : true))
          .map(clone);
      }
      case 'chat_create_session': {
        const sessionId = `sess-${nextSessionSeq++}`;
        const title = typeof args?.title === 'string' && args.title.trim() ? args.title.trim() : 'Chat';
        const session = {
          session_id: sessionId,
          title,
          updated_at: new Date().toISOString(),
          message_count: 0,
          conversation_id: nextSessionSeq,
          project_id: args?.projectId ?? args?.project_id ?? null,
          repository_id: args?.repositoryId ?? args?.repository_id ?? null,
          repo_root: args?.repoRoot ?? args?.repo_root ?? null,
          archived: false,
        };
        sessions.set(sessionId, session);
        messages.set(sessionId, []);
        pins.set(sessionId, []);
        strategies.set(sessionId, 'balanced');
        persist();
        return clone(session);
      }
      case 'chat_rename_session': {
        const sid = requireNonEmpty(args?.sessionId ?? args?.session_id, 'sessionId');
        const title = requireNonEmpty(args?.title, 'title');
        const hit = sessions.get(sid);
        if (!hit) throw new Error(`Chat session "${sid}" not found`);
        hit.title = title;
        hit.updated_at = new Date().toISOString();
        persist();
        return clone(hit);
      }
      case 'chat_archive_session': {
        const sid = requireNonEmpty(args?.sessionId ?? args?.session_id, 'sessionId');
        const hit = sessions.get(sid);
        if (!hit) throw new Error(`Chat session "${sid}" not found`);
        hit.archived = true;
        persist();
        return null;
      }
      case 'chat_unarchive_session': {
        const sid = requireNonEmpty(args?.sessionId ?? args?.session_id, 'sessionId');
        const hit = sessions.get(sid);
        if (!hit) throw new Error(`Chat session "${sid}" not found`);
        hit.archived = false;
        persist();
        return null;
      }
      case 'chat_get_messages': {
        const sid = requireNonEmpty(args?.sessionId ?? args?.session_id, 'sessionId');
        return (messages.get(sid) ?? []).map((row) => {
          const copy = clone(row);
          if (typeof copy?.metadata_json === 'string' && copy.metadata_json.trim()) {
            try {
              const parsed = JSON.parse(copy.metadata_json);
              if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
                if (copy.compaction_audit === undefined && parsed.compaction_audit !== undefined) {
                  copy.compaction_audit = parsed.compaction_audit;
                }
                if (copy.posture_audit === undefined && parsed.posture_audit !== undefined) {
                  copy.posture_audit = parsed.posture_audit;
                }
              }
            } catch {
              // ignore malformed metadata_json
            }
          }
          return copy;
        });
      }
      case 'chat_append_message': {
        const input = args?.input ?? args;
        const sid = requireNonEmpty(input?.session_id ?? input?.sessionId, 'session_id');
        if (!sessions.has(sid)) {
          throw new Error(`Chat session "${sid}" does not exist`);
        }
        const role = requireNonEmpty(input?.role, 'role');
        const content = typeof input?.content === 'string' ? input.content : '';
        const id = nextMsgSeq++;
        const row = {
          id,
          session_id: sid,
          role,
          content,
          created_at: new Date().toISOString(),
          metadata_json: input?.metadata_json ?? null,
        };
        const list = messages.get(sid) ?? [];
        list.push(row);
        messages.set(sid, list);
        const sess = sessions.get(sid);
        if (sess) {
          sess.message_count = list.length;
          sess.updated_at = row.created_at;
        }
        persist();
        return id;
      }
      case 'chat_turn': {
        const input = args?.input ?? args;
        const sid = requireNonEmpty(
          input?.chat_session_id ?? input?.session_id,
          'session_id',
        );
        if (!sessions.has(sid)) {
          throw new Error(`Chat session "${sid}" does not exist`);
        }
        const prompt = requireNonEmpty(input?.prompt, 'prompt');
        const strategy = strategies.get(sid) ?? 'balanced';
        const list = messages.get(sid) ?? [];
        const userId = nextMsgSeq++;
        const userRow = {
          id: userId,
          session_id: sid,
          role: 'user',
          content: prompt,
          created_at: new Date().toISOString(),
          metadata_json: null,
        };
        const compaction_audit = {
          compacted: list.length > 6,
          summarizer_model: list.length > 6 ? 'local/qwen3-4b' : null,
          summarizer_fallback: false,
          prefix_stable: true,
          strategy,
          budget_tokens: 8000,
          head_anchor_preserved: true,
          kept_messages: Math.min(list.length + 2, 10),
          total_loaded: list.length + 2,
        };
        const posture_audit = {
          tier: 'local',
          mode: 'verify',
          strategy,
          oversight_level: 'cautious',
        };
        const asstId = nextMsgSeq++;
        const replyText = `Recorded turn for ${sid}: ${prompt}`;
        const asstRow = {
          id: asstId,
          session_id: sid,
          role: 'assistant',
          content: replyText,
          created_at: new Date().toISOString(),
          metadata_json: JSON.stringify({ compaction_audit, posture_audit }),
        };
        list.push(userRow, asstRow);
        messages.set(sid, list);
        const sess = sessions.get(sid);
        if (sess) {
          sess.message_count = list.length;
          sess.updated_at = asstRow.created_at;
        }
        persist();
        return {
          mode: 'sync',
          reply: replyText,
          model_used: 'local/qwen3-4b',
          latency_ms: 42,
          compaction_audit,
          posture_audit,
          events: [],
        };
      }

      case 'get_session_context_pins': {
        const sid = typeof (args?.sessionId ?? args?.session_id) === 'string'
          ? String(args?.sessionId ?? args?.session_id).trim()
          : '';
        if (!sid) return [];
        return clone(pins.get(sid) ?? []);
      }
      case 'set_session_context_pins': {
        const sid = requireNonEmpty(args?.sessionId ?? args?.session_id, 'sessionId');
        if (!Array.isArray(args?.pins)) {
          throw new Error('pins must be an array');
        }
        const validated = args.pins.map((p: any) => ({
          ...p,
          id: requireNonEmpty(p?.id, 'pin.id'),
          label: requireNonEmpty(p?.label, 'pin.label'),
        }));
        pins.set(sid, validated);
        persist();
        return clone(validated);
      }

      case 'get_context_budget': {
        const sid = typeof (args?.sessionId ?? args?.session_id) === 'string'
          ? String(args?.sessionId ?? args?.session_id).trim()
          : '';
        const strategy = (sid && strategies.get(sid)) || 'balanced';
        return {
          max_context_tokens: 128_000,
          reserved_tokens: 8_000,
          threshold_tokens: 102_400,
          usable_tokens: 120_000,
          strategy,
          used_tokens: sid ? computeUsedTokens(sid) : 0,
        };
      }
      case 'set_context_budget_strategy': {
        const sid = requireNonEmpty(args?.sessionId ?? args?.session_id, 'sessionId');
        const next = requireNonEmpty(args?.strategy, 'strategy').toLowerCase();
        if (!VALID_STRATEGIES.has(next)) {
          throw new Error(`Invalid compaction strategy: ${next}`);
        }
        strategies.set(sid, next);
        persist();
        return {
          max_context_tokens: 128_000,
          reserved_tokens: 8_000,
          threshold_tokens: 102_400,
          usable_tokens: 120_000,
          strategy: next,
          used_tokens: computeUsedTokens(sid),
        };
      }

      case 'hopper_list': {
        return Array.from(hopper.values()).map(clone);
      }
      case 'hopper_submit': {
        const intent = requireNonEmpty(args?.intent, 'intent');
        const priority = args?.priority == null ? 1 : Number(args.priority);
        if (!VALID_PRIORITIES.has(priority)) {
          throw new Error(`Invalid task priority: ${priority}`);
        }
        const n = nextHopperSeq++;
        const itemId = `hop-${n}`;
        const sessionId = typeof args?.sessionId === 'string' && args.sessionId.trim()
          ? args.sessionId.trim()
          : null;
        const item = {
          item_id: itemId,
          intent,
          priority,
          state: 'inbox',
          task_id: 9000 + n,
          session_id: sessionId,
          agent_id: null,
          remote_node: null,
          project_id: sessionId ? (sessions.get(sessionId)?.project_id ?? null) : null,
          repository_id: sessionId ? (sessions.get(sessionId)?.repository_id ?? null) : null,
          orch_task_id: null,
        };
        hopper.set(itemId, item);
        persist();
        return clone(item);
      }
      case 'hopper_rename': {
        const itemId = requireNonEmpty(args?.itemId, 'itemId');
        const intent = requireNonEmpty(args?.intent, 'intent');
        const hit = hopper.get(itemId);
        if (!hit) throw new Error(`Hopper task "${itemId}" not found`);
        hit.intent = intent;
        persist();
        return clone(hit);
      }
      case 'hopper_mark_done': {
        const itemId = requireNonEmpty(args?.itemId, 'itemId');
        const hit = hopper.get(itemId);
        if (!hit) throw new Error(`Hopper task "${itemId}" not found`);
        hit.state = 'done';
        persist();
        return clone(hit);
      }
      case 'hopper_reopen': {
        const itemId = requireNonEmpty(args?.itemId, 'itemId');
        const hit = hopper.get(itemId);
        if (!hit) throw new Error(`Hopper task "${itemId}" not found`);
        hit.state = 'inbox';
        persist();
        return clone(hit);
      }
      case 'hopper_reprioritize': {
        const itemId = requireNonEmpty(args?.itemId, 'itemId');
        const priority = Number(args?.priority);
        if (!VALID_PRIORITIES.has(priority)) {
          throw new Error(`Invalid task priority: ${priority}`);
        }
        const hit = hopper.get(itemId);
        if (!hit) throw new Error(`Hopper task "${itemId}" not found`);
        hit.priority = priority;
        persist();
        return clone(hit);
      }
      case 'hopper_cancel': {
        const itemId = requireNonEmpty(args?.itemId, 'itemId');
        const hit = hopper.get(itemId);
        if (!hit) throw new Error(`Hopper task "${itemId}" not found`);
        hit.state = 'cancelled';
        persist();
        return clone(hit);
      }

      default:
        return origInvoke(cmd, args);
    }
  };
}

/**
 * Install the stateful Axis Tauri mock on a Playwright `Page`.
 * Composes `installTauriMock` (shell chrome/bootstrap) with real in-memory
 * `Map` stores persisted in `sessionStorage` so reload & isolation tests prove
 * real CRUD semantics and validation errors.
 */
export async function installStatefulAxisMock(
  page: Page,
  options: StatefulAxisMockOptions = {},
): Promise<void> {
  const initialView = options.initialView ?? 'chat';
  const baseScript = mockInitScript(installTauriMock, initialView);
  const content = `${baseScript}\n(${installStatefulAxisLayer.toString()})();`;
  await page.addInitScript({ content });
}
