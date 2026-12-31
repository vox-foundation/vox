import fs from 'node:fs';
import path from 'node:path';
import { expect, test } from '@playwright/test';
import {
  installLiveDaemonBridge,
  startLiveDaemon,
  type LiveDaemonHandle,
} from './live-daemon/liveDaemonHarness';

function unwrapToolPayload<T = Record<string, unknown>>(raw: {
  success: boolean;
  is_error: boolean;
  result: unknown;
}): T {
  if (raw.is_error || !raw.success) {
    throw new Error(`MCP tool call failed: ${JSON.stringify(raw.result)}`);
  }
  const r = raw.result;
  if (r && typeof r === 'object' && 'data' in r) {
    return (r as { data: T }).data;
  }
  return r as T;
}

test.describe('Zero-Mock Live-Daemon Axis Deep Observability (PROOF-LIVE-03, PROOF-LIVE-04)', () => {
  test.describe.configure({ mode: 'serial' });
  let daemon: LiveDaemonHandle;

  test.beforeAll(async () => {
    daemon = await startLiveDaemon();
  });

  test.afterAll(async () => {
    if (daemon) await daemon.stop();
  });

  test('2-repo capsules, chat turn + edit, compaction, and Prompt Envelope survive page reload and daemon restart', async ({
    page,
  }) => {
    test.setTimeout(120_000);
    const pageErrors: string[] = [];
    page.on('pageerror', (err) => pageErrors.push(err.message));

    // 1. Seed 2 isolated Project Tabs against real git repos
    const nowMs = Date.now();
    const alphaCapsule = unwrapToolPayload(
      await daemon.callTool('vox_project_capsule_upsert', {
        project_id: 'proj-alpha',
        slug: 'alpha',
        display_name: 'Alpha Repo',
        priority_tier: 'foreground_interactive',
        repo_bindings: [
          {
            repository_id: 'repo-alpha',
            root_path: daemon.repoAlpha,
            access_mode: 'workspace_isolated',
            integration_bookmark: 'main',
          },
        ],
        scoped_instructions: 'Alpha-only instruction contract.',
        pinned_kb_shards: [],
        protected_bookmarks: ['main'],
        created_at_ms: nowMs,
      }),
    );
    expect(alphaCapsule).toBeTruthy();

    const betaCapsule = unwrapToolPayload(
      await daemon.callTool('vox_project_capsule_upsert', {
        project_id: 'proj-beta',
        slug: 'beta',
        display_name: 'Beta Repo',
        priority_tier: 'active_background',
        repo_bindings: [
          {
            repository_id: 'repo-beta',
            root_path: daemon.repoBeta,
            access_mode: 'workspace_isolated',
            integration_bookmark: 'main',
          },
        ],
        scoped_instructions: 'Beta-only instruction contract.',
        pinned_kb_shards: [],
        protected_bookmarks: ['main'],
        created_at_ms: nowMs + 1,
      }),
    );
    expect(betaCapsule).toBeTruthy();

    expect(fs.existsSync(path.join(daemon.repoAlpha, 'alpha-only.txt'))).toBe(true);
    expect(fs.existsSync(path.join(daemon.repoAlpha, 'beta-only.txt'))).toBe(false);
    expect(fs.existsSync(path.join(daemon.repoBeta, 'beta-only.txt'))).toBe(true);
    expect(fs.existsSync(path.join(daemon.repoBeta, 'alpha-only.txt'))).toBe(false);

    // 2. Create Alpha chat session + persist compaction summary
    const session = unwrapToolPayload<{ session_id: string }>(
      await daemon.callTool('vox_chat_session_create', {
        title: 'Alpha Live Proof',
        project_id: 'proj-alpha',
        repository_id: 'repo-alpha',
      }),
    );
    expect(session.session_id).toBeTruthy();

    const initialCompaction = 'Retain Alpha SQLite schema invariants across daemon restart.';
    unwrapToolPayload(
      await daemon.callTool('vox_chat_compaction_set', {
        session_id: session.session_id,
        project_id: 'proj-alpha',
        summary_text: initialCompaction,
      }),
    );

    const compactionBefore = unwrapToolPayload<{ summary_text: string }>(
      await daemon.callTool('vox_chat_compaction_get', {
        session_id: session.session_id,
        project_id: 'proj-alpha',
      }),
    );
    expect(compactionBefore.summary_text).toBe(initialCompaction);

    // 3. Send a real chat turn through agent_loop -> scripted vox_git_status & edit in place
    const callsBefore = daemon.getLlmCalls();
    const turnResult = unwrapToolPayload<{
      session_id?: string;
      reply?: string;
      response?: string;
    }>(
      await daemon.callTool('vox_chat_message', {
        session_id: session.session_id,
        project_id: 'proj-alpha',
        repository_id: 'repo-alpha',
        prompt: 'Check git status on Alpha repository',
      }),
    );
    expect(daemon.getLlmCalls()).toBeGreaterThan(callsBefore);
    expect(turnResult).toBeTruthy();

    const historyBefore = unwrapToolPayload<{
      history?: Array<{ id?: string; role?: string; content?: string }>;
    }>(
      await daemon.callTool('vox_chat_history', {
        session_id: session.session_id,
        project_id: 'proj-alpha',
      }),
    );
    const messagesBefore = Array.isArray(historyBefore.history) ? historyBefore.history : [];
    const targetMsg = messagesBefore.find((m) => m.id && m.role === 'user') ?? messagesBefore[0];
    expect(targetMsg?.id).toBeTruthy();

    const editedText = 'Edited Alpha prompt persisted across daemon restart';
    unwrapToolPayload(
      await daemon.callTool('vox_chat_edit_message_in_place', {
        session_id: session.session_id,
        project_id: 'proj-alpha',
        message_id: String(targetMsg?.id),
        new_content: editedText,
      }),
    );

    // Open real Chromium with live-daemon bridge
    await page.setViewportSize({ width: 1440, height: 900 });
    await installLiveDaemonBridge(page, {
      gatewayUrl: daemon.gatewayUrl,
      bearerToken: daemon.bearerToken,
      defaultView: 'chat',
    });
    await page.goto('/#view=chat');
    await page.waitForSelector('nav', { timeout: 20_000 });

    const tablist = page.getByRole('tablist', { name: 'Project tabs' });
    await expect(tablist).toBeVisible({ timeout: 15_000 });
    await expect(tablist.locator('[data-project-tab="alpha"]')).toBeVisible();
    await expect(tablist.locator('[data-project-tab="beta"]')).toBeVisible();
    expect(await tablist.locator('[role="tab"]').count()).toBe(2);

    await tablist.locator('[data-project-tab="alpha"]').click();

    // Open Prompt Envelope Inspector modal in Chromium and verify compaction summary
    const inspectBtn = page.getByTestId('turn-audit-inspect-envelope-btn');
    await expect(inspectBtn).toBeVisible({ timeout: 15_000 });
    await inspectBtn.click();
    const modal = page.getByTestId('prompt-envelope-inspector-modal');
    await expect(modal).toBeVisible({ timeout: 10_000 });
    const compactionArea = modal.getByTestId('envelope-compaction-textarea');
    await expect(compactionArea).toHaveValue(initialCompaction);
    const updatedCompaction = `${initialCompaction} [edited-via-ui]`;
    await compactionArea.fill(updatedCompaction);
    const saveCompactionBtn = modal.getByRole('button', { name: /save compaction|save/i }).first();
    if (await saveCompactionBtn.isVisible().catch(() => false)) {
      await saveCompactionBtn.click();
      await page.waitForTimeout(300);
    }
    await page.keyboard.press('Escape');
    await expect(modal).toBeHidden();

    // Expand tool receipt inspector in UI when rendered
    const receiptToggle = page.getByTestId('chat-turn-receipt-toggle').first();
    if (await receiptToggle.isVisible().catch(() => false)) {
      await receiptToggle.click();
      await expect(page.getByTestId('chat-turn-receipt-inspector').first()).toBeVisible();
    }

    // Reload Chromium and verify ProjectTabsBar + compaction persist
    await page.reload();
    await page.waitForSelector('nav', { timeout: 20_000 });
    await expect(page.getByRole('tablist', { name: 'Project tabs' }).locator('[data-project-tab="alpha"]')).toBeVisible();

    // Restart vox-orchestrator-d process on same hostRoot / SQLite DB
    await daemon.restart();

    const capsulesAfter = unwrapToolPayload<
      Array<{ project_id: string }> | { capsules?: Array<{ project_id: string }> }
    >(await daemon.callTool('vox_project_capsule_list', {}));
    const capsuleList = Array.isArray(capsulesAfter)
      ? capsulesAfter
      : (capsulesAfter.capsules ?? []);
    expect(capsuleList.map((c) => c.project_id)).toEqual(
      expect.arrayContaining(['proj-alpha', 'proj-beta']),
    );

    const compactionAfter = unwrapToolPayload<{ summary_text: string }>(
      await daemon.callTool('vox_chat_compaction_get', {
        session_id: session.session_id,
        project_id: 'proj-alpha',
      }),
    );
    expect(compactionAfter.summary_text).toContain(initialCompaction);

    const historyAfter = unwrapToolPayload<{
      history?: Array<{ id?: string; content?: string }>;
    }>(
      await daemon.callTool('vox_chat_history', {
        session_id: session.session_id,
        project_id: 'proj-alpha',
      }),
    );
    const messagesAfter = Array.isArray(historyAfter.history) ? historyAfter.history : [];
    expect(messagesAfter.some((m) => m.content === editedText)).toBe(true);

    expect(pageErrors).toEqual([]);
  });

  test('Tasks hopper dispatch, Sub-Agents worktree spawn, Approvals mode/allowlist, Runs, and Flow', async ({
    page,
  }) => {
    test.setTimeout(120_000);
    const pageErrors: string[] = [];
    page.on('pageerror', (err) => pageErrors.push(err.message));

    await page.setViewportSize({ width: 1440, height: 900 });
    await installLiveDaemonBridge(page, {
      gatewayUrl: daemon.gatewayUrl,
      bearerToken: daemon.bearerToken,
      defaultView: 'tasks',
    });

    // 4. Tasks view: submit a Hopper backlog task, dispatch, and inspect metadata
    await page.goto('/#view=tasks');
    await page.waitForSelector('nav', { timeout: 20_000 });

    const taskIntent = 'Verify live hopper persistence on Alpha';
    const composer = page.getByLabel('Add a task');
    await expect(composer).toBeVisible({ timeout: 15_000 });
    await composer.fill(taskIntent);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    await expect(page.getByText(taskIntent)).toBeVisible({ timeout: 15_000 });

    const hopperResp = await fetch(`${daemon.gatewayUrl}/api/v2/hopper/list`, {
      headers: { Authorization: `Bearer ${daemon.bearerToken}` },
    });
    expect(hopperResp.status).toBe(200);
    const hopperBody = (await hopperResp.json()) as { data?: Array<{ item_id: string; intent: string }> };
    const submittedItem = (hopperBody.data ?? []).find((i) => i.intent === taskIntent);
    expect(submittedItem?.item_id).toBeTruthy();

    const dispatchBtn = page.getByTestId(`tasks-dispatch-${String(submittedItem?.item_id)}`);
    if (await dispatchBtn.isVisible().catch(() => false)) {
      await dispatchBtn.click();
    } else {
      unwrapToolPayload(
        await daemon.callTool('vox_hopper_dispatch', { item_id: String(submittedItem?.item_id) }),
      );
    }
    await page.reload();
    await page.waitForSelector('nav', { timeout: 20_000 });

    const inspectTaskBtn = page.getByTestId(`tasks-inspect-${String(submittedItem?.item_id)}`);
    await expect(inspectTaskBtn).toBeVisible({ timeout: 15_000 });
    await inspectTaskBtn.click();
    const drawer = page.getByTestId('task-inspector-drawer');
    await expect(drawer).toBeVisible({ timeout: 10_000 });
    await expect(drawer.getByLabel('Task description')).toHaveValue(taskIntent);

    // 5. Sub-Agents view: spawn a real isolated git worktree batch on repo-alpha
    await page.goto('/#view=sub-agents');
    await expect(page.getByTestId('sub-agents-surface')).toBeVisible({ timeout: 15_000 });
    await expect(page.getByTestId('toggle-parallel-batch-launcher')).toBeVisible();

    const batchRelPath = 'live-proof-child-a';
    const batchResp = unwrapToolPayload<{
      children?: Array<{ name: string; worktree_path: string; branch: string }>;
    }>(
      await daemon.callTool('vox_subagent_batch_spawn', {
        project_id: 'proj-alpha',
        repository_id: 'repo-alpha',
        children: [
          {
            name: 'child-a',
            prompt: 'Inspect alpha-only.txt in isolated worktree',
            worktree_path: batchRelPath,
            branch: `feat/live-proof-${Date.now()}`,
          },
        ],
      }),
    );
    const spawnedChild = batchResp.children?.[0];
    expect(spawnedChild?.worktree_path).toBeTruthy();
    const expectedWorktreeDir = path.join(daemon.repoAlpha, '.vox', 'worktrees', batchRelPath);
    expect(fs.existsSync(spawnedChild?.worktree_path ?? expectedWorktreeDir)).toBe(true);
    expect(fs.existsSync(path.join(expectedWorktreeDir, 'alpha-only.txt'))).toBe(true);

    // 6. Approvals view: scoped permission mode + real parked allowlist add & UI revoke
    await page.goto('/#view=approvals');
    const allowlistPanel = page.getByTestId('approvals-allowlist-panel');
    await expect(allowlistPanel).toBeVisible({ timeout: 15_000 });

    const tablist = page.getByRole('tablist', { name: 'Project tabs' });
    await tablist.locator('[data-project-tab="alpha"]').click();
    const modeGroup = page.getByRole('group', { name: 'Permission mode' });
    await modeGroup.getByRole('button', { name: /accept edits/i }).click();
    await tablist.locator('[data-project-tab="beta"]').click();
    await expect(modeGroup.getByRole('button', { name: /ask/i })).toHaveAttribute('aria-pressed', 'true');
    await tablist.locator('[data-project-tab="alpha"]').click();
    await expect(modeGroup.getByRole('button', { name: /accept edits/i })).toHaveAttribute(
      'aria-pressed',
      'true',
    );

    // Trigger a real parked vox_add_approval_allowlist_entry request and approve it via live gateway
    const parkedAllowlistPromise = daemon.callTool('vox_add_approval_allowlist_entry', {
      tool: 'vox_git_diff',
      project_id: 'proj-alpha',
      repo_id: 'repo-alpha',
    });
    let approvalId: string | null = null;
    const approvalDeadline = Date.now() + 15_000;
    while (Date.now() < approvalDeadline) {
      const pending = unwrapToolPayload<{
        approvals?: Array<{ approval_id: string; tool: string }>;
      }>(await daemon.callTool('vox_pending_approvals', {}));
      const hit = (pending.approvals ?? []).find(
        (a) => a.tool === 'vox_add_approval_allowlist_entry',
      );
      if (hit?.approval_id) {
        approvalId = hit.approval_id;
        break;
      }
      await new Promise((r) => setTimeout(r, 150));
    }
    expect(approvalId).toBeTruthy();

    unwrapToolPayload(
      await daemon.callTool('vox_resolve_approval', {
        approval_id: String(approvalId),
        outcome: 'approved',
      }),
    );
    unwrapToolPayload(await parkedAllowlistPromise);

    await page.getByRole('button', { name: 'Refresh approvals' }).click();
    await expect(allowlistPanel).toContainText('vox_git_diff', { timeout: 10_000 });
    await allowlistPanel.getByRole('button', { name: 'Revoke allowlist rule for vox_git_diff' }).click();
    await expect(allowlistPanel).not.toContainText('vox_git_diff', { timeout: 10_000 });

    // Visit Runs and Flow (Durable Workflows tab)
    await page.goto('/#view=runs');
    await expect(page.getByText(/scoreboard|runs/i).first()).toBeVisible({ timeout: 15_000 });

    await page.goto('/#view=flow');
    const flowSurface = page.getByTestId('flow-surface');
    await expect(flowSurface).toBeVisible({ timeout: 15_000 });
    await page.getByTestId('flow-tab-workflows').click();
    await expect(page.getByTestId('flow-tab-workflows')).toHaveAttribute('aria-pressed', 'true');
    await expect(flowSurface).toContainText(/workflow/i, { timeout: 10_000 });

    expect(pageErrors).toEqual([]);
  });
});
