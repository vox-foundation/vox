/**
 * Shared environment seeding + bootstrap responses for the Tauri-invoke mocks
 * (tauriMock.ts, tauriMockVariants.ts).
 *
 * `page.addInitScript(fn, arg)` serialises ONLY the function body, so module
 * imports are invisible in the browser. Instead, `addMockInitScript` composes
 * one script string that (1) installs these helpers on
 * `window.__VOX_MOCK_SHARED__` from their `.toString()` source and (2) invokes
 * the installer. Every function here must therefore be self-contained (no
 * captured module scope).
 */
import type { Page } from '@playwright/test';

/** Seed localStorage tabs, call log, event plumbing, and transformCallback. */
export function seedMockEnvironment(viewKey: string): void {
  try {
    window.localStorage.setItem(
      'vox_workbench_tabs.v1',
      JSON.stringify({
        openTabs: Array.from(new Set(['chat', viewKey])),
        activeTab: viewKey,
      }),
    );
    if (!window.localStorage.getItem('vox_sidebar_mode')) {
      window.localStorage.setItem('vox_sidebar_mode', JSON.stringify('full'));
    }
    if (!(window as any).__VOX_MOCK_ACCOUNTS__) {
      (window as any).__VOX_MOCK_ACCOUNTS__ = {
        activeId: 'acc_tester',
        prefsByAccount: {},
        accounts: [
          {
            id: 'acc_tester',
            provider: 'local_offline',
            display_name: 'tester@vox',
            email: null,
            handle: 'tester',
            avatar_url: null,
            in_place_db: true,
            has_session: false,
            session_status: 'local_offline',
            active: true,
            db_path: '/tmp/vox.db',
          },
        ],
      };
    }
  } catch {
    // sandboxed contexts may deny localStorage
  }
  (window as any).__TAURI_CALLS__ = [];
  (window as any).__VOX_IPC_ACTIVE_COUNT__ = 0;
  (window as any).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (_event: string, _eventId: number) => {},
  };
  // Event registry + emit helper: `plugin:event|listen` registers transformed
  // callback ids here; specs drive streams via
  //   page.evaluate(([ev, payload]) => (window as any).__TAURI_EMIT__(ev, payload), [...])
  (window as any).__TAURI_EVENT_LISTENERS__ = {} as Record<string, string[]>;
  (window as any).__TAURI_EMIT__ = (event: string, payload: unknown) => {
    const ids: string[] = ((window as any).__TAURI_EVENT_LISTENERS__ ?? {})[event] ?? [];
    for (const id of ids) {
      const cb = (window as any)[id];
      if (typeof cb === 'function') cb({ event, id: 0, payload });
    }
  };
  (window as any).__TAURI_INTERNALS__ = {
    ...((window as any).__TAURI_INTERNALS__ || {}),
    transformCallback: (cb: (...args: unknown[]) => unknown) => {
      const id = `cb_${Math.random().toString(36).slice(2)}`;
      (window as any)[id] = cb;
      return id;
    },
  };
}

/** Handle the tauri event plugin commands; `undefined` means "not an event cmd". */
export function eventPluginResponse(cmd: string, args: any): number | null | undefined {
  if (cmd === 'plugin:event|listen') {
    const reg = (window as any).__TAURI_EVENT_LISTENERS__ as
      | Record<string, string[]>
      | undefined;
    // Each listen gets its own id so `unlisten` can drop exactly that handler: without this, a StrictMode
    // double effect leaves a dead handler registered and every emit reaches the component twice.
    const w = window as any;
    const eventId: number = (w.__TAURI_EVENT_NEXT_ID__ = (w.__TAURI_EVENT_NEXT_ID__ ?? 0) + 1);
    if (reg && typeof args?.event === 'string' && typeof args?.handler === 'string') {
      (reg[args.event] ??= []).push(args.handler);
      (w.__TAURI_EVENT_BY_ID__ ??= {})[eventId] = { event: args.event, handler: args.handler };
    }
    return eventId;
  }
  if (cmd === 'plugin:event|unlisten') {
    const w = window as any;
    const hit = (w.__TAURI_EVENT_BY_ID__ ?? {})[args?.eventId];
    const reg = w.__TAURI_EVENT_LISTENERS__ as Record<string, string[]> | undefined;
    if (hit && reg?.[hit.event]) {
      reg[hit.event] = reg[hit.event].filter((h) => h !== hit.handler);
      delete w.__TAURI_EVENT_BY_ID__[args.eventId];
    }
    return null;
  }
  return undefined;
}

/** Commands that must succeed for the app shell to mount at all (single copy). */
export function bootstrapResponse(cmd: string, viewKey: string, args?: any): unknown {
  const store = (typeof window !== 'undefined' && (window as any).__VOX_MOCK_ACCOUNTS__) || {
    activeId: 'acc_tester',
    prefsByAccount: {},
    accounts: [
      {
        id: 'acc_tester',
        provider: 'local_offline',
        display_name: 'tester@vox',
        email: null,
        handle: 'tester',
        avatar_url: null,
        in_place_db: true,
        has_session: false,
        session_status: 'local_offline',
        active: true,
        db_path: '/tmp/vox.db',
      },
    ],
  };
  switch (cmd) {
    case 'get_initial_view': return viewKey;
    case 'get_build_info': return { version: '0.6.0', display: '0.6.0+local (dev)' };
    case 'get_orchestrator_status_bin': return new Uint8Array([0x80]);
    case 'get_orchestrator_status': return { agent_count: 0, agents: [], recent_events: [], alerts: [], peers: [] };
    case 'get_action_manifest': return { x_vox_version: 2, schema_version: 1, generated_from: 'mock', actions: [] };
    case 'get_gui_preference': {
      const key = String(args?.key ?? '');
      return (store.prefsByAccount?.[store.activeId] ?? {})[key] ?? null;
    }
    case 'set_gui_preference': {
      const key = String(args?.key ?? '');
      if (key) {
        store.prefsByAccount = store.prefsByAccount ?? {};
        store.prefsByAccount[store.activeId] = store.prefsByAccount[store.activeId] ?? {};
        store.prefsByAccount[store.activeId][key] = String(args?.value ?? '');
      }
      return null;
    }
    case 'get_gamify_settings': return { enabled: false, mode: 'off' };
    case 'get_active_account': {
      const found = store.accounts.find((a: any) => a.id === store.activeId) ?? store.accounts[0];
      return { ...found, active: true };
    }
    case 'list_accounts':
      return {
        active_account_id: store.activeId,
        accounts: store.accounts.map((a: any) => ({ ...a, active: a.id === store.activeId })),
      };
    case 'list_auth_providers': {
      const list: Array<Record<string, unknown>> = [
        { id: 'local_offline', display_name: 'Local Offline Profile', configured: true, supports_device_flow: false, hint: null },
        { id: 'google', display_name: 'Google', configured: true, supports_device_flow: false, hint: null },
        { id: 'github', display_name: 'GitHub', configured: true, supports_device_flow: true, hint: null },
      ];
      if (typeof window !== 'undefined' && (window as any).__VOX_MOCK_EMAIL_RELAY__ === true) {
        list.push({ id: 'email_relay', display_name: 'Email', configured: true, supports_device_flow: false, hint: null });
      }
      return list;
    }
    case 'start_email_otp': {
      store.pendingEmail = String(args?.email ?? 'operator@example.com');
      return {
        challenge_id: 'chal_mock_otp_1',
        delivery: 'otp',
        expires_in_secs: 300,
      };
    }
    case 'verify_email_otp': {
      const email = store.pendingEmail || 'operator@example.com';
      const local = email.split('@')[0] || 'operator';
      const id = 'acc_email_1';
      const existing = store.accounts.find((a: any) => a.id === id);
      if (existing) {
        existing.has_session = true;
        existing.session_status = 'active';
        store.activeId = id;
        return { ...existing, active: true };
      }
      const created = {
        id,
        provider: 'email_relay',
        display_name: local,
        email,
        handle: local,
        avatar_url: null,
        in_place_db: false,
        has_session: true,
        session_status: 'active',
        active: true,
        db_path: `/tmp/accounts/${id}/vox.db`,
      };
      store.accounts.push(created);
      store.activeId = id;
      return created;
    }
    case 'start_email_magic_link': {
      const email = String(args?.email ?? 'magic@example.com');
      const local = email.split('@')[0] || 'magic';
      const id = 'acc_email_magic_1';
      const created = {
        id,
        provider: 'email_relay',
        display_name: local,
        email,
        handle: local,
        avatar_url: null,
        in_place_db: false,
        has_session: true,
        session_status: 'active',
        active: true,
        db_path: `/tmp/accounts/${id}/vox.db`,
      };
      store.accounts.push(created);
      store.activeId = id;
      return created;
    }
    case 'create_local_account': {
      const id = `acc_local_${store.accounts.length + 1}`;
      const created = {
        id,
        provider: 'local_offline',
        display_name: String(args?.displayName ?? 'New Profile'),
        email: args?.email ?? null,
        handle: args?.handle ?? null,
        avatar_url: null,
        in_place_db: false,
        has_session: false,
        session_status: 'local_offline',
        active: false,
        db_path: `/tmp/accounts/${id}/vox.db`,
      };
      store.accounts.push(created);
      return created;
    }
    case 'start_oauth_sign_in': {
      const prov = String(args?.provider ?? 'google');
      const existing = store.accounts.find((a: any) => a.provider === prov);
      if (existing) {
        existing.has_session = true;
        existing.session_status = 'active';
        store.activeId = existing.id;
        return { ...existing, active: true };
      }
      const id = `acc_${prov}_1`;
      const created = {
        id,
        provider: prov,
        display_name: prov === 'google' ? 'Ada Lovelace' : 'Octocat',
        email: prov === 'google' ? 'ada@example.com' : 'octo@example.com',
        handle: prov === 'google' ? 'ada' : 'octocat',
        avatar_url: null,
        in_place_db: false,
        has_session: true,
        session_status: 'active',
        active: true,
        db_path: `/tmp/accounts/${id}/vox.db`,
      };
      store.accounts.push(created);
      store.activeId = id;
      return created;
    }
    case 'switch_account': {
      const target = String(args?.target ?? '');
      const found = store.accounts.find((a: any) => a.id === target || a.handle === target) ?? store.accounts[0];
      store.activeId = found.id;
      return { ...found, active: true };
    }
    case 'sign_out_account': {
      const signAll = Boolean(args?.all);
      const targetId = String(args?.accountId ?? store.activeId);
      for (const acc of store.accounts) {
        if (signAll || acc.id === targetId) {
          acc.has_session = false;
          if (acc.provider !== 'local_offline') {
            acc.session_status = 'signed_out';
          }
        }
      }
      return null;
    }
    case 'sign_out_all_accounts': {
      for (const acc of store.accounts) {
        acc.has_session = false;
        if (acc.provider !== 'local_offline') {
          acc.session_status = 'signed_out';
        }
      }
      return store.accounts.length;
    }
    case 'get_account_telemetry_state':
    case 'set_telemetry_consent_mode':
    case 'set_account_telemetry_opt_in':
    case 'rotate_account_telemetry_id': {
      store.telemetry = store.telemetry ?? { consent_state: 'denied', enabledByAcc: {}, idsByAcc: {}, pending: 0 };
      const acc = store.accounts.find((a: any) => a.id === store.activeId) ?? store.accounts[0];
      if (cmd === 'set_telemetry_consent_mode') {
        const mode = String(args?.mode ?? 'local');
        store.telemetry.consent_state = mode === 'cloud' ? 'granted' : 'denied';
        if (store.telemetry.consent_state === 'denied') store.telemetry.pending = 0;
      } else if (cmd === 'set_account_telemetry_opt_in') {
        const enabled = Boolean(args?.enabled);
        store.telemetry.enabledByAcc[acc.id] = enabled;
        if (enabled && !store.telemetry.idsByAcc[acc.id]) {
          store.telemetry.idsByAcc[acc.id] = 'tsub_11111111111111111111111111111111';
        }
        if (!enabled) store.telemetry.pending = 0;
      } else if (cmd === 'rotate_account_telemetry_id') {
        store.telemetry.idsByAcc[acc.id] = 'tsub_22222222222222222222222222222222';
        store.telemetry.pending = 0;
      }
      return {
        consent_state: store.telemetry.consent_state,
        remote_allowed: store.telemetry.consent_state === 'granted',
        account_id: acc.id,
        account_display_name: acc.display_name,
        attribution_enabled: Boolean(store.telemetry.enabledByAcc[acc.id]),
        telemetry_subject_id: store.telemetry.idsByAcc[acc.id] ?? null,
        pending_spool_count: store.telemetry.pending ?? 0,
      };
    }
    case 'preview_telemetry_spool': {
      store.telemetry = store.telemetry ?? { consent_state: 'denied', enabledByAcc: {}, idsByAcc: {}, pending: 0 };
      const acc = store.accounts.find((a: any) => a.id === store.activeId) ?? store.accounts[0];
      const sub = store.telemetry.enabledByAcc[acc.id] ? (store.telemetry.idsByAcc[acc.id] ?? null) : null;
      return {
        pending_count: store.telemetry.pending ?? 0,
        account_subject_id: sub,
        consent_state: store.telemetry.consent_state,
        payload: sub ? { account_subject_id: sub, records: [] } : { records: [] },
      };
    }
    case 'get_active_model': return null;
    case 'get_selection_policy': return { chain: [], free_tier: true };
    case 'vox_docs_index': return [];
    // Non-fresh-install defaults so the first-run OnboardingWizard (Task 15)
    // doesn't cover the shell in specs that don't override these explicitly.
    case 'list_secret_status': return [{ id: 'OPENROUTER_API_KEY', isPresent: true }];
    case 'inference_provider_status': return [];
    default: return null;
  }
}

const SHARED_SNIPPET = [
  'window.__VOX_MOCK_SHARED__ = {',
  `  seedMockEnvironment: ${seedMockEnvironment.toString()},`,
  `  eventPluginResponse: ${eventPluginResponse.toString()},`,
  `  bootstrapResponse: ${bootstrapResponse.toString()},`,
  '};',
].join('\n');

/** Compose the full init script for an installer (exported for unit tests). */
export function mockInitScript(installer: (viewKey: string) => void, viewKey: string): string {
  return `${SHARED_SNIPPET}\n(${installer.toString()})(${JSON.stringify(viewKey)});`;
}

/** The ONLY supported way to inject a mock installer into a Playwright page. */
export async function addMockInitScript(
  page: Page,
  installer: (viewKey: string) => void,
  viewKey: string,
): Promise<void> {
  await page.addInitScript({ content: mockInitScript(installer, viewKey) });
}

/** Vitest helper: run an installer against the (fake) global window. */
export function runInstallerWithShared(
  installer: (viewKey: string) => void,
  viewKey: string,
): void {
  (globalThis as any).window.__VOX_MOCK_SHARED__ = {
    seedMockEnvironment,
    eventPluginResponse,
    bootstrapResponse,
  };
  installer(viewKey);
}
