import { execFileSync, spawn, type ChildProcess } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';

const THIS_DIR = path.dirname(fileURLToPath(import.meta.url));
const BIN_NAME = process.platform === 'win32' ? 'vox-orchestrator-d.exe' : 'vox-orchestrator-d';
const DAEMON_BIN = path.resolve(THIS_DIR, '../../../../../target/debug', BIN_NAME);

export const LIVE_DAEMON_ALLOWED_TOOLS: readonly string[] = [
  'vox_chat_session_create', 'vox_chat_session_append', 'vox_chat_session_rename', 'vox_chat_session_archive', 'vox_chat_message',
  'vox_chat_edit_message_in_place', 'vox_chat_regenerate', 'vox_chat_history', 'vox_chat_preview_context_envelope', 'vox_chat_compact_up_to',
  'vox_chat_compaction_get', 'vox_chat_compaction_set', 'vox_project_capsule_list', 'vox_project_capsule_upsert', 'vox_hopper_submit',
  'vox_hopper_dispatch', 'vox_hopper_rename', 'vox_hopper_reopen', 'vox_hopper_cancel', 'vox_hopper_mark_done', 'vox_hopper_reprioritize',
  'vox_task_status', 'vox_task_complete', 'vox_task_retry', 'vox_task_edit_spec', 'vox_cancel_task', 'vox_subagent_batch_spawn',
  'vox_subagent_control', 'vox_pending_approvals', 'vox_resolve_approval', 'vox_list_approval_allowlist', 'vox_add_approval_allowlist_entry',
  'vox_remove_approval_allowlist_entry', 'vox_gui_run_start', 'vox_gui_run_finish', 'vox_gui_run_cancel', 'vox_gui_run_retry',
  'vox_workflow_list', 'vox_workflow_inspect', 'vox_workflow_signal', 'vox_workflow_drain', 'vox_git_status', 'vox_git_diff',
  'vox_gui_preference_get', 'vox_gui_preference_set', 'vox_orchestrator_status', 'vox_jj_workspace_status', 'vox_scheduler_queue_status',
  'vox_plan_node_upsert', 'vox_plan_node_status', 'vox_plan_node_delete', 'vox_plan_nodes_approve',
  'vox_memory_store',
];

export interface LiveToolCallResponse { success: boolean; is_error: boolean; result: unknown; }

export interface LiveDaemonHandle {
  gatewayUrl: string; bearerToken: string; repoAlpha: string; repoBeta: string; hostRoot: string; voxHome: string; llmUrl: string;
  getLlmCalls(): number;
  callTool(name: string, args?: Record<string, unknown>): Promise<LiveToolCallResponse>;
  restart(): Promise<void>;
  stop(): Promise<void>;
}

export interface LiveDaemonBridgeOptions { gatewayUrl: string; bearerToken: string; defaultView?: string; }

interface ScriptedLlmServer { url: string; getCalls(): number; close(): Promise<void>; }

function getFreePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on('error', reject);
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      if (!addr || typeof addr === 'string') return srv.close(() => reject(new Error('port allocation failed')));
      srv.close((err) => (err ? reject(err) : resolve(addr.port)));
    });
  });
}

function initGitRepo(dir: string, markerFile: string, content: string): void {
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, markerFile), content, 'utf8');
  const git = (args: string[]) => execFileSync('git', ['-C', dir, ...args], { stdio: 'pipe' });
  git(['init']);
  git(['config', 'user.email', 'live-e2e@vox.local']);
  git(['config', 'user.name', 'Vox Live E2E']);
  git(['add', markerFile]);
  git(['commit', '-m', `chore: seed ${markerFile}`]);
}

function startScriptedLlmServer(): Promise<ScriptedLlmServer> {
  let calls = 0;
  const server = http.createServer((req, res) => {
    const reqPath = (req.url ?? '').split('?')[0];
    if (req.method === 'GET' && (reqPath === '/v1/models' || reqPath === '/models')) {
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ object: 'list', data: [{ id: 'scripted-live-model', object: 'model', owned_by: 'test' }] }));
      return;
    }
    if (req.method === 'GET' && reqPath === '/api/tags') {
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ models: [] }));
      return;
    }
    if (req.method !== 'POST' || !['/v1/chat/completions', '/chat/completions', '/api/v1/chat/completions'].includes(reqPath)) {
      res.writeHead(404, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ error: { message: `unexpected route ${req.method} ${reqPath}` } }));
      return;
    }
    const chunks: Buffer[] = [];
    req.on('data', (c: Buffer) => chunks.push(c));
    req.on('end', () => {
      calls += 1;
      let body: Record<string, unknown>;
      try {
        body = JSON.parse(Buffer.concat(chunks).toString('utf8')) as Record<string, unknown>;
      } catch (err) {
        res.writeHead(400, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify({ error: { message: `invalid JSON: ${String(err)}` } }));
        return;
      }
      const messages = Array.isArray(body.messages) ? (body.messages as Array<Record<string, unknown>>) : [];
      const tools = Array.isArray(body.tools) ? (body.tools as Array<Record<string, unknown>>) : [];
      const hasGitStatus = tools.some((t) => (t.function as Record<string, unknown> | undefined)?.name === 'vox_git_status' || t.name === 'vox_git_status');
      let lastUserIdx = -1;
      for (let i = messages.length - 1; i >= 0; i -= 1) {
        if (messages[i]?.role === 'user') { lastUserIdx = i; break; }
      }
      const sawTool = messages.slice(Math.max(0, lastUserIdx)).some((m) => m?.role === 'tool');
      const wantsTool = hasGitStatus && !sawTool;
      const model = typeof body.model === 'string' ? body.model : 'scripted-live-model';
      const replyText = 'Live daemon verified repository status via vox_git_status.';
      const id = `chatcmpl-live-${calls}`;
      if (body.stream === true) {
        const delta = wantsTool
          ? { tool_calls: [{ index: 0, id: `call_git_${calls}`, type: 'function', function: { name: 'vox_git_status', arguments: '{}' } }] }
          : { role: 'assistant', content: replyText };
        res.writeHead(200, { 'Content-Type': 'text/event-stream' });
        res.write(`data: ${JSON.stringify({ id, model, choices: [{ index: 0, delta, finish_reason: null }] })}\n\n`);
        res.write(`data: ${JSON.stringify({ id, model, choices: [{ index: 0, delta: {}, finish_reason: wantsTool ? 'tool_calls' : 'stop' }] })}\n\n`);
        res.end('data: [DONE]\n\n');
        return;
      }
      const message = wantsTool
        ? { role: 'assistant', content: null, tool_calls: [{ id: `call_git_${calls}`, type: 'function', function: { name: 'vox_git_status', arguments: '{}' } }] }
        : { role: 'assistant', content: replyText };
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({
        id, object: 'chat.completion', model,
        choices: [{ index: 0, message, finish_reason: wantsTool ? 'tool_calls' : 'stop' }],
        usage: { prompt_tokens: 16, completion_tokens: 10, total_tokens: 26 },
      }));
    });
  });
  return new Promise((resolve, reject) => {
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      if (!addr || typeof addr === 'string') return server.close(() => reject(new Error('LLM bind failed')));
      resolve({
        url: `http://127.0.0.1:${addr.port}`,
        getCalls: () => calls,
        close: () => new Promise<void>((ok, fail) => server.close((e) => (e ? fail(e) : ok()))),
      });
    });
  });
}

async function waitForHealth(gatewayUrl: string, proc: ChildProcess, logs: string[]): Promise<void> {
  const deadline = Date.now() + 30_000;
  let lastErr = '';
  while (Date.now() < deadline) {
    if (proc.exitCode !== null) {
      throw new Error(`vox-orchestrator-d exited early (code=${proc.exitCode}):\n${logs.slice(-60).join('')}`);
    }
    try {
      const resp = await fetch(`${gatewayUrl}/health`);
      if (resp.status === 200) return;
      lastErr = `HTTP ${resp.status}`;
    } catch (err) {
      lastErr = String(err);
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`Daemon not healthy at ${gatewayUrl}/health (${lastErr}):\n${logs.slice(-60).join('')}`);
}

async function terminateChild(proc: ChildProcess | null): Promise<void> {
  if (!proc || proc.exitCode !== null || proc.killed) return;
  await new Promise<void>((resolve) => {
    const timer = setTimeout(() => { if (proc.exitCode === null) proc.kill('SIGKILL'); }, 5_000);
    proc.once('exit', () => { clearTimeout(timer); resolve(); });
    proc.kill('SIGTERM');
  });
}

export async function startLiveDaemon(): Promise<LiveDaemonHandle> {
  if (!fs.existsSync(DAEMON_BIN)) {
    throw new Error(`Missing compiled daemon binary at ${DAEMON_BIN}. Run: cargo build -p vox-orchestrator-d`);
  }
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'vox-live-daemon-'));
  const voxHome = path.join(root, 'vox-home');
  const hostRoot = path.join(root, 'host');
  const repoAlpha = path.join(hostRoot, 'repo-alpha');
  const repoBeta = path.join(hostRoot, 'repo-beta');
  fs.mkdirSync(path.join(voxHome, 'projects'), { recursive: true });
  fs.mkdirSync(path.join(hostRoot, '.vox'), { recursive: true });
  initGitRepo(repoAlpha, 'alpha-only.txt', 'alpha repository marker\n');
  initGitRepo(repoBeta, 'beta-only.txt', 'beta repository marker\n');

  const llm = await startScriptedLlmServer();
  const [daemonPort, httpPort] = [await getFreePort(), await getFreePort()];
  const bearerToken = crypto.randomBytes(24).toString('hex');
  const daemonToken = crypto.randomBytes(24).toString('hex');
  const gatewayUrl = `http://127.0.0.1:${httpPort}`;

  let child: ChildProcess | null = null;
  let logs: string[] = [];

  const spawnDaemon = async (): Promise<void> => {
    logs = [];
    const env: NodeJS.ProcessEnv = {};
    for (const k of ['PATH', 'TMPDIR', 'TEMP', 'TMP', 'SYSTEMROOT', 'WINDIR', 'LANG', 'LC_ALL', 'USER', 'LOGNAME', 'TERM', 'SHELL']) {
      if (process.env[k] !== undefined) env[k] = process.env[k];
    }
    Object.assign(env, {
      HOME: voxHome,
      VOX_HOME: voxHome,
      VOX_SECRETS_BACKEND: 'env_only',
      VOX_SECRETS_KEYRING: 'off',
      VOX_SECRETS_AUTH_PATH: path.join(root, 'empty-auth.json'),
      VOX_WORKSPACE_JOURNEY_STORE: 'project', VOX_DISABLE_AUTO_KB_REINDEX: '1',
      VOX_ORCHESTRATOR_DAEMON_SOCKET: `127.0.0.1:${daemonPort}`, VOX_ORCHESTRATOR_DAEMON_TOKEN: daemonToken,
      VOX_MCP_HTTP_ENABLED: '1', VOX_MCP_HTTP_HOST: '127.0.0.1', VOX_MCP_HTTP_PORT: String(httpPort),
      VOX_MCP_HTTP_BEARER_TOKEN: bearerToken, VOX_MCP_HTTP_ALLOWED_TOOLS: LIVE_DAEMON_ALLOWED_TOOLS.join(','),
      VOX_MCP_HTTP_RATE_LIMIT_PER_MINUTE: '1000',
      OPENROUTER_BASE_URL: llm.url, OPENROUTER_API_KEY: 'test-scripted-key',
      OLLAMA_URL: llm.url, POPULI_URL: llm.url, VOX_POPULI_LOCAL_OLLAMA_URL: llm.url,
      VOX_SEARCH_WEB_RESEARCH_DISABLED: '1',
    });
    const proc = spawn(DAEMON_BIN, [], { cwd: hostRoot, env, stdio: ['ignore', 'pipe', 'pipe'] });
    const pushLog = (chunk: Buffer) => {
      logs.push(chunk.toString('utf8'));
      if (logs.length > 200) logs.splice(0, logs.length - 200);
    };
    proc.stdout?.on('data', pushLog);
    proc.stderr?.on('data', pushLog);
    child = proc;
    await waitForHealth(gatewayUrl, proc, logs);
  };

  await spawnDaemon();

  return {
    gatewayUrl, bearerToken, repoAlpha, repoBeta, hostRoot, voxHome, llmUrl: llm.url,
    getLlmCalls: () => llm.getCalls(),
    callTool: async (name: string, args: Record<string, unknown> = {}) => {
      const resp = await fetch(`${gatewayUrl}/v1/tools/call`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${bearerToken}` },
        body: JSON.stringify({ name, args }),
      });
      if (!resp.ok) throw new Error(`POST /v1/tools/call (${name}) HTTP ${resp.status}: ${await resp.text()}`);
      return (await resp.json()) as LiveToolCallResponse;
    },
    restart: async () => { await terminateChild(child); child = null; await spawnDaemon(); },
    stop: async () => {
      await terminateChild(child);
      child = null;
      await llm.close();
      if (process.env.VOX_KEEP_LIVE_E2E_TMP !== '1') {
        fs.rmSync(root, { recursive: true, force: true, maxRetries: 8, retryDelay: 150 });
      }
    },
  };
}

export async function installLiveDaemonBridge(
  page: Page,
  { gatewayUrl, bearerToken, defaultView = 'chat' }: LiveDaemonBridgeOptions,
): Promise<void> {
  await page.addInitScript(
    ({ gatewayUrl, bearerToken, defaultView }) => {
      try {
        window.localStorage.setItem('vox_sidebar_mode', JSON.stringify('wide'));
        window.localStorage.setItem('vox_onboarding_dismissed', 'true');
      } catch (err) {
        console.warn('live-daemon localStorage seed skipped', err);
      }
      const w = window as unknown as Record<string, unknown> & {
        __TAURI_CALLS__: Array<{ cmd: string; args: unknown }>;
        __VOX_IPC_ACTIVE_COUNT__: number;
        __TAURI_EVENT_NEXT_ID__: number;
        __TAURI_EVENT_LISTENERS__: Record<string, string[]>;
        __TAURI_EVENT_BY_ID__: Record<number, { event: string; handler: string }>;
        __TAURI_EMIT__: (event: string, payload: unknown) => void;
        __VOX_LIVE_WS__?: WebSocket;
      };
      w.__TAURI_CALLS__ = [];
      w.__VOX_IPC_ACTIVE_COUNT__ = 0;
      w.__TAURI_EVENT_NEXT_ID__ = 0;
      w.__TAURI_EVENT_LISTENERS__ = {};
      w.__TAURI_EVENT_BY_ID__ = {};
      w.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => undefined };
      w.__TAURI_EMIT__ = (event: string, payload: unknown) => {
        for (const id of w.__TAURI_EVENT_LISTENERS__[event] ?? []) {
          const cb = w[id];
          if (typeof cb === 'function') (cb as (ev: unknown) => void)({ event, id: 0, payload });
        }
      };

      const ws = new WebSocket(`${gatewayUrl.replace(/^http/, 'ws')}/v1/ws`);
      w.__VOX_LIVE_WS__ = ws;
      ws.addEventListener('open', () => ws.send(JSON.stringify({ type: 'auth', args: { token: bearerToken } })));
      ws.addEventListener('message', (ev) => {
        if (typeof ev.data !== 'string') return;
        try {
          const frame = JSON.parse(ev.data) as { type?: string; data?: unknown };
          if (frame.type === 'agent_event') w.__TAURI_EMIT__('vox://agent-events', frame.data ?? frame);
        } catch (err) {
          console.warn('live-daemon ws parse error', err);
        }
      });

      const bearer = { Authorization: `Bearer ${bearerToken}` };
      const jsonHeaders = { ...bearer, 'Content-Type': 'application/json' };
      const qs = (params: Record<string, unknown>): string => {
        const sp = new URLSearchParams();
        for (const [k, v] of Object.entries(params)) {
          if (v !== undefined && v !== null && String(v).length > 0) sp.set(k, String(v));
        }
        const s = sp.toString();
        return s ? `?${s}` : '';
      };
      const apiReq = async (method: 'GET' | 'POST', p: string, body?: unknown): Promise<unknown> => {
        const r = await fetch(`${gatewayUrl}${p}`, {
          method,
          headers: method === 'POST' ? jsonHeaders : bearer,
          ...(method === 'POST' ? { body: JSON.stringify(body ?? {}) } : {}),
        });
        if (!r.ok) throw new Error(`${method} ${p} failed: HTTP ${r.status}`);
        const env = (await r.json()) as { data?: unknown; error?: { message?: string } };
        if (env.error) throw new Error(env.error.message ?? `${method} ${p} error`);
        return env.data;
      };
      const callMcp = async (name: string, args: Record<string, unknown> = {}) => {
        const r = await fetch(`${gatewayUrl}/v1/tools/call`, {
          method: 'POST', headers: jsonHeaders, body: JSON.stringify({ name, args }),
        });
        if (!r.ok) throw new Error(`POST /v1/tools/call (${name}) failed: HTTP ${r.status}`);
        const env = (await r.json()) as { is_error?: boolean; result?: unknown };
        return { tool: name, is_error: Boolean(env.is_error), result: env.result };
      };
      const unwrap = (resp: { is_error: boolean; result: unknown }, tool: string): unknown => {
        const r = resp.result;
        if (resp.is_error) {
          throw new Error(typeof r === 'string' ? r : (r && typeof r === 'object' && 'error' in r ? String((r as { error?: unknown }).error) : `${tool} failed`));
        }
        return r && typeof r === 'object' && 'data' in r ? (r as { data: unknown }).data : r;
      };
      const mcpVal = async (tool: string, args: Record<string, unknown>) => unwrap(await callMcp(tool, args), tool);

      w.__TAURI_INTERNALS__ = {
        transformCallback: (cb: (...args: unknown[]) => unknown) => {
          const id = `cb_${Math.random().toString(36).slice(2)}`;
          w[id] = cb;
          return id;
        },
        invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
          w.__VOX_IPC_ACTIVE_COUNT__ += 1;
          w.__TAURI_CALLS__.push({ cmd, args });
          try {
            if (cmd === 'plugin:event|listen') {
              const eventId = (w.__TAURI_EVENT_NEXT_ID__ += 1);
              if (typeof args.event === 'string' && typeof args.handler === 'string') {
                (w.__TAURI_EVENT_LISTENERS__[args.event] ??= []).push(args.handler);
                w.__TAURI_EVENT_BY_ID__[eventId] = { event: args.event, handler: args.handler };
              }
              return eventId;
            }
            if (cmd === 'plugin:event|unlisten') {
              const hit = w.__TAURI_EVENT_BY_ID__[Number(args.eventId)];
              if (hit && w.__TAURI_EVENT_LISTENERS__[hit.event]) {
                w.__TAURI_EVENT_LISTENERS__[hit.event] = w.__TAURI_EVENT_LISTENERS__[hit.event].filter((h) => h !== hit.handler);
                delete w.__TAURI_EVENT_BY_ID__[Number(args.eventId)];
              }
              return null;
            }
            if (cmd === 'invoke_mcp_tool') return callMcp(String(args.tool ?? ''), (args.args as Record<string, unknown>) ?? {});
            if (cmd === 'chat_list_sessions') {
              return apiReq('GET', `/api/v2/chat/sessions${qs({
                limit: args.limit, include_archived: args.includeArchived ?? args.include_archived,
                project_id: args.projectId ?? args.project_id, repository_id: args.repositoryId ?? args.repository_id,
              })}`);
            }
            if (cmd === 'chat_create_session') {
              return mcpVal('vox_chat_session_create', {
                title: args.title, project_id: args.projectId ?? args.project_id, repository_id: args.repositoryId ?? args.repository_id,
              });
            }
            if (cmd === 'chat_get_messages') {
              return apiReq('GET', `/api/v2/chat/sessions/${encodeURIComponent(String(args.sessionId ?? args.session_id ?? ''))}/messages${qs({ limit: args.limit })}`);
            }
            if (cmd === 'chat_turn') return mcpVal('vox_chat_message', (args.input as Record<string, unknown>) ?? args);
            if (cmd === 'hopper_list') return apiReq('GET', '/api/v2/hopper/list');
            if (cmd === 'hopper_submit') {
              return mcpVal('vox_hopper_submit', {
                intent: args.intent, affinity: args.affinity ?? [], session_id: args.sessionId ?? args.session_id,
                priority: args.priority, project_id: args.projectId ?? args.project_id,
                repository_id: args.repositoryId ?? args.repository_id, dispatch_mode: args.dispatchMode ?? args.dispatch_mode,
              });
            }
            if (cmd === 'hopper_dispatch' || cmd === 'hopper_mark_done' || cmd === 'hopper_reopen' || cmd === 'hopper_cancel') {
              return mcpVal(`vox_${cmd}`, { item_id: args.itemId ?? args.item_id });
            }
            if (cmd === 'hopper_reprioritize') return mcpVal('vox_hopper_reprioritize', { item_id: args.itemId ?? args.item_id, priority: args.priority });
            if (cmd === 'hopper_rename') {
              return mcpVal('vox_hopper_rename', {
                item_id: args.itemId ?? args.item_id, intent: args.intent,
                repository_id: args.repositoryId ?? args.repository_id, clear_repository_id: args.clearRepositoryId ?? args.clear_repository_id,
              });
            }
            if (cmd === 'list_gui_runs') return apiReq('GET', `/api/v2/runs/gui${qs({ limit: args.limit, project_id: args.projectId ?? args.project_id, repository_id: args.repositoryId ?? args.repository_id })}`);
            if (cmd === 'get_task_diff') {
              return mcpVal('vox_git_diff', {
                path: args.path ?? undefined,
                task_id: args.taskId ?? args.task_id ?? undefined,
                project_id: args.projectId ?? args.project_id ?? undefined,
                repository_id: args.repositoryId ?? args.repository_id ?? undefined,
              });
            }
            if (cmd === 'get_gui_run') return apiReq('GET', `/api/v2/runs/gui/${encodeURIComponent(String(args.runId ?? args.run_id ?? ''))}`);
            if (cmd === 'activity_query') {
              const f = (args.filter as Record<string, unknown>) ?? args;
              return apiReq('GET', `/api/v2/activity${qs({
                agent_id: f.agent_id, kind: f.kind, session_id: f.session_id, project_id: f.project_id,
                repository_id: f.repository_id, task_id: f.task_id, limit: f.limit, before_id: f.before_id,
              })}`);
            }
            if (cmd === 'get_context_budget') return apiReq('GET', `/api/v2/orchestrator/context-budget${qs({ session_id: args.sessionId ?? args.session_id })}`);
            if (cmd === 'list_orchestrator_tasks') return apiReq('GET', '/api/v2/orchestrator/tasks');
            if (cmd === 'list_subagent_tree') {
              const body = (await apiReq('GET', '/api/v2/orchestrator/subagent-tree')) as { tree?: unknown } | unknown[];
              return Array.isArray(body) ? body : Array.isArray(body?.tree) ? body.tree : [];
            }
            if (cmd === 'cancel_orchestrator_task') return apiReq('POST', '/api/v2/orchestrator/tasks/cancel', { task_id: args.taskId ?? args.task_id });
            if (cmd === 'reorder_orchestrator_task') return apiReq('POST', '/api/v2/orchestrator/tasks/reorder', { task_id: args.taskId ?? args.task_id, priority: args.priority });
            if (cmd === 'list_plan_nodes') {
              const sid = encodeURIComponent(String(args.planSessionId ?? args.plan_session_id ?? ''));
              return apiReq('GET', `/api/v2/plan/sessions/${sid}/nodes${qs({ version: args.planVersion ?? args.plan_version })}`);
            }
            if (cmd === 'get_gui_preference') return mcpVal('vox_gui_preference_get', { key: args.key });
            if (cmd === 'set_gui_preference') { await callMcp('vox_gui_preference_set', { key: args.key, value: args.value }); return null; }
            if (cmd === 'get_session_context_pins') {
              const rawSid = args.sessionId ?? args.session_id;
              const sid = typeof rawSid === 'string' ? rawSid.trim() : '';
              if (!sid) throw new Error('get_session_context_pins requires a non-empty sessionId');
              const raw = await mcpVal('vox_gui_preference_get', { key: `gui.session_context_pins.${sid}` });
              return typeof raw === 'string' && raw.trim() ? JSON.parse(raw) : [];
            }
            if (cmd === 'set_session_context_pins') {
              const rawSid = args.sessionId ?? args.session_id;
              const sid = typeof rawSid === 'string' ? rawSid.trim() : '';
              if (!sid) throw new Error('set_session_context_pins requires a non-empty sessionId');
              const pins = Array.isArray(args.pins) ? args.pins : [];
              await callMcp('vox_gui_preference_set', { key: `gui.session_context_pins.${sid}`, value: JSON.stringify(pins) });
              return pins;
            }
            if (cmd === 'get_model_scoreboard') return apiReq('GET', `/api/v2/models/scoreboard${qs({ window_days: args.windowDays ?? args.window_days })}`);
            if (cmd === 'get_routing_summary_live') return apiReq('GET', '/api/v2/models/routing-summary');
            if (cmd === 'get_routing_health') return apiReq('GET', '/api/v2/models/routing-health');
            if (cmd === 'get_llm_spend') return apiReq('GET', `/api/v2/llm/spend${qs({ session_id: args.sessionId ?? args.session_id })}`);
            if (cmd === 'get_initial_view') return defaultView;
            if (cmd === 'get_build_info') return { display: 'live-daemon', version: '0.7.0' };
            if (cmd === 'axis_backend_status') {
              const r = await fetch(`${gatewayUrl}/v1/profile`, { headers: bearer });
              if (!r.ok) throw new Error(`GET /v1/profile failed: HTTP ${r.status}`);
              const profile = (await r.json()) as { server_version?: string };
              return { mode: 'remote', remoteUrl: gatewayUrl, connected: true, serverVersion: profile.server_version };
            }
            throw new Error(`LiveDaemonBridge: unmapped Tauri command '${cmd}' (defaultView=${defaultView})`);
          } finally {
            w.__VOX_IPC_ACTIVE_COUNT__ = Math.max(0, w.__VOX_IPC_ACTIVE_COUNT__ - 1);
          }
        },
      };
    },
    { gatewayUrl, bearerToken, defaultView },
  );
}
