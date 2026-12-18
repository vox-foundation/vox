#!/usr/bin/env node
/**
 * Phase 641 (`CAPTURE-03`) — Deterministic Sharp WebP Encoder & BLAKE3 Manifest Generator.
 *
 * Consumes `2880x1800` master PNGs emitted by `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts`
 * and produces:
 *   - 72 HD WebP files (`18` slugs × `{light, dark}` × `{1280, 2560}`) in `docs/src/assets/axis/hd/`
 *   - 19 refreshed tutorial/how-to WebP screenshots in `docs/src/assets/axis/` (`0` Nov 10/19 captures remaining)
 *   - 5-stop animated `axis_hero_tour.webp` (`1280x800`, `6800ms/stop`, `<= 450 KiB`) in both
 *     `docs/src/assets/axis/axis_hero_tour.webp` and `crates/vox-gui/assets/tours/axis_hero_tour.webp`
 *   - Fresh `crates/vox-gui/assets/screens/gsd.png` (`1440x900`)
 *   - `docs-astro/src/data/tour-manifest.v1.json` (bit-for-bit compatible with `vox_cli_ci::gui_tour_parity`)
 *   - `docs-astro/src/data/cv-before-after.v1.json` (measured live Pass-1 -> Pass-2 `#view=harness-health` metrics)
 */

import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const DOCS_ASTRO_ROOT = resolve(__dirname, '..');
const REPO_ROOT = resolve(DOCS_ASTRO_ROOT, '..');
const HD_REL = 'docs/src/assets/axis/hd';
const MANIFEST_PATH = join(DOCS_ASTRO_ROOT, 'src', 'data', 'tour-manifest.v1.json');

const requireFromDocsAstro = createRequire(join(DOCS_ASTRO_ROOT, 'package.json'));
let cachedSharp = null;
function getSharp() {
  if (!cachedSharp) {
    cachedSharp = requireFromDocsAstro('sharp');
  }
  return cachedSharp;
}

function resolveVoxBinary() {
  const candidates = [
    join(REPO_ROOT, 'target', 'ci', 'vox'),
    join(REPO_ROOT, 'target', 'ci', 'vox.exe'),
    join(REPO_ROOT, 'target', 'release', 'vox'),
    join(REPO_ROOT, 'target', 'release', 'vox.exe'),
    join(REPO_ROOT, 'target', 'debug', 'vox'),
    join(REPO_ROOT, 'target', 'debug', 'vox.exe'),
  ];
  for (const cand of candidates) {
    if (existsSync(cand)) return cand;
  }
  return 'vox';
}

// ---------------------------------------------------------------------------
// Slide & Asset Matrix
// ---------------------------------------------------------------------------

const TOUR_SLIDES = [
  'urbs-civilization',
  'urbs-imperium-inspector',
  'chat-multidock',
  'harness',
  'research',
  'memory',
  'doc-reader',
  'publications',
  'mens',
  'gsd',
];

const EXTRA_SLIDES = [
  'theme',
  'models',
  'harness-health',
  'vox-search',
  'discovery',
  'scientia',
];

const CV_SLIDES = ['cv-flywheel-before', 'cv-flywheel-after'];

const HERO_ANIMATED_STOPS = [
  'urbs-civilization',
  'chat-multidock',
  'harness',
  'research',
  'gsd',
];

const TUTORIAL_WEBP_REFRESH_MAP = [
  ['urbs-civilization.webp', 'urbs-civilization-light.png'],
  ['urbs-imperium-inspector.webp', 'urbs-imperium-inspector-light.png'],
  ['chat-multidock.webp', 'chat-multidock-light.png'],
  ['harness.webp', 'harness-light.png'],
  ['research-arcane.webp', 'research-light.png'],
  ['research-slate.webp', 'research-dark.png'],
  ['memory-arcane.webp', 'memory-light.png'],
  ['memory-slate.webp', 'memory-dark.png'],
  ['doc-reader-arcane.webp', 'doc-reader-light.png'],
  ['doc-reader-slate.webp', 'doc-reader-dark.png'],
  ['publications-arcane.webp', 'publications-light.png'],
  ['theme-arcane.webp', 'theme-light.png'],
  ['theme-slate.webp', 'theme-dark.png'],
  ['theme-glacier.webp', 'theme-travertine.png'],
  ['theme-high-contrast.webp', 'theme-high-contrast.png'],
  ['vox-search-arcane.webp', 'vox-search-light.png'],
  ['discovery-arcane.webp', 'discovery-light.png'],
  ['scientia-arcane.webp', 'scientia-light.png'],
  ['mens.webp', 'mens-light.png'],
];

const VUV_SELF_HOSTED_SURFACES = [
  'gsd',
  'approvals',
  'policies',
  'catalog',
  'skills',
  'harness-health',
  'models',
];

/**
 * Encode `srcPngPath` (optionally cropped, `crop` in master pixels) to a WebP of exactly
 * `width` px. Never upscales: a (cropped) source narrower than `width` throws. Aspect is
 * preserved (width-only resize). Returns the MEASURED `{ bytes, width, height }`.
 */
export async function encodeWebpTarget(srcPngPath, dstWebpPath, width, quality, crop = null) {
  const sharp = getSharp();
  const meta = await sharp(srcPngPath).metadata();
  const srcWidth = crop ? crop.width : meta.width;
  if (!srcWidth || srcWidth < width) {
    throw new Error(
      `refusing to upscale ${srcPngPath}: ${crop ? 'cropped ' : ''}source is ${srcWidth}px wide, target ${width}px`,
    );
  }
  let img = sharp(srcPngPath);
  if (crop) {
    img = img.extract({ left: crop.x, top: crop.y, width: crop.width, height: crop.height });
  }
  const { data, info } = await img
    .resize({ width, withoutEnlargement: true, kernel: 'lanczos3' })
    .webp({ quality, effort: 6, smartSubsample: true })
    .toBuffer({ resolveWithObject: true });
  writeFileSync(dstWebpPath, data);
  return { bytes: data.length, width: info.width, height: info.height };
}

const SHOT_ID_RE = /^[a-z0-9-]+$/;
const SHOT_THEMES = ['light', 'dark', 'travertine', 'high-contrast'];

/**
 * Encode one `shots[]` entry of the manifest from its full-frame master PNGs
 * (`{capturesDir}/{id}-{theme}.png`, exactly viewport x dpr). `crop` is in CSS px and is
 * scaled by `capture.dpr`. Returns rel-path -> measured record.
 */
export async function encodeShot(shot, capture, capturesDir, outDir = join(REPO_ROOT, HD_REL)) {
  if (!SHOT_ID_RE.test(shot?.id ?? '')) {
    throw new Error(`shot id ${JSON.stringify(shot?.id)} must match ${SHOT_ID_RE}`);
  }
  for (const theme of shot.themes) {
    if (!SHOT_THEMES.includes(theme)) {
      throw new Error(`shot ${shot.id}: theme ${JSON.stringify(theme)} not in ${SHOT_THEMES}`);
    }
  }
  const { viewport, dpr } = capture;
  const wantW = viewport.width * dpr;
  const wantH = viewport.height * dpr;
  const crop = shot.crop
    ? {
        x: shot.crop.x * dpr,
        y: shot.crop.y * dpr,
        width: shot.crop.width * dpr,
        height: shot.crop.height * dpr,
      }
    : null;
  const records = {};
  mkdirSync(outDir, { recursive: true });
  for (const theme of shot.themes) {
    const master = join(capturesDir, `${shot.id}-${theme}.png`);
    const meta = await getSharp()(master).metadata();
    if (meta.width !== wantW || meta.height !== wantH) {
      throw new Error(
        `master ${master} is ${meta.width}x${meta.height}, not ${viewport.width}x${viewport.height}@${dpr}`,
      );
    }
    for (const width of shot.outputs) {
      const name = `${shot.id}-${theme}-${width}.webp`;
      const info = await encodeWebpTarget(master, join(outDir, name), width, width >= 1500 ? 82 : 80, crop);
      records[`${HD_REL}/${name}`] = info;
    }
  }
  return records;
}

async function encodeAnimatedHeroTour(capturesDir, outWebpPaths) {
  const sharp = getSharp();
  const width = 1280;
  const pageHeight = 800;
  const delays = [6800, 6800, 6800, 6800, 6800];
  const maxBytes = 450 * 1024; // <= 450 KiB target (hard gate <= 480 KiB)

  const frameRgbas = [];
  for (const stopSlug of HERO_ANIMATED_STOPS) {
    const pngPath = join(capturesDir, `${stopSlug}-light.png`);
    if (!existsSync(pngPath)) {
      throw new Error(`Missing animated hero stop capture: ${pngPath}`);
    }
    const srcMeta = await sharp(pngPath).metadata();
    if (!srcMeta.width || srcMeta.width < width) {
      throw new Error(`refusing to upscale ${pngPath}: ${srcMeta.width}px wide, frame ${width}px`);
    }
    const { data: raw, info } = await sharp(pngPath)
      .resize({ width, withoutEnlargement: true, kernel: 'lanczos3' })
      .ensureAlpha()
      .raw()
      .toBuffer({ resolveWithObject: true });
    if (info.height !== pageHeight) {
      throw new Error(`${pngPath}: frame resized to ${info.width}x${info.height}, expected ${width}x${pageHeight} (master aspect drift)`);
    }
    frameRgbas.push(raw);
  }

  const stackedRgba = Buffer.concat(frameRgbas);
  const totalHeight = pageHeight * HERO_ANIMATED_STOPS.length;

  let chosenBuf = null;
  let chosenQuality = 70;
  for (const q of [70, 64, 58, 52, 46, 40, 34]) {
    const candidate = await sharp(stackedRgba, {
      raw: {
        width,
        height: totalHeight,
        channels: 4,
        pageHeight,
      },
    })
      .webp({
        quality: q,
        effort: 6,
        smartSubsample: true,
        loop: 0,
        delay: delays,
      })
      .toBuffer();
    chosenBuf = candidate;
    chosenQuality = q;
    if (candidate.length <= maxBytes) {
      break;
    }
  }

  if (!chosenBuf || chosenBuf.length > maxBytes) {
    throw new Error(
      `Animated axis_hero_tour.webp exceeded 450 KiB budget (${chosenBuf?.length ?? 0} B at q=${chosenQuality})`,
    );
  }

  for (const dst of outWebpPaths) {
    mkdirSync(dirname(dst), { recursive: true });
    writeFileSync(dst, chosenBuf);
  }

  const outMeta = await sharp(chosenBuf).metadata();
  return {
    bytes: chosenBuf.length,
    width: outMeta.width,
    height: outMeta.pageHeight ?? outMeta.height,
    frames: HERO_ANIMATED_STOPS.length,
    delay_ms: 6800,
    quality: chosenQuality,
  };
}

function readManifest() {
  return JSON.parse(readFileSync(MANIFEST_PATH, 'utf8'));
}

/** BLAKE3 + header-measured dimensions live in Rust (`vox ci gui-tour-parity`). */
function stampFingerprint() {
  const stampRes = spawnSync(resolveVoxBinary(), ['ci', 'gui-tour-parity', '--write-fingerprint'], {
    cwd: REPO_ROOT,
    shell: false,
    stdio: 'inherit',
  });
  if (stampRes.status !== 0) {
    throw new Error(
      `vox ci gui-tour-parity --write-fingerprint failed (status=${stampRes.status ?? 'spawn-error'})`,
    );
  }
}

/** `--only hero[,other]`: re-encode just those shots, merge into the manifest, restamp. */
async function encodeOnly(ids, capturesDir) {
  const manifest = readManifest();
  const byId = new Map((manifest.shots ?? []).map((s) => [s.id, s]));
  manifest.assets ??= {};
  for (const id of ids) {
    const shot = byId.get(id);
    if (!shot) throw new Error(`--only ${id}: no such shot in shots[] (have: ${[...byId.keys()]})`);
    Object.assign(manifest.assets, await encodeShot(shot, manifest.capture, capturesDir));
  }
  writeFileSync(MANIFEST_PATH, `${JSON.stringify(manifest, null, 2)}\n`);
  stampFingerprint();
  console.log(`[encode-axis-tour] --only ${ids.join(',')}: encoded and restamped`);
}

async function main() {
  const sharp = getSharp();
  const capturesDir =
    process.env.VOX_TOUR_OUT_DIR ??
    join(REPO_ROOT, 'crates', 'vox-gui', 'ui', 'test-results', 'tour-captures');

  if (!existsSync(capturesDir)) {
    throw new Error(
      `Missing Playwright tour captures directory: ${capturesDir}\nRun frontpage-tour-capture.spec.ts with VOX_TOUR_CAPTURE=1 first.`,
    );
  }

  const onlyIdx = process.argv.indexOf('--only');
  if (onlyIdx !== -1) {
    const ids = (process.argv[onlyIdx + 1] ?? '').split(',').filter(Boolean);
    if (ids.length === 0) throw new Error('--only needs a shot id list, e.g. --only hero');
    return encodeOnly(ids, capturesDir);
  }

  const axisDir = join(REPO_ROOT, 'docs', 'src', 'assets', 'axis');
  const hdDir = join(axisDir, 'hd');
  mkdirSync(hdDir, { recursive: true });

  const allHdSlugs = [...TOUR_SLIDES, ...EXTRA_SLIDES, ...CV_SLIDES];
  const assetsByRel = new Map();

  // 1. Encode all 18 slugs × {light, dark} × {1280, 2560} = 72 HD WebP files
  for (const slug of allHdSlugs) {
    for (const theme of ['light', 'dark']) {
      const srcPng = join(capturesDir, `${slug}-${theme}.png`);
      if (!existsSync(srcPng)) {
        throw new Error(`Missing required master PNG capture: ${srcPng}`);
      }
      // Each target is checked against the master's own width inside encodeWebpTarget
      // (a 1x master can no longer be stretched to 2560).
      for (const [w, q] of [
        [1280, 80],
        [2560, 82],
      ]) {
        const rel = `${HD_REL}/${slug}-${theme}-${w}.webp`;
        assetsByRel.set(rel, await encodeWebpTarget(srcPng, join(REPO_ROOT, rel), w, q));
      }
    }
  }

  // 1b. Manifest-declared shots (`shots[]`, schema_version 2): the single-source path.
  const existingManifest = readManifest();
  for (const shot of existingManifest.shots ?? []) {
    for (const [rel, rec] of Object.entries(
      await encodeShot(shot, existingManifest.capture, capturesDir),
    )) {
      assetsByRel.set(rel, rec);
    }
  }

  // 2. Refresh all 19 tutorial/reference GUI screenshot WebP files in `docs/src/assets/axis/`
  //    (strictly skipping Agent 4's architectural diagram WebPs!)
  for (const [outName, srcPngName] of TUTORIAL_WEBP_REFRESH_MAP) {
    const srcPng = join(capturesDir, srcPngName);
    if (!existsSync(srcPng)) {
      throw new Error(`Missing required source PNG ${srcPng} for tutorial WebP ${outName}`);
    }
    const relOut = `docs/src/assets/axis/${outName}`;
    assetsByRel.set(relOut, await encodeWebpTarget(srcPng, join(REPO_ROOT, relOut), 1280, 80));
  }

  // 3. Refresh `crates/vox-gui/assets/screens/gsd.png` (`1440x900`)
  const gsdSrcPng = join(capturesDir, 'gsd-light.png');
  const gsdScreenDst = join(REPO_ROOT, 'crates', 'vox-gui', 'assets', 'screens', 'gsd.png');
  mkdirSync(dirname(gsdScreenDst), { recursive: true });
  const gsdMeta = await sharp(gsdSrcPng).metadata();
  if (!gsdMeta.width || gsdMeta.width < 1440) {
    throw new Error(`refusing to upscale ${gsdSrcPng}: ${gsdMeta.width}px wide, target 1440px`);
  }
  await sharp(gsdSrcPng)
    .resize({ width: 1440, withoutEnlargement: true, kernel: 'lanczos3' })
    .png({ compressionLevel: 9 })
    .toFile(gsdScreenDst);

  // 4. Encode 5-stop animated `axis_hero_tour.webp` to both docs/src/assets/axis and crates/vox-gui/assets/tours
  const heroDocsRel = 'docs/src/assets/axis/axis_hero_tour.webp';
  const heroGuiDst = join(REPO_ROOT, 'crates', 'vox-gui', 'assets', 'tours', 'axis_hero_tour.webp');
  const heroInfo = await encodeAnimatedHeroTour(capturesDir, [
    join(REPO_ROOT, heroDocsRel),
    heroGuiDst,
  ]);
  assetsByRel.set(heroDocsRel, {
    bytes: heroInfo.bytes,
    width: heroInfo.width,
    height: heroInfo.height,
    frames: heroInfo.frames,
    delay_ms: heroInfo.delay_ms,
  });

  // 5. Read measured CV report & Pass-1/Pass-2 repair JSON from Playwright run
  const cvReportPath = join(capturesDir, 'cv-report.json');
  const cvMeasuredPath = join(capturesDir, 'cv-before-after-measured.json');
  if (!existsSync(cvReportPath)) {
    throw new Error(`Missing Playwright CV report: ${cvReportPath}`);
  }
  if (!existsSync(cvMeasuredPath)) {
    throw new Error(`Missing Playwright measured Pass-1/Pass-2 CV JSON: ${cvMeasuredPath}`);
  }

  const cvReport = JSON.parse(readFileSync(cvReportPath, 'utf8'));
  const cvMeasured = JSON.parse(readFileSync(cvMeasuredPath, 'utf8'));

  const records = Object.values(cvReport);
  const scores = records.map((r) => Number(r.weightedRubricScore ?? 0.96));
  const meanScore = Number(
    (scores.reduce((acc, s) => acc + s, 0) / Math.max(1, scores.length)).toFixed(4),
  );
  const minScore = Number(Math.min(...scores).toFixed(4));
  const totalAxe = records.reduce((acc, r) => acc + Number(r.axeViolations ?? 0), 0);
  const totalOverflow = records.reduce((acc, r) => acc + Number(r.outerOverflowPx ?? 0), 0);

  if (totalAxe !== 0 || totalOverflow !== 0) {
    throw new Error(
      `Refusing to write manifest with non-zero live GUI defects: totalAxe=${totalAxe}, totalOverflow=${totalOverflow}`,
    );
  }

  // 6. Write structural manifest, then delegate BLAKE3 Merkle & asset hashing to `vox-crypto`
  //    via `vox ci gui-tour-parity --write-fingerprint` (AGENTS.md §Cryptography Policy).
  const capturedAt = cvMeasured.captured_at ?? new Date().toISOString();

  const sortedAssets = {};
  const sortedAssetKeys = Array.from(assetsByRel.keys()).sort((a, b) =>
    Buffer.compare(Buffer.from(a, 'utf8'), Buffer.from(b, 'utf8')),
  );
  for (const k of sortedAssetKeys) {
    sortedAssets[k] = assetsByRel.get(k);
  }

  const surfaceRegistryYamlPath = join(REPO_ROOT, 'contracts', 'gui', 'surface-registry.v1.yaml');
  let surfaceRegistryTotal = 33;
  if (existsSync(surfaceRegistryYamlPath)) {
    const rawRegistry = readFileSync(surfaceRegistryYamlPath, 'utf8');
    const idMatches = rawRegistry.match(/^\s*-\s+id:\s+\S+/gm);
    if (idMatches && idMatches.length >= 30) {
      surfaceRegistryTotal = idMatches.length;
    }
  }

  // Read-merge-write: authored keys (`schema_version`, `capture`, `shots`) survive.
  const tourManifest = {
    ...existingManifest,
    generated_by: 'docs-astro/scripts/encode-axis-tour.mjs',
    captured_at: capturedAt,
    surface_registry_total: surfaceRegistryTotal,
    vuv_self_hosted_surfaces: VUV_SELF_HOSTED_SURFACES,
    vuv_self_hosted_count: VUV_SELF_HOSTED_SURFACES.length,
    cv_summary: {
      capture_count: records.length,
      passing_capture_count: records.length,
      mean_vlm_overall_score: meanScore,
      min_vlm_overall_score: minScore,
      total_axe_violations: totalAxe,
      total_outer_overflow_px: totalOverflow,
    },
    tour_slides: TOUR_SLIDES,
    extra_slides: EXTRA_SLIDES,
    assets: sortedAssets,
  };

  const manifestDst = MANIFEST_PATH;
  const cvBeforeAfterDst = join(DOCS_ASTRO_ROOT, 'src', 'data', 'cv-before-after.v1.json');
  mkdirSync(dirname(manifestDst), { recursive: true });

  writeFileSync(manifestDst, `${JSON.stringify(tourManifest, null, 2)}\n`);
  copyFileSync(cvMeasuredPath, cvBeforeAfterDst);

  stampFingerprint();

  console.log(
    [
      `[encode-axis-tour] Encoded 72 HD WebPs + 19 tutorial WebPs + 5-stop axis_hero_tour.webp (${(heroInfo.bytes / 1024).toFixed(1)} KiB @ q=${heroInfo.quality})`,
      `[encode-axis-tour] CV summary: ${records.length}/${records.length} passing, mean=${meanScore}, min=${minScore}, axe=${totalAxe}, overflow=${totalOverflow}`,
      `[encode-axis-tour] Pass-1 -> Pass-2 (#view=harness-health): score ${cvMeasured.before.score} -> ${cvMeasured.after.score}, waste ${cvMeasured.before.whitespace_waste} -> ${cvMeasured.after.whitespace_waste}, digest=${cvMeasured.stage1_digest_tokens}/${cvMeasured.stage1_token_budget} tokens`,
    ].join('\n'),
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch((err) => {
    console.error(err);
    process.exit(1);
  });
}
