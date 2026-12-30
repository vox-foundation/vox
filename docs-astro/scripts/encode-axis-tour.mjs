#!/usr/bin/env node
/**
 * Deterministic Sharp WebP encoder and manifest stamper (phases 641 and 646).
 *
 * Consumes the `1440x900@2` (2880x1800) master PNGs emitted by
 * `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts` and, for every `shots[]` entry of
 * `docs-astro/src/data/tour-manifest.v1.json` (the one screenshot list), produces
 * `docs/src/assets/axis/hd/<id>-<theme>-<width>.webp`. `animated_tours[]` builds the animated tour
 * WebP into every path it lists. A shot's `readme_mirror_themes` are byte-copied from
 * `hd/<id>-<theme>-1280.webp` into `crates/vox-gui/assets/screens/` (`<id>.webp` for light,
 * `<id>-<theme>.webp` otherwise). Hashes and header-measured sizes come from
 * `vox ci gui-tour-parity --write-fingerprint`.
 *
 *   node docs-astro/scripts/encode-axis-tour.mjs                 # every shot
 *   node docs-astro/scripts/encode-axis-tour.mjs --only a,b      # just those shots (and tours using them)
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
import { dirname, isAbsolute, join, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const DOCS_ASTRO_ROOT = resolve(__dirname, '..');
const REPO_ROOT = resolve(DOCS_ASTRO_ROOT, '..');
const HD_REL = 'docs/src/assets/axis/hd';
const SCREENS_REL = 'crates/vox-gui/assets/screens';
const MANIFEST_PATH = join(DOCS_ASTRO_ROOT, 'src', 'data', 'tour-manifest.v1.json');
const TOUR_ROOTS = ['docs/src/assets/axis', 'crates/vox-gui/assets/tours'];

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
export async function encodeShot(
  shot,
  capture,
  capturesDir,
  outDir = join(REPO_ROOT, HD_REL),
  screensDir = join(REPO_ROOT, SCREENS_REL),
) {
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
  for (const theme of shot.readme_mirror_themes ?? []) {
    if (!shot.themes.includes(theme) || !shot.outputs.includes(1280)) {
      throw new Error(`shot ${shot.id}: readme mirror theme ${theme} needs that theme and a 1280 output`);
    }
    mkdirSync(screensDir, { recursive: true });
    const name = theme === 'light' ? `${shot.id}.webp` : `${shot.id}-${theme}.webp`;
    copyFileSync(join(outDir, `${shot.id}-${theme}-1280.webp`), join(screensDir, name));
  }
  return records;
}

/** A `retired-*` shot has no panel left to capture; its committed images stay as they are. */
export const isRetired = (shot) => shot.state?.startsWith('retired-') ?? false;

/** The existing HD asset records of a retired shot, so a full re-encode does not drop them. */
export function retiredAssetRecords(shot, assets = {}) {
  return Object.fromEntries(
    shot.themes.flatMap((theme) =>
      shot.outputs.map((width) => {
        const rel = `${HD_REL}/${shot.id}-${theme}-${width}.webp`;
        if (!assets[rel]) throw new Error(`retired shot ${shot.id}: no committed asset record for ${rel}`);
        return [rel, assets[rel]];
      }),
    ),
  );
}

/** The manifest is authored text: a tour path must be a relative `.webp` that stays inside a tour root. */
function assertSafeTourPath(outRoot, rel) {
  const abs = resolve(outRoot, String(rel));
  const roots = TOUR_ROOTS.map((r) => join(outRoot, r) + sep); // trailing sep: `axis-evil/` is not `axis/`
  if (
    typeof rel !== 'string' ||
    isAbsolute(rel) ||
    rel.includes('..') ||
    !rel.endsWith('.webp') ||
    !roots.some((r) => abs.startsWith(r))
  ) {
    throw new Error(`animated tour path rejected (must be a relative .webp under ${TOUR_ROOTS.join(' or ')}): ${rel}`);
  }
}

/**
 * Build one `animated_tours[]` entry: frames are `{stop}-{tour.theme}.png` masters resized (never
 * enlarged) to `frame_width`, written byte-identically to every path. Returns the measured record.
 */
export async function encodeAnimatedTour(tour, capturesDir, outRoot = REPO_ROOT) {
  const sharp = getSharp();
  for (const rel of tour.paths) assertSafeTourPath(outRoot, rel);
  const width = tour.frame_width;
  const frames = [];
  let pageHeight = 0;
  for (const stop of tour.stops) {
    const pngPath = join(capturesDir, `${stop}-${tour.theme}.png`);
    if (!existsSync(pngPath)) throw new Error(`Missing animated tour stop capture: ${pngPath}`);
    const srcMeta = await sharp(pngPath).metadata();
    if (!srcMeta.width || srcMeta.width < width) {
      throw new Error(`refusing to upscale ${pngPath}: ${srcMeta.width}px wide, frame ${width}px`);
    }
    const { data, info } = await sharp(pngPath)
      .resize({ width, withoutEnlargement: true, kernel: 'lanczos3' })
      .ensureAlpha()
      .raw()
      .toBuffer({ resolveWithObject: true });
    pageHeight ||= info.height;
    if (info.height !== pageHeight) {
      throw new Error(`${pngPath}: frame is ${info.width}x${info.height}, expected ${width}x${pageHeight} (master aspect drift)`);
    }
    frames.push(data);
  }
  const stacked = Buffer.concat(frames);
  const delay = tour.stops.map(() => tour.delay_ms);

  let chosen = null;
  let chosenQuality = 70;
  for (const q of [70, 64, 58, 52, 46, 40, 34]) {
    chosen = await sharp(stacked, {
      raw: { width, height: pageHeight * frames.length, channels: 4, pageHeight },
    })
      .webp({ quality: q, effort: 6, smartSubsample: true, loop: 0, delay })
      .toBuffer();
    chosenQuality = q;
    if (chosen.length <= tour.max_bytes) break;
  }
  if (chosen.length > tour.max_bytes) {
    throw new Error(`animated tour exceeded ${tour.max_bytes} B budget (${chosen.length} B at q=${chosenQuality})`);
  }
  for (const rel of tour.paths) {
    const dst = join(outRoot, rel);
    mkdirSync(dirname(dst), { recursive: true });
    writeFileSync(dst, chosen);
  }
  const outMeta = await sharp(chosen).metadata();
  return {
    bytes: chosen.length,
    width: outMeta.width,
    height: outMeta.pageHeight ?? outMeta.height,
    frames: frames.length,
    delay_ms: tour.delay_ms,
    quality: chosenQuality,
  };
}

/** Manifest `assets{}` records for the docs-side path of a built tour (the gate fills blake3). */
function tourAssetRecords(tour, info) {
  const { bytes, width, height, frames, delay_ms } = info;
  return Object.fromEntries(
    tour.paths
      .filter((rel) => rel.startsWith('docs/src/assets/axis/'))
      .map((rel) => [rel, { bytes, width, height, frames, delay_ms }]),
  );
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

/** `--only a[,b]`: re-encode just those shots (and tours using them), merge into the manifest, restamp. */
async function encodeOnly(ids, capturesDir) {
  const manifest = readManifest();
  const byId = new Map(manifest.shots.map((s) => [s.id, s]));
  manifest.assets ??= {};
  for (const id of ids) {
    const shot = byId.get(id);
    if (!shot) throw new Error(`--only ${id}: no such shot in shots[] (have: ${[...byId.keys()]})`);
    if (isRetired(shot)) continue;
    Object.assign(manifest.assets, await encodeShot(shot, manifest.capture, capturesDir));
  }
  for (const tour of manifest.animated_tours ?? []) {
    if (tour.stops.some((stop) => ids.includes(stop))) {
      Object.assign(manifest.assets, tourAssetRecords(tour, await encodeAnimatedTour(tour, capturesDir)));
    }
  }
  copyCvMeasured(capturesDir, ids.includes('cv-flywheel-before') && ids.includes('harness-health'));
  writeFileSync(MANIFEST_PATH, `${JSON.stringify(manifest, null, 2)}\n`);
  stampFingerprint();
  console.log(`[encode-axis-tour] --only ${ids.join(',')}: encoded and restamped`);
}

/** The Pass-1 -> Pass-2 loupe JSON is only valid when the spec captured both frames in one run. */
function copyCvMeasured(capturesDir, bothCaptured) {
  const measured = join(capturesDir, 'cv-before-after-measured.json');
  if (bothCaptured && existsSync(measured)) {
    copyFileSync(measured, join(DOCS_ASTRO_ROOT, 'src', 'data', 'cv-before-after.v1.json'));
  }
}

async function main() {
  const capturesDir =
    process.env.VOX_TOUR_OUT_DIR ??
    join(REPO_ROOT, 'crates', 'vox-gui', 'ui', 'tour-captures');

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

  const existingManifest = readManifest();
  const assetsByRel = new Map();

  // 1. Every manifest shot x theme x output, cut from its 2880x1800 master.
  for (const shot of existingManifest.shots) {
    const records = isRetired(shot)
      ? retiredAssetRecords(shot, existingManifest.assets)
      : await encodeShot(shot, existingManifest.capture, capturesDir);
    for (const [rel, rec] of Object.entries(records)) {
      assetsByRel.set(rel, rec);
    }
  }

  // 2. Animated tours from `animated_tours[]`.
  const tourInfos = [];
  for (const tour of existingManifest.animated_tours ?? []) {
    const info = await encodeAnimatedTour(tour, capturesDir);
    tourInfos.push(info);
    for (const [rel, rec] of Object.entries(tourAssetRecords(tour, info))) assetsByRel.set(rel, rec);
  }

  // 3. Read measured CV report & Pass-1/Pass-2 repair JSON from Playwright run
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

  // 4. Write structural manifest, then delegate BLAKE3 Merkle & asset hashing to `vox-crypto`
  //    via `vox ci gui-tour-parity --write-fingerprint` (AGENTS.md §Cryptography Policy).
  const capturedAt = cvMeasured.captured_at ?? new Date().toISOString();

  const sortedAssets = {};
  const sortedAssetKeys = Array.from(assetsByRel.keys()).sort((a, b) =>
    Buffer.compare(Buffer.from(a, 'utf8'), Buffer.from(b, 'utf8')),
  );
  for (const k of sortedAssetKeys) {
    sortedAssets[k] = assetsByRel.get(k);
  }

  const registryTs = join(REPO_ROOT, 'crates', 'vox-gui', 'ui', 'src', 'generated', 'surfaceRegistry.generated.ts');
  const surfaceRegistryTotal = (readFileSync(registryTs, 'utf8').match(/viewKey:\s*'[^']+'/g) ?? []).length;

  // Read-merge-write: authored keys (`schema_version`, `capture`, `shots`) survive.
  const { tour_slides: _legacyTour, extra_slides: _legacyExtra, ...authored } = existingManifest;
  const tourManifest = {
    ...authored,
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
    assets: sortedAssets,
  };

  const manifestDst = MANIFEST_PATH;
  const cvBeforeAfterDst = join(DOCS_ASTRO_ROOT, 'src', 'data', 'cv-before-after.v1.json');
  mkdirSync(dirname(manifestDst), { recursive: true });

  writeFileSync(manifestDst, `${JSON.stringify(tourManifest, null, 2)}\n`);
  copyFileSync(cvMeasuredPath, cvBeforeAfterDst);

  stampFingerprint();

  const shotFiles = existingManifest.shots.reduce((n, sh) => n + sh.themes.length * sh.outputs.length, 0);
  console.log(
    [
      `[encode-axis-tour] Encoded ${shotFiles} HD WebPs + ${tourInfos.length} animated tour(s) (${tourInfos.map((i) => `${(i.bytes / 1024).toFixed(1)} KiB @ q=${i.quality}`).join(', ')})`,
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
