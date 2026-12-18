/**
 * 2560x853 hero banner composed from real, sharp 2560x1600 Axis captures (the `hd/*-2560.webp`
 * files written earlier in the same encode run). Every panel is a native-resolution crop:
 * no resize of any capture, so no upscaling. Imported by `encode-axis-tour.mjs`
 * (Node strips the types natively); also runnable on its own: `node docs-astro/scripts/hero-banner.ts`.
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const docsAstroRoot = resolve(here, '..');
const repoRoot = resolve(docsAstroRoot, '..');
const sharp = createRequire(join(docsAstroRoot, 'package.json'))('sharp');

export interface BannerInfo {
  bytes: number;
  width: number;
  height: number;
  quality: number;
}

const W = 2560;
const H = 853;
const PW = 700;
const PH = 560;
const STEP = 590; // < PW, so neighbours overlap by 110 px
const X0 = Math.round((W - (3 * STEP + PW)) / 2);
// Frontpage eager-image budget is 120 KiB for banner + bust (26 KiB); keep headroom.
const MAX_BYTES = 94_000;

// slug -> native crop origin (left/top in the 2560x1600 capture; sidebar skipped).
const PANELS: { slug: string; left: number; top: number; y: number }[] = [
  { slug: 'dashboard', left: 430, top: 90, y: 255 },
  { slug: 'chat-multidock', left: 1480, top: 90, y: 235 },
  { slug: 'gsd', left: 440, top: 270, y: 255 },
  { slug: 'memory', left: 430, top: 90, y: 235 },
];

const svg = (body: string): Buffer =>
  Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}">${body}</svg>`);

export async function encodeHeroBanner(dstWebp: string): Promise<BannerInfo> {
  const hdDir = join(repoRoot, 'docs/src/assets/axis/hd');
  const roundMask = Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${PW}" height="${PH}"><rect width="${PW}" height="${PH}" rx="18" fill="#fff"/></svg>`,
  );
  const layers: { input: Buffer; left: number; top: number }[] = [];
  for (const [i, p] of PANELS.entries()) {
    const x = X0 + i * STEP;
    const crop = await sharp(join(hdDir, `${p.slug}-dark-2560.webp`))
      .extract({ left: p.left, top: p.top, width: PW, height: PH })
      .composite([{ input: roundMask, blend: 'dest-in' }])
      .png()
      .toBuffer();
    const shadow = svg(
      '<defs><filter id="b" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="22"/></filter></defs>' +
        `<rect x="${x - 6}" y="${p.y + 14}" width="${PW + 12}" height="${PH}" rx="22" fill="#000" fill-opacity="0.75" filter="url(#b)"/>`,
    );
    const border = svg(
      `<rect x="${x + 1}" y="${p.y + 1}" width="${PW - 2}" height="${PH - 2}" rx="17" fill="none" stroke="#c9a24a" stroke-opacity="0.85" stroke-width="2"/>`,
    );
    layers.push(
      { input: shadow, left: 0, top: 0 },
      { input: crop, left: x, top: p.y },
      { input: border, left: 0, top: 0 },
    );
  }
  const bg = svg(
    '<defs><radialGradient id="g" cx="50%" cy="0%" r="90%"><stop offset="0" stop-color="#2a2010"/>' +
      '<stop offset="1" stop-color="#0b0a08"/></radialGradient></defs>' +
      `<rect width="${W}" height="${H}" fill="url(#g)"/>` +
      '<text x="80" y="110" font-family="Georgia, Times New Roman, serif" font-size="66" font-weight="700" fill="#f4e7c3">' +
      'VOX · Typed language, agent workbench &amp; local AI foundry</text>' +
      '<text x="84" y="175" font-family="Helvetica, Arial, sans-serif" font-size="38" fill="#d9c79a">' +
      'Compile-time totality from schema to native desktop UI · voxlang.org</text>',
  );
  const flat = await sharp(bg).composite(layers).png().toBuffer();

  // Highest quality that fits the byte budget.
  let buf: Buffer = Buffer.alloc(0);
  let quality = 0;
  for (const q of [90, 85, 80, 75, 70, 65, 60, 55, 50, 45, 40]) {
    buf = await sharp(flat).webp({ quality: q, effort: 6, smartSubsample: false }).toBuffer();
    quality = q;
    if (buf.length <= MAX_BYTES) break;
  }
  if (buf.length > MAX_BYTES) throw new Error(`hero banner ${buf.length} B exceeds ${MAX_BYTES} B`);
  mkdirSync(dirname(dstWebp), { recursive: true });
  writeFileSync(dstWebp, buf);
  return { bytes: buf.length, width: W, height: H, quality };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const info = await encodeHeroBanner(join(repoRoot, 'docs/src/assets/axis/vox_hero_banner.webp'));
  console.log(JSON.stringify(info));
}
