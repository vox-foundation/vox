/** Scenario D: 1280x800 Light & Dark CV layout critique capture for v12.4. */
import { test, expect } from '@playwright/test';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { installTauriMock } from '../lib/tauriMock';
import { addMockInitScript } from '../lib/tauriMockShared';

const OUT_DIR = process.env.VOX_V124_CV_DIR ?? '/tmp/v124-cv-screenshots';

test.describe('v12.4 Scenario D — Project Command Center CV Capture', () => {
  test('captures 1280x800 light & dark screenshots and asserts structural layout invariants', async ({ page }) => {
    fs.mkdirSync(OUT_DIR, { recursive: true });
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
          scoped_instructions: 'Keep backend contract DTOs synchronized with frontend consumers.',
          pinned_kb_shards: ['kb:alpha/contract', 'kb:alpha/jj-rules'],
          protected_bookmarks: ['main', 'proj/alpha/integration'],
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
          scoped_instructions: 'Shared runtime optimization pass.',
          pinned_kb_shards: ['kb:beta/perf'],
          protected_bookmarks: ['main'],
          created_at_ms: 2,
        },
      ];
      const workspaces = {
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
                description: 'Alpha API schema update',
                bookmarks: ['main'],
                protected_bookmark: true,
                conflict_count: 1,
                conflict_sides: ['alpha side', 'beta side'],
                parent_change_ids: [],
                is_working_copy: true,
              },
            ],
          },
          {
            project_id: 'proj-alpha',
            repository_id: 'vox-web',
            workspace_name: 'ws-alpha-web-s1',
            agent_slot: 's1',
            change_id: 'qrstuvwx',
            commit_id: '99887766',
            op_id: 'op-alpha-web-1',
            freshness: 'fresh',
            conflict_count: 0,
            preview_port: 41010,
            target_slot: 'ws-slot-1',
            dag_nodes: [],
          },
        ],
      };
      const scheduler = {
        active_local_model: 'qwen3-coder-32b',
        foreground_share_pct: 64,
        entries: [
          {
            task_id: 'task-101',
            agent_source: 'ui_tab',
            breakdown: {
              task_id: 'task-101',
              project_id: 'proj-alpha',
              tier: 'foreground_interactive',
              base_weight: 100,
              wait_ms: 420,
              grace_remaining_ms: 1580,
              pity_bonus: 0,
              ceiling_remaining_ms: 14580,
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
      if (origInvoke && (window as any).__TAURI_INTERNALS__) {
        (window as any).__TAURI_INTERNALS__.invoke = async (cmd: string, args: any) => {
          if (cmd === 'invoke_mcp_tool') {
            const tool = args?.tool;
            if (tool === 'vox_project_capsule_list') return { is_error: false, result: capsules };
            if (tool === 'vox_jj_workspace_status') {
              return { is_error: false, result: (workspaces as any)[args?.args?.project_id] ?? [] };
            }
            if (tool === 'vox_scheduler_queue_status') return { is_error: false, result: scheduler };
          }
          return origInvoke(cmd, args);
        };
      }
    });

    await page.setViewportSize({ width: 1280, height: 800 });
    await page.emulateMedia({ colorScheme: 'light' });
    await page.goto('/');
    await page.waitForSelector('[data-slot="project-tabs-bar"]', { timeout: 15_000 });
    await expect(page.getByText('kqxmtpvz', { exact: true })).toBeVisible();
    const overflowLight = await page.evaluate(
      () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
    );
    expect(overflowLight).toBe(false);
    await page.screenshot({ path: path.join(OUT_DIR, 'v124-command-center-light-1280x800.png'), fullPage: false });

    await page.emulateMedia({ colorScheme: 'dark' });
    await page.reload();
    await page.waitForSelector('[data-slot="project-tabs-bar"]', { timeout: 15_000 });
    await page.evaluate(() => {
      document.documentElement.setAttribute('data-theme', 'void');
    });
    await expect(page.getByText('kqxmtpvz', { exact: true })).toBeVisible();
    const overflowDark = await page.evaluate(
      () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
    );
    expect(overflowDark).toBe(false);
    await page.screenshot({ path: path.join(OUT_DIR, 'v124-command-center-dark-1280x800.png'), fullPage: false });
  });
});
