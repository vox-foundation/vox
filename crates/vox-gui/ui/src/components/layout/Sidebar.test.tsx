import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, cleanup, waitFor } from '@testing-library/react';
import React from 'react';

const { invokeMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
}));

vi.mock('../../generated/surfaceRegistry.generated', () => ({
  SURFACE_REGISTRY: [
    { viewKey: 'dashboard', navLabel: 'Dashboard', parentSurface: 'agents', tier: 'surface' },
    { viewKey: 'flow', navLabel: 'Flow', parentSurface: 'agents', tier: 'surface' },
    { viewKey: 'memory', navLabel: 'Memory', parentSurface: 'search', tier: 'surface' },
    { viewKey: 'settings', navLabel: 'Settings', parentSurface: null, tier: 'surface' },
    { viewKey: 'explorer', navLabel: 'Explorer', parentSurface: null, tier: 'surface' },
  ],
}));

import { Sidebar, normalizeSidebarMode } from './Sidebar';
import { LanguageProvider } from '../../hooks/useLanguage';

const baseProps = {
  view: 'dashboard',
  onOpenParent: vi.fn(),
  onOpenTab: vi.fn(),
  agentsCount: 2,
  data: {
    agents: [],
    stream: [],
    alerts: [],
    skills: [],
    peers: [],
    kpis: {} as any,
    contextChips: [],
  },
  mode: 'full' as const,
  setMode: vi.fn(),
  pushToast: vi.fn(),
  appVersion: '0.6.0',
};

function installDefaultAccountInvokeMock() {
  let activeId = 'acc_local';
  const accounts = [
    {
      id: 'acc_local',
      provider: 'local_offline',
      display_name: 'Local Operator',
      handle: 'local',
      in_place_db: true,
      has_session: false,
      active: true,
      db_path: '/tmp/vox.db',
    },
    {
      id: 'acc_work',
      provider: 'local_offline',
      display_name: 'Work Profile',
      handle: 'work',
      in_place_db: false,
      has_session: false,
      active: false,
      db_path: '/tmp/accounts/acc_work/vox.db',
    },
  ];
  invokeMock.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
    if (cmd === 'list_accounts') {
      return Promise.resolve({
        active_account_id: activeId,
        accounts: accounts.map(a => ({ ...a, active: a.id === activeId })),
      });
    }
    if (cmd === 'get_active_account') {
      const found = accounts.find(a => a.id === activeId) ?? accounts[0];
      return Promise.resolve({ ...found, active: true });
    }
    if (cmd === 'switch_account') {
      const target = String(args?.target ?? '');
      const found = accounts.find(a => a.id === target || a.handle === target) ?? accounts[0];
      activeId = found.id;
      return Promise.resolve({ ...found, active: true });
    }
    if (cmd === 'sign_out_account') {
      return Promise.resolve(null);
    }
    return Promise.resolve(null);
  });
}

function renderSidebar(extraProps: Partial<typeof baseProps> = {}) {
  return render(
    <LanguageProvider>
      <Sidebar {...baseProps} {...extraProps} />
    </LanguageProvider>,
  );
}

describe('Sidebar badges', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    installDefaultAccountInvokeMock();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  it('includes needs-you count in Runs nav aria-label', () => {
    renderSidebar({ needsYouCount: 3 });
    expect(screen.getByRole('button', { name: 'Review, 3 items need you' })).toBeDefined();
  });

  it('uses default Runs aria-label when nothing needs attention', () => {
    renderSidebar({ needsYouCount: 0 });
    expect(screen.getByRole('button', { name: 'Review' })).toBeDefined();
  });

  it('includes failing count in Settings nav aria-label', () => {
    renderSidebar({ policyBadge: { count: 2, status: 'fail' } });
    expect(screen.getByRole('button', { name: /Settings.*2 policy failures/i })).toBeDefined();
  });

  it('uses default Settings aria-label when nothing is failing', () => {
    renderSidebar({ policyBadge: { count: 0, status: 'pass' } });
    expect(screen.getByRole('button', { name: 'Settings' })).toBeDefined();
  });

  it('exposes Explorer shortcut with browse everything Vox can do aria-label', () => {
    renderSidebar();
    expect(screen.getByRole('button', { name: /Explorer.*browse everything Vox can do/i })).toBeDefined();
  });
});

describe('Sidebar has no nav filter', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  it('renders no nav filter input or toggle', () => {
    renderSidebar();
    expect(screen.queryByTestId('sidebar-nav-filter')).toBeNull();
    expect(screen.queryByRole('button', { name: /filter navigation/i })).toBeNull();
  });

  it('still renders top-level nav items', () => {
    renderSidebar();
    expect(screen.getByRole('button', { name: 'Chat' })).toBeDefined();
    expect(screen.getByRole('button', { name: /^Agents/i })).toBeDefined();
  });

  it('workspace nav calls onOpenParent with workspace key', () => {
    const onOpenParent = vi.fn();
    renderSidebar({ onOpenParent });
    fireEvent.click(screen.getByRole('button', { name: /^Workspace$/i }));
    expect(onOpenParent).toHaveBeenCalledWith('workspace');
  });
});

describe('Sidebar orchestrator freshness dot', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  afterEach(() => {
    vi.spyOn(Date, 'now').mockRestore();
  });

  it('uses live styling when orchestrator events are fresh', () => {
    vi.spyOn(Date, 'now').mockReturnValue(10_000);
    renderSidebar({ lastOrchEventAt: 9_500, orchUsesPolling: false, liveFreshMs: 1_000 });
    const dot = screen.getByTestId('sidebar-orch-freshness-dot');
    expect(dot.className).toMatch(/bg-\(--color-status-pass\)/);
    expect(dot.className).not.toMatch(/bg-text-muted/);
  });

  it('uses stale styling when orchestrator events are stale', () => {
    vi.spyOn(Date, 'now').mockReturnValue(10_000);
    renderSidebar({ lastOrchEventAt: 5_000, orchUsesPolling: false, liveFreshMs: 1_000 });
    const dot = screen.getByTestId('sidebar-orch-freshness-dot');
    expect(dot.className).toMatch(/bg-text-muted/);
    expect(dot.className).not.toMatch(/bg-\(--color-status-pass\)/);
  });
});

describe('Sidebar language labels', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  it('shows English nav label by default', () => {
    renderSidebar();
    expect(screen.getByRole('button', { name: 'Settings' })).toBeDefined();
  });

  it('shows Latin nav label when vox.lang=la', () => {
    window.localStorage.setItem('vox.lang', 'la');
    renderSidebar();
    expect(screen.getByRole('button', { name: 'Configuratio' })).toBeDefined();
  });
});

describe('Sidebar accordion (default and wide modes)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  it('expands the parent containing the active view in full mode', () => {
    renderSidebar({ view: 'flow', mode: 'full' });
    expect(screen.getByRole('button', { name: /^flow$/i })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /^tasks$/i })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^policies$/i })).not.toBeInTheDocument();
  });

  it('normalizes legacy sidebar modes (hidden -> rail, default/wide -> full)', () => {
    expect(normalizeSidebarMode('hidden')).toBe('rail');
    expect(normalizeSidebarMode(JSON.stringify('hidden'))).toBe('rail');
    expect(normalizeSidebarMode('default')).toBe('full');
    expect(normalizeSidebarMode('wide')).toBe('full');
    expect(normalizeSidebarMode(JSON.stringify('wide'))).toBe('full');
    expect(normalizeSidebarMode('rail')).toBe('rail');
    expect(normalizeSidebarMode('full')).toBe('full');
    expect(normalizeSidebarMode('unknown')).toBe('full');
    expect(normalizeSidebarMode(undefined)).toBe('full');
  });

  it('names the runs child "Runs" under the "Review" parent, in the active language', () => {
    renderSidebar({ view: 'runs', mode: 'full' });
    expect(screen.getByRole('button', { name: /^runs$/i })).toBeInTheDocument();
    cleanup();
    window.localStorage.setItem('vox.lang', 'la');
    renderSidebar({ view: 'runs', mode: 'full' });
    expect(screen.getByRole('button', { name: /^cursus$/i })).toBeInTheDocument();
  });

  it('does not render a child tree in rail mode', () => {
    renderSidebar({ view: 'flow', mode: 'rail' });
    expect(screen.queryByRole('button', { name: /^tasks$/i })).not.toBeInTheDocument();
  });

  it('renders a portaled flyout menu for subsections in rail mode on hover or click and navigates', () => {
    const onOpenTab = vi.fn();
    renderSidebar({ view: 'flow', mode: 'rail', onOpenTab });
    // In rail mode, the inline tree is collapsed
    expect(screen.queryByRole('button', { name: /^tasks$/i })).not.toBeInTheDocument();
    // Clicking the parent reveals the portaled flyout menu
    const agentsBtn = screen.getByRole('button', { name: /Agents/ });
    fireEvent.click(agentsBtn);
    expect(screen.getByTestId('rail-flyout-agents')).toBeInTheDocument();
    const taskItem = screen.getByRole('menuitem', { name: /^tasks$/i });
    expect(taskItem).toBeInTheDocument();
    fireEvent.click(taskItem);
    expect(onOpenTab).toHaveBeenCalledWith('tasks');
  });

  it('clicking a child calls onOpenTab with that child key', () => {
    const onOpenTab = vi.fn();
    renderSidebar({ view: 'flow', mode: 'full', onOpenTab });
    fireEvent.click(screen.getByRole('button', { name: /^tasks$/i }));
    expect(onOpenTab).toHaveBeenCalledWith('tasks');
  });

  it('the peek chevron expands a parent without navigating (does not call onOpenParent/onOpenTab)', () => {
    const onOpenParent = vi.fn();
    const onOpenTab = vi.fn();
    renderSidebar({ view: 'flow', mode: 'full', onOpenParent, onOpenTab });
    fireEvent.click(screen.getByRole('button', { name: /expand knowledge/i }));
    expect(onOpenParent).not.toHaveBeenCalled();
    expect(onOpenTab).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: /^memory$/i })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^tasks$/i })).not.toBeInTheDocument();
  });

  it('clicking the active parent\'s own chevron collapses its default-expanded children', () => {
    renderSidebar({ view: 'flow', mode: 'full' });
    expect(screen.getByRole('button', { name: /^tasks$/i })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /collapse agents/i }));
    expect(screen.queryByRole('button', { name: /^tasks$/i })).not.toBeInTheDocument();
  });
});

describe('Sidebar chat sessions section (Task 9)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  const chatSession = (overrides: Partial<{
    session_id: string; title: string; updated_at: string; message_count: number;
    conversation_id: number; repository_id: string | null;
  }> = {}) => ({
    session_id: 's1', title: 'First chat', updated_at: '2026-01-01T00:00:00Z',
    message_count: 1, conversation_id: 1, repository_id: 'repo-a', ...overrides,
  });

  it('renders SessionSidebarSection (not the generic static children list) when the chat parent is expanded in full mode and chatSessions is provided', () => {
    renderSidebar({
      view: 'chat',
      mode: 'full',
      chatSessions: [chatSession()],
      activeSessionId: 's1',
      onSessionChange: vi.fn(),
      onCreateSession: vi.fn(),
    });
    // SessionSidebarSection's own "+ New session" control is the reliable
    // marker that the real section rendered, not the generic per-parent
    // static children button list (which chat has none of).
    expect(screen.getByRole('button', { name: /new session/i })).toBeInTheDocument();
    expect(screen.getByText('First chat')).toBeInTheDocument();
  });

  it('does not render the session section when chatSessions is not provided, even with the chat parent expanded', () => {
    renderSidebar({ view: 'chat', mode: 'full' });
    expect(screen.queryByRole('button', { name: /new session/i })).not.toBeInTheDocument();
  });

  it('clicking a session row calls onSessionChange with its session id', () => {
    const onSessionChange = vi.fn();
    renderSidebar({
      view: 'chat',
      mode: 'full',
      chatSessions: [chatSession({ session_id: 's1', title: 'First chat' })],
      activeSessionId: null,
      onSessionChange,
      onCreateSession: vi.fn(),
    });
    fireEvent.click(screen.getByText('First chat'));
    expect(onSessionChange).toHaveBeenCalledWith('s1');
  });
});

describe('Sidebar degraded Review badge', () => {
  beforeEach(() => {
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  it('shows a degraded badge instead of all-clear when a source failed', () => {
    renderSidebar({ needsYouCount: 0, needsYouDegraded: ['approvals'] } as never);
    const review = screen.getByRole('button', { name: "Review, couldn't load approvals" });
    expect(review.textContent).toContain('!');
  });

  it('keeps the count and names the failed source when other sources have items', () => {
    renderSidebar({ needsYouCount: 2, needsYouDegraded: ['feedback'] } as never);
    expect(screen.getByRole('button', { name: "Review, 2 items need you (couldn't load feedback)" })).toBeDefined();
  });
});


import { StaticBackendStatusProvider } from '../../hooks/useBackendStatus';

describe('Sidebar remote gating', () => {
  it('marks unavailable child surfaces with their reason', () => {
    render(
      <LanguageProvider>
        <StaticBackendStatusProvider
          status={{ mode: 'remote', url: 'https://vox.lan:3921/', profile: null, surfaces: [{ surface: 'dashboard', available: true, reason: null }] }}
        >
          <Sidebar {...baseProps} mode="full" view="dashboard" />
        </StaticBackendStatusProvider>
      </LanguageProvider>,
    );
    const flow = screen.getAllByRole('button').find((b) => b.getAttribute('data-unavailable') === 'not_in_profile');
    expect(flow).toBeTruthy();
    expect(flow?.getAttribute('title')).toMatch(/not available on this server/i);
  });
});

describe('Sidebar Gigme toggle, never-hidden, and drag/keyboard separator', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  it('omits hide/restore buttons and toggles full <-> rail via the single Gigme header button', () => {
    const setMode = vi.fn();
    const { rerender } = renderSidebar({ mode: 'full', setMode });

    expect(screen.queryByTestId('sidebar-hide-button')).toBeNull();
    expect(screen.queryByTestId('sidebar-restore-button')).toBeNull();

    const toggleBtn = screen.getByTestId('sidebar-toggle-button');
    expect(toggleBtn).toHaveAttribute('aria-label', 'Collapse navigation sidebar');
    expect(toggleBtn).toHaveAttribute('aria-expanded', 'true');
    fireEvent.click(toggleBtn);
    expect(setMode).toHaveBeenCalledWith('rail');

    rerender(
      <LanguageProvider>
        <Sidebar {...baseProps} mode="rail" setMode={setMode} />
      </LanguageProvider>,
    );
    const expandBtn = screen.getByTestId('sidebar-toggle-button');
    expect(expandBtn).toHaveAttribute('aria-label', 'Expand navigation sidebar');
    expect(expandBtn).toHaveAttribute('aria-expanded', 'false');
    fireEvent.click(expandBtn);
    expect(setMode).toHaveBeenCalledWith('full');
  });

  it('exposes accessible separator attributes, double-click toggle, and keyboard resizing', () => {
    const setMode = vi.fn();
    renderSidebar({ mode: 'full', setMode });

    const sep = screen.getByRole('separator', { name: 'Resize navigation sidebar' });
    expect(sep).toHaveAttribute('aria-valuemin', '56');
    expect(sep).toHaveAttribute('aria-valuemax', '220');
    expect(sep).toHaveAttribute('aria-valuenow', '220');

    fireEvent.doubleClick(sep);
    expect(setMode).toHaveBeenLastCalledWith('rail');

    fireEvent.keyDown(sep, { key: 'ArrowLeft' });
    expect(setMode).toHaveBeenLastCalledWith('rail');

    fireEvent.keyDown(sep, { key: 'ArrowRight' });
    expect(setMode).toHaveBeenLastCalledWith('full');

    fireEvent.keyDown(sep, { key: 'Enter' });
    expect(setMode).toHaveBeenLastCalledWith('rail');

    fireEvent.keyDown(sep, { key: ' ' });
    expect(setMode).toHaveBeenLastCalledWith('rail');
  });

  it('snaps to rail or full on pointer drag release across the 138px midpoint', () => {
    const setMode = vi.fn();
    const { rerender } = renderSidebar({ mode: 'full', setMode });
    const sep = screen.getByTestId('sidebar-resize-handle');

    // Drag full (220px) left by 140px -> 80px (< 138px) => snaps to rail
    fireEvent.pointerDown(sep, { button: 0, clientX: 220, pointerId: 1 });
    fireEvent(window, new MouseEvent('pointermove', { clientX: 80 }));
    fireEvent(window, new MouseEvent('pointerup', { clientX: 80 }));
    expect(setMode).toHaveBeenLastCalledWith('rail');

    // Short drag left by 20px -> 200px (>= 138px) => stays full
    fireEvent.pointerDown(sep, { button: 0, clientX: 220, pointerId: 2 });
    fireEvent(window, new MouseEvent('pointermove', { clientX: 200 }));
    fireEvent(window, new MouseEvent('pointerup', { clientX: 200 }));
    expect(setMode).toHaveBeenLastCalledWith('full');

    // Drag rail (56px) right by 140px -> 196px (>= 138px) => snaps to full
    rerender(
      <LanguageProvider>
        <Sidebar {...baseProps} mode="rail" setMode={setMode} />
      </LanguageProvider>,
    );
    fireEvent.pointerDown(screen.getByTestId('sidebar-resize-handle'), { button: 0, clientX: 56, pointerId: 3 });
    fireEvent(window, new MouseEvent('pointermove', { clientX: 196 }));
    fireEvent(window, new MouseEvent('pointerup', { clientX: 196 }));
    expect(setMode).toHaveBeenLastCalledWith('full');
  });

  it('groups top-level navigation under the 5 v4.0 domain headers and collapses non-chat child list visually by default (NAV-CONSOLIDATE-01..02)', () => {
    renderSidebar({ mode: 'full', view: 'dashboard' });
    expect(screen.getByTestId('sidebar-domain-group-operate-chat')).toBeInTheDocument();
    expect(screen.getByTestId('sidebar-domain-group-agents-runs')).toBeInTheDocument();
    expect(screen.getByTestId('sidebar-domain-group-workspace')).toBeInTheDocument();
    expect(screen.getByTestId('sidebar-domain-group-knowledge')).toBeInTheDocument();
    expect(screen.getByTestId('sidebar-domain-group-compute-system')).toBeInTheDocument();

    const childList = screen.getByTestId('sidebar-child-list');
    expect(childList.className).toContain('sr-only');
  });

  it('renders the AxisMark glyph + AXIS wordmark, Vox Axis footer, and rail mark', () => {
    const { container, rerender } = renderSidebar();
    expect(container.querySelector('svg[aria-label="Axis"]')).toBeInTheDocument();
    expect(screen.getByText('AXIS')).toBeInTheDocument();
    expect(screen.queryByText('VOX')).toBeNull();
    expect(screen.getByText(/Vox Axis/)).toBeInTheDocument();

    rerender(
      <LanguageProvider>
        <Sidebar {...baseProps} mode="rail" />
      </LanguageProvider>,
    );
    expect(container.querySelector('svg[aria-label="Axis"]')).toBeInTheDocument();
  });
});

describe('Sidebar pinned account menu (SIDE-06)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    installDefaultAccountInvokeMock();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  it('opens account menu, switches accounts, routes to Settings -> Accounts, and signs out', async () => {
    const onOpenTab = vi.fn();
    const pushToast = vi.fn();
    renderSidebar({ mode: 'full', onOpenTab, pushToast });

    await waitFor(() => {
      expect(screen.getByText('Local Operator')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('sidebar-account-trigger'));
    expect(screen.getByTestId('sidebar-account-menu')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('sidebar-account-item-acc_work'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('switch_account', { target: 'acc_work' });
    });

    fireEvent.click(screen.getByTestId('sidebar-account-trigger'));
    fireEvent.click(screen.getByTestId('sidebar-account-add'));
    expect(onOpenTab).toHaveBeenCalledWith('settings');
    expect(JSON.parse(window.localStorage.getItem('vox_settings_seed') ?? '{}')).toEqual({
      section: 'accounts',
    });

    fireEvent.click(screen.getByTestId('sidebar-account-trigger'));
    fireEvent.click(screen.getByTestId('sidebar-account-signout'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('sign_out_account', {
        accountId: 'acc_work',
        all: false,
      });
    });
  });
});

describe('Sidebar pinned account menu (SIDE-06)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    installDefaultAccountInvokeMock();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  it('opens account menu, switches accounts, routes to Settings -> Accounts, and signs out', async () => {
    const onOpenTab = vi.fn();
    const pushToast = vi.fn();
    renderSidebar({ mode: 'full', onOpenTab, pushToast });

    await waitFor(() => {
      expect(screen.getByText('Local Operator')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('sidebar-account-trigger'));
    expect(screen.getByTestId('sidebar-account-menu')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('sidebar-account-item-acc_work'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('switch_account', { target: 'acc_work' });
    });

    fireEvent.click(screen.getByTestId('sidebar-account-trigger'));
    fireEvent.click(screen.getByTestId('sidebar-account-add'));
    expect(onOpenTab).toHaveBeenCalledWith('settings');
    expect(JSON.parse(window.localStorage.getItem('vox_settings_seed') ?? '{}')).toEqual({
      section: 'accounts',
    });

    fireEvent.click(screen.getByTestId('sidebar-account-trigger'));
    fireEvent.click(screen.getByTestId('sidebar-account-signout'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('sign_out_account', {
        accountId: 'acc_work',
        all: false,
      });
    });
  });
});

describe('Sidebar pinned account menu (SIDE-06)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    installDefaultAccountInvokeMock();
    Element.prototype.scrollIntoView = vi.fn();
    window.localStorage.clear();
  });

  it('opens account menu, switches accounts, routes to Settings -> Accounts, and signs out', async () => {
    const onOpenTab = vi.fn();
    const pushToast = vi.fn();
    renderSidebar({ mode: 'full', onOpenTab, pushToast });

    await waitFor(() => {
      expect(screen.getByText('Local Operator')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('sidebar-account-trigger'));
    expect(screen.getByTestId('sidebar-account-menu')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('sidebar-account-item-acc_work'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('switch_account', { target: 'acc_work' });
    });

    fireEvent.click(screen.getByTestId('sidebar-account-trigger'));
    fireEvent.click(screen.getByTestId('sidebar-account-add'));
    expect(onOpenTab).toHaveBeenCalledWith('settings');
    expect(JSON.parse(window.localStorage.getItem('vox_settings_seed') ?? '{}')).toEqual({
      section: 'accounts',
    });

    fireEvent.click(screen.getByTestId('sidebar-account-trigger'));
    fireEvent.click(screen.getByTestId('sidebar-account-signout'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('sign_out_account', {
        accountId: 'acc_work',
        all: false,
      });
    });
  });
});
