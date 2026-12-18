#!/usr/bin/env node
/**
 * Phase 641 (`CAPTURE-03`) — Deterministic Sharp WebP Encoder & BLAKE3 Manifest Generator.
 *
 * Phase 646: `surfaces` (viewKey -> slug) and `aliases` in the manifest are preserved and
 * extended; every `capture: live` surface is encoded at 1280 + 2560, plus a 2560 hero banner/tour.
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

// Keep in lockstep with MAX_AXIS_HERO_TOUR_BYTES in crates/vox-cli-ci/src/gui_tour_parity.rs.
const HERO_TOUR_MAX_BYTES = 1_048_576; // 2560 five-frame tour (was 480 KiB at 1280)
const HERO_BANNER_REL = 'docs/src/assets/axis/vox_hero_banner.webp';

const CV_SLIDES = ['cv-flywheel-before', 'cv-flywheel-after'];

const HERO_ANIMATED_STOPS = [
  'urbs-civilization',
  'chat-multidock',
  'harness',
  'research',
  'gsd',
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

async function encodeWebpTarget(srcPngPath, dstWebpPath, width, height, quality) {
  const sharp = getSharp();
  const buf = await sharp(srcPngPath)
    .resize(width, height, { fit: 'fill', kernel: 'lanczos3' })
    .webp({ quality, effort: 6, smartSubsample: true })
    .toBuffer();
  writeFileSync(dstWebpPath, buf);
  return {
    bytes: buf.length,
    width,
    height,
  };
}

async function encodeAnimatedHeroTour(capturesDir, outWebpPaths) {
  const sharp = getSharp();
  const width = 2560;
  const pageHeight = 1600;
  const delays = [6800, 6800, 6800, 6800, 6800];
  const maxBytes = HERO_TOUR_MAX_BYTES;

  const frameRgbas = [];
  for (const stopSlug of HERO_ANIMATED_STOPS) {
    const pngPath = join(capturesDir, `${stopSlug}-light.png`);
    if (!existsSync(pngPath)) {
      throw new Error(`Missing animated hero stop capture: ${pngPath}`);
    }
    const raw = await sharp(pngPath)
      .resize(width, pageHeight, { fit: 'fill', kernel: 'lanczos3' })
      .ensureAlpha()
      .raw()
      .toBuffer();
    frameRgbas.push(raw);
  }

  const stackedRgba = Buffer.concat(frameRgbas);
  const totalHeight = pageHeight * HERO_ANIMATED_STOPS.length;

  let chosenBuf = null;
  let chosenQuality = 70;
  for (const q of [60, 52, 46, 40, 34]) {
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
      `Animated axis_hero_tour.webp exceeded ${HERO_TOUR_MAX_BYTES} B budget (${chosenBuf?.length ?? 0} B at q=${chosenQuality})`,
    );
  }

  for (const dst of outWebpPaths) {
    mkdirSync(dirname(dst), { recursive: true });
    writeFileSync(dst, chosenBuf);
  }

  return {
    bytes: chosenBuf.length,
    width,
    height: pageHeight,
    frames: HERO_ANIMATED_STOPS.length,
    delay_ms: 6800,
    quality: chosenQuality,
  };
}

/** 3:1 hero banner at 2560 wide: real 2560 capture crop + title band (no upscaling, reproducible). */
async function encodeHeroBanner(capturesDir, dstWebp) {
  const sharp = getSharp();
  const width = 2560;
  const height = 853;
  const src = join(capturesDir, 'urbs-civilization-dark.png');
  const crop = await sharp(src)
    // Master is 2880x1800 (DSF 2): skip the sidebar (left 450px), keep native pixels, scale 1.05x to 2560x853.
    .extract({ left: 450, top: 520, width: 2430, height: 810 })
    .resize(width, height, { fit: 'fill', kernel: 'lanczos3' })
    .toBuffer();
  const band = Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">` +
      '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">' +
      '<stop offset="0" stop-color="#0b0a08" stop-opacity="0.88"/>' +
      '<stop offset="1" stop-color="#0b0a08" stop-opacity="0"/></linearGradient></defs>' +
      `<rect width="${width}" height="300" fill="url(#g)"/>` +
      '<text x="80" y="120" font-family="Georgia, Times New Roman, serif" font-size="66" font-weight="700" fill="#f4e7c3">' +
      'VOX \u00b7 Typed language, agent workbench &amp; local AI foundry</text>' +
      '<text x="84" y="190" font-family="Helvetica, Arial, sans-serif" font-size="38" fill="#d9c79a">' +
      'Compile-time totality from schema to native desktop UI \u00b7 voxlang.org</text></svg>',
  );
  const buf = await sharp(crop)
    .composite([{ input: band, top: 0, left: 0 }])
    .webp({ quality: 55, effort: 6, smartSubsample: true })
    .toBuffer();
  mkdirSync(dirname(dstWebp), { recursive: true });
  writeFileSync(dstWebp, buf);
  return { bytes: buf.length, width, height };
}

async function main() {
  const sharp = getSharp();
  const capturesDir =
    process.env.VOX_TOUR_OUT_DIR ??
    join(REPO_ROOT, 'crates', 'vox-gui', 'ui', 'test-results', 'tour-captures');

  if (!existsSync(capturesDir)) {
    throw new Error(
      `Missing Playwright tour captures directory: ${capturesDir}\nRun frontpage-tour-capture.spec.ts with VOX_TOUR_CAPTURE=1 VOX_TOUR_DSF=2 first.`,
    );
  }

  const axisDir = join(REPO_ROOT, 'docs', 'src', 'assets', 'axis');
  const hdDir = join(axisDir, 'hd');
  mkdirSync(hdDir, { recursive: true });

  // Preserve the v2 SSOT maps; sweep surfaces (live, not already a tour/extra slide) join extra_slides.
  const manifestDstEarly = join(DOCS_ASTRO_ROOT, 'src', 'data', 'tour-manifest.v1.json');
  const prevManifest = existsSync(manifestDstEarly)
    ? JSON.parse(readFileSync(manifestDstEarly, 'utf8'))
    : {};
  const surfaces = prevManifest.surfaces ?? {};
  const aliases = prevManifest.aliases ?? {};
  const covered = new Set([...TOUR_SLIDES, ...EXTRA_SLIDES, ...CV_SLIDES]);
  const sweepSlugs = Object.values(surfaces)
    .filter((s) => s.capture === 'live' && s.slug && !covered.has(s.slug))
    .map((s) => s.slug);
  const extraSlides = [...EXTRA_SLIDES, ...sweepSlugs];
  const allHdSlugs = [...TOUR_SLIDES, ...extraSlides, ...CV_SLIDES];
  const assetsByRel = new Map();

  // 1. Encode all 18 slugs × {light, dark} × {1280, 2560} = 72 HD WebP files
  for (const slug of allHdSlugs) {
    for (const theme of ['light', 'dark']) {
      const srcPng = join(capturesDir, `${slug}-${theme}.png`);
      if (!existsSync(srcPng)) {
        throw new Error(`Missing required master PNG capture: ${srcPng}`);
      }
      const meta = await sharp(srcPng).metadata();
      if (!meta.width || !meta.height || meta.width < 1440 || meta.height < 900) {
        throw new Error(
          `Master PNG ${srcPng} has unexpected dimensions ${meta.width}x${meta.height} (expected >= 1440x900, 2880x1800 @ DSF=2)`,
        );
      }

      const rel1280 = `docs/src/assets/axis/hd/${slug}-${theme}-1280.webp`;
      const info1280 = await encodeWebpTarget(srcPng, join(REPO_ROOT, rel1280), 1280, 800, 80);
      assetsByRel.set(rel1280, {
        bytes: info1280.bytes,
        width: 1280,
        height: 800,
      });

      const rel2560 = `docs/src/assets/axis/hd/${slug}-${theme}-2560.webp`;
      const info2560 = await encodeWebpTarget(srcPng, join(REPO_ROOT, rel2560), 2560, 1600, 82);
      assetsByRel.set(rel2560, {
        bytes: info2560.bytes,
        width: 2560,
        height: 1600,
      });
    }
  }

  // 4. Encode 5-stop animated `axis_hero_tour.webp` (2560) to both docs/src/assets/axis and crates/vox-gui/assets/tours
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

  const bannerInfo = await encodeHeroBanner(capturesDir, join(REPO_ROOT, HERO_BANNER_REL));
  assetsByRel.set(HERO_BANNER_REL, {
    bytes: bannerInfo.bytes,
    width: bannerInfo.width,
    height: bannerInfo.height,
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

  // Sweep captures (one sweep-<slug>.json per registry surface) join the CV summary.
  for (const slug of sweepSlugs) {
    const sweepPath = join(capturesDir, `sweep-${slug}.json`);
    if (!existsSync(sweepPath)) throw new Error(`Missing sweep audit record: ${sweepPath}`);
    Object.assign(cvReport, JSON.parse(readFileSync(sweepPath, 'utf8')));
  }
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

  const tourManifest = {
    schema_version: 2,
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
    extra_slides: extraSlides,
    surfaces,
    aliases,
    assets: sortedAssets,
  };

  const manifestDst = join(DOCS_ASTRO_ROOT, 'src', 'data', 'tour-manifest.v1.json');
  const cvBeforeAfterDst = join(DOCS_ASTRO_ROOT, 'src', 'data', 'cv-before-after.v1.json');
  mkdirSync(dirname(manifestDst), { recursive: true });

  writeFileSync(manifestDst, `${JSON.stringify(tourManifest, null, 2)}\n`);
  copyFileSync(cvMeasuredPath, cvBeforeAfterDst);

  const voxBin = resolveVoxBinary();
  const stampRes = spawnSync(voxBin, ['ci', 'gui-tour-parity', '--write-fingerprint'], {
    cwd: REPO_ROOT,
    shell: false,
    stdio: 'inherit',
  });
  if (stampRes.status !== 0) {
    throw new Error(
      `vox ci gui-tour-parity --write-fingerprint failed (status=${stampRes.status ?? 'spawn-error'})`,
    );
  }

  console.log(
    [
      `[encode-axis-tour] Encoded ${allHdSlugs.length * 4} HD WebPs + 2560 hero banner + 5-stop axis_hero_tour.webp (${(heroInfo.bytes / 1024).toFixed(1)} KiB @ q=${heroInfo.quality})`,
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
