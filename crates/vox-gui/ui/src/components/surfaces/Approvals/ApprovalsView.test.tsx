import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, fireEvent } from '@testing-library/react';
import React from 'react';

const invokeMock = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

const noopToast = () => {};

import { ApprovalsView } from './ApprovalsView';
import { LanguageProvider } from '../../../hooks/useLanguage';
import { ProjectTabProvider } from '../../project-tabs/ProjectTabContext';
import { navigateToOrchestrationEntity } from '../../../lib/orchestrationDeepLink';
import type { ProjectCapsuleDto } from '../../../transport/projectTabsRpc';

const TEST_PROJECT: ProjectCapsuleDto = {
  project_id: 'proj-alpha',
  slug: 'alpha',
  display_name: 'Alpha Project',
  priority_tier: 'foreground_interactive',
  repo_bindings: [
    {
      repository_id: 'repo-alpha',
      root_path: '/tmp/alpha',
      access_mode: 'workspace_isolated',
      integration_bookmark: 'main',
    },
  ],
  scoped_instructions: '',
  pinned_kb_shards: [],
  protected_bookmarks: [],
  created_at_ms: 0,
};

function envelope(approvals: unknown[]) {
  return {
    is_error: false,
    result: { approvals },
  };
}

describe('ApprovalsView', () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it('shows the empty state when there are no pending approvals', async () => {
    invokeMock.mockResolvedValue(envelope([]));
    render(<LanguageProvider><ApprovalsView pushToast={noopToast} /></LanguageProvider>);
    await waitFor(() => {
      expect(screen.getByText(/No pending approvals/i)).toBeDefined();
    });
  });

  it('renders the approval queue as a polite live region', async () => {
    invokeMock.mockResolvedValue(
      envelope([
        { approval_id: 'ap-1', tool: 'shell', summary: 'rm -rf', requested_at_ms: Date.now() },
      ]),
    );
    render(<LanguageProvider><ApprovalsView pushToast={noopToast} /></LanguageProvider>);
    await waitFor(() => {
      expect(screen.getByText('rm -rf')).toBeDefined();
    });
    const region = screen.getByText('rm -rf').closest('[aria-live="polite"]');
    expect(region).not.toBeNull();
  });

  it('gives the approve/reject buttons accessible labels and explicit type', async () => {
    invokeMock.mockResolvedValue(
      envelope([
        { approval_id: 'ap-1', tool: 'shell', summary: 'do thing', requested_at_ms: Date.now() },
      ]),
    );
    render(<LanguageProvider><ApprovalsView pushToast={noopToast} /></LanguageProvider>);
    const approve = await screen.findByRole('button', { name: /approve do thing|approve ap-1/i });
    const reject = await screen.findByRole('button', { name: /reject do thing|reject ap-1/i });
    expect(approve.getAttribute('type')).toBe('button');
    expect(reject.getAttribute('type')).toBe('button');
  });

  it('does not leak a raw TypeError toast when vox_pending_approvals resolves null', async () => {
    invokeMock.mockResolvedValue(null);
    const toasts: any[] = [];
    render(<LanguageProvider><ApprovalsView pushToast={(t: any) => toasts.push(t)} /></LanguageProvider>);
    await waitFor(() => {
      expect(screen.getByText(/No pending approvals/i)).toBeDefined();
    });
    // No leaked "res is null" / "is_error" TypeError text anywhere in the toasts or the DOM.
    expect(toasts.some((t) => /is_error|typeerror|res is null/i.test(String(t.body)))).toBe(false);
    expect(screen.queryByText(/is_error|TypeError|res is null/i)).toBeNull();
  });

  it('does not leak a raw TypeError toast when vox_resolve_approval resolves null', async () => {
    invokeMock.mockImplementation((_cmd: string, args: any) => {
      if (args?.tool === 'vox_pending_approvals') {
        return Promise.resolve(
          envelope([{ approval_id: 'ap-1', tool: 'shell', summary: 'do thing', requested_at_ms: Date.now() }]),
        );
      }
      if (args?.tool === 'vox_resolve_approval') {
        return Promise.resolve(null);
      }
      return Promise.resolve(envelope([]));
    });
    const toasts: any[] = [];
    render(<LanguageProvider><ApprovalsView pushToast={(t: any) => toasts.push(t)} /></LanguageProvider>);
    const approve = await screen.findByRole('button', { name: /approve do thing|approve ap-1/i });
    approve.click();
    await waitFor(() => {
      expect(toasts.some((t) => t.title === 'Resolve failed')).toBe(true);
    });
    expect(toasts.some((t) => /is_error|typeerror|res is null/i.test(String(t.body)))).toBe(false);
  });

  it('renders ApprovalsView columns with appropriate headers', async () => {
    invokeMock.mockResolvedValue(
      envelope([
        { approval_id: 'ap-1', tool: 'shell', summary: 'do thing', requested_at_ms: Date.now() },
      ]),
    );
    render(<LanguageProvider><ApprovalsView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => {
      expect(screen.getByText('Request ID')).toBeDefined();
      expect(screen.getByText('Action Description')).toBeDefined();
    });
  });

  it('passes project_id and repo_id to vox_add_approval_allowlist_entry and revokes scoped rules', async () => {
    invokeMock.mockImplementation((_cmd: string, args: any) => {
      if (args?.tool === 'vox_pending_approvals') {
        return Promise.resolve(
          envelope([
            {
              approval_id: 'ap-scoped',
              tool: 'vox_run_shell',
              summary: 'cargo check',
              requested_at_ms: Date.now(),
              project_id: 'proj-alpha',
              repository_id: 'repo-alpha',
              session_id: 'sess-9',
              task_id: 'task-42',
              agent_id: 'agent-7',
              args_json: '{"cmd":"cargo check"}',
              diff_preview: '--- a/x.rs\n+++ b/x.rs',
            },
          ]),
        );
      }
      if (args?.tool === 'vox_list_approval_allowlist') {
        return Promise.resolve({
          is_error: false,
          result: { data: { repo_id: 'repo-alpha', tools: ['vox_run_shell'] } },
        });
      }
      if (args?.tool === 'vox_add_approval_allowlist_entry') {
        return Promise.resolve({ is_error: false, result: { data: { added: true } } });
      }
      if (args?.tool === 'vox_remove_approval_allowlist_entry') {
        return Promise.resolve({ is_error: false, result: { data: { removed: true } } });
      }
      if (args?.tool === 'vox_resolve_approval') {
        return Promise.resolve({ is_error: false, result: { data: { resolved: true } } });
      }
      return Promise.resolve({ is_error: false, result: null });
    });

    render(
      <LanguageProvider>
        <ProjectTabProvider initialProjects={[TEST_PROJECT]} initialActiveProjectId="proj-alpha">
          <ApprovalsView pushToast={vi.fn()} />
        </ProjectTabProvider>
      </LanguageProvider>,
    );

    const allowlistPanel = await screen.findByTestId('approvals-allowlist-panel');
    await waitFor(() => {
      expect(allowlistPanel.textContent).toContain('vox_run_shell');
    });

    expect(screen.getByTestId('approval-meta-project').textContent).toContain('proj-alpha');
    expect(screen.getByTestId('approval-meta-repo').textContent).toContain('repo-alpha');
    expect(screen.getByTestId('approval-meta-session').textContent).toContain('sess-9');
    expect(screen.getByTestId('approval-meta-task').textContent).toContain('task-42');
    expect(screen.getByTestId('approval-meta-agent').textContent).toContain('agent-7');
    expect(screen.getByTestId('approval-args-json').textContent).toContain('"cmd": "cargo check"');
    expect(screen.getByTestId('approval-diff-preview').textContent).toContain('+++ b/x.rs');

    const alwaysAllowCheckbox = screen.getByLabelText(/Always allow vox_run_shell in this repository/i);
    fireEvent.click(alwaysAllowCheckbox);
    fireEvent.click(screen.getByRole('button', { name: /approve cargo check/i }));

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith(
        'invoke_mcp_tool',
        expect.objectContaining({
          tool: 'vox_add_approval_allowlist_entry',
          args: { project_id: 'proj-alpha', repo_id: 'repo-alpha', tool: 'vox_run_shell' },
        }),
      );
    });

    fireEvent.click(screen.getByRole('button', { name: /Revoke allowlist rule for vox_run_shell/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith(
        'invoke_mcp_tool',
        expect.objectContaining({
          tool: 'vox_remove_approval_allowlist_entry',
          args: { project_id: 'proj-alpha', repo_id: 'repo-alpha', tool: 'vox_run_shell' },
        }),
      );
    });
  });

  it('consumes approval deep link and selects the matching request', async () => {
    invokeMock.mockImplementation((_cmd: string, args: any) => {
      if (args?.tool === 'vox_pending_approvals') {
        return Promise.resolve(
          envelope([
            { approval_id: 'ap-1', tool: 'shell', summary: 'first', requested_at_ms: Date.now() },
            { approval_id: 'ap-2', tool: 'write', summary: 'second', requested_at_ms: Date.now() },
          ]),
        );
      }
      return Promise.resolve({ is_error: false, result: { data: { tools: [] } } });
    });

    navigateToOrchestrationEntity({ kind: 'approval', entityId: 'ap-2' });

    render(
      <LanguageProvider>
        <ApprovalsView pushToast={vi.fn()} />
      </LanguageProvider>,
    );

    await waitFor(() => {
      expect(screen.getByTestId('approvals-inspector-pane').textContent).toContain('Request #ap-2');
    });
  });

  it('persists Always allow under the approval own project_id and repository_id when different from active tab', async () => {
    invokeMock.mockImplementation((_cmd: string, args: any) => {
      if (args?.tool === 'vox_pending_approvals') {
        return Promise.resolve(
          envelope([
            {
              approval_id: 'ap-other',
              tool: 'vox_run_shell',
              summary: 'cargo check other repo',
              requested_at_ms: Date.now(),
              project_id: 'proj-beta',
              repository_id: 'repo-beta',
            },
          ]),
        );
      }
      if (args?.tool === 'vox_list_approval_allowlist') {
        return Promise.resolve(envelope({ tools: [] }));
      }
      return Promise.resolve({ is_error: false, result: { data: { resolved: true } } });
    });

    render(
      <LanguageProvider>
        <ProjectTabProvider initialProjects={[TEST_PROJECT]} initialActiveProjectId="proj-alpha">
          <ApprovalsView pushToast={vi.fn()} />
        </ProjectTabProvider>
      </LanguageProvider>,
    );

    const checkbox = await screen.findByLabelText(/Always allow vox_run_shell in proj-beta · repo-beta/i);
    fireEvent.click(checkbox);
    fireEvent.click(screen.getByRole('button', { name: /approve cargo check other repo/i }));

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith(
        'invoke_mcp_tool',
        expect.objectContaining({
          tool: 'vox_add_approval_allowlist_entry',
          args: { project_id: 'proj-beta', repo_id: 'repo-beta', tool: 'vox_run_shell' },
        }),
      );
    });
  });
});
