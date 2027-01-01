import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import React from 'react';

const invokeMock = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

const noopToast = () => {};

import { ApprovalsView } from './ApprovalsView';
import { LanguageProvider } from '../../../hooks/useLanguage';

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

  it('classifies REV- task reviews as task_review, hides allowlist checkbox, and filters by Reviews', async () => {
    invokeMock.mockImplementation((cmd: string, args: any) => {
      if (cmd === 'get_task_diff') return Promise.resolve('diff --git a/src/lib.rs b/src/lib.rs\n+ok');
      if (args?.tool === 'vox_pending_approvals') {
        return Promise.resolve(
          envelope([
            { approval_id: 'ap-1', tool: 'vox_run_shell', summary: 'cargo check', requested_at_ms: Date.now() },
            { approval_id: 'REV-42', tool: 'orchestrator.task_review', summary: 'Review task 42', requested_at_ms: Date.now() },
          ]),
        );
      }
      return Promise.resolve(envelope([]));
    });
    render(<LanguageProvider><ApprovalsView pushToast={vi.fn()} /></LanguageProvider>);
    await screen.findByTestId('select-approval-REV-42');
    screen.getByTestId('approvals-filter-reviews').click();
    await waitFor(() => {
      expect(screen.queryByText('cargo check')).toBeNull();
      expect(screen.getByText('Review task 42')).toBeDefined();
    });
    expect(screen.queryByText('Always allow')).toBeNull();
    expect(screen.getByTestId('approvals-inspector-pane').textContent).toContain('task_review');
    screen.getByTestId('inspector-inspect-diff-btn').click();
    await waitFor(() => {
      expect(screen.getByTestId('inspector-diff-preview').textContent).toContain('diff --git a/src/lib.rs');
    });
  });
});
