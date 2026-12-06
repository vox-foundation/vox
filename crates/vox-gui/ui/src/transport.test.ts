import { describe, it, expect, vi, beforeEach } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import { invoke } from '@tauri-apps/api/core';
import { voxTransport, feedbackList, feedbackResolve } from './transport';

const mockInvoke = invoke as ReturnType<typeof vi.fn>;

describe('VoxTransport new methods', () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it('logFrontend calls log_frontend with level + message', async () => {
    mockInvoke.mockResolvedValue(undefined);
    await voxTransport.logFrontend('warn', 'test warning');
    expect(mockInvoke).toHaveBeenCalledWith('log_frontend', { level: 'warn', message: 'test warning' });
  });

  it('getGuiPreference returns null when backend returns null', async () => {
    mockInvoke.mockResolvedValue(null);
    const result = await voxTransport.getGuiPreference('dock-layout');
    expect(mockInvoke).toHaveBeenCalledWith('get_gui_preference', { key: 'dock-layout' });
    expect(result).toBeNull();
  });

  it('getGuiPreference returns string value', async () => {
    mockInvoke.mockResolvedValue('{"collapsed":false}');
    const result = await voxTransport.getGuiPreference('dock-layout');
    expect(result).toBe('{"collapsed":false}');
  });

  it('setGuiPreference calls set_gui_preference', async () => {
    mockInvoke.mockResolvedValue(undefined);
    await voxTransport.setGuiPreference('dock-layout', '{"collapsed":true}');
    expect(mockInvoke).toHaveBeenCalledWith('set_gui_preference', { key: 'dock-layout', value: '{"collapsed":true}' });
  });

  it('invokeMcpTool forwards tool name and args', async () => {
    mockInvoke.mockResolvedValue({ is_error: false, result: { ok: true } });
    const result = await voxTransport.invokeMcpTool('vox_skill_list', {});
    expect(mockInvoke).toHaveBeenCalledWith('invoke_mcp_tool', {
      tool: 'vox_skill_list',
      args: {},
      permissionMode: null,
    });
    expect(result).toEqual({ is_error: false, result: { ok: true } });
  });

  it('openLocator forwards the locator object and returns the outcome', async () => {
    mockInvoke.mockResolvedValue({ action: 'opened' });
    const locator = { kind: 'file' as const, value: 'src/main.rs' };
    const outcome = await voxTransport.openLocator(locator);
    expect(mockInvoke).toHaveBeenCalledWith('open_locator', { locator });
    expect(outcome).toEqual({ action: 'opened' });
  });

  it('openLocator passes a web locator through unchanged', async () => {
    mockInvoke.mockResolvedValue({ action: 'spawned' });
    const locator = { kind: 'web' as const, value: 'https://example.test' };
    await voxTransport.openLocator(locator);
    expect(mockInvoke).toHaveBeenCalledWith('open_locator', { locator });
  });

  it('voxDocsIndex calls vox_docs_index', async () => {
    mockInvoke.mockResolvedValue([]);
    await voxTransport.voxDocsIndex();
    expect(mockInvoke).toHaveBeenCalledWith('vox_docs_index');
  });

  it('readDocMarkdown calls read_doc_markdown with path', async () => {
    mockInvoke.mockResolvedValue('# Title\n\nBody text');
    const result = await voxTransport.readDocMarkdown('docs/src/reference/cli.md');
    expect(mockInvoke).toHaveBeenCalledWith('read_doc_markdown', {
      path: 'docs/src/reference/cli.md',
    });
    expect(result).toBe('# Title\n\nBody text');
  });

  it('voxSearchQuery calls vox_search_query with scope', async () => {
    mockInvoke.mockResolvedValue({ hits: [], total: 0 });
    await voxTransport.voxSearchQuery('foo', 10, ['repo']);
    expect(mockInvoke).toHaveBeenCalledWith('vox_search_query', {
      query: 'foo',
      limit: 10,
      scope: ['repo'],
    });
  });

  it('getOrchestratorStatusBin calls get_orchestrator_status_bin', async () => {
    const bytes = new Uint8Array([0x80]);
    mockInvoke.mockResolvedValue(bytes);
    const result = await voxTransport.getOrchestratorStatusBin();
    expect(mockInvoke).toHaveBeenCalledWith('get_orchestrator_status_bin');
    expect(result).toBe(bytes);
  });

  it('listPolicies calls policy_list and maps id to name', async () => {
    mockInvoke.mockResolvedValue([
      { id: 'fmt.rust', title: 'Rust formatting', domain: 'format', group: 'Formatting' },
      { id: 'lint.clippy', title: 'Clippy', domain: 'lint', group: 'Lint' },
    ]);
    const result = await voxTransport.listPolicies();
    expect(mockInvoke).toHaveBeenCalledWith('policy_list', { domain: null, group: null });
    expect(result).toEqual([
      { name: 'fmt.rust' },
      { name: 'lint.clippy' },
    ]);
  });

  it('listPolicies returns empty array when backend returns non-array', async () => {
    mockInvoke.mockResolvedValue(null);
    const result = await voxTransport.listPolicies();
    expect(result).toEqual([]);
  });

  it('getActiveAccount calls get_active_account', async () => {
    mockInvoke.mockResolvedValue({
      id: 'acc_1',
      provider: 'local_offline',
      display_name: 'Alice',
      in_place_db: true,
      has_session: false,
      session_status: 'local_offline',
      active: true,
      db_path: '/tmp/vox.db',
    });
    const result = await voxTransport.getActiveAccount();
    expect(mockInvoke).toHaveBeenCalledWith('get_active_account');
    expect(result.display_name).toBe('Alice');
  });

  it('startOAuthSignIn and listAuthProviders call Tauri OAuth commands', async () => {
    mockInvoke.mockResolvedValueOnce([{ id: 'google', display_name: 'Google', configured: true, supports_device_flow: false }]);
    const providers = await voxTransport.listAuthProviders();
    expect(mockInvoke).toHaveBeenCalledWith('list_auth_providers');
    expect(providers[0].id).toBe('google');

    mockInvoke.mockResolvedValueOnce({
      id: 'acc_google_1',
      provider: 'google',
      display_name: 'Ada',
      in_place_db: false,
      has_session: true,
      session_status: 'active',
      active: true,
      db_path: '/tmp/accounts/acc_google_1/vox.db',
    });
    const acc = await voxTransport.startOAuthSignIn('google');
    expect(mockInvoke).toHaveBeenCalledWith('start_oauth_sign_in', { provider: 'google' });
    expect(acc.provider).toBe('google');

    mockInvoke.mockResolvedValueOnce({ challenge_id: 'chal_1', delivery: 'otp', expires_in_secs: 300 });
    const chal = await voxTransport.startEmailOtp('ada@example.com');
    expect(mockInvoke).toHaveBeenCalledWith('start_email_otp', { email: 'ada@example.com' });
    expect(chal.challenge_id).toBe('chal_1');

    mockInvoke.mockResolvedValueOnce({
      id: 'acc_email_1',
      provider: 'email_relay',
      display_name: 'ada',
      in_place_db: false,
      has_session: true,
      session_status: 'active',
      active: true,
      db_path: '/tmp/accounts/acc_email_1/vox.db',
    });
    const verified = await voxTransport.verifyEmailOtp('chal_1', '123456');
    expect(mockInvoke).toHaveBeenCalledWith('verify_email_otp', { challengeId: 'chal_1', code: '123456' });
    expect(verified.provider).toBe('email_relay');
  });

  it('calls unified account telemetry commands', async () => {
    mockInvoke.mockResolvedValueOnce({
      consent_state: 'granted',
      remote_allowed: true,
      account_id: 'acc_1',
      account_display_name: 'Ada',
      attribution_enabled: true,
      telemetry_subject_id: 'tsub_0123456789abcdef0123456789abcdef',
      pending_spool_count: 1,
    });
    const st = await voxTransport.setAccountTelemetryOptIn(true);
    expect(mockInvoke).toHaveBeenCalledWith('set_account_telemetry_opt_in', { enabled: true });
    expect(st.attribution_enabled).toBe(true);

    mockInvoke.mockResolvedValueOnce({
      pending_count: 1,
      account_subject_id: 'tsub_0123456789abcdef0123456789abcdef',
      consent_state: 'granted',
      payload: { records: [] },
    });
    const prev = await voxTransport.previewTelemetrySpool(20);
    expect(mockInvoke).toHaveBeenCalledWith('preview_telemetry_spool', { limit: 20 });
    expect(prev.pending_count).toBe(1);
  });

  it('getLlmSpend calls get_llm_spend with empty session scope', async () => {
    mockInvoke.mockResolvedValue({
      sessionUsd: 0.1,
      dayUsd: 0.5,
      totalUsd: 3.25,
      dailyBudgetUsd: 10,
      perSessionBudgetUsd: 2,
    });
    const result = await voxTransport.getLlmSpend();
    expect(mockInvoke).toHaveBeenCalledWith('get_llm_spend', {});
    expect(result.totalUsd).toBe(3.25);
  });

  it('getGamifySettings calls get_gamify_settings', async () => {
    mockInvoke.mockResolvedValue({ enabled: false, mode: 'serious' });
    const result = await voxTransport.getGamifySettings();
    expect(mockInvoke).toHaveBeenCalledWith('get_gamify_settings');
    expect(result).toEqual({ enabled: false, mode: 'serious' });
  });

  it('recordGuiEvent calls record_gui_event with hook + metadata', async () => {
    mockInvoke.mockResolvedValue({
      xpGranted: 5,
      lumensGranted: 0,
      achievementTitle: 'XP',
    });
    const result = await voxTransport.recordGuiEvent('chat_message_sent', { session_id: 's1' });
    expect(mockInvoke).toHaveBeenCalledWith('record_gui_event', {
      eventType: 'chat_message_sent',
      metadata: { session_id: 's1' },
    });
    expect(result).toEqual({
      xpGranted: 5,
      lumensGranted: 0,
      achievementTitle: 'XP',
    });
  });

  it('recordGuiEvent passes null metadata when omitted', async () => {
    mockInvoke.mockResolvedValue({
      xpGranted: 0,
      lumensGranted: 0,
      achievementTitle: null,
    });
    await voxTransport.recordGuiEvent('palette_navigation');
    expect(mockInvoke).toHaveBeenCalledWith('record_gui_event', {
      eventType: 'palette_navigation',
      metadata: null,
    });
  });

  it('listOrchestratorTasks calls list_orchestrator_tasks', async () => {
    mockInvoke.mockResolvedValue([
      {
        id: 1,
        description: 'Ship feature',
        priority: 'normal',
        lifecycle: 'queued',
        agent_id: null,
        session_id: 'sess-1',
        estimated_complexity: 2,
        depends_on: [],
        write_files: [],
        remote_node: null,
      },
    ]);
    const result = await voxTransport.listOrchestratorTasks();
    expect(mockInvoke).toHaveBeenCalledWith('list_orchestrator_tasks');
    expect(result).toHaveLength(1);
    expect(result[0]?.description).toBe('Ship feature');
  });

  // Root-cause regression test: `invoke_mcp_tool` (crates/vox-gui/src/commands/mcp.rs)
  // is a Tauri command returning `Result<Value, String>` — Tauri's IPC delivers this
  // to JS as an already-deserialized object `{ tool, is_error, result }`, never a JSON
  // string. feedbackList/feedbackResolve used to call `JSON.parse(res)` on that object,
  // which JS coerces to the literal string "[object Object]" before JSON.parse ever
  // runs, producing `SyntaxError: "[object Object]" is not valid JSON` — exactly the
  // error surfaced in the Needs You dock panel.
  it('feedbackList does not JSON.parse the invoke_mcp_tool response object', async () => {
    mockInvoke.mockResolvedValue({
      tool: 'vox_feedback_list',
      is_error: false,
      result: {
        success: true,
        data: {
          needs_you: [
            {
              id: 'fb-1',
              kind: 'doubt',
              prompt: 'Which approach?',
              options: ['a', 'b'],
              gates: [],
              doubted_task_id: null,
              surface: 'needs_you',
              info_gain_bits: 1.5,
            },
          ],
          withheld: [],
        },
      },
    });
    const result = await feedbackList();
    expect(mockInvoke).toHaveBeenCalledWith('invoke_mcp_tool', {
      tool: 'vox_feedback_list',
      args: {},
    });
    expect(result.needsYou).toHaveLength(1);
    expect(result.needsYou[0]?.feedbackId).toBe('fb-1');
  });

  it('feedbackList throws a readable error when the daemon reports failure', async () => {
    mockInvoke.mockResolvedValue({
      tool: 'vox_feedback_list',
      is_error: true,
      result: { success: false, error: 'daemon unreachable' },
    });
    await expect(feedbackList()).rejects.toThrow('daemon unreachable');
  });

  it('feedbackResolve does not JSON.parse the invoke_mcp_tool response object', async () => {
    mockInvoke.mockResolvedValue({
      tool: 'vox_resolve_feedback',
      is_error: false,
      result: { success: true, data: null },
    });
    await expect(feedbackResolve('fb-1', { approve: true })).resolves.toBeUndefined();
  });
});
