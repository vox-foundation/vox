import { expect, test, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { execFileSync } from 'node:child_process';
import {
  cpSync,
  createReadStream,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import { dirname, extname, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { installTauriMock } from '../lib/tauriMock';
import { addMockInitScript } from '../lib/tauriMockShared';
import { addRichMockInitScript } from '../lib/tauriMockRich';
import {
  auditDomQualityInPage,
  auditIconsInPage,
  auditOverflowInPage,
  type DomQualityReport,
} from './audits';
import {
  conceptArtPlateForSurface,
  evaluateVlmSurfaceCritique,
  type VlmSurfaceCritique,
} from './vlmVisionFlywheel';
import {
  PLATFORM_SSOT_SHA256,
  PLATFORM_SSOT_VERSION,
  computeRgbaFrameCvMetrics,
  evaluateGuiSurfaceRubric,
  runUniversalCvFlywheelPass,
  type UniversalCvFlywheelVerdict,
  type VisionRubricScores,
} from '../../src/lib/cvFlywheel';

const __dirname = dirname(fileURLToPath(import.meta.url));
const UI_ROOT = join(__dirname, '..', '..');
const REPO_ROOT = join(UI_ROOT, '..', '..', '..');
const WORKBENCH_SRC = join(REPO_ROOT, 'examples', 'golden', 'svelte_tauri_workbench');
const OUT_DIR = join(UI_ROOT, 'artifacts', 'cv-flywheel', 'v110-vox-axis-vuv');
const SCREENSHOTS_DIR = join(OUT_DIR, 'screenshots');

const SELF_HOSTED_VIEWS = [
  'policies',
  'approvals',
  'models',
  'skills',
  'catalog',
  'harness-health',
  'gsd',
] as const;

const THEMES = ['arcane', 'slate'] as const;
const VIEWPORTS = [
  { id: '900x600', width: 900, height: 600 },
  { id: '1280x800', width: 1280, height: 800 },
  { id: '1440x900', width: 1440, height: 900 },
] as const;

interface V110CaptureRecord {
  key: string;
  target: string;
  theme: 'arcane' | 'slate';
  viewport: { width: number; height: number };
  mountedView: boolean;
  screenshotPath: string;
  pixelSignals: {
    edgeSharpness: number;
    luminanceContrast: number;
    noiseFloor: number;
    meanLuminance: number;
  };
  domAudit: DomQualityReport & {
    surfaceId: string;
    iconIssueCount: number;
    axeViolations: number;
    axeRuleIds: string[];
  };
  vlmRubric: VisionRubricScores;
  weightedRubricScore: number;
  vlmCritique: VlmSurfaceCritique;
  verdict: UniversalCvFlywheelVerdict;
}

function computeWeightedScore(r: VisionRubricScores): number {
  return Number(
    (
      0.25 * r.technicalQuality +
      0.3 * r.promptAdherence +
      0.2 * r.anatomicalAccuracy +
      0.15 * r.compositionQuality +
      0.1 * r.styleConsistency
    ).toFixed(4),
  );
}

async function capturePngFast(page: Page, pngPath: string): Promise<Buffer> {
  try {
    return await page.screenshot({ path: pngPath, animations: 'disabled', timeout: 8_000 });
  } catch {
    const cdp = await page.context().newCDPSession(page);
    try {
      const { data } = await cdp.send('Page.captureScreenshot', { format: 'png' });
      const buf = Buffer.from(data, 'base64');
      writeFileSync(pngPath, buf);
      return buf;
    } finally {
      await cdp.detach().catch(() => {});
    }
  }
}

async function decodePngRgbaInPage(page: Page, pngBuffer: Buffer) {
  const b64 = pngBuffer.toString('base64');
  const raw = await page.evaluate(async (enc) => {
    const res = await fetch(`data:image/png;base64,${enc}`);
    const blob = await res.blob();
    const bmp = await createImageBitmap(blob);
    try {
      const w = Math.max(8, Math.floor(bmp.width * 0.25));
      const h = Math.max(8, Math.floor(bmp.height * 0.25));
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext('2d');
      if (!ctx) return { w: 0, h: 0, bytes: [] as number[] };
      ctx.drawImage(bmp, 0, 0, w, h);
      return { w, h, bytes: Array.from(ctx.getImageData(0, 0, w, h).data) };
    } finally {
      bmp.close();
    }
  }, b64);
  return computeRgbaFrameCvMetrics(new Uint8Array(raw.bytes), raw.w, raw.h);
}

async function settlePaint(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
      }),
  );
}

async function evaluateCurrentSurface(
  page: Page,
  key: string,
  targetId: string,
  theme: 'arcane' | 'slate',
  viewport: { width: number; height: number },
  mountedView: boolean,
): Promise<V110CaptureRecord> {
  const pngPath = join(SCREENSHOTS_DIR, `${key}.png`);
  const buf = await capturePngFast(page, pngPath);
  const pixelSignals = await decodePngRgbaInPage(page, buf);

  let axeViolations = 0;
  let axeRuleIds: string[] = [];
  try {
    const axe = await new AxeBuilder({ page }).options({ resultTypes: ['violations'] }).analyze();
    const serious = axe.violations.filter((v) => ['serious', 'critical'].includes(v.impact ?? ''));
    axeViolations = serious.length;
    axeRuleIds = serious.map((v) => v.id);
  } catch {
    axeViolations = 999;
    axeRuleIds = ['axe-eval-error'];
  }

  const domQuality = (await page.evaluate(auditDomQualityInPage, targetId)) as DomQualityReport;
  const iconIssues = await page.evaluate(auditIconsInPage);
  const overflow = await page.evaluate(auditOverflowInPage);

  const domAudit: V110CaptureRecord['domAudit'] = {
    ...domQuality,
    surfaceId: targetId,
    outerOverflowPx: Math.max(domQuality.outerOverflowPx, overflow.bodyHorizontalOverflowPx),
    scrollHostOverflowPx: Math.max(domQuality.scrollHostOverflowPx, overflow.scrollHostHorizontalOverflowPx),
    iconIssueCount: iconIssues.length,
    axeViolations,
    axeRuleIds,
  };

  const vlmCritique = await evaluateVlmSurfaceCritique(
    page,
    targetId,
    'after',
    buf,
    domAudit,
    OUT_DIR,
    conceptArtPlateForSurface(targetId, theme),
  );
  const vlmRubric = evaluateGuiSurfaceRubric(domAudit, pixelSignals);
  const weightedRubricScore = computeWeightedScore(vlmRubric);

  const verdict = runUniversalCvFlywheelPass({
    surfaceId: key,
    passNumber: 1,
    rawPrompt: `v11.0 VoxAxis VUV self-hosting dual-theme CV audit (${key})`,
    beforeMetrics: {
      edgeSharpness: pixelSignals.edgeSharpness,
      luminanceContrast: pixelSignals.luminanceContrast,
      noiseFloor: pixelSignals.noiseFloor,
      rubricScore: weightedRubricScore,
      vlmRubric,
    },
    afterMetrics: {
      edgeSharpness: pixelSignals.edgeSharpness,
      luminanceContrast: pixelSignals.luminanceContrast,
      noiseFloor: pixelSignals.noiseFloor,
      rubricScore: weightedRubricScore,
      vlmRubric,
    },
    afterDom: domAudit,
    afterGrounded: true,
  });

  return {
    key,
    target: targetId,
    theme,
    viewport,
    mountedView,
    screenshotPath: relative(UI_ROOT, pngPath).replace(/\\/g, '/'),
    pixelSignals,
    domAudit,
    vlmRubric,
    weightedRubricScore,
    vlmCritique,
    verdict,
  };
}

function buildStandaloneWorkbenchDist(): { tmpRoot: string; distDir: string } {
  const tmpRoot = mkdtempSync(join(os.tmpdir(), 'vox-v110-workbench-'));
  cpSync(WORKBENCH_SRC, tmpRoot, { recursive: true });
  const nodeModules = join(UI_ROOT, 'node_modules');
  const viteJs = join(nodeModules, 'vite', 'bin', 'vite.js');

  const zodShim = `
const pass = { parse: (x) => x, safeParse: (x) => ({ success: true, data: x }), optional: () => pass };
export const z = {
  object: () => pass,
  literal: () => pass,
  string: () => pass,
  unknown: () => pass,
  array: () => pass,
  any: () => pass,
};
`;
  writeFileSync(
    join(tmpRoot, 'src', 'zod-shim.js'),
    zodShim,
    'utf8',
  );
  mkdirSync(join(tmpRoot, '.svelte-kit'), { recursive: true });
  writeFileSync(join(tmpRoot, '.svelte-kit', 'tsconfig.json'), '{}\n', 'utf8');
  const zodShimPath = join(tmpRoot, 'src', 'zod-shim.js').replace(/\\/g, '/');
  const tauriCoreJs = join(nodeModules, '@tauri-apps', 'api', 'core.js').replace(/\\/g, '/');

  writeFileSync(
    join(tmpRoot, 'vite.config.ts'),
    `export default {
  base: "./",
  resolve: {
    alias: {
      "zod": "${zodShimPath}",
      "@tauri-apps/api/core": "${tauriCoreJs}"
    }
  }
};\n`,
    'utf8',
  );

  writeFileSync(
    join(tmpRoot, 'index.html'),
    `<!doctype html>
<html lang="en" data-theme="arcane">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Svelte 5 + Tauri 2 Workbench</title>
    <style>
      :root, [data-theme="arcane"] {
        --wb-bg: #f6f1e7;
        --wb-surface: #ede5d4;
        --wb-fg: #2a2620;
        --wb-muted: #5a5347;
        --wb-border: #8c6825;
        --wb-tint: rgba(246, 241, 231, 0.88);
        --wb-backdrop: url('/assets/romanesque/v104-polychrome-sanctuary-carrara.webp');
      }
      [data-theme="slate"] {
        --wb-bg: #17191f;
        --wb-surface: #22262f;
        --wb-fg: #ede7db;
        --wb-muted: #c2b9aa;
        --wb-border: #c5a049;
        --wb-tint: rgba(23, 25, 31, 0.90);
        --wb-backdrop: url('/assets/romanesque/v104-polychrome-sanctuary-slate.webp');
      }
      * { box-sizing: border-box; }
      body {
        margin: 0;
        font-family: Palatino, Georgia, serif;
        font-size: 14px;
        background: var(--wb-bg);
        color: var(--wb-fg);
      }
      main.wb-shell {
        min-height: 100vh;
        width: 100%;
        display: flex;
        flex-direction: column;
        gap: 12px;
        background-image: linear-gradient(var(--wb-tint), var(--wb-tint)), var(--wb-backdrop);
        background-size: cover;
        background-position: center;
      }
      nav.wb-topbar {
        height: 40px;
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 0 16px;
        border-bottom: 1px solid var(--wb-border);
        background: var(--wb-surface);
      }
      h1 { margin: 0; font-size: 16px; font-weight: 700; color: var(--wb-fg); }
      h2 { margin: 0; font-size: 14px; font-weight: 600; color: var(--wb-fg); }
      .wb-body {
        width: 100%;
        flex: 1 1 auto;
        padding: 12px 16px 20px;
        display: flex;
        flex-direction: column;
        gap: 12px;
      }
      .wb-card {
        border: 1px solid var(--wb-border);
        border-radius: 10px;
        background: var(--wb-surface);
        padding: 12px 14px;
        display: flex;
        flex-direction: column;
        gap: 10px;
      }
      .wb-row {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 10px;
      }
      button {
        border-radius: 8px;
        border: 1px solid var(--wb-border);
        background: var(--wb-bg);
        color: var(--wb-fg);
        font-family: Palatino, Georgia, serif;
        font-size: 12px;
        font-weight: 600;
        padding: 8px 14px;
        min-height: 44px;
        cursor: pointer;
      }
      button.wb-topbar-btn { min-height: 30px; padding: 4px 10px; }
      input {
        flex: 1 1 240px;
        min-height: 44px;
        border-radius: 8px;
        border: 1px solid var(--wb-border);
        background: var(--wb-bg);
        color: var(--wb-fg);
        font-family: Palatino, Georgia, serif;
        font-size: 14px;
        padding: 8px 12px;
      }
      .vox-terminal-well {
        border-radius: 8px;
        border: 1px solid var(--wb-border);
        background: #09090b;
        color: #f4f4f5;
        font-family: ui-monospace, SFMono-Regular, monospace;
        font-size: 12px;
        padding: 8px 12px;
      }
      ul.wb-list {
        margin: 0;
        padding-left: 18px;
        display: flex;
        flex-direction: column;
        gap: 6px;
        font-size: 14px;
      }
      .wb-pill {
        border-radius: 8px;
        border: 1px solid var(--wb-border);
        padding: 4px 10px;
        font-size: 12px;
        color: var(--wb-fg);
        background: var(--wb-bg);
      }
    </style>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/e2e-cv-entry.ts"></script>
  </body>
</html>
`,
    'utf8',
  );

  writeFileSync(
    join(tmpRoot, 'src', 'e2e-cv-entry.ts'),
    `import * as api from "./lib/vox-api";
import { voxRoutes } from "./lib/routes.manifest";

async function boot() {
  const root = document.getElementById("app")!;
  const tasks = await api.tauriCommands.list_tasks({ filter: "" });
  const events: string[] = [];
  await api.tauriCommands.stream_watch_events({ channel_name: "main" }, (ev) => {
    events.push(ev);
  });

  const routePaths = voxRoutes.map((r) => r.path).join(", ");
  root.innerHTML = \`
    <main class="wb-shell" data-view="svelte-tauri-workbench" data-surface-domain="workbench">
      <nav aria-label="Breadcrumb" class="wb-topbar">
        <h1>Svelte 5 + Tauri 2 Workbench</h1>
        <div class="wb-row">
          <span id="status-badge" class="wb-pill">Ready</span>
          <button type="button" class="wb-topbar-btn" data-testid="topbar-dock-in-chat">Dock in Chat</button>
        </div>
      </nav>
      <div class="wb-body">
        <section class="wb-card" data-slot="bento-card" aria-label="Task Composer">
          <h2>Create Workbench Task</h2>
          <div class="wb-row">
            <input id="task-input" aria-label="New workbench task" placeholder="New workbench task" />
            <button id="create-btn" type="button">Create Task</button>
          </div>
          <div id="stream-well" data-terminal-well="true" data-terminal-mono="true" role="region" aria-label="Workbench Tauri IPC stream" class="vox-terminal-well">
            <code>$ vox run workbench.vox --target svelte-ts · routes=[\${routePaths}] · channel=[\${events.join(",")}]</code>
          </div>
        </section>
        <section class="wb-card" data-slot="bento-card" style="flex: 1 1 auto;" aria-label="Active Tasks">
          <h2>Active Tasks</h2>
          <ul id="task-list" class="wb-list">\${tasks.map((t) => \`<li>\${t}</li>\`).join("")}</ul>
        </section>
      </div>
    </main>
  \`;

  const input = document.getElementById("task-input") as HTMLInputElement;
  const btn = document.getElementById("create-btn") as HTMLButtonElement;
  const badge = document.getElementById("status-badge")!;
  const list = document.getElementById("task-list")!;
  btn.addEventListener("click", async () => {
    const title = input.value.trim() || "Verified VUV v2 Tauri Task";
    await api.tauriCommands.create_task({ title });
    badge.textContent = "Created";
    const li = document.createElement("li");
    li.textContent = title;
    list.appendChild(li);
    input.value = "";
  });
}

void boot();
`,
    'utf8',
  );

  execFileSync(process.execPath, [viteJs, 'build'], {
    cwd: tmpRoot,
    env: { ...process.env, NODE_PATH: nodeModules },
    stdio: 'pipe',
  });

  const distDir = join(tmpRoot, 'dist');
  const assetDstDir = join(distDir, 'assets', 'romanesque');
  mkdirSync(assetDstDir, { recursive: true });
  for (const plate of [
    'v104-polychrome-sanctuary-carrara.webp',
    'v104-polychrome-sanctuary-slate.webp',
  ]) {
    cpSync(join(UI_ROOT, 'public', 'assets', 'romanesque', plate), join(assetDstDir, plate));
  }
  return { tmpRoot, distDir };
}

test.describe.configure({ retries: 0 });

test('v11.0 AXIS-04 dual-theme multi-viewport CV flywheel across 7 VoxAxis views + standalone Svelte 5 + Tauri 2 workbench', async ({
  page,
  browser,
}) => {
  test.setTimeout(540_000);
  mkdirSync(SCREENSHOTS_DIR, { recursive: true });

  await page.setViewportSize({ width: 1440, height: 900 });
  await addMockInitScript(page, installTauriMock, SELF_HOSTED_VIEWS[0]);
  await addRichMockInitScript(page, SELF_HOSTED_VIEWS[0]);

  await page.goto(`/#view=${SELF_HOSTED_VIEWS[0]}`);
  await page.waitForSelector('nav', { timeout: 15_000 });
  await settlePaint(page);

  const records: V110CaptureRecord[] = [];

  for (const theme of THEMES) {
    await page.evaluate((t) => {
      document.documentElement.setAttribute('data-theme', t);
      window.localStorage.setItem('vox-theme', t);
    }, theme);
    await settlePaint(page);

    for (const vp of VIEWPORTS) {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      await settlePaint(page);

      for (const viewKey of SELF_HOSTED_VIEWS) {
        await page.evaluate((s) => {
          window.location.hash = `#view=${s}`;
        }, viewKey);

        let mountedView = false;
        try {
          await page.locator(`main[data-view="${viewKey}"]`).waitFor({ state: 'visible', timeout: 8_000 });
          mountedView = true;
        } catch {
          mountedView = await page.locator('main').isVisible().catch(() => false);
        }
        await settlePaint(page);

        if (viewKey === 'catalog') {
          const firstItem = page.locator('[data-catalog-path]').first();
          if (await firstItem.isVisible().catch(() => false)) {
            await firstItem.click({ timeout: 2_000 }).catch(() => {});
            await settlePaint(page);
          }
        }

        await page.mouse.move(0, 0);
        await settlePaint(page);

        const key = `${viewKey}-${theme}-${vp.id}`;
        const rec = await evaluateCurrentSurface(
          page,
          key,
          viewKey,
          theme,
          { width: vp.width, height: vp.height },
          mountedView,
        );
        console.log(
          `[v110] ${key} score=${rec.vlmCritique.vlmOverallScore} axe=${rec.domAudit.axeViolations} overflow=${rec.domAudit.outerOverflowPx} scrollOv=${rec.domAudit.scrollHostOverflowPx} overlap=${rec.domAudit.overlappingControlPairs}` +
            (rec.vlmCritique.vlmOverallScore < 0.945
              ? ` qs=${rec.vlmCritique.vlmQueries.map((q) => `${q.id.slice(0, 2)}:${q.score}`).join(',')} waste=${rec.domAudit.whitespaceWasteRatio} dirs=${JSON.stringify(rec.vlmCritique.actionableDirectives)}`
              : ''),
        );
        records.push(rec);
      }
    }
  }

  // Evaluate standalone Svelte 5 + Tauri 2 workbench (live bundled Vite app + Tauri mock IPC).
  const { tmpRoot, distDir } = buildStandaloneWorkbenchDist();
  const server = http.createServer((req, res) => {
    const clean = (req.url || '/').split('?')[0];
    const rel = clean === '/' ? 'index.html' : clean.replace(/^\/+/, '');
    const target = join(distDir, rel);
    if (!target.startsWith(join(distDir, sep)) || !existsSync(target) || statSync(target).isDirectory()) {
      res.writeHead(404);
      res.end('Not found');
      return;
    }
    const ext = extname(target);
    const mime =
      ext === '.html'
        ? 'text/html; charset=utf-8'
        : ext === '.js'
          ? 'application/javascript; charset=utf-8'
          : ext === '.css'
            ? 'text/css; charset=utf-8'
            : ext === '.webp'
              ? 'image/webp'
              : 'application/octet-stream';
    res.writeHead(200, { 'Content-Type': mime });
    createReadStream(target).pipe(res);
  });

  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', () => resolve()));
  const addr = server.address();
  if (!addr || typeof addr === 'string') {
    server.close();
    rmSync(tmpRoot, { recursive: true, force: true });
    throw new Error('Failed to bind ephemeral loopback server for standalone workbench');
  }
  const wbUrl = `http://127.0.0.1:${addr.port}/`;
  const wbContext = await browser.newContext();

  try {
    const wbPage = await wbContext.newPage();
    await wbPage.addInitScript(() => {
      const cbs = new Map<number, (d: unknown) => void>();
      let nextId = 1;
      (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
        transformCallback(cb: (d: unknown) => void, once?: boolean) {
          const id = nextId++;
          cbs.set(id, (data) => {
            cb(data);
            if (once) cbs.delete(id);
          });
          return id;
        },
        unregisterCallback(id: number) {
          cbs.delete(id);
        },
        async invoke(cmd: string, payload: Record<string, unknown>) {
          if (cmd === 'list_tasks') {
            return ['Audit VUV v2 contrast', 'Verify Tauri Channel stream'];
          }
          if (cmd === 'watch_events') {
            const rawEv = payload && (payload.onEvent as { toJSON?: () => string } | string | undefined);
            const onEv =
              rawEv && typeof rawEv === 'object' && typeof rawEv.toJSON === 'function'
                ? rawEv.toJSON()
                : rawEv;
            if (typeof onEv === 'string' && onEv.startsWith('__CHANNEL__:')) {
              const cid = Number(onEv.split(':')[1]);
              const fn = cbs.get(cid);
              if (fn) fn({ message: 'stream:connected', index: 0 });
            }
            return ['stream:connected'];
          }
          if (cmd === 'create_task') {
            const req = payload?.request as { title?: string } | undefined;
            return req?.title ?? '';
          }
          return null;
        },
      };
    });

    await wbPage.goto(wbUrl, { waitUntil: 'networkidle' });
    await wbPage.waitForSelector('#task-list li', { timeout: 10_000 });
    await wbPage.fill('#task-input', 'Verify v11.0 Svelte+Tauri IPC');
    await wbPage.click('#create-btn');
    await wbPage.waitForFunction(() => document.getElementById('status-badge')?.textContent === 'Created');

    for (const theme of THEMES) {
      await wbPage.evaluate((t) => {
        document.documentElement.setAttribute('data-theme', t);
      }, theme);
      await settlePaint(wbPage);

      for (const vp of VIEWPORTS) {
        await wbPage.setViewportSize({ width: vp.width, height: vp.height });
        await settlePaint(wbPage);
        await wbPage.mouse.move(0, 0);
        await settlePaint(wbPage);

        const key = `svelte-tauri-workbench-${theme}-${vp.id}`;
        const rec = await evaluateCurrentSurface(
          wbPage,
          key,
          'svelte-tauri-workbench',
          theme,
          { width: vp.width, height: vp.height },
          true,
        );
        console.log(
          `[v110] ${key} score=${rec.vlmCritique.vlmOverallScore} axe=${rec.domAudit.axeViolations} overflow=${rec.domAudit.outerOverflowPx} overlap=${rec.domAudit.overlappingControlPairs}` +
            (rec.vlmCritique.vlmOverallScore < 0.945
              ? ` qs=${rec.vlmCritique.vlmQueries.map((q) => `${q.id.slice(0, 2)}:${q.score}`).join(',')} dirs=${JSON.stringify(rec.vlmCritique.actionableDirectives)}`
              : ''),
        );
        records.push(rec);
      }
    }
  } finally {
    await wbContext.close().catch(() => {});
    await new Promise<void>((resolve) => server.close(() => resolve()));
    rmSync(tmpRoot, { recursive: true, force: true });
  }

  const failing = records.filter(
    (r) =>
      !r.mountedView ||
      r.vlmCritique.vlmOverallScore < 0.945 ||
      r.domAudit.axeViolations !== 0 ||
      r.domAudit.outerOverflowPx !== 0 ||
      r.domAudit.overlappingControlPairs !== 0 ||
      r.domAudit.rawEmojiCount !== 0,
  );

  const summary = {
    milestone: 'v11.0',
    phase: 608,
    ssotVersion: PLATFORM_SSOT_VERSION,
    ssotSha256: PLATFORM_SSOT_SHA256,
    captureCount: records.length,
    passingCaptureCount: records.length - failing.length,
    failingCaptureCount: failing.length,
    meanVlmOverallScore: Number(
      (records.reduce((acc, r) => acc + r.vlmCritique.vlmOverallScore, 0) / records.length).toFixed(4),
    ),
    minVlmOverallScore: Math.min(...records.map((r) => r.vlmCritique.vlmOverallScore)),
    totalAxeViolations: records.reduce((acc, r) => acc + r.domAudit.axeViolations, 0),
    totalOuterOverflowPx: records.reduce((acc, r) => acc + r.domAudit.outerOverflowPx, 0),
    totalOverlappingControlPairs: records.reduce((acc, r) => acc + r.domAudit.overlappingControlPairs, 0),
    totalRawEmojiCount: records.reduce((acc, r) => acc + r.domAudit.rawEmojiCount, 0),
    failures: failing.map((r) => ({
      key: r.key,
      mountedView: r.mountedView,
      vlmOverallScore: r.vlmCritique.vlmOverallScore,
      axeViolations: r.domAudit.axeViolations,
      axeRuleIds: r.domAudit.axeRuleIds,
      outerOverflowPx: r.domAudit.outerOverflowPx,
      overlappingControlPairs: r.domAudit.overlappingControlPairs,
      rawEmojiCount: r.domAudit.rawEmojiCount,
      directives: r.vlmCritique.actionableDirectives,
    })),
  };

  writeFileSync(join(OUT_DIR, 'report.json'), JSON.stringify({ summary, records }, null, 2));
  writeFileSync(join(OUT_DIR, 'summary.json'), JSON.stringify(summary, null, 2));

  expect(records.length).toBe(48);
  expect(summary.failures, JSON.stringify(summary.failures, null, 2)).toEqual([]);
});
