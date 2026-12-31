import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, fireEvent } from '@testing-library/react';
import React from 'react';
import { invoke } from '@tauri-apps/api/core';

const MOCK_TASKS = [
  {
    item_id: 'task-1',
    intent: 'Task 1',
    priority: 1,
    state: 'assigned',
  },
  {
    item_id: 'task-2',
    intent: 'Task 2',
    priority: 2,
    state: 'inbox',
  },
];

// Mock Tauri invoke — TasksView calls list_orchestrator_tasks on mount.
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue([]),
}));

// Mock @tauri-apps/api/event (listen)
const { mockListen, mockUnlisten } = vi.hoisted(() => {
  const mockUn = vi.fn();
  const mockLi = vi.fn().mockResolvedValue(mockUn);
  return { mockListen: mockLi, mockUnlisten: mockUn };
});
vi.mock('@tauri-apps/api/event', () => ({
  listen: mockListen,
}));

vi.mock('../../../transport', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../../transport')>()),
  feedbackList: vi.fn().mockResolvedValue({ needsYou: [], withheld: [] }),
  listenFeedbackChanged: vi.fn().mockResolvedValue(() => {}),
  hopperList: vi.fn().mockResolvedValue([]),
  hopperMarkDone: vi.fn().mockResolvedValue({}),
  hopperReopen: vi.fn().mockResolvedValue({}),
  hopperSubmit: vi.fn().mockResolvedValue({ item_id: 'h-new', intent: 'new task', priority: 1, state: 'inbox', task_id: 1 }),
  voxTransport: {
    listOrchestratorTasks: vi.fn().mockResolvedValue([]),
    chatListSessions: vi.fn().mockResolvedValue([]),
    invokeMcpTool: vi.fn().mockResolvedValue({ is_error: false, result: { success: true, data: {} } }),
  },
}));

import { feedbackList, hopperList, hopperReopen, hopperSubmit, listenFeedbackChanged, voxTransport } from '../../../transport';
import { navigateToOrchestrationEntity } from '../../../lib/orchestrationDeepLink';
import { TasksView } from './TasksView';
import { TaskComposer } from './TaskComposer';
import type { AttentionInbox } from '../../../hooks/useAttentionInbox';

describe('TasksView', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(invoke).mockResolvedValue([]);
    vi.mocked(hopperList).mockResolvedValue(MOCK_TASKS as any);
    vi.mocked(voxTransport.listOrchestratorTasks).mockResolvedValue([]);
    vi.mocked(voxTransport.invokeMcpTool).mockResolvedValue({
      is_error: false,
      result: { success: true, data: {} },
    } as any);
  });

  it('renders the Tasks heading', async () => {
    render(<TasksView />);
    expect(screen.getByText('Tasks')).toBeDefined();
  });

  it('renders In progress and Queued section headings', async () => {
    render(<TasksView />);
    await waitFor(() => {
      expect(screen.getAllByText(/In progress/i).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/Queued/i).length).toBeGreaterThan(0);
    });
  });

  it('shows empty-state messages when lists are empty', async () => {
    vi.mocked(hopperList).mockResolvedValueOnce([]);
    render(<TasksView />);
    expect(screen.getByPlaceholderText('Add a task…')).toBeDefined();
    await waitFor(() => {
      expect(screen.getByText('No tasks in this workspace')).toBeDefined();
    });
  });

  it('renders the Add button', () => {
    render(<TasksView />);
    expect(screen.getByText('Add')).toBeDefined();
  });

  it('every button carries an explicit type="button"', async () => {
    render(<TasksView />);
    await waitFor(() => {
      for (const b of screen.getAllByRole('button')) {
        expect(b.getAttribute('type')).toBe('button');
      }
    });
  });

  it('the refresh control has an accessible label', () => {
    render(<TasksView />);
    expect(screen.getByLabelText('Refresh tasks')).toBeDefined();
  });

  it('the add-task input is labeled', () => {
    render(<TasksView />);
    expect(screen.getByLabelText('Add a task')).toBeDefined();
  });

  it('subscribes to vox://tasks-changed on mount', async () => {
    render(<TasksView />);
    await waitFor(() => {
      expect(mockListen).toHaveBeenCalledWith(
        'vox://tasks-changed',
        expect.any(Function),
      );
    });
  });

  it('calls unlisten on unmount', async () => {
    const { unmount } = render(<TasksView />);
    await waitFor(() => expect(mockListen).toHaveBeenCalled());
    unmount();
    await waitFor(() => expect(mockUnlisten).toHaveBeenCalled());
  });

  it('does NOT set a polling interval', async () => {
    const setIntervalSpy = vi.spyOn(globalThis, 'setInterval');
    render(<TasksView />);
    expect(setIntervalSpy).not.toHaveBeenCalled();
    setIntervalSpy.mockRestore();
  });

  it('renders columns using DataTable key definitions', async () => {
    render(<TasksView />);
    await waitFor(() => {
      expect(screen.getByText('Priority')).toBeDefined();
      expect(screen.getByText('Task ID')).toBeDefined();
    });
  });

  it('renders Blocked section when a task matches feedback gates', async () => {
    vi.mocked(feedbackList).mockResolvedValue({
      needsYou: [
        {
          feedbackId: 'F-1',
          kind: 'clarification',
          prompt: 'Which database?',
          options: ['sqlite', 'postgres'],
          gates: [999],
          doubtedTaskId: null,
          surface: 'needs_you',
          infoGainBits: 0.8,
        },
      ],
      withheld: [],
    });
    vi.mocked(hopperList).mockResolvedValue([
      {
        item_id: 'task-blocked',
        intent: 'A blocked task',
        priority: 1,
        state: 'inbox',
        task_id: 999,
        orch_task_id: 999,
      },
    ] as any);
    render(<TasksView />);
    await waitFor(() => {
      expect(screen.getAllByText(/Blocked/i).length).toBeGreaterThan(0);
      expect(screen.getByText(/waiting on Needs You/i)).toBeDefined();
    });
  });

  it('does not block a hopper row on task_id hash when orch_task_id is absent', async () => {
    vi.mocked(feedbackList).mockResolvedValue({
      needsYou: [
        {
          feedbackId: 'F-2',
          kind: 'clarification',
          prompt: 'Which file?',
          options: ['a', 'b'],
          gates: [999],
          doubtedTaskId: null,
          surface: 'needs_you',
          infoGainBits: 0.5,
        },
      ],
      withheld: [],
    });
    vi.mocked(hopperList).mockResolvedValue([
      {
        item_id: 'task-unlinked',
        intent: 'Unlinked hopper task',
        priority: 1,
        state: 'inbox',
        task_id: 999,
        orch_task_id: null,
      },
    ] as any);
    render(<TasksView />);
    await waitFor(() => {
      expect(screen.getByText('Unlinked hopper task')).toBeDefined();
    });
    expect(screen.queryByText(/waiting on Needs You/i)).toBeNull();
  });

  it('sources hopper rows from the shared attention inbox and only self-fetches the orchestrator read', async () => {
    const attention = {
      approvals: [],
      needsYou: [],
      withheld: [],
      blockedTasksCount: 0,
      totalCount: 0,
      hopperTasks: [
        { item_id: 'task-1', intent: 'Task 1', priority: 1, state: 'assigned', task_id: 1 },
        { item_id: 'task-2', intent: 'Task 2', priority: 2, state: 'inbox', task_id: 2 },
      ],
      refresh: vi.fn(),
      resolveApproval: vi.fn(),
      resolveFeedback: vi.fn(),
    };
    render(<TasksView attention={attention as any} />);
    await waitFor(() => {
      expect(screen.getByText('Task 1')).toBeDefined();
      expect(screen.getByText('Task 2')).toBeDefined();
    });
    expect(invoke).not.toHaveBeenCalled();
    expect(hopperList).not.toHaveBeenCalled();
    expect(feedbackList).not.toHaveBeenCalled();
    // Phase 2 Task 10: attention mode still runs the orchestrator merge read,
    // subscribed to tasks-changed only (no feedback listener, no polling).
    expect(mockListen).toHaveBeenCalledWith('vox://tasks-changed', expect.any(Function));
  });

  it('names every row\'s priority select by its task (axe select-name)', async () => {
    const attention = {
      approvals: [],
      needsYou: [],
      withheld: [],
      blockedTasksCount: 0,
      totalCount: 0,
      hopperTasks: [
        { item_id: 'task-1', intent: 'Task 1', priority: 1, state: 'assigned', task_id: 1 },
        { item_id: 'task-2', intent: 'Task 2', priority: 2, state: 'inbox', task_id: 2 },
      ],
      refresh: vi.fn(),
      resolveApproval: vi.fn(),
      resolveFeedback: vi.fn(),
    };
    render(<TasksView attention={attention as any} />);
    expect(await screen.findByRole('combobox', { name: 'Priority for task #task-1' })).toBeDefined();
    expect(screen.getByRole('combobox', { name: 'Priority for task #task-2' })).toBeDefined();
  });

  it('derives blocked lifecycle from attention.needsYou gates, not its own fetch, when attention is provided', async () => {
    const attention = {
      approvals: [],
      withheld: [],
      blockedTasksCount: 1,
      totalCount: 1,
      needsYou: [
        {
          feedbackId: 'F-1',
          kind: 'clarification',
          prompt: 'Which database?',
          options: ['sqlite', 'postgres'],
          gates: [999],
          doubtedTaskId: null,
          surface: 'needs_you',
          infoGainBits: 0.8,
        },
      ],
      hopperTasks: [
        { item_id: 'task-blocked', intent: 'A blocked task', priority: 1, state: 'inbox', task_id: 999, orch_task_id: 999 },
      ],
      refresh: vi.fn(),
      resolveApproval: vi.fn(),
      resolveFeedback: vi.fn(),
    };
    render(<TasksView attention={attention as any} />);
    await waitFor(() => {
      expect(screen.getAllByText(/Blocked/i).length).toBeGreaterThan(0);
      expect(screen.getByText(/waiting on Needs You/i)).toBeDefined();
    });
  });

  it('mutations (e.g. cancel) refresh via the shared attention inbox, not the local self-fetch', async () => {
    const attention = {
      approvals: [],
      needsYou: [],
      withheld: [],
      blockedTasksCount: 0,
      totalCount: 0,
      hopperTasks: [
        { item_id: 'task-1', intent: 'Task 1', priority: 1, state: 'assigned', task_id: 1 },
      ],
      refresh: vi.fn().mockResolvedValue(undefined),
      resolveApproval: vi.fn(),
      resolveFeedback: vi.fn(),
    };
    vi.mocked(invoke).mockResolvedValue(undefined);
    render(<TasksView attention={attention as any} />);
    await waitFor(() => expect(screen.getByText('Task 1')).toBeDefined());
    fireEvent.click(screen.getByTitle('Cancel task'));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('hopper_cancel', { itemId: 'task-1' }));
    await waitFor(() => expect(attention.refresh).toHaveBeenCalled());
    expect(hopperList).not.toHaveBeenCalled();
  });

  it('submits typed intent via TaskComposer onSubmit', () => {
    const onSubmit = vi.fn();
    render(<TaskComposer onSubmit={onSubmit} />);
    fireEvent.change(screen.getByPlaceholderText(/add a task/i), { target: { value: 'ship it' } });
    fireEvent.click(screen.getByRole('button', { name: /add/i }));
    expect(onSubmit).toHaveBeenCalledWith('ship it');
  });

  it('does not claim chat submissions land here, and says where rows really come from', () => {
    const attention: AttentionInbox = {
      approvals: [],
      needsYou: [],
      withheld: [],
      blockedTasksCount: 0,
      hopperTasks: [],
      totalCount: 0,
      refresh: vi.fn().mockResolvedValue(undefined),
      resolveApproval: vi.fn().mockResolvedValue(undefined),
      resolveFeedback: vi.fn().mockResolvedValue(undefined),
    };
    render(<TasksView attention={attention} />);
    expect(screen.queryByText(/chat submissions land here/i)).toBeNull();
    expect(screen.queryByText(/are not listed here yet/i)).toBeNull();
    expect(screen.getByText(/tagged by origin/i)).toBeInTheDocument();
    expect(screen.getByText(/hopper to-dos/i)).toBeInTheDocument();
    expect(screen.getByText(/orchestrator task graph/i)).toBeInTheDocument();
  });

  it('mounts and unmounts without unhandled rejections when listenFeedbackChanged() rejects', async () => {
    vi.mocked(hopperList).mockResolvedValueOnce([]);
    vi.mocked(feedbackList).mockResolvedValueOnce({ needsYou: [], withheld: [] });
    vi.mocked(listenFeedbackChanged).mockRejectedValueOnce(new Error('event bridge unavailable'));
    const { unmount } = render(<TasksView />);
    await waitFor(() => expect(screen.getByText('Tasks')).toBeInTheDocument());
    unmount();
    await new Promise((r) => setTimeout(r, 0));
  });

  it('hides completed/cancelled by default, keeps failed visible in its own group, and reveals hidden rows via toggle', async () => {
    vi.mocked(hopperList).mockResolvedValueOnce([
      { item_id: 'h-active', intent: 'Active item', priority: 1, state: 'inbox', task_id: 1 },
      { item_id: 'h-done', intent: 'Done item', priority: 1, state: 'done', task_id: 2 },
      { item_id: 'h-cancel', intent: 'Cancelled item', priority: 1, state: 'cancelled', task_id: 3 },
      { item_id: 'h-fail', intent: 'Failed item', priority: 1, state: 'failed', task_id: 4 },
    ] as any);
    render(<TasksView />);
    await waitFor(() => expect(screen.getByText('Active item')).toBeInTheDocument());
    expect(screen.getByText('Failed item')).toBeInTheDocument();
    expect(screen.getByText('Failed (1)')).toBeInTheDocument();
    expect(screen.queryByText('Done item')).toBeNull();
    expect(screen.queryByText('Cancelled item')).toBeNull();

    const toggle = screen.getByTestId('tasks-show-terminal-toggle');
    expect(toggle).toHaveTextContent('Done / Cancelled (2)');
    fireEvent.click(toggle);

    await waitFor(() => {
      expect(screen.getByText('Done item')).toBeInTheDocument();
      expect(screen.getByText('Cancelled item')).toBeInTheDocument();
      expect(screen.getByText('Cancelled (1)')).toBeInTheDocument();
      expect(screen.getByText('Failed item')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('tasks-reopen-h-done'));
    await waitFor(() => expect(hopperReopen).toHaveBeenCalledWith('h-done'));
  });

  it('submits new tasks via hopperSubmit with active session filter', async () => {
    vi.mocked(hopperList).mockResolvedValue([
      { item_id: 'h1', intent: 'One', priority: 1, state: 'inbox', task_id: 1, session_id: 's1' },
      { item_id: 'h2', intent: 'Two', priority: 1, state: 'inbox', task_id: 2, session_id: 's2' },
    ] as any);
    render(<TasksView />);
    await waitFor(() => expect(screen.getByText('s1')).toBeInTheDocument());
    fireEvent.click(screen.getByText('s1'));
    fireEvent.change(screen.getByPlaceholderText('Add a task…'), { target: { value: 'Scoped task' } });
    fireEvent.click(screen.getByText('Add'));
    await waitFor(() => expect(hopperSubmit).toHaveBeenCalledWith('Scoped task', [], 's1'));
  });

  it('deduplicates hopper rows whose orch_task_id matches an orchestrator row', async () => {
    vi.mocked(voxTransport.listOrchestratorTasks).mockResolvedValueOnce([
      {
        id: 77,
        description: 'Linked graph task',
        priority: 'normal',
        lifecycle: 'in_progress',
        agent_id: 1,
        session_id: 's1',
        estimated_complexity: 2,
        depends_on: [],
        write_files: [],
        remote_node: null,
      },
    ] as any);
    vi.mocked(hopperList).mockResolvedValueOnce([
      {
        item_id: 'h-linked',
        intent: 'Linked hopper mirror',
        priority: 2,
        state: 'assigned',
        task_id: 77,
        orch_task_id: 77,
        session_id: 's1',
      },
      {
        item_id: 'h-solo',
        intent: 'Standalone hopper todo',
        priority: 2,
        state: 'inbox',
        task_id: 78,
        session_id: 's1',
      },
    ] as any);
    render(<TasksView />);
    await waitFor(() => {
      expect(screen.getByText('Linked graph task')).toBeInTheDocument();
      expect(screen.getByText('Standalone hopper todo')).toBeInTheDocument();
    });
    expect(screen.queryByText('Linked hopper mirror')).toBeNull();
  });

  it('loads session titles from voxTransport.chatListSessions instead of localStorage', async () => {
    localStorage.setItem('vox_chat_sessions', JSON.stringify([{ id: 's1', title: 'Stale Local' }]));
    vi.mocked(voxTransport.chatListSessions).mockResolvedValueOnce([
      { session_id: 's1', title: 'Server Alpha' },
      { session_id: 's2', title: 'Server Beta' },
    ]);
    vi.mocked(hopperList).mockResolvedValueOnce([
      { item_id: 'h1', intent: 'One', priority: 2, state: 'inbox', task_id: 1, session_id: 's1' },
      { item_id: 'h2', intent: 'Two', priority: 2, state: 'inbox', task_id: 2, session_id: 's2' },
    ] as any);
    render(<TasksView />);
    await waitFor(() => {
      expect(screen.getByText('Server Alpha')).toBeInTheDocument();
      expect(screen.getByText('Server Beta')).toBeInTheDocument();
    });
    expect(screen.queryByText('Stale Local')).toBeNull();
    localStorage.removeItem('vox_chat_sessions');
  });

  it('merges plan nodes from list_plan_nodes and filters by origin', async () => {
    vi.mocked(voxTransport.chatListSessions).mockResolvedValueOnce([
      { session_id: 's-plan', title: 'Plan Session' },
    ]);
    vi.mocked(voxTransport.listOrchestratorTasks).mockResolvedValueOnce([
      {
        id: 12,
        description: 'Orch task item',
        priority: 'normal',
        lifecycle: 'in_progress',
        agent_id: 4,
        session_id: 's-plan',
        estimated_complexity: 2,
        depends_on: [],
        write_files: ['src/lib.rs'],
        remote_node: null,
      },
    ] as any);
    vi.mocked(hopperList).mockResolvedValueOnce([
      { item_id: 'h-1', intent: 'Hopper item', priority: 1, state: 'inbox', task_id: 1, session_id: 's-plan' },
    ] as any);
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === 'list_plan_nodes') {
        return [{ node_id: 'n-1', description: 'Plan node step', status: 'pending' }];
      }
      return [];
    });

    render(<TasksView />);
    await waitFor(() => {
      expect(screen.getByText('Plan node step')).toBeInTheDocument();
      expect(screen.getByText('Orch task item')).toBeInTheDocument();
      expect(screen.getByText('Hopper item')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('tasks-origin-filter-plan'));
    await waitFor(() => {
      expect(screen.getByText('Plan node step')).toBeInTheDocument();
      expect(screen.queryByText('Orch task item')).toBeNull();
      expect(screen.queryByText('Hopper item')).toBeNull();
    });

    fireEvent.click(screen.getByTestId('tasks-origin-filter-orchestrator'));
    await waitFor(() => {
      expect(screen.getByText('Orch task item')).toBeInTheDocument();
      expect(screen.queryByText('Plan node step')).toBeNull();
    });
  });

  it('opens TaskInspectorDrawer to edit orchestrator spec and trigger repo-scoped diff', async () => {
    vi.mocked(voxTransport.listOrchestratorTasks).mockResolvedValue([
      {
        id: 42,
        description: 'Original spec',
        priority: 'normal',
        lifecycle: 'in_progress',
        agent_id: 9,
        session_id: 's-edit',
        project_id: 'proj-1',
        repository_id: 'repo-1',
        estimated_complexity: 2,
        depends_on: [10],
        write_files: ['src/a.rs'],
        read_files: ['docs/spec.md'],
        remote_node: null,
      },
    ] as any);
    vi.mocked(hopperList).mockResolvedValueOnce([]);
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === 'get_task_diff') {
        return 'diff --git a/src/a.rs b/src/a.rs\n@@ -1 +1 @@\n-old\n+new\n';
      }
      return [];
    });

    render(<TasksView />);
    await waitFor(() => expect(screen.getByText('Original spec')).toBeInTheDocument());
    fireEvent.click(screen.getByTestId('tasks-inspect-42'));

    await waitFor(() => expect(screen.getByTestId('task-inspector-drawer')).toBeInTheDocument());
    fireEvent.change(screen.getByLabelText('Task description'), { target: { value: 'Updated spec' } });
    fireEvent.click(screen.getByTestId('task-inspector-save-spec'));

    await waitFor(() => {
      expect(voxTransport.invokeMcpTool).toHaveBeenCalledWith(
        'vox_task_edit_spec',
        expect.objectContaining({
          task_id: 42,
          description: 'Updated spec',
          write_files: ['src/a.rs'],
          read_files: ['docs/spec.md'],
          depends_on: [10],
        }),
      );
    });

    fireEvent.click(screen.getByTestId('task-inspector-view-diff'));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('get_task_diff', {
        path: null,
        projectId: 'proj-1',
        repositoryId: 'repo-1',
        taskId: '42',
      });
      expect(screen.getByTestId('task-diff-text')).toBeInTheDocument();
    });
  });

  it('renders inline blocking HITL approval card and resolves via vox_resolve_approval', async () => {
    vi.mocked(voxTransport.listOrchestratorTasks).mockResolvedValueOnce([
      {
        id: 55,
        description: 'Blocked deployment task',
        priority: 'urgent',
        lifecycle: 'blocked',
        agent_id: 3,
        session_id: 's-apr',
        estimated_complexity: 2,
        depends_on: [],
        write_files: [],
        remote_node: null,
      },
    ] as any);
    vi.mocked(hopperList).mockResolvedValueOnce([]);
    vi.mocked(voxTransport.invokeMcpTool).mockImplementation(async (tool: string) => {
      if (tool === 'vox_pending_approvals') {
        return {
          is_error: false,
          result: {
            success: true,
            data: {
              approvals: [
                {
                  approval_id: 'AP-55',
                  tool: 'vox_terminal_exec',
                  summary: 'Approve deploy for task 55',
                  requested_at_ms: 1700000000000,
                  session_id: 's-apr',
                  command: 'cargo check -p vox-gui',
                },
              ],
            },
          },
        } as any;
      }
      return { is_error: false, result: { success: true, data: { resolved: true } } } as any;
    });

    navigateToOrchestrationEntity({ kind: 'task', entityId: 'orch:55', sessionId: 's-apr' });
    render(<TasksView />);

    await waitFor(() => {
      expect(screen.getByTestId('task-inspector-approval-card')).toBeInTheDocument();
      expect(screen.getByText('Approve deploy for task 55')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('task-approval-approve-AP-55'));
    await waitFor(() => {
      expect(voxTransport.invokeMcpTool).toHaveBeenCalledWith('vox_resolve_approval', {
        approval_id: 'AP-55',
        outcome: 'approved',
      });
    });
  });

  it('does not show another task approval that only shares session_id', async () => {
    vi.mocked(voxTransport.listOrchestratorTasks).mockResolvedValueOnce([
      {
        id: 56,
        description: 'Different blocked task',
        priority: 'urgent',
        lifecycle: 'blocked',
        agent_id: 3,
        session_id: 's-shared',
        estimated_complexity: 2,
        depends_on: [],
        write_files: [],
        remote_node: null,
      },
    ] as any);
    vi.mocked(hopperList).mockResolvedValueOnce([]);
    vi.mocked(voxTransport.invokeMcpTool).mockImplementation(async (tool: string) => {
      if (tool === 'vox_pending_approvals') {
        return {
          is_error: false,
          result: {
            success: true,
            data: {
              approvals: [
                {
                  approval_id: 'AP-99',
                  tool: 'vox_terminal_exec',
                  summary: 'Approve deploy for task 99',
                  requested_at_ms: 1700000000000,
                  session_id: 's-shared',
                  task_id: '99',
                },
              ],
            },
          },
        } as any;
      }
      return { is_error: false, result: { success: true, data: { resolved: true } } } as any;
    });

    navigateToOrchestrationEntity({ kind: 'task', entityId: 'orch:56', sessionId: 's-shared' });
    render(<TasksView />);

    await waitFor(() => {
      expect(screen.getByTestId('task-inspector-approval-section')).toBeInTheDocument();
      expect(
        screen.getByText('No matching pending approval found for this task.'),
      ).toBeInTheDocument();
      expect(screen.queryByTestId('task-inspector-approval-card')).toBeNull();
    });
  });
});
