import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';

const mockBudget = vi.hoisted(() => ({
  max_context_tokens: 128_000,
  reserved_tokens: 10_000,
  threshold_tokens: 102_400,
  usable_tokens: 118_000,
  strategy: 'balanced',
  used_tokens: 0,
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn((cmd: string) => {
    if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
    return Promise.resolve(null);
  }),
}));

import { invoke } from '@tauri-apps/api/core';
import { ChatExecutionRail, sessionSpendSeriesKey } from './ChatExecutionRail';
import { __resetTaskLedgerForTests, recordTaskLedgerOp } from '../../../lib/taskLedgerSync';
import { LanguageProvider } from '../../../hooks/useLanguage';
import { fireEvent, within } from '@testing-library/react';
import { countCompletedTurns } from './ChatExecutionRail';

const sampleKpis = {
  activeAgents: { value: 3 },
  queueDepth: { value: 7 },
  mesh: { peers: 2 },
};

describe('ChatExecutionRail', () => {
  beforeEach(() => {
    localStorage.clear();
    __resetTaskLedgerForTests();
  });

  afterEach(() => {
    localStorage.removeItem('vox.metric.series.v1.chat.session-spend');
    localStorage.removeItem('vox.metric.series.v1.chat.session-spend.sess-a');
    localStorage.removeItem('vox.metric.series.v1.chat.session-spend.sess-b');
  });

  it('renders task list section with aria-label Active tasks', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[{ id: 't1', title: 'Fix CI', status: 'running' }]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
        />
      </LanguageProvider>,
    );
    expect(screen.getByRole('region', { name: /active tasks/i })).toBeInTheDocument();
    expect(screen.getByText('Fix CI')).toBeInTheDocument();
    expect(screen.getByText(/running/i)).toBeInTheDocument();
  });

  it('truncates a long task title to a single line rather than wrapping', () => {
    const longTitle = 'Describe a task with a very long and detailed multi-clause description that would otherwise wrap across several lines in the rail';
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[{ id: 't1', title: longTitle, status: 'running' }]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
        />
      </LanguageProvider>,
    );
    const titleEl = screen.getByText(longTitle);
    expect(titleEl.className).toContain('truncate');
    expect(titleEl).toHaveAttribute('title', longTitle);
  });


  it('labels the aside landmark (axe landmark-unique)', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
        />
      </LanguageProvider>,
    );
    expect(screen.getByRole('complementary')).toHaveAttribute('aria-label', 'Execution rail');
  });


  it('has no leftover per-panel collapse/expand chevron UI (panel visibility is controlled entirely by the dock Panels menu now)', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
        />
      </LanguageProvider>,
    );
    expect(screen.queryByRole('button', { name: /collapse execution rail/i })).toBeNull();
    expect(screen.queryByRole('button', { name: /expand execution rail/i })).toBeNull();
  });


  it('renders ContextWindowMeter after budget loads', async () => {
    const defaultProps = {
      tasks: [],
      kpis: { activeAgents: { value: 0 }, queueDepth: { value: 0 }, mesh: { peers: 0 } },
      onNavigate: vi.fn(),
    };
    render(<LanguageProvider><ChatExecutionRail {...defaultProps} /></LanguageProvider>);
    await waitFor(() => {
      expect(screen.getByRole('meter')).toBeInTheDocument();
    });
  });


  it('shows a session-spend spark after sessionSpentUsd changes', async () => {
    const { rerender } = render(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} kpis={sampleKpis} onNavigate={vi.fn()} sessionSpentUsd={0.1} />
      </LanguageProvider>,
    );
    rerender(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} kpis={sampleKpis} onNavigate={vi.fn()} sessionSpentUsd={0.4} />
      </LanguageProvider>,
    );
    expect(await screen.findByTestId('execution-rail-spend-spark')).toBeInTheDocument();
  });

  it('keys the session-spend series by session id and does not blend a switch', async () => {
    const { rerender } = render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
          sessionId="sess-a"
          sessionSpentUsd={0.1}
        />
      </LanguageProvider>,
    );
    rerender(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
          sessionId="sess-a"
          sessionSpentUsd={0.4}
        />
      </LanguageProvider>,
    );
    expect(await screen.findByTestId('execution-rail-spend-spark')).toBeInTheDocument();
    expect(screen.getByTestId('execution-rail-session')).toHaveTextContent('$0.40');
    const keyA = `vox.metric.series.v1.${sessionSpendSeriesKey('sess-a')}`;
    expect(localStorage.getItem(keyA)).toContain('0.4');

    rerender(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
          sessionId="sess-b"
          sessionSpentUsd={0.05}
        />
      </LanguageProvider>,
    );
    expect(screen.getByTestId('execution-rail-session')).toHaveTextContent('$0.05');
    expect(screen.queryByTestId('execution-rail-spend-spark')).toBeNull();
    expect(localStorage.getItem(keyA)).toContain('0.4');
  });

  it('drops a late context-budget response from the previous session', async () => {
    let resolveA!: (value: typeof mockBudget) => void;
    const delayedA = new Promise<typeof mockBudget>((resolve) => {
      resolveA = resolve;
    });
    const { invoke } = await import('@tauri-apps/api/core');
    vi.mocked(invoke).mockImplementation((cmd: string, args?: { sessionId?: string }) => {
      if (cmd === 'get_context_budget') {
        if (args?.sessionId === 'sess-a') return delayedA;
        return Promise.resolve({
          ...mockBudget,
          max_context_tokens: 1000,
          reserved_tokens: 0,
          threshold_tokens: 800,
          usable_tokens: 1000,
          used_tokens: 10,
        });
      }
      return Promise.resolve(null);
    });

    const { rerender } = render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
          sessionId="sess-a"
        />
      </LanguageProvider>,
    );
    rerender(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
          sessionId="sess-b"
        />
      </LanguageProvider>,
    );
    await waitFor(() => {
      expect(screen.getByRole('meter').getAttribute('aria-valuenow')).toBe('10');
    });
    resolveA({
      ...mockBudget,
      max_context_tokens: 1000,
      reserved_tokens: 0,
      threshold_tokens: 800,
      usable_tokens: 1000,
      used_tokens: 900,
    });
    await Promise.resolve();
    expect(screen.getByRole('meter').getAttribute('aria-valuenow')).toBe('10');
  });

  it('hides the context meter when the new session budget fetch fails', async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    vi.mocked(invoke).mockImplementation((cmd: string, args?: { sessionId?: string }) => {
      if (cmd === 'get_context_budget') {
        if (args?.sessionId === 'sess-a') {
          return Promise.resolve({
            ...mockBudget,
            max_context_tokens: 1000,
            reserved_tokens: 0,
            threshold_tokens: 800,
            usable_tokens: 1000,
            used_tokens: 900,
          });
        }
        return Promise.reject(new Error('daemon down'));
      }
      return Promise.resolve(null);
    });

    const { rerender } = render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
          sessionId="sess-a"
        />
      </LanguageProvider>,
    );
    await waitFor(() => {
      expect(screen.getByRole('meter').getAttribute('aria-valuenow')).toBe('900');
    });
    rerender(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
          sessionId="sess-b"
        />
      </LanguageProvider>,
    );
    await waitFor(() => {
      expect(screen.queryByRole('meter')).toBeNull();
    });
  });

  it('passes used_tokens to ContextWindowMeter so it reflects real fill percentage', async () => {
    // Override the mock to return 25% usage (250 / 1000).
    const { invoke } = await import('@tauri-apps/api/core');
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') {
        return Promise.resolve({
          max_context_tokens: 1000,
          reserved_tokens: 0,
          threshold_tokens: 800,
          usable_tokens: 1000,
          strategy: 'balanced',
          used_tokens: 250,
        });
      }
      return Promise.resolve(null);
    });

    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={{ activeAgents: { value: 0 }, queueDepth: { value: 0 }, mesh: { peers: 0 } }}
          onNavigate={vi.fn()}
        />
      </LanguageProvider>,
    );

    await waitFor(() => {
      const meter = screen.getByRole('meter');
      expect(meter).toBeInTheDocument();
      // aria-label should say 25% full
      expect(meter.getAttribute('aria-label')).toContain('25%');
      // aria-valuenow should be the real used_tokens value
      expect(meter.getAttribute('aria-valuenow')).toBe('250');
    });
  });

  it('renders execution-rail-lock-chip with holding state and resource id', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[
            {
              id: 't1',
              title: 'Migrate orders table',
              status: 'running',
              lock: { resourceId: 'db://orders/42', state: 'holding' },
            },
          ]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
        />
      </LanguageProvider>,
    );
    const chip = screen.getByTestId('execution-rail-lock-chip');
    expect(chip).toBeInTheDocument();
    expect(chip).toHaveAttribute('data-lock-state', 'holding');
    expect(chip).toHaveAttribute('title', 'db://orders/42');
    expect(chip).toHaveTextContent('holding db://orders/42');
  });

  it('renders execution-rail-lock-chip with waiting state', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[
            {
              id: 't1',
              title: 'Migrate orders table',
              status: 'pending',
              lock: { resourceId: 'db://orders/42', state: 'waiting' },
            },
          ]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
        />
      </LanguageProvider>,
    );
    const chip = screen.getByTestId('execution-rail-lock-chip');
    expect(chip).toBeInTheDocument();
    expect(chip).toHaveAttribute('data-lock-state', 'waiting');
    expect(chip).toHaveAttribute('title', 'db://orders/42');
    expect(chip).toHaveTextContent('waiting on db://orders/42');
  });

  it('renders no lock chip for a task without lock', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[{ id: 't1', title: 'Task without lock', status: 'running' }]}
          kpis={sampleKpis}
          onNavigate={vi.fn()}
        />
      </LanguageProvider>,
    );
    expect(screen.queryByTestId('execution-rail-lock-chip')).toBeNull();
  });
});

describe('ChatExecutionRail — this session only (plan 3a)', () => {
  const routing = {
    model: 'deepseek/deepseek-flash (offline)',
    reason: 'lowest cost that fits the mode',
    state: 'confirmed',
    alternatives: ['anthropic/claude-haiku', 'google/gemini-flash'],
  };
  const old = { kpis: sampleKpis, onNavigate: vi.fn() };

  it('shows a Routing section for the next turn and never the word Intents', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} routing={routing} {...old} />
      </LanguageProvider>,
    );
    const region = screen.getByRole('region', { name: 'Routing' });
    expect(within(region).getByTestId('execution-rail-routing-scope')).toHaveTextContent('next turn');
    expect(within(region).getByTestId('execution-rail-routing').textContent).toBe(
      'Routes to deepseek/deepseek-flash (offline) — lowest cost that fits the mode',
    );
    expect(screen.queryByText(/intents/i)).toBeNull();
  });

  it('truncates the routing line and keeps the full text in its title', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} routing={routing} {...old} />
      </LanguageProvider>,
    );
    const line = screen.getByTestId('execution-rail-routing');
    expect(line.className).toContain('truncate');
    expect(line).toHaveAttribute('title', line.textContent);
  });

  it('omits the dash when the server sent no reason', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} routing={{ ...routing, reason: null }} {...old} />
      </LanguageProvider>,
    );
    expect(screen.getByTestId('execution-rail-routing').textContent).toBe('Routes to deepseek/deepseek-flash (offline)');
  });

  it('keeps alternatives and the model state behind a closed disclosure, with an explaining tooltip', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} routing={routing} {...old} />
      </LanguageProvider>,
    );
    const details = screen.getByText('Why this model').closest('details')!;
    expect(details).not.toHaveAttribute('open');
    expect(details).toHaveTextContent('Alternatives: anthropic/claude-haiku, google/gemini-flash');
    const state = screen.getByTestId('execution-rail-routing-state');
    expect(details.contains(state)).toBe(true);
    expect(state).toHaveAttribute('title', expect.stringContaining('eligible for routing'));
  });

  it('clicking the routing line opens the Routing panel', () => {
    const onOpenRouting = vi.fn();
    render(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} routing={routing} onOpenRouting={onOpenRouting} {...old} />
      </LanguageProvider>,
    );
    fireEvent.click(screen.getByTestId('execution-rail-routing'));
    expect(onOpenRouting).toHaveBeenCalledTimes(1);
  });

  it('renders no Agents roster and no global Resources block even when handed their old inputs', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          agents={[{ id: 'a1', codename: 'Aquila', task: 'Refactor', phase: 'Idle' }]}
          activeModel="deepseek/deepseek-flash"
          openrouterSpendUsd={3.2}
          {...old}
        />
      </LanguageProvider>,
    );
    expect(screen.queryByRole('region', { name: /agent shards/i })).toBeNull();
    expect(screen.queryByLabelText('Resource strip')).toBeNull();
    for (const id of ['agents', 'queue', 'mesh', 'model', 'openrouter']) {
      expect(screen.queryByTestId(`execution-rail-${id}`)).toBeNull();
    }
  });

  it('keeps the one session-scoped number: Session spend', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} sessionId="sess-a" sessionSpentUsd={0.25} {...old} />
      </LanguageProvider>,
    );
    expect(screen.getByRole('region', { name: 'Session spend' })).toHaveTextContent('$0.25');
  });

  it('refreshes the context meter once per completed turn, not once per session', async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    vi.mocked(invoke).mockImplementation((cmd: string) =>
      cmd === 'get_context_budget' ? Promise.resolve(mockBudget) : Promise.resolve(null),
    );
    vi.mocked(invoke).mockClear();
    const budgetCalls = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'get_context_budget').length;
    const ui = (turns: number) => (
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} sessionId="sess-a" turnsCompleted={turns} {...old} />
      </LanguageProvider>
    );
    const { rerender } = render(ui(0));
    await waitFor(() => expect(budgetCalls()).toBe(1));
    rerender(ui(1));
    await waitFor(() => expect(budgetCalls()).toBe(2));
    rerender(ui(1));
    rerender(ui(2));
    await waitFor(() => expect(budgetCalls()).toBe(3));
    expect(screen.getByRole('meter')).toBeInTheDocument();
  });

  it('Phase 5 lock chips still render under their task beside the Routing section (regression)', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[
            {
              id: 't1',
              title: 'Migrate orders table',
              status: 'running',
              lock: { resourceId: 'db://orders/42', state: 'holding' },
            },
          ]}
          routing={routing}
          {...old}
        />
      </LanguageProvider>,
    );
    const tasksRegion = screen.getByRole('region', { name: /active tasks/i });
    expect(within(tasksRegion).getByTestId('execution-rail-lock-chip')).toHaveTextContent('holding db://orders/42');
    expect(screen.getByRole('region', { name: 'Routing' })).toBeInTheDocument();
  });

  it('supports inline task addition, editing, status toggle, removal, and editable session context pins', async () => {
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      if (cmd === 'get_session_context_pins') {
        return Promise.resolve([
          { id: 'ctx-1', label: '@kb:where-things-live.md', scope: 'RRF 0.98' },
        ]);
      }
      if (cmd === 'hopper_submit') {
        return Promise.resolve({
          item_id: 'h-new-1',
          intent: 'New inline task',
          priority: 2,
          state: 'inbox',
          task_id: 99,
        });
      }
      return Promise.resolve(null);
    });
    render(
      <LanguageProvider>
        <ChatExecutionRail
          sessionId="sess-edit-1"
          tasks={[{ id: 't1', title: 'Initial task', status: 'running', origin: 'hopper' }]}
          {...old}
        />
      </LanguageProvider>,
    );

    // 1. Edit existing task title
    fireEvent.click(screen.getByTestId('execution-rail-task-edit-t1'));
    const editInput = screen.getByTestId('execution-rail-task-edit-input');
    fireEvent.change(editInput, { target: { value: 'Updated task title' } });
    fireEvent.keyDown(editInput, { key: 'Enter' });
    expect(screen.getByText('Updated task title')).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith('hopper_rename', {
      itemId: 't1',
      intent: 'Updated task title',
    });

    // 2. Toggle task status -> calls hopper_mark_done with { itemId: 't1' }
    fireEvent.click(screen.getByTestId('execution-rail-task-toggle-t1'));
    expect(invoke).toHaveBeenCalledWith('hopper_mark_done', { itemId: 't1' });
    fireEvent.click(screen.getByTestId('execution-rail-show-done-toggle'));
    expect(screen.getByText('completed')).toBeInTheDocument();
    expect(screen.getByTestId('execution-rail-task-reopen-t1')).toBeInTheDocument();

    // 2b. Cycle priority P1 (normal) -> P2 (urgent) -> calls hopper_reprioritize with { itemId: 't1', priority: 2 }
    fireEvent.click(screen.getByTestId('execution-rail-task-priority-t1'));
    expect(screen.getByTestId('execution-rail-task-priority-t1')).toHaveTextContent('P2');
    expect(invoke).toHaveBeenCalledWith('hopper_reprioritize', { itemId: 't1', priority: 2 });

    // 2c. Pure hopper rows without orchTaskId disable doubt/verify instead of passing string ids to u64 commands
    expect(screen.getByTestId('execution-rail-task-doubt-t1')).toBeDisabled();
    expect(screen.getByTestId('execution-rail-task-verify-t1')).toBeDisabled();
    expect(invoke).not.toHaveBeenCalledWith('doubt_orchestrator_task', expect.anything());
    expect(invoke).not.toHaveBeenCalledWith('force_orchestrator_verify', expect.anything());

    // 3. Add a new task inline -> awaits hopper_submit and swaps in real server item_id
    const addInput = screen.getByTestId('execution-rail-add-task-input');
    fireEvent.change(addInput, { target: { value: 'New inline task' } });
    fireEvent.click(screen.getByTestId('execution-rail-add-task-btn'));
    await waitFor(() => expect(screen.getByText('New inline task')).toBeInTheDocument());
    expect(invoke).toHaveBeenCalledWith('hopper_submit', {
      intent: 'New inline task',
      affinity: [],
      sessionId: 'sess-edit-1',
    });
    expect(screen.getByTestId('execution-rail-task-toggle-h-new-1')).toBeInTheDocument();

    // 4. Remove initial task -> calls hopper_cancel with { itemId: 't1' }
    fireEvent.click(screen.getByTestId('execution-rail-task-remove-t1'));
    expect(screen.queryByText('Updated task title')).toBeNull();
    expect(invoke).toHaveBeenCalledWith('hopper_cancel', { itemId: 't1' });
    expect(screen.getByTestId('execution-rail-cas-rev')).toHaveTextContent(/Synced · v\d+/);
    expect(screen.getByTestId('execution-rail-progress-svg')).toBeInTheDocument();
    expect(screen.queryByTestId('execution-rail-health-svg')).toBeNull();
    const auditDeck = screen.getByTestId('execution-rail-audit-deck');
    expect(auditDeck).toBeInTheDocument();
    expect(auditDeck).toHaveTextContent('No turn audit yet');
    expect(screen.queryByText(/All checks passing/i)).toBeNull();
    expect(screen.queryByText(/\.vox Hooks: 3 active/i)).toBeNull();
    expect(screen.queryByText(/Oracle: Ready/i)).toBeNull();
    expect(screen.queryByText(/100% pass rate/i)).toBeNull();

    // 5. Edit and add pinned session context items
    fireEvent.click(await screen.findByTestId('execution-rail-context-edit-ctx-1'));
    const pinEditInput = screen.getByTestId('execution-rail-context-edit-input');
    fireEvent.change(pinEditInput, { target: { value: '@kb:layers.toml' } });
    fireEvent.keyDown(pinEditInput, { key: 'Enter' });
    expect(screen.getByText(/@kb:layers\.toml/)).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith(
      'set_session_context_pins',
      expect.objectContaining({
        pins: expect.arrayContaining([
          expect.objectContaining({ id: 'ctx-1', label: '@kb:layers.toml' }),
        ]),
      }),
    );

    const addPinInput = screen.getByTestId('execution-rail-add-context-input');
    fireEvent.change(addPinInput, { target: { value: 'crates/vox-gui/src/main.rs' } });
    fireEvent.click(screen.getByTestId('execution-rail-add-context-btn'));
    expect(screen.getByText(/crates\/vox-gui\/src\/main\.rs/)).toBeInTheDocument();
  });

  it('routes orchestrator task edits/priority/remove to orchestrator IPC and surfaces submit failures', async () => {
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      if (cmd === 'hopper_submit') return Promise.reject(new Error('submit rejected'));
      return Promise.resolve(null);
    });
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[{ id: '42', title: 'Orch task', status: 'in_progress', origin: 'orchestrator' }]}
          {...old}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByTestId('execution-rail-task-edit-42'));
    const editInput = screen.getByTestId('execution-rail-task-edit-input');
    fireEvent.change(editInput, { target: { value: 'Orch task renamed' } });
    fireEvent.keyDown(editInput, { key: 'Enter' });
    expect(invoke).toHaveBeenCalledWith('edit_orchestrator_task', {
      taskId: 42,
      description: 'Orch task renamed',
    });

    fireEvent.click(screen.getByTestId('execution-rail-task-priority-42'));
    expect(invoke).toHaveBeenCalledWith('reorder_orchestrator_task', {
      taskId: 42,
      priority: 'urgent',
    });

    fireEvent.click(screen.getByTestId('execution-rail-task-doubt-42'));
    expect(invoke).toHaveBeenCalledWith('doubt_orchestrator_task', {
      taskId: 42,
      reason: 'Flagged from Execution Rail',
    });

    fireEvent.click(screen.getByTestId('execution-rail-task-verify-42'));
    expect(invoke).toHaveBeenCalledWith('force_orchestrator_verify', { taskId: 42 });

    fireEvent.click(screen.getByTestId('execution-rail-task-remove-42'));
    expect(invoke).toHaveBeenCalledWith('cancel_orchestrator_task', { taskId: 42 });

    const addInput = screen.getByTestId('execution-rail-add-task-input');
    fireEvent.change(addInput, { target: { value: 'Doomed task' } });
    fireEvent.click(screen.getByTestId('execution-rail-add-task-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('execution-rail-task-error')).toHaveTextContent(/submit rejected/i);
    });
    expect(screen.queryByText('Doomed task')).toBeNull();
  });

  it('keeps completed/cancelled hopper tasks behind Done / Cancelled toggle, keeps failed visible, and ignores plan deltas', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[
            { id: 'h-active', title: 'Active todo', status: 'queued', origin: 'hopper' },
            { id: 'h-failed', title: 'Failed todo', status: 'failed', origin: 'hopper' },
            { id: 'h-done', title: 'Finished todo', status: 'completed', origin: 'hopper' },
          ]}
          sessionId="sess-a"
          {...old}
        />
      </LanguageProvider>,
    );
    expect(screen.getByText('Active todo')).toBeInTheDocument();
    expect(screen.getByText('Failed todo')).toBeInTheDocument();
    expect(screen.queryByText('Finished todo')).toBeNull();
    const toggle = screen.getByTestId('execution-rail-show-done-toggle');
    expect(toggle).toHaveTextContent('Done / Cancelled (1)');
    fireEvent.click(toggle);
    expect(screen.getByText('Finished todo')).toBeInTheDocument();
    fireEvent.click(screen.getByTestId('execution-rail-task-reopen-h-done'));
    expect(invoke).toHaveBeenCalledWith('hopper_reopen', { itemId: 'h-done' });

    recordTaskLedgerOp({
      kind: 'add',
      taskId: 'plan-node-99',
      title: 'Plan-only step',
      origin: 'plan',
      planSessionId: 'ps-1',
      actor: 'human',
    });
    expect(screen.queryByText('Plan-only step')).toBeNull();
  });

  it('renders turn-level compaction and posture receipt badge (v2.5 RECEIPT-UI)', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          compactionAudit={{
            strategy: 'conservative',
            budget_tokens: 8000,
            head_anchor_preserved: true,
            total_loaded: 14,
            kept_messages: 10,
            dropped_messages: 4,
          }}
          postureAudit={{
            clutch: 'genius',
            risk: 'low',
            tier: 'local',
            mode: 'verify',
            oversight_level: 'cautious',
            kb_scope: 'verified',
            grounding_check_enabled: true,
            hydrated_from_session_posture: true,
          }}
        />
      </LanguageProvider>,
    );
    const badge = screen.getByTestId('chat-turn-receipt-badge');
    expect(badge).toHaveTextContent('Goal Anchor: Kept · 8,000 BPE (10/14 msgs)');
    expect(badge).toHaveTextContent('genius/low · @verified');
  });

  it('provides segmented inspector tabs (All, Plan & Tasks, Context, Routing) and circular progress ring (RAIL-UNIFY-01..02)', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[
            { id: 't1', title: 'Done step', status: 'completed' },
            { id: 't2', title: 'Active step', status: 'running' },
          ]}
          routing={routing}
          {...old}
        />
      </LanguageProvider>,
    );
    expect(screen.getByTestId('execution-rail-segmented-tabs')).toBeInTheDocument();
    expect(screen.getByTestId('execution-rail-progress-ring')).toBeInTheDocument();

    const tasksTab = screen.getByTestId('execution-rail-tab-tasks');
    const contextTab = screen.getByTestId('execution-rail-tab-context');
    const routingTab = screen.getByTestId('execution-rail-tab-routing');
    const allTab = screen.getByTestId('execution-rail-tab-all');

    fireEvent.click(tasksTab);
    expect(tasksTab).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByTestId('execution-rail-context-pins').className).toContain('sr-only');

    fireEvent.click(contextTab);
    expect(contextTab).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByTestId('execution-rail-context-pins').className).not.toContain('sr-only');

    fireEvent.click(routingTab);
    expect(routingTab).toHaveAttribute('aria-selected', 'true');

    fireEvent.click(allTab);
    expect(allTab).toHaveAttribute('aria-selected', 'true');
  });
});

describe('countCompletedTurns', () => {
  const m = (role: 'user' | 'assistant' | 'system', status: 'pending' | 'streaming' | 'done' | 'failed', i: number) => ({
    id: `m${i}`,
    role,
    text: '',
    status,
    runId: 'r',
  });

  it('counts finished assistant replies only (done or failed)', () => {
    expect(
      countCompletedTurns([
        m('user', 'done', 1),
        m('assistant', 'done', 2),
        m('assistant', 'failed', 3),
        m('assistant', 'streaming', 4),
        m('assistant', 'pending', 5),
        m('system', 'done', 6),
      ]),
    ).toBe(2);
    expect(countCompletedTurns([])).toBe(0);
  });

  it('binds postureAudit.classified_spoke and live routed model instead of hardcoded Qwen3-8B', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          routing={{
            model: 'mens/vox-arch-9b',
            state: 'local',
            alternatives: [],
            isAuto: false,
            isFallback: false,
          }}
          postureAudit={{
            classified_spoke: 'rust_workspace',
            requested_posture: 'balanced',
            resolved_posture: 'balanced',
          } as any}
        />
      </LanguageProvider>,
    );
    expect(screen.getByText('rust_workspace · mens/vox-arch-9b')).toBeInTheDocument();
    expect(screen.queryByText(/Qwen3-8B/)).toBeNull();
  });

  it('displays workspace_target (base) instead of fake vox_lang when classified_spoke is null on Python workspaces (GUI-CFG-04)', () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          kpis={sampleKpis}
          routing={{
            model: 'qwen3-coder-30b',
            state: 'confirmed',
            alternatives: [],
            isAuto: true,
            isFallback: false,
          }}
          postureAudit={{
            classified_spoke: null,
            workspace_target: 'python',
            spoke_policy: 'base_plus_harness',
            detection_reason: 'active_file:app/orders.py',
            clutch: 'efficiency',
            risk: 'moderate',
            kb_scope: 'auto',
          } as any}
        />
      </LanguageProvider>,
    );
    expect(screen.getByText('python (base) · qwen3-coder-30b')).toBeInTheDocument();
    expect(screen.queryByText(/vox_lang/)).toBeNull();
    const receipt = screen.getByTestId('chat-turn-receipt-badge');
    expect(receipt).toHaveTextContent('python');
    expect(receipt).toHaveTextContent('base_plus_harness');
  });

  it('clears context pins when switching to a pin-less session and ignores foreign pin sync events', async () => {
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation((cmd: string, args?: { sessionId?: string | null }) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      if (cmd === 'get_session_context_pins') {
        if (args?.sessionId === 'sess-a') {
          return Promise.resolve([
            { id: 'pin-a1', label: '@kb:alpha.md', kind: 'kb', value: 'alpha.md', scope: 'pinned' },
          ]);
        }
        return Promise.resolve([]);
      }
      return Promise.resolve(null);
    });

    try {
      const { rerender } = render(
        <LanguageProvider>
          <ChatExecutionRail tasks={[]} kpis={sampleKpis} sessionId="sess-a" />
        </LanguageProvider>,
      );

      expect(await screen.findByText('@kb:alpha.md')).toBeInTheDocument();

      // Foreign session broadcast must be ignored
      fireEvent(
        window,
        new CustomEvent('vox:context-pins-change', {
          detail: {
            sessionId: 'sess-other',
            source: 'inspector',
            pins: [{ id: 'pin-foreign', label: '@kb:foreign.md', scope: 'pinned' }],
          },
        }),
      );
      expect(screen.queryByText('@kb:foreign.md')).toBeNull();
      expect(screen.getByText('@kb:alpha.md')).toBeInTheDocument();

      // Unscoped broadcast (sessionId: undefined) must also be rejected
      fireEvent(
        window,
        new CustomEvent('vox:context-pins-change', {
          detail: {
            sessionId: undefined,
            source: 'inspector',
            pins: [{ id: 'pin-unscoped', label: '@kb:unscoped.md', scope: 'pinned' }],
          },
        }),
      );
      expect(screen.queryByText('@kb:unscoped.md')).toBeNull();
      expect(screen.getByText('@kb:alpha.md')).toBeInTheDocument();

      // Switching to a pin-less session clears contextPins cleanly
      rerender(
        <LanguageProvider>
          <ChatExecutionRail tasks={[]} kpis={sampleKpis} sessionId="sess-b" />
        </LanguageProvider>,
      );
      await waitFor(() => {
        expect(screen.queryByText('@kb:alpha.md')).toBeNull();
        expect(screen.getByText(/no pinned context items/i)).toBeInTheDocument();
      });
    } finally {
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });

  it('resets local added tasks and edits when sessionId changes', async () => {
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      if (cmd === 'get_session_context_pins') return Promise.resolve([]);
      if (cmd === 'hopper_submit') {
        return Promise.resolve({ item_id: 'hop-1', intent: 'Session A local task', priority: 1 });
      }
      return Promise.resolve(null);
    });

    try {
      const { rerender } = render(
        <LanguageProvider>
          <ChatExecutionRail
            tasks={[{ id: 'shared-1', title: 'Base task', status: 'pending', origin: 'hopper' }]}
            kpis={sampleKpis}
            sessionId="sess-a"
          />
        </LanguageProvider>,
      );

      const input = screen.getByTestId('execution-rail-add-task-input');
      fireEvent.change(input, { target: { value: 'Session A local task' } });
      fireEvent.click(screen.getByTestId('execution-rail-add-task-btn'));
      await waitFor(() => {
        expect(screen.getByText('Session A local task')).toBeInTheDocument();
        expect(screen.getByTestId('execution-rail-task-toggle-hop-1')).toBeInTheDocument();
      });

      // Switch session — local optimistic additions from sess-a must clear
      rerender(
        <LanguageProvider>
          <ChatExecutionRail
            tasks={[{ id: 'shared-2', title: 'Session B task', status: 'pending', origin: 'hopper' }]}
            kpis={sampleKpis}
            sessionId="sess-b"
          />
        </LanguageProvider>,
      );
      await waitFor(() => {
        expect(screen.queryByText('Session A local task')).toBeNull();
        expect(screen.getByText('Session B task')).toBeInTheDocument();
      });
    } finally {
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });

  it('skips pin, strategy, and checkpoint backend writes when sessionId is empty and ignores foreign ledger rev bumps', async () => {
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockClear();
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      return Promise.resolve(null);
    });

    try {
      render(
        <LanguageProvider>
          <ChatExecutionRail tasks={[]} kpis={sampleKpis} sessionId="" />
        </LanguageProvider>,
      );

      // No default pins rendered
      expect(screen.getByText(/no pinned context items/i)).toBeInTheDocument();
      // Foreign scope delta must not bump ledgerRev
      const initialRev = screen.getByTestId('execution-rail-cas-rev').textContent;
      recordTaskLedgerOp(
        {
          kind: 'add',
          taskId: 'foreign-t1',
          title: 'Foreign',
          origin: 'hopper',
          sessionId: 'sess-other',
          actor: 'human',
        },
        'proj-other::sess-other',
      );
      expect(screen.getByTestId('execution-rail-cas-rev').textContent).toBe(initialRev);

      // Attempting to capture checkpoint or add a pin without sessionId skips backend writes
      fireEvent.click(screen.getByTestId('chat-checkpoint-capture-btn'));
      const addPinInput = screen.getByTestId('execution-rail-add-context-input');
      fireEvent.change(addPinInput, { target: { value: '@kb:local-only.md' } });
      fireEvent.click(screen.getByTestId('execution-rail-add-context-btn'));

      expect(invoke).not.toHaveBeenCalledWith('set_session_context_pins', expect.anything());
      expect(invoke).not.toHaveBeenCalledWith('get_session_context_pins', expect.anything());
      expect(invoke).not.toHaveBeenCalledWith('get_session_chat_posture', expect.anything());
      expect(invoke).not.toHaveBeenCalledWith('vcs_checkpoint_capture', expect.anything());
      expect(invoke).not.toHaveBeenCalledWith('vcs_checkpoint_list', expect.anything());
    } finally {
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });

  it('renders honest idle Turn Audit deck with no fake checks or progressbar', () => {
    const { container } = render(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} />
      </LanguageProvider>,
    );

    expect(container.querySelectorAll('select')).toHaveLength(0);
    const deck = screen.getByTestId('execution-rail-audit-deck');
    expect(deck).toHaveTextContent('Turn Audit');
    expect(deck).toHaveTextContent('No tasks yet');
    expect(deck).toHaveTextContent('No turn audit yet');
    expect(within(deck).queryByRole('progressbar')).toBeNull();
    expect(screen.queryByTestId('execution-rail-health-svg')).toBeNull();
    expect(screen.queryByText(/All checks passing/i)).toBeNull();
    expect(screen.queryByText(/\.vox Hooks: 3 active/i)).toBeNull();
    expect(screen.queryByText(/Oracle: Ready/i)).toBeNull();
    expect(screen.queryByText(/100% pass rate/i)).toBeNull();
  });

  it('renders real task counts, compactionAudit, and postureAudit chips in Turn Audit deck', () => {
    const { rerender } = render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[
            { id: 't1', title: 'Done task', status: 'completed' },
            { id: 't2', title: 'Failed task', status: 'failed' },
            { id: 't3', title: 'Active task', status: 'running' },
          ]}
          compactionAudit={{
            compacted: true,
            summarizer_model: 'local/qwen3-4b',
            summarizer_fallback: true,
            prefix_stable: true,
          }}
          postureAudit={{
            tier: 'local',
            mode: 'verify',
            strategy: 'conservative',
            oversight_level: 'cautious',
          }}
        />
      </LanguageProvider>,
    );

    const deck = screen.getByTestId('execution-rail-audit-deck');
    expect(within(deck).getByTestId('execution-rail-audit-tasks')).toHaveTextContent(
      '1 done · 1 failed · 1 active',
    );
    const progress = within(deck).getByRole('progressbar');
    expect(progress).toHaveAttribute('aria-valuenow', '33');

    const compaction = within(deck).getByTestId('execution-rail-audit-compaction');
    expect(compaction).toHaveTextContent('Compacted');
    expect(compaction).toHaveTextContent('local/qwen3-4b');
    expect(within(compaction).getByTestId('execution-rail-audit-fallback')).toHaveTextContent(
      'Fallback',
    );
    expect(within(compaction).getByTestId('execution-rail-audit-prefix')).toHaveTextContent(
      'Prefix stable',
    );

    const posture = within(deck).getByTestId('execution-rail-audit-posture');
    expect(posture).toHaveTextContent('tier: local');
    expect(posture).toHaveTextContent('mode: verify');
    expect(posture).toHaveTextContent('strategy: conservative');
    expect(posture).toHaveTextContent('oversight: cautious');

    rerender(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[{ id: 't1', title: 'Done task', status: 'done' }]}
          compactionAudit={{
            compacted: false,
            summarizer_model: null,
            summarizer_fallback: false,
            prefix_stable: false,
          }}
          postureAudit={null}
        />
      </LanguageProvider>,
    );

    expect(screen.getByTestId('execution-rail-audit-compaction')).toHaveTextContent('Verbatim');
    expect(screen.queryByTestId('execution-rail-audit-fallback')).toBeNull();
    expect(screen.getByTestId('execution-rail-audit-prefix')).toHaveTextContent('Prefix shifted');
    expect(screen.queryByTestId('execution-rail-audit-posture')).toBeNull();
    expect(screen.getByTestId('execution-rail-audit-progress')).toHaveAttribute('aria-valuenow', '100');
  });

  it('renders VoxSelect target-repo switcher when capsuleRepos provided and persists compaction strategy with feedback', async () => {
    const onSelectRepo = vi.fn();
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation((cmd: string, args?: { strategy?: string }) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      if (cmd === 'set_context_budget_strategy') {
        return Promise.resolve({ ...mockBudget, strategy: args?.strategy ?? 'balanced' });
      }
      return Promise.resolve(null);
    });

    try {
      const { container, rerender } = render(
        <LanguageProvider>
          <ChatExecutionRail
            tasks={[]}
            sessionId="sess-repo-1"
            activeRepoId="repo-alpha"
            capsuleRepos={[
              { repository_id: 'repo-alpha', access_mode: 'rw' },
              { repository_id: 'repo-beta', access_mode: 'ro' },
            ]}
            onSelectRepo={onSelectRepo}
          />
        </LanguageProvider>,
      );

      expect(container.querySelectorAll('select')).toHaveLength(0);
      const repoSelect = screen.getByTestId('execution-rail-repo-select');
      expect(repoSelect).toHaveAttribute('data-slot', 'select-trigger');
      expect(repoSelect).toHaveTextContent('repo-alpha (rw)');

      fireEvent.keyDown(repoSelect, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'repo-beta (ro)' }));
      expect(onSelectRepo).toHaveBeenCalledWith('repo-beta');

      const strategySelect = await screen.findByTestId('execution-rail-compaction-strategy');
      expect(strategySelect).toHaveAttribute('data-slot', 'select-trigger');
      expect(screen.queryByTestId('context-meter-strategy-balanced')).toBeNull();
      expect(screen.queryByTestId('context-meter-strategy-aggressive')).toBeNull();
      expect(screen.queryByTestId('context-meter-strategy-conservative')).toBeNull();
      fireEvent.keyDown(strategySelect, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'Keep more' }));

      await waitFor(() => {
        expect(invoke).toHaveBeenCalledWith('set_context_budget_strategy', {
          sessionId: 'sess-repo-1',
          strategy: 'conservative',
        });
      });
      await waitFor(() => {
        expect(screen.getByTestId('execution-rail-compaction-notice')).toHaveTextContent(
          'Saved: Keep more',
        );
      });

      rerender(
        <LanguageProvider>
          <ChatExecutionRail tasks={[]} sessionId="sess-repo-1" capsuleRepos={[]} />
        </LanguageProvider>,
      );
      expect(screen.queryByTestId('execution-rail-repo-section')).toBeNull();
    } finally {
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });

  it('rolls back compaction strategy and ignores stale responses on rejection (H3)', async () => {
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    let rejectFirst!: (reason?: unknown) => void;
    let resolveSecond!: (value: typeof mockBudget) => void;
    let callCount = 0;
    vi.mocked(invoke).mockImplementation((cmd: string, args?: { strategy?: string }) => {
      if (cmd === 'get_context_budget') return Promise.resolve({ ...mockBudget, strategy: 'balanced' });
      if (cmd === 'set_context_budget_strategy') {
        callCount += 1;
        if (callCount === 1) {
          return Promise.reject(new Error('save denied'));
        }
        if (callCount === 2) {
          return new Promise<typeof mockBudget>((_res, rej) => {
            rejectFirst = rej;
          });
        }
        return new Promise<typeof mockBudget>((res) => {
          resolveSecond = res;
        });
      }
      return Promise.resolve(null);
    });

    try {
      render(
        <LanguageProvider>
          <ChatExecutionRail tasks={[]} sessionId="sess-h3" />
        </LanguageProvider>,
      );

      const strategySelect = await screen.findByTestId('execution-rail-compaction-strategy');
      expect(strategySelect).toHaveTextContent('Balanced');

      // Single failure rolls back optimistic change and keeps error notice visible
      fireEvent.keyDown(strategySelect, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'Keep more' }));

      await waitFor(() => {
        expect(screen.getByTestId('execution-rail-compaction-notice')).toHaveTextContent(
          /save denied/i,
        );
      });
      expect(strategySelect).toHaveTextContent('Balanced');

      // Overlapping requests: stale rejection from request 2 must not clobber request 3
      fireEvent.keyDown(strategySelect, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'Compact' }));
      fireEvent.keyDown(strategySelect, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'Keep more' }));

      resolveSecond({ ...mockBudget, strategy: 'conservative' });
      await waitFor(() => {
        expect(screen.getByTestId('execution-rail-compaction-notice')).toHaveTextContent(
          'Saved: Keep more',
        );
      });
      rejectFirst(new Error('stale failure'));
      await Promise.resolve();
      expect(strategySelect).toHaveTextContent('Keep more');
      expect(screen.getByTestId('execution-rail-compaction-notice')).toHaveTextContent(
        'Saved: Keep more',
      );
    } finally {
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });

  it('does not fabricate spoke from task title substrings or Goal Anchor defaults when audits are null (H4)', async () => {
    render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[{ id: 't1', title: 'Fix rust cargo build for mcp tool voice mesh skill', status: 'running' }]}
          routing={{
            model: 'mens/test-model',
            state: 'confirmed',
            alternatives: [],
            isAuto: false,
            isFallback: false,
          }}
          compactionAudit={null}
          postureAudit={null}
        />
      </LanguageProvider>,
    );

    expect(screen.getByText('auto · mens/test-model')).toBeInTheDocument();
    expect(screen.queryByText(/rust_workspace/)).toBeNull();
    expect(screen.queryByText(/mcp_tool_chain/)).toBeNull();
    expect(screen.queryByText(/speech_to_code/)).toBeNull();
    expect(screen.queryByText(/populi_mesh/)).toBeNull();
    expect(screen.queryByText(/skill_creation/)).toBeNull();

    const badge = await screen.findByTestId('chat-turn-receipt-badge');
    expect(badge).toHaveTextContent('Compaction: defaults (balanced)');
    expect(badge).toHaveTextContent('Posture: defaults');
    expect(badge.textContent).not.toContain('Goal Anchor: Kept');
    expect(badge.textContent).not.toContain('4,000 BPE');
    expect(badge.textContent).not.toContain('efficiency/moderate');
  });

  it('rolls back contextPins and shows inline error when set_session_context_pins rejects (M3)', async () => {
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    const dispatched: CustomEvent[] = [];
    const listener = (ev: Event) => dispatched.push(ev as CustomEvent);
    window.addEventListener('vox:context-pins-change', listener);

    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      if (cmd === 'get_session_context_pins') {
        return Promise.resolve([
          { id: 'pin-1', label: '@kb:existing.md', kind: 'kb', value: 'existing.md', scope: 'pinned' },
        ]);
      }
      if (cmd === 'set_session_context_pins') {
        return Promise.reject(new Error('pin write failed'));
      }
      return Promise.resolve(null);
    });

    try {
      render(
        <LanguageProvider>
          <ChatExecutionRail tasks={[]} sessionId="sess-m3" />
        </LanguageProvider>,
      );

      expect(await screen.findByText('@kb:existing.md')).toBeInTheDocument();

      const addPinInput = screen.getByTestId('execution-rail-add-context-input');
      fireEvent.change(addPinInput, { target: { value: '@kb:doomed.md' } });
      fireEvent.click(screen.getByTestId('execution-rail-add-context-btn'));

      await waitFor(() => {
        expect(screen.getByTestId('execution-rail-context-error')).toHaveTextContent(
          /pin write failed/i,
        );
      });
      expect(screen.queryByText('@kb:doomed.md')).toBeNull();
      expect(screen.getByText('@kb:existing.md')).toBeInTheDocument();
      expect(dispatched).toHaveLength(0);
    } finally {
      window.removeEventListener('vox:context-pins-change', listener);
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });

  it('does not bump task ledger rev when backend task mutation IPC rejects (L3)', async () => {
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      if (cmd === 'hopper_mark_done') return Promise.reject(new Error('mark done failed'));
      if (cmd === 'hopper_rename') return Promise.reject(new Error('rename failed'));
      if (cmd === 'hopper_cancel') return Promise.reject(new Error('cancel failed'));
      return Promise.resolve(null);
    });

    try {
      render(
        <LanguageProvider>
          <ChatExecutionRail
            tasks={[{ id: 't-l3', title: 'Stable task', status: 'pending', origin: 'hopper' }]}
            sessionId="sess-l3"
          />
        </LanguageProvider>,
      );

      const initialRev = screen.getByTestId('execution-rail-cas-rev').textContent;

      fireEvent.click(screen.getByTestId('execution-rail-task-toggle-t-l3'));
      await waitFor(() => {
        expect(screen.getByTestId('execution-rail-task-error')).toHaveTextContent(/mark done failed/i);
      });
      expect(screen.getByTestId('execution-rail-cas-rev').textContent).toBe(initialRev);

      fireEvent.click(screen.getByTestId('execution-rail-task-edit-t-l3'));
      const editInput = screen.getByTestId('execution-rail-task-edit-input');
      fireEvent.change(editInput, { target: { value: 'Renamed fail' } });
      fireEvent.keyDown(editInput, { key: 'Enter' });
      await waitFor(() => {
        expect(screen.getByTestId('execution-rail-task-error')).toHaveTextContent(/rename failed/i);
      });
      expect(screen.getByTestId('execution-rail-cas-rev').textContent).toBe(initialRev);

      fireEvent.click(screen.getByTestId('execution-rail-task-remove-t-l3'));
      await waitFor(() => {
        expect(screen.getByTestId('execution-rail-task-error')).toHaveTextContent(/cancel failed/i);
      });
      expect(screen.getByTestId('execution-rail-cas-rev').textContent).toBe(initialRev);
      expect(screen.getByText('Stable task')).toBeInTheDocument();
    } finally {
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });

  it('renders collapsible Live Activity & Locks deck with transport pill, pause/resume agents, and lock holders (OBS-03)', () => {
    const onPauseAgent = vi.fn();
    const onResumeAgent = vi.fn();
    const { rerender, container } = render(
      <LanguageProvider>
        <ChatExecutionRail
          tasks={[]}
          transportMode="local_daemon"
          liveAgents={[
            {
              id: 7,
              codename: 'Aquila',
              paused: false,
              in_progress: true,
              current_phase: 'editing',
              repository_id: 'vox-api',
              task_id: '42',
            },
            {
              id: 8,
              codename: 'Vega',
              paused: true,
              in_progress: false,
              current_phase: 'paused',
            },
          ]}
          fileLocks={[{ repository_id: 'vox-api', path: 'src/lib.rs', agent_id: 7 }]}
          resourceLocks={[{ resource_id: 'db://orders/42', holder: 'Aquila' }]}
          onPauseAgent={onPauseAgent}
          onResumeAgent={onResumeAgent}
        />
      </LanguageProvider>,
    );

    expect(container.querySelectorAll('select')).toHaveLength(0);
    const deck = screen.getByTestId('execution-rail-live-activity');
    expect(deck).toBeInTheDocument();
    expect(within(deck).getByTestId('execution-rail-transport-pill')).toHaveTextContent('Local Daemon');
    expect(within(deck).getByTestId('execution-rail-live-agent-7')).toHaveTextContent('Aquila');
    expect(within(deck).getByTestId('execution-rail-live-agent-7')).toHaveTextContent('editing');
    expect(within(deck).getByTestId('execution-rail-live-agent-8')).toHaveTextContent('Vega');
    expect(within(deck).getByTestId('execution-rail-file-lock-row')).toHaveTextContent('vox-api:src/lib.rs');
    expect(within(deck).getByTestId('execution-rail-file-lock-row')).toHaveTextContent('agent 7');
    expect(within(deck).getByTestId('execution-rail-resource-lock-row')).toHaveTextContent('db://orders/42');
    expect(within(deck).getByTestId('execution-rail-resource-lock-row')).toHaveTextContent('Aquila');

    fireEvent.click(within(deck).getByTestId('execution-rail-agent-pause-7'));
    expect(onPauseAgent).toHaveBeenCalledWith(7);
    fireEvent.click(within(deck).getByTestId('execution-rail-agent-resume-8'));
    expect(onResumeAgent).toHaveBeenCalledWith(8);

    // Collapsible toggle hides body while keeping transport pill visible
    fireEvent.click(within(deck).getByTestId('execution-rail-live-activity-toggle'));
    expect(within(deck).getByTestId('execution-rail-live-activity-toggle')).toHaveAttribute('aria-expanded', 'false');
    expect(within(deck).queryByTestId('execution-rail-live-agent-7')).toBeNull();
    expect(within(deck).getByTestId('execution-rail-transport-pill')).toHaveTextContent('Local Daemon');

    // Transport pill switches cleanly for remote_gateway and replaying
    rerender(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} transportMode="remote_gateway" />
      </LanguageProvider>,
    );
    expect(screen.getByTestId('execution-rail-transport-pill')).toHaveTextContent('Remote Gateway');

    rerender(
      <LanguageProvider>
        <ChatExecutionRail tasks={[]} transportMode="replaying" />
      </LanguageProvider>,
    );
    expect(screen.getByTestId('execution-rail-transport-pill')).toHaveTextContent('Replaying...');
  });

  it('renders inline per-task target-repo VoxSelect, persists edits, calls onSetTaskRepo, and stamps repositoryId on new hopper tasks (749 H6)', async () => {
    const onSetTaskRepo = vi.fn();
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      if (cmd === 'hopper_submit') {
        return Promise.resolve({
          item_id: 'h-repo-new',
          intent: 'Repo-scoped task',
          priority: 1,
          state: 'inbox',
          task_id: 101,
        });
      }
      return Promise.resolve(null);
    });

    try {
      const { container } = render(
        <LanguageProvider>
          <ChatExecutionRail
            tasks={[
              {
                id: 't-repo-1',
                title: 'Update API route',
                status: 'pending',
                origin: 'hopper',
                repositoryId: 'repo-alpha',
              },
            ]}
            sessionId="sess-task-repo"
            activeRepoId="repo-beta"
            capsuleRepos={[
              { repository_id: 'repo-alpha', access_mode: 'rw' },
              { repository_id: 'repo-beta', access_mode: 'ro' },
            ]}
            onSetTaskRepo={onSetTaskRepo}
          />
        </LanguageProvider>,
      );

      expect(container.querySelectorAll('select')).toHaveLength(0);
      const taskRepoSelect = screen.getByTestId('execution-rail-task-repo-t-repo-1');
      expect(taskRepoSelect).toHaveAttribute('data-slot', 'select-trigger');
      expect(taskRepoSelect).toHaveTextContent('repo-alpha');

      fireEvent.keyDown(taskRepoSelect, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'repo-beta' }));
      expect(onSetTaskRepo).toHaveBeenCalledWith(
        expect.objectContaining({ id: 't-repo-1', repositoryId: 'repo-alpha' }),
        'repo-beta',
      );
      expect(taskRepoSelect).toHaveTextContent('repo-beta');

      // Clearing selection persists null in taskEdits and notifies callback
      fireEvent.keyDown(taskRepoSelect, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'Any repo' }));
      expect(onSetTaskRepo).toHaveBeenCalledWith(
        expect.objectContaining({ id: 't-repo-1', repositoryId: 'repo-beta' }),
        null,
      );
      expect(taskRepoSelect).toHaveTextContent('Any repo');

      // Newly submitted hopper task stamps activeRepoId onto its rendered per-task repo select
      const addInput = screen.getByTestId('execution-rail-add-task-input');
      fireEvent.change(addInput, { target: { value: 'Repo-scoped task' } });
      fireEvent.click(screen.getByTestId('execution-rail-add-task-btn'));
      const newTaskRepoSelect = await screen.findByTestId('execution-rail-task-repo-h-repo-new');
      expect(newTaskRepoSelect).toHaveTextContent('repo-beta');
    } finally {
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });

  it('rolls back task repository edit and reports error when onSetTaskRepo rejects (F3)', async () => {
    const onSetTaskRepo = vi.fn().mockRejectedValue(new Error('repo update denied'));
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      return Promise.resolve(null);
    });

    try {
      render(
        <LanguageProvider>
          <ChatExecutionRail
            tasks={[
              {
                id: 't-repo-rb',
                title: 'Rollback test',
                status: 'pending',
                origin: 'hopper',
                repositoryId: 'repo-alpha',
              },
            ]}
            sessionId="sess-task-repo-rb"
            activeRepoId="repo-alpha"
            capsuleRepos={[
              { repository_id: 'repo-alpha', access_mode: 'rw' },
              { repository_id: 'repo-beta', access_mode: 'ro' },
            ]}
            onSetTaskRepo={onSetTaskRepo}
          />
        </LanguageProvider>,
      );

      const taskRepoSelect = screen.getByTestId('execution-rail-task-repo-t-repo-rb');
      expect(taskRepoSelect).toHaveTextContent('repo-alpha');

      fireEvent.keyDown(taskRepoSelect, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'repo-beta' }));

      await waitFor(() => {
        expect(taskRepoSelect).toHaveTextContent('repo-alpha');
        expect(screen.getByText(/repo update denied/i)).toBeInTheDocument();
      });
    } finally {
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });

  it('persists inline task repo edits directly via backend when onSetTaskRepo is absent (CR-1) and guards rapid out-of-order failures (CR-10)', async () => {
    const prevImpl = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'get_context_budget') return Promise.resolve(mockBudget);
      return Promise.resolve(null);
    });

    try {
      const { unmount } = render(
        <LanguageProvider>
          <ChatExecutionRail
            tasks={[{ id: 't-no-cb', title: 'Direct persist', status: 'pending', origin: 'hopper', repositoryId: 'repo-alpha' }]}
            sessionId="sess-no-cb"
            capsuleRepos={[
              { repository_id: 'repo-alpha', access_mode: 'rw' },
              { repository_id: 'repo-beta', access_mode: 'rw' },
            ]}
          />
        </LanguageProvider>,
      );
      const directSel = screen.getByTestId('execution-rail-task-repo-t-no-cb');
      fireEvent.keyDown(directSel, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'repo-beta' }));
      expect(invoke).toHaveBeenCalledWith('hopper_rename', {
        itemId: 't-no-cb',
        repositoryId: 'repo-beta',
        clearRepositoryId: false,
      });
      unmount();

      let rejectB!: (err: Error) => void;
      let resolveC!: () => void;
      const onSetTaskRepo = vi
        .fn()
        .mockImplementationOnce(() => new Promise<void>((_, rej) => { rejectB = rej; }))
        .mockImplementationOnce(() => new Promise<void>((res) => { resolveC = res; }));

      render(
        <LanguageProvider>
          <ChatExecutionRail
            tasks={[{ id: 't-seq', title: 'Sequence', status: 'pending', origin: 'hopper', repositoryId: 'repo-a' }]}
            sessionId="sess-seq"
            capsuleRepos={[
              { repository_id: 'repo-a', access_mode: 'rw' },
              { repository_id: 'repo-b', access_mode: 'rw' },
              { repository_id: 'repo-c', access_mode: 'rw' },
            ]}
            onSetTaskRepo={onSetTaskRepo}
          />
        </LanguageProvider>,
      );
      const sel = screen.getByTestId('execution-rail-task-repo-t-seq');
      fireEvent.keyDown(sel, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'repo-b' }));
      fireEvent.keyDown(sel, { key: 'ArrowDown' });
      fireEvent.click(screen.getByRole('option', { name: 'repo-c' }));
      expect(sel).toHaveTextContent('repo-c');

      rejectB(new Error('stale failure'));
      resolveC();
      await Promise.resolve();
      await Promise.resolve();
      expect(sel).toHaveTextContent('repo-c');
    } finally {
      if (prevImpl) vi.mocked(invoke).mockImplementation(prevImpl);
    }
  });
});


