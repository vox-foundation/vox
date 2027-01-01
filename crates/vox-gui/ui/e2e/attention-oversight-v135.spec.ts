/** v13.5 Playwright E2E: REV-<task_id> Approvals UX & Honest NeedsYou Auto-Steered Teaching UI. */
import { test, expect } from '@playwright/test';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';

test.describe('v13.5 attention, oversight & REV-<task_id> UX', () => {
  test('ApprovalsView classifies REV-42 as task_review, hides allowlist, filters Reviews, and resolves', async ({
    page,
  }) => {
    await addMockInitScript(page, installTauriMock, 'approvals');
    await page.addInitScript(() => {
      const w = window as any;
      const origInvoke = w.__TAURI_INTERNALS__?.invoke?.bind(w.__TAURI_INTERNALS__);
      w.__TAURI_INTERNALS__.invoke = async (cmd: string, args: any) => {
        if (cmd === 'invoke_mcp_tool' && args?.tool === 'vox_pending_approvals') {
          const rows = (w.__V135_APPROVALS__ ??= [
            {
              approval_id: 'AP-000001',
              tool: 'vox_run_shell',
              summary: 'rm -rf build',
              requested_at_ms: Date.now() - 60_000,
            },
            {
              approval_id: 'REV-42',
              tool: 'orchestrator.task_review',
              summary: '[floor:task_review] Review required for task 42',
              requested_at_ms: Date.now() - 30_000,
            },
          ]);
          return { tool: 'vox_pending_approvals', is_error: false, result: { data: { approvals: rows } } };
        }
        if (cmd === 'invoke_mcp_tool' && args?.tool === 'vox_resolve_approval') {
          w.__TAURI_CALLS__.push({ cmd, args });
          w.__V135_APPROVALS__ = (w.__V135_APPROVALS__ ?? []).filter(
            (r: any) => r.approval_id !== args?.args?.approval_id,
          );
          return {
            tool: 'vox_resolve_approval',
            is_error: false,
            result: { data: { resolved: true, approval_id: args?.args?.approval_id } },
          };
        }
        if (cmd === 'get_task_diff') {
          return 'diff --git a/src/lib.rs b/src/lib.rs\n+pub fn verified() {}';
        }
        return origInvoke(cmd, args);
      };
    });

    await page.goto('/');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await expect(page.getByTestId('select-approval-REV-42')).toBeVisible();

    await page.getByTestId('approvals-filter-reviews').click();
    await expect(page.getByText('rm -rf build')).toHaveCount(0);
    await expect(
      page.getByRole('cell', { name: '[floor:task_review] Review required for task 42' }),
    ).toBeVisible();
    await expect(page.getByRole('checkbox')).toHaveCount(0);
    await expect(page.getByTestId('approvals-inspector-pane')).toContainText('task_review');

    await page.getByTestId('inspector-inspect-diff-btn').click();
    await expect(page.getByTestId('inspector-diff-preview')).toContainText('pub fn verified()');

    await page.getByTestId('inspector-approve-btn').click();
    await expect(page.getByRole('status').getByText('Approved')).toBeVisible();
    await expect(page.getByTestId('select-approval-REV-42')).toHaveCount(0);
  });

  test('NeedsYouSurface renders zero demo data, shows [Auto-Steered] withheld card, and submits inline Answer', async ({
    page,
  }) => {
    await addMockInitScript(page, installTauriMock, 'needs-you');
    await page.addInitScript(() => {
      const w = window as any;
      const origInvoke = w.__TAURI_INTERNALS__?.invoke?.bind(w.__TAURI_INTERNALS__);
      w.__V135_FEEDBACK__ = {
        needs_you: [],
        withheld: [
          {
            id: 'FB-W42',
            kind: 'clarification',
            prompt: 'Should I rename the helper before updating tests?',
            options: [],
            gates: [],
            doubted_task_id: null,
            surface: 'withheld',
            info_gain_bits: 0.14,
            cost_ms: 0,
            meta: {
              channel: 'vox_chat_message',
              pester_kind: 'permission_pester',
              auto_steered: true,
              policy_reason: 'permission_pester_suppressed_standard',
            },
          },
        ],
      };
      w.__TAURI_INTERNALS__.invoke = async (cmd: string, args: any) => {
        if (cmd === 'invoke_mcp_tool' && args?.tool === 'vox_feedback_list') {
          return { tool: 'vox_feedback_list', is_error: false, result: { success: true, data: w.__V135_FEEDBACK__ } };
        }
        if (cmd === 'invoke_mcp_tool' && args?.tool === 'vox_resolve_feedback') {
          w.__TAURI_CALLS__.push({ cmd, args });
          w.__V135_FEEDBACK__.withheld = w.__V135_FEEDBACK__.withheld.filter(
            (r: any) => r.id !== args?.args?.feedback_id,
          );
          return { tool: 'vox_resolve_feedback', is_error: false, result: { success: true, data: { resolved: true } } };
        }
        return origInvoke(cmd, args);
      };
    });

    await page.goto('/');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await expect(page.getByTestId('needs-you-kpi-strip')).toBeVisible();
    const surface = page.getByRole('region', { name: 'Surface content' });
    await expect(surface).not.toContainText('anthropic/claude-sonnet');
    await expect(surface).not.toContainText('3 Running');
    await expect(surface).not.toContainText('PolicyGuard::strict_with_audit');
    await expect(page.getByTestId('feedback-auto-steered-badge-FB-W42')).toBeVisible();
    await expect(page.getByText(/vox_chat_message · permission_pester · 0\.14 bits/)).toBeVisible();

    await page.getByRole('button', { name: 'Should have asked — Answer' }).click();
    await page.getByLabel('Clarification answer text').fill('Ask before renaming exported helpers');
    await page.getByRole('button', { name: 'Send Answer' }).click();

    await expect(page.getByTestId('feedback-auto-steered-badge-FB-W42')).toHaveCount(0);
    const resolveCalls = await page.evaluate(() =>
      (window as any).__TAURI_CALLS__.filter(
        (c: any) => c.cmd === 'invoke_mcp_tool' && c.args?.tool === 'vox_resolve_feedback',
      ),
    );
    expect(resolveCalls).toHaveLength(1);
    expect(resolveCalls[0].args.args).toEqual({
      feedback_id: 'FB-W42',
      action: { action: 'answer', option: null, text: 'Ask before renaming exported helpers' },
    });
  });
});
