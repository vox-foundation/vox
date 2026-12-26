/** End-to-end verification for the One-Tab-Per-Project Command Center. */
import { test, expect } from '@playwright/test';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';

test.describe('Project Tabs Command Center', () => {
  test.beforeEach(async ({ page }) => {
    await addMockInitScript(page, installTauriMock, 'repository');
    await page.addInitScript(() => {
      const origInvoke = (window as any).__TAURI_INTERNALS__?.invoke;
      const capsules = [
        {
          project_id: 'proj-alpha',
          slug: 'alpha',
          display_name: 'Alpha Platform',
          priority_tier: 'foreground_interactive',
          repo_bindings: [
            { repository_id: 'vox-api', root_path: '/repo/vox-api', access_mode: 'workspace_isolated', integration_bookmark: 'proj/alpha/integration' },
            { repository_id: 'vox-web', root_path: '/repo/vox-web', access_mode: 'workspace_isolated', integration_bookmark: 'proj/alpha/integration' },
          ],
          scoped_instructions: 'Alpha instructions for API and Web.',
          pinned_kb_shards: ['kb:alpha/contract'],
          protected_bookmarks: ['main'],
          created_at_ms: 1,
        },
        {
          project_id: 'proj-beta',
          slug: 'beta',
          display_name: 'Beta Shared',
          priority_tier: 'active_background',
          repo_bindings: [
            { repository_id: 'vox-api', root_path: '/repo/vox-api', access_mode: 'workspace_isolated', integration_bookmark: 'proj/beta/integration' },
          ],
          scoped_instructions: 'Beta instructions for shared library.',
          pinned_kb_shards: ['kb:beta/rules'],
          protected_bookmarks: ['main'],
          created_at_ms: 2,
        },
      ];
      const workspaces: Record<string, any[]> = {
        'proj-alpha': [
          {
            project_id: 'proj-alpha',
            repository_id: 'vox-api',
            workspace_name: 'ws-alpha-api-s1',
            agent_slot: 's1',
            change_id: 'kqxmtpvz',
            commit_id: 'a1b2c3d4',
            op_id: 'op-alpha-1',
            freshness: 'conflict',
            conflict_count: 1,
            preview_port: 41000,
            target_slot: 'ws-slot-0',
            dag_nodes: [
              {
                change_id: 'kqxmtpvz',
                commit_id: 'a1b2c3d4',
                description: 'Alpha API change',
                bookmarks: ['main'],
                protected_bookmark: true,
                conflict_count: 1,
                conflict_sides: ['alpha side', 'beta side'],
                parent_change_ids: [],
                is_working_copy: true,
              },
            ],
          },
        ],
        'proj-beta': [
          {
            project_id: 'proj-beta',
            repository_id: 'vox-api',
            workspace_name: 'ws-beta-api-s2',
            agent_slot: 's2',
            change_id: 'yzwxuvts',
            commit_id: 'd4c3b2a1',
            op_id: 'op-beta-1',
            freshness: 'fresh',
            conflict_count: 0,
            preview_port: 41010,
            target_slot: 'ws-slot-1',
            dag_nodes: [
              {
                change_id: 'yzwxuvts',
                commit_id: 'd4c3b2a1',
                description: 'Beta shared change',
                bookmarks: [],
                protected_bookmark: false,
                conflict_count: 0,
                conflict_sides: [],
                parent_change_ids: [],
                is_working_copy: true,
              },
            ],
          },
        ],
      };
      const scheduler = {
        active_local_model: 'qwen3-coder-32b',
        foreground_share_pct: 62,
        entries: [
          {
            task_id: 'task-101',
            agent_source: 'ui_tab',
            breakdown: {
              task_id: 'task-101',
              project_id: 'proj-alpha',
              tier: 'foreground_interactive',
              base_weight: 100,
              wait_ms: 400,
              grace_remaining_ms: 1600,
              pity_bonus: 0,
              ceiling_remaining_ms: 14600,
              ceiling_override: false,
              affinity_bonus: 25,
              swap_penalty: 0,
              total_score: 125,
              queue_position: 1,
              dispatch_target: 'local_gpu',
            },
          },
        ],
      };
      (window as any).__PROJECT_TAB_CALLS__ = [];
      if (origInvoke && (window as any).__TAURI_INTERNALS__) {
        (window as any).__TAURI_INTERNALS__.invoke = async (cmd: string, args: any) => {
          if (cmd === 'invoke_mcp_tool') {
            const tool = args?.tool;
            if (tool === 'vox_project_capsule_list') {
              return { is_error: false, result: capsules };
            }
            if (tool === 'vox_jj_workspace_status') {
              const pid = args?.args?.project_id;
              return { is_error: false, result: pid ? workspaces[pid] ?? [] : [] };
            }
            if (tool === 'vox_scheduler_queue_status') {
              return { is_error: false, result: scheduler };
            }
            if (tool === 'vox_jj_op_restore') {
              (window as any).__PROJECT_TAB_CALLS__.push({ tool, args: args?.args });
              return {
                is_error: false,
                result: {
                  repository_id: args?.args?.repository_id,
                  restored_op_id: args?.args?.op_id,
                  change_id: 'kqxmtpvz',
                },
              };
            }
          }
          return origInvoke(cmd, args);
        };
      }
    });
  });

  test('switches multi-repo project tabs and confirms op restore without overflow', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (err) => errors.push(err.message));

    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/');
    await page.waitForSelector('[data-slot="project-tabs-bar"]', { timeout: 15_000 });

    await expect(page.getByRole('tab', { name: /Alpha Platform/i })).toBeVisible();
    await expect(page.getByRole('tab', { name: /Beta Shared/i })).toBeVisible();

    const overflow1280 = await page.evaluate(
      () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
    );
    expect(overflow1280).toBe(false);

    await page.getByRole('tab', { name: /Beta Shared/i }).click();
    await expect(page.getByText('Beta instructions for shared library.')).toBeVisible();
    await expect(page.getByText('yzwxuvts', { exact: true })).toBeVisible();

    await page.getByRole('button', { name: /Restore Checkpoint/i }).click();
    await expect(page.getByRole('alertdialog', { name: /Confirm restore checkpoint/i })).toBeVisible();
    await page.getByRole('button', { name: /Confirm Restore/i }).click();

    const calls = await page.evaluate(() => (window as any).__PROJECT_TAB_CALLS__);
    expect(calls).toHaveLength(1);
    expect(calls[0]).toMatchObject({
      tool: 'vox_jj_op_restore',
      args: { repository_id: 'vox-api', op_id: 'op-beta-1' },
    });

    await page.setViewportSize({ width: 960, height: 640 });
    const overflow960 = await page.evaluate(
      () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
    );
    expect(overflow960).toBe(false);
    expect(errors).toEqual([]);
  });
});
