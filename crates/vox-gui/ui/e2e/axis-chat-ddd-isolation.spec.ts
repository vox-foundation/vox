/**
 * SEC-DDD-03: Stateful E2E verification of Axis Project Tabs, multi-repo bindings,
 * tab-switch isolation, task CRUD persistence across reload, and honest Turn Audit
 * + Live Activity & Locks rendering.
 */
import { test, expect } from '@playwright/test';
import { installStatefulAxisMock } from './lib/tauriMockStateful';

test.describe('Axis Chat DDD isolation & stateful persistence', () => {
  test.beforeEach(async ({ page }) => {
    await installStatefulAxisMock(page, { initialView: 'chat' });
    await page.setViewportSize({ width: 1400, height: 900 });
  });

  test('proves Project Tabs tablist purity, multi-repo bindings, tab isolation, task CRUD persistence, and honest audit decks', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (err) => errors.push(err.message));

    await page.goto('/#view=chat');
    await page.waitForSelector('[data-slot="project-tabs-bar"]', { timeout: 15_000 });

    // (a) Create a second Project Tab and verify role="tablist" contains ONLY role="tab" elements
    await page.getByRole('button', { name: /New Project/i }).click();
    const createForm = page.getByRole('form', { name: /Create project/i });
    await createForm.getByLabel('Slug').fill('payments');
    await createForm.getByLabel('Display name').fill('Payments Core');
    await createForm.getByLabel('Repository path').fill('/workspace/payments-core');
    await createForm.getByRole('button', { name: /Create Project/i }).click();

    await expect(page.getByRole('tab', { name: /Payments Core/i })).toHaveAttribute('aria-selected', 'true');

    const tablist = page.getByRole('tablist', { name: 'Project tabs' });
    const tablistCheck = await tablist.evaluate((el) => {
      const children = Array.from(el.children);
      const nonTabRoles = children
        .filter((child) => child.getAttribute('role') !== 'tab')
        .map((child) => `${child.tagName}:${child.getAttribute('role') ?? 'none'}`);
      const hasSettingsInside = Boolean(el.querySelector('[data-project-settings]'));
      return {
        childCount: children.length,
        nonTabRoles,
        hasSettingsInside,
      };
    });
    expect(tablistCheck.childCount).toBe(2);
    expect(tablistCheck.nonTabRoles).toEqual([]);
    expect(tablistCheck.hasSettingsInside).toBe(false);
    // Sibling settings trigger lives strictly outside role="tablist"
    const settingsBtn = page.locator('[data-project-settings="payments"]');
    await expect(settingsBtn).toBeVisible();

    // (b) Multi-repo binding management in ProjectRepoPopover
    await settingsBtn.click();
    const popover = page.getByRole('region', { name: 'Payments Core settings' });
    await expect(popover).toBeVisible();
    await expect(popover.getByText('Repositories (1)')).toBeVisible();

    await popover.getByRole('button', { name: /Add Repo/i }).click();
    await popover.getByLabel('Repository ID').fill('payments-worker');
    await popover.getByLabel('Root path').fill('/workspace/payments-worker');
    await popover.getByRole('button', { name: /Save Repo/i }).click();

    await expect(popover.getByText('Repositories (2)')).toBeVisible();
    await expect(popover.getByText('payments-worker', { exact: true })).toBeVisible();

    // Close popover
    await popover.getByRole('button', { name: 'Close project settings' }).click();

    // (c) Tab switch isolation: Alpha still has 1 repo, Payments keeps 2 repos
    await page.getByRole('tab', { name: /Alpha Platform/i }).click();
    await expect(page.getByRole('tab', { name: /Alpha Platform/i })).toHaveAttribute('aria-selected', 'true');
    await page.locator('[data-project-settings="alpha"]').click();
    const alphaPopover = page.getByRole('region', { name: 'Alpha Platform settings' });
    await expect(alphaPopover.getByText('Repositories (1)')).toBeVisible();
    await expect(alphaPopover.getByText('payments-worker')).toHaveCount(0);
    await alphaPopover.getByRole('button', { name: 'Close project settings' }).click();

    // Verify stateful mock rejected invalid duplicate slug and empty repo list
    const validationCheck = await page.evaluate(async () => {
      const invoke = (window as any).__TAURI_INTERNALS__.invoke;
      const dupSlug = await invoke('invoke_mcp_tool', {
        tool: 'vox_project_capsule_upsert',
        args: {
          project_id: 'proj-dup',
          slug: 'payments',
          display_name: 'Duplicate',
          priority_tier: 'foreground_interactive',
          repo_bindings: [
            {
              repository_id: 'dup-repo',
              root_path: '/workspace/dup',
              access_mode: 'workspace_isolated',
              integration_bookmark: 'proj/dup/integration',
            },
          ],
        },
      });
      const zeroRepos = await invoke('invoke_mcp_tool', {
        tool: 'vox_project_capsule_upsert',
        args: {
          project_id: 'proj-alpha',
          slug: 'alpha',
          display_name: 'Alpha Platform',
          priority_tier: 'foreground_interactive',
          repo_bindings: [],
        },
      });
      return { dupSlugError: dupSlug.is_error, zeroReposError: zeroRepos.is_error };
    });
    expect(validationCheck.dupSlugError).toBe(true);
    expect(validationCheck.zeroReposError).toBe(true);

    // Switch back to Payments Core and confirm 2 repos survived the switch
    await page.getByRole('tab', { name: /Payments Core/i }).click();
    await page.locator('[data-project-settings="payments"]').click();
    const paymentsAgain = page.getByRole('region', { name: 'Payments Core settings' });
    await expect(paymentsAgain.getByText('Repositories (2)')).toBeVisible();
    await paymentsAgain.getByRole('button', { name: 'Close project settings' }).click();

    // (d) Task creation / rename / toggle / cancel persistence in ChatExecutionRail
    await page.getByRole('tab', { name: /Alpha Platform/i }).click();
    const rail = page.getByRole('complementary', { name: 'Execution rail' });
    await expect(rail).toBeVisible();

    const addInput = rail.getByTestId('execution-rail-add-task-input');
    await addInput.fill('Ship isolation check');
    await rail.getByTestId('execution-rail-add-task-btn').click();
    await expect(rail.getByText('Ship isolation check')).toBeVisible();

    // Rename the newly created task (hop-1)
    await rail.getByTestId('execution-rail-task-edit-hop-1').click();
    const editInput = rail.getByTestId('execution-rail-task-edit-input');
    await editInput.fill('Ship DDD isolation check');
    await editInput.press('Enter');
    await expect(rail.getByText('Ship DDD isolation check')).toBeVisible();

    // Toggle done -> appears under Done / Cancelled
    await rail.getByTestId('execution-rail-task-toggle-hop-1').click();
    const doneToggle = rail.getByTestId('execution-rail-show-done-toggle');
    await expect(doneToggle).toContainText('Done / Cancelled (1)');
    await doneToggle.click();
    await expect(rail.getByText('Ship DDD isolation check')).toBeVisible();

    // Create a second task (hop-2) and cancel it
    await addInput.fill('Disposable scratch task');
    await rail.getByTestId('execution-rail-add-task-btn').click();
    await expect(rail.getByText('Disposable scratch task')).toBeVisible();
    await rail.getByTestId('execution-rail-task-remove-hop-2').click();
    await expect(rail.getByText('Disposable scratch task')).toHaveCount(0);

    // Reload and verify stateful sessionStorage-backed persistence
    await page.reload();
    await page.waitForSelector('[data-slot="project-tabs-bar"]', { timeout: 15_000 });
    await expect(page.getByRole('tab', { name: /Payments Core/i })).toBeVisible();
    const snap = await page.evaluate(() => (window as any).__STATEFUL_AXIS_MOCK__.snapshot());
    const hop1 = snap.hopper.find((t: any) => t.item_id === 'hop-1');
    const hop2 = snap.hopper.find((t: any) => t.item_id === 'hop-2');
    expect(hop1?.intent).toBe('Ship DDD isolation check');
    expect(hop1?.state).toBe('done');
    expect(hop2?.state).toBe('cancelled');

    // (e) Honest Turn Audit + Live Activity & Locks rendering (zero fake pass copy)
    const railAfter = page.getByRole('complementary', { name: 'Execution rail' });
    const auditDeck = railAfter.getByTestId('execution-rail-audit-deck');
    await expect(auditDeck).toBeVisible();
    await expect(auditDeck).toContainText('Turn Audit');
    const liveActivity = railAfter.getByTestId('execution-rail-live-activity');
    await expect(liveActivity).toBeVisible();
    await expect(railAfter.getByTestId('execution-rail-transport-pill')).toContainText(/Local Daemon|Remote Gateway|Replaying\.\.\./);

    // Verify live agent Aquila + lock rows render from orch-status
    const aquilaRow = liveActivity.getByTestId('execution-rail-live-agent-1');
    await expect(aquilaRow).toBeVisible();
    await expect(aquilaRow).toContainText('Aquila');
    await expect(aquilaRow).toContainText('editing');
    await expect(liveActivity.getByTestId('execution-rail-file-lock-row')).toContainText('vox-api:src/lib.rs');
    await expect(liveActivity.getByTestId('execution-rail-resource-lock-row')).toContainText('db://alpha/session');
    await expect(liveActivity.getByTestId('execution-rail-resource-lock-row')).toContainText('Aquila');

    // Pause Aquila -> reload -> verify paused state persists -> Resume
    await liveActivity.getByTestId('execution-rail-agent-pause-1').click();
    await expect(aquilaRow).toContainText('paused');
    await expect(liveActivity.getByTestId('execution-rail-agent-resume-1')).toBeVisible();

    await page.reload();
    await page.waitForSelector('[data-slot="project-tabs-bar"]', { timeout: 15_000 });
    const railReloaded = page.getByRole('complementary', { name: 'Execution rail' });
    const liveReloaded = railReloaded.getByTestId('execution-rail-live-activity');
    const aquilaReloaded = liveReloaded.getByTestId('execution-rail-live-agent-1');
    await expect(aquilaReloaded).toContainText('Aquila');
    await expect(aquilaReloaded).toContainText('paused');
    await expect(liveReloaded.getByTestId('execution-rail-file-lock-row')).toContainText('vox-api:src/lib.rs');
    await expect(liveReloaded.getByTestId('execution-rail-resource-lock-row')).toContainText('db://alpha/session');

    await liveReloaded.getByTestId('execution-rail-agent-resume-1').click();
    await expect(aquilaReloaded).toContainText('editing');
    await expect(liveReloaded.getByTestId('execution-rail-agent-pause-1')).toBeVisible();

    const railText = (await railReloaded.textContent()) ?? '';
    expect(railText).not.toMatch(/All checks passing/i);
    expect(railText).not.toMatch(/100% pass rate/i);
    expect(await railReloaded.locator('select').count()).toBe(0);

    expect(errors).toEqual([]);
  });
});
