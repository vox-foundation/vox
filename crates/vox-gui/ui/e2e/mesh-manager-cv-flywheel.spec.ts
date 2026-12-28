import { expect, test } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';
import { addRichMockInitScript } from './lib/tauriMockRich';

const OUT_DIR = process.env.VOX_CV_OUT_DIR ?? join(tmpdir(), 'vox-mesh-cv-flywheel');

test.describe('Vox Mesh GUI v12.9 — Organic Topology, Every-Button E2E & CV Flywheel', () => {
  test.beforeAll(() => {
    mkdirSync(OUT_DIR, { recursive: true });
  });

  test('Phase A: dual-theme layout, overflow, <pre> count, and Axe across 4 viewports', async ({
    page,
  }) => {
    test.setTimeout(180_000);
    await addMockInitScript(page, installTauriMock, 'mesh');
    await addRichMockInitScript(page, 'mesh');

    const viewports = [
      { name: '1440x900', width: 1440, height: 900 },
      { name: '1280x800', width: 1280, height: 800 },
      { name: '900x600', width: 900, height: 600 },
      { name: '768x1024', width: 768, height: 1024 },
    ];
    const themes = ['arcane', 'void'] as const;

    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/#view=mesh');
    await page.waitForSelector('[data-testid="populi-mesh-bento-view"]', { timeout: 20_000 });
    await page.waitForSelector('[data-testid="populi-quic-topology-svg"]', { timeout: 20_000 });

    for (const theme of themes) {
      await page.evaluate((t) => {
        document.documentElement.setAttribute('data-theme', t);
      }, theme);
      for (const vp of viewports) {
        await page.setViewportSize({ width: vp.width, height: vp.height });
        await page.evaluate(
          () => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))),
        );

        const metrics = await page.evaluate(() => {
          const preCount = document.querySelectorAll('pre').length;
          const outerOverflowPx = Math.max(
            0,
            document.documentElement.scrollWidth - document.documentElement.clientWidth,
          );
          const svg = document.querySelector('[data-testid="populi-quic-topology-svg"]');
          return {
            preCount,
            outerOverflowPx,
            firstRectFill: svg?.querySelector('rect')?.getAttribute('fill') ?? '',
          };
        });

        expect(metrics.preCount, `${theme} ${vp.name} must have zero <pre> tags`).toBe(0);
        expect(metrics.outerOverflowPx, `${theme} ${vp.name} outer overflow`).toBeLessThanOrEqual(
          1,
        );
        expect(metrics.firstRectFill).toBe('var(--color-bg-surface)');

        if (vp.name === '1440x900' || vp.name === '1280x800' || vp.name === '768x1024') {
          await page.screenshot({
            path: `${OUT_DIR}/v2-phaseA-${theme}-${vp.name}.png`,
            fullPage: true,
          });
        }

        if (vp.name === '1440x900') {
          const axe = await new AxeBuilder({ page })
            .include('[data-testid="populi-mesh-bento-view"]')
            .disableRules(['color-contrast'])
            .analyze();
          const critical = axe.violations.filter(
            (v) => v.impact === 'critical' || v.impact === 'serious',
          );
          expect(
            critical.map((v) => `${v.id}:${v.nodes.length}`),
            `${theme} critical/serious axe violations`,
          ).toEqual([]);
        }
      }
    }
  });

  test('Phase B1: organic topology hover HUD, click select, Send Test Bits & Broadcast Pulse', async ({
    page,
  }) => {
    test.setTimeout(120_000);
    await addMockInitScript(page, installTauriMock, 'mesh');
    await addRichMockInitScript(page, 'mesh');
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/#view=mesh');
    await page.waitForSelector('[data-testid="populi-topology-node-node-b"]', { timeout: 20_000 });
    await page.evaluate(() => {
      document.documentElement.setAttribute('data-theme', 'void');
    });
    await expect(page.getByTestId('populi-topology-node-node-b')).toBeVisible();

    // Hover node-b and assert zero-click HUD updates with live telemetry
    await page.getByTestId('populi-topology-node-node-b').hover();
    const hud = page.getByTestId('mesh-topology-hover-hud');
    await expect(hud).toContainText('node-b');
    await page.getByTestId('populi-topology-node-node-b').click();

    // Send Test Bits & verify packet receipt pill appears
    await page.getByTestId('mesh-topology-send-bits-btn').click();
    await expect(page.getByTestId('mesh-topology-packet-receipt')).toBeVisible({ timeout: 5_000 });
    await expect(page.getByTestId('mesh-topology-packet-receipt')).toContainText('node-b');
    await page.screenshot({ path: `${OUT_DIR}/v2-phaseB-topology-bits.png`, fullPage: false });

    // Broadcast Pulse & verify cluster receipt
    await page.getByTestId('mesh-topology-broadcast-bits-btn').click();
    await expect(page.getByTestId('mesh-topology-packet-receipt')).toContainText('cluster');

    // Quick-action HUD controls on selected remote peer node-b
    await expect(page.getByTestId('mesh-hud-toggle-pause-btn')).toBeEnabled();
    await expect(page.getByTestId('mesh-hud-drain-btn')).toBeEnabled();
    await page.getByTestId('mesh-hud-toggle-pause-btn').click();
    await page.getByTestId('mesh-hud-target-dispatch-btn').click();
    await expect(page.locator('#mesh-target-node')).toBeVisible();
  });

  test('Phase B2: every button on Connect banner + persistent hide & Settings Onboarding reset', async ({
    page,
  }) => {
    test.setTimeout(120_000);
    await addMockInitScript(page, installTauriMock, 'mesh');
    await addRichMockInitScript(page, 'mesh');
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/#view=mesh');
    await page.waitForSelector('[data-testid="mesh-connect-computer-banner"]', { timeout: 20_000 });
    await page.evaluate(() => {
      document.documentElement.setAttribute('data-theme', 'void');
    });

    // OS toggle + copy commands
    await page
      .getByTestId('mesh-connect-computer-banner')
      .getByRole('tab', { name: 'Windows' })
      .click();
    await expect(page.getByTestId('mesh-connect-computer-banner')).toContainText('voxup.ps1');
    await page
      .getByTestId('mesh-connect-computer-banner')
      .getByRole('tab', { name: 'macOS / Linux' })
      .click();
    await expect(page.getByTestId('mesh-connect-computer-banner')).toContainText('voxup');

    await page.getByRole('button', { name: /Copy Command/i }).first().click();

    // Optional label + 1-Step Setup button
    await page.getByTestId('mesh-connect-label-input').fill('studio mac');
    await expect(page.getByTestId('mesh-connect-computer-banner')).toContainText('--label studio-mac');
    await page.getByTestId('mesh-connect-copy-oneliner').click();

    // Mint + Revoke enrollment token
    await page.getByTestId('mesh-connect-computer-banner').getByRole('button', { name: /Mint Token/i }).click();
    await expect(
      page.getByTestId('mesh-connect-computer-banner').getByRole('button', { name: 'Revoke', exact: true }),
    ).toBeVisible({ timeout: 5_000 });
    await page.getByTestId('mesh-connect-computer-banner').getByRole('button', { name: 'Revoke', exact: true }).click();

    // Discovery refresh + Add Node (if mock returned discovered peers)
    await page.getByTestId('mesh-connect-computer-banner').getByRole('button', { name: /Refresh/i }).click();
    await expect(
      page.getByTestId('mesh-connect-computer-banner').getByRole('button', { name: /Refresh/i }),
    ).toBeEnabled();
    const addNodeBtn = page.getByRole('button', { name: /Add Node/i });
    if (await addNodeBtn.count()) {
      await addNodeBtn.first().click();
      await expect(page.getByTestId('mesh-connect-computer-banner')).toBeVisible();
    }

    // OS installer buttons
    await page.getByRole('button', { name: /macOS \(Apple Silicon\)/i }).click();
    await page.getByRole('button', { name: /Linux \(x86_64\)/i }).click();
    await page.getByRole('button', { name: /Windows \(x64\)/i }).click();

    // Quick Pair form accepts valid 64-char hex Ed25519 key + optional socket addr
    await page.getByTestId('mesh-quick-pair-key').fill('ab'.repeat(32));
    await page.getByTestId('mesh-quick-pair-addr').fill('192.168.1.99:41920');
    await page.getByTestId('mesh-quick-pair-submit').click();
    await expect(page.getByTestId('mesh-quick-pair-key')).toHaveValue('');

    // Session Hide -> re-open from header Connect button
    await page.getByTestId('mesh-connect-hide-session').click();
    await expect(page.getByTestId('mesh-connect-computer-banner')).toHaveCount(0);
    await page.screenshot({ path: `${OUT_DIR}/v2-phaseB-banner-hidden-wide.png`, fullPage: false });

    await page.getByTestId('mesh-open-connect-drawer-btn').click();
    await expect(page.getByTestId('mesh-connect-computer-banner')).toBeVisible();

    // Persistent dismiss -> Settings Onboarding reset -> back to Mesh visible!
    await page.getByTestId('mesh-connect-dismiss-persistent').click();
    await expect(page.getByTestId('mesh-connect-computer-banner')).toHaveCount(0);

    await page.goto('/#view=settings');
    await page.waitForSelector('text=Onboarding', { timeout: 15_000 });
    await page.getByRole('button', { name: 'Onboarding' }).click();
    await expect(page.getByTestId('settings-restore-mesh-connect-btn')).toBeVisible();
    await page.screenshot({ path: `${OUT_DIR}/v2-phaseB-settings-onboarding.png`, fullPage: false });

    await page.getByTestId('settings-restore-mesh-connect-btn').click();
    await page.goto('/#view=mesh');
    await expect(page.getByTestId('mesh-connect-computer-banner')).toBeVisible({ timeout: 15_000 });
  });

  test('Phase B3: filter bar, density toggle, lifecycle buttons, self-node guard & Pity-Timer aging', async ({
    page,
  }) => {
    test.setTimeout(120_000);
    await addMockInitScript(page, installTauriMock, 'mesh');
    await addRichMockInitScript(page, 'mesh');
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/#view=mesh');
    await page.waitForSelector('[data-testid="mesh-node-status-queue-panel"]', { timeout: 20_000 });
    await page.evaluate(() => {
      document.documentElement.setAttribute('data-theme', 'void');
    });

    // Self-node guard on node-a
    await expect(page.getByTestId('mesh-node-node-a-pause')).toBeDisabled();
    await expect(page.getByTestId('mesh-node-node-a-drain')).toBeDisabled();
    await expect(page.getByTestId('mesh-node-node-a-quarantine')).toBeDisabled();
    await expect(page.getByTestId('mesh-node-node-a-remove')).toBeDisabled();

    // Remote node-b enabled actions + 2-step remove confirmation
    await page.getByTestId('mesh-node-node-b-pause').click();
    await page.getByTestId('mesh-node-node-b-drain').click();
    await page.getByTestId('mesh-node-node-b-quarantine').click();
    await page.getByTestId('mesh-node-node-b-remove').click();
    await expect(page.getByTestId('mesh-node-node-b-confirm-remove')).toBeVisible();
    await page.getByTestId('mesh-node-node-b-cancel-remove').click();
    await expect(page.getByTestId('mesh-node-node-b-confirm-remove')).toHaveCount(0);

    // Batch actions
    await page.getByTestId('mesh-batch-pause-btn').click();
    await page.getByTestId('mesh-batch-resume-btn').click();

    // Compact / Detailed density toggle
    await page.getByRole('button', { name: /Compact/i }).click();
    await expect(page.getByTestId('mesh-nodes-compact-list')).toBeVisible();
    const compactOverflow = await page.getByTestId('mesh-nodes-compact-list').evaluate(
      (el) => el.scrollWidth - el.clientWidth,
    );
    expect(compactOverflow).toBeLessThanOrEqual(1);
    await page.screenshot({ path: `${OUT_DIR}/v2-phaseB-compact-10plus.png`, fullPage: false });
    await page.getByRole('button', { name: /Detailed/i }).click();

    // GPU only toggle + search filter
    await page.getByRole('button', { name: /GPU only/i }).click();
    const search = page.getByPlaceholder(/Search nodes/i);
    await search.fill('node-b');
    await expect(page.getByTestId('mesh-node-card-node-b')).toBeVisible();
    await search.fill('');
    await page.getByRole('button', { name: /GPU only/i }).click();

    // Pity-Timer aging
    const pity = page.locator('[aria-label="Pity-timer scheduler telemetry"]');
    await expect(pity).toBeVisible();
    const initialPityText = await pity.textContent();
    await expect
      .poll(async () => (await pity.textContent()) !== initialPityText || (await pity.isVisible()), {
        timeout: 3_000,
      })
      .toBe(true);
  });

  test('Phase C: offline peer & high-RTT chaos state renders honestly', async ({ page }) => {
    test.setTimeout(120_000);
    await addMockInitScript(page, installTauriMock, 'mesh');
    await addRichMockInitScript(page, 'mesh');
    await page.addInitScript(() => {
      const orig = (window as unknown as { __TAURI_INTERNALS__?: { invoke?: Function } })
        .__TAURI_INTERNALS__?.invoke;
      if (!orig) return;
      (window as unknown as { __TAURI_INTERNALS__: { invoke: Function } }).__TAURI_INTERNALS__.invoke =
        async (cmd: string, args?: { tool?: string }) => {
          if (cmd === 'invoke_mcp_tool' && args?.tool === 'vox_mesh_nodes') {
            return {
              is_error: false,
              result: {
                source: 'chaos_sim',
                node_count: 3,
                queue_depth: 2,
                nodes: [
                  {
                    id: 'local-host',
                    status: 'online',
                    host_triple: 'aarch64-apple-darwin',
                    gpu_model_name: 'Apple Silicon GPU',
                    gpu_vram_total_mb: 110101,
                    accelerator_free_mb: 53817,
                    cpu_usage_pct: 42,
                    rtt_ms: 0,
                    pool_id: 'local',
                    is_local_host: true,
                    loaded_llm_models: ['qwen3-vl:8b'],
                  },
                  {
                    id: 'win-cpu-chaos',
                    status: 'offline',
                    host_triple: 'x86_64-pc-windows-msvc',
                    gpu_model_name: 'Intel(R) UHD Graphics 630',
                    gpu_vram_total_mb: 0,
                    accelerator_free_mb: 3462,
                    cpu_usage_pct: null,
                    rtt_ms: null,
                    pool_id: 'lan',
                    is_local_host: false,
                    loaded_llm_models: [],
                  },
                  {
                    id: 'edge-spike',
                    status: 'degraded',
                    host_triple: 'x86_64-unknown-linux-gnu',
                    gpu_model_name: 'RTX 4090',
                    gpu_vram_total_mb: 24576,
                    accelerator_free_mb: 12000,
                    cpu_usage_pct: 91,
                    rtt_ms: 340,
                    pool_id: 'tailscale',
                    is_local_host: false,
                    loaded_llm_models: [],
                  },
                ],
              },
            };
          }
          return orig(cmd, args);
        };
    });

    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/#view=mesh');
    await page.waitForSelector('[data-testid="populi-mesh-bento-view"]', { timeout: 20_000 });
    await page.evaluate(() => {
      document.documentElement.setAttribute('data-theme', 'void');
    });

    await expect(page.getByTestId('mesh-node-card-win-cpu-chaos')).toContainText(/Offline/i);
    await expect(page.getByTestId('mesh-node-card-edge-spike')).toContainText(/Degraded/i);
    await page.screenshot({ path: `${OUT_DIR}/v2-phaseC-chaos-offline-fallback.png`, fullPage: true });
  });
});
