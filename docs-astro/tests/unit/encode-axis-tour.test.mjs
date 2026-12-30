import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { encodeAnimatedTour, encodeShot, encodeWebpTarget, isRetired, retiredAssetRecords } from '../../scripts/encode-axis-tour.mjs';

const sharp = createRequire(fileURLToPath(new URL('../../package.json', import.meta.url)))('sharp');
const dir = mkdtempSync(join(tmpdir(), 'encode-axis-'));
test.after(() => rmSync(dir, { recursive: true, force: true }));

async function png(name, width, height) {
  const p = join(dir, name);
  await sharp({ create: { width, height, channels: 3, background: '#a33' } })
    .png()
    .toFile(p);
  return p;
}
const CAPTURE = { viewport: { width: 1440, height: 900 }, dpr: 2 };

test('refuses to upscale a 1x master to 2560', async () => {
  const src = await png('m1x.png', 1440, 900);
  await assert.rejects(encodeWebpTarget(src, join(dir, 'o.webp'), 2560, 80), /refusing to upscale/);
});

test('2x master downscales to measured 2560x1600 and 1280x800', async () => {
  const src = await png('m2x.png', 2880, 1800);
  assert.deepEqual(
    await encodeWebpTarget(src, join(dir, 'a.webp'), 2560, 80).then(({ width, height }) => ({ width, height })),
    { width: 2560, height: 1600 },
  );
  const small = await encodeWebpTarget(src, join(dir, 'b.webp'), 1280, 80);
  assert.equal(small.width, 1280);
  assert.equal(small.height, 800);
  assert.ok(small.bytes > 0);
});

test('crop is measured post-crop: 1504x500 -> 1504 ok, 1600 refused', async () => {
  const src = await png('m2x-crop.png', 2880, 1800);
  const crop = { x: 0, y: 0, width: 1504, height: 500 };
  const ok = await encodeWebpTarget(src, join(dir, 'c.webp'), 1504, 80, crop);
  assert.equal(ok.width, 1504);
  assert.equal(ok.height, 500);
  await assert.rejects(
    encodeWebpTarget(src, join(dir, 'd.webp'), 1600, 80, crop),
    /refusing to upscale/,
  );
});

test('encodeShot rejects a 1x master and unsafe ids', async () => {
  await png('hero-light.png', 1440, 900);
  const shot = { id: 'hero', themes: ['light'], crop: null, outputs: [752] };
  await assert.rejects(encodeShot(shot, CAPTURE, dir, dir), /not 1440x900@2/);
  for (const id of ['../x', 'a/b', 'A', '']) {
    await assert.rejects(encodeShot({ ...shot, id }, CAPTURE, dir, dir), /must match/);
  }
  await assert.rejects(encodeShot({ ...shot, themes: ['../dark'] }, CAPTURE, dir, dir), /theme/);
});

test('encodeShot scales the CSS-px crop by dpr and returns measured records', async () => {
  await png('wide-light.png', 2880, 1800);
  const shot = { id: 'wide', themes: ['light'], crop: { x: 0, y: 0, width: 752, height: 250 }, outputs: [752, 1504] };
  const rec = await encodeShot(shot, CAPTURE, dir, dir);
  assert.deepEqual(
    Object.entries(rec).map(([k, v]) => [k.split('/').pop(), v.width, v.height]),
    [
      ['wide-light-752.webp', 752, 250],
      ['wide-light-1504.webp', 1504, 500],
    ],
  );
});

test('encodeShot byte-copies readme_mirror_themes into the screens dir, light unsuffixed', async () => {
  await png('mir-light.png', 2880, 1800);
  await png('mir-dark.png', 2880, 1800);
  const screens = join(dir, 'screens');
  const shot = { id: 'mir', themes: ['light', 'dark'], crop: null, outputs: [1280], readme_mirror_themes: ['light', 'dark'] };
  await encodeShot(shot, CAPTURE, dir, dir, screens);
  for (const [theme, name] of [['light', 'mir.webp'], ['dark', 'mir-dark.webp']]) {
    assert.deepEqual(readFileSync(join(screens, name)), readFileSync(join(dir, `mir-${theme}-1280.webp`)));
  }
  await assert.rejects(
    encodeShot({ ...shot, readme_mirror_themes: ['travertine'] }, CAPTURE, dir, dir, screens),
    /readme mirror theme/,
  );
});

test('encodeAnimatedTour writes identical bytes to every path and refuses a narrow stop', async () => {
  await png('s1-light.png', 2880, 1800);
  await png('s2-light.png', 2880, 1800);
  const tour = {
    paths: ['docs/src/assets/axis/t.webp', 'crates/vox-gui/assets/tours/t.webp'],
    stops: ['s1', 's2'],
    theme: 'light',
    frame_width: 1280,
    delay_ms: 100,
    max_bytes: 400000,
  };
  const info = await encodeAnimatedTour(tour, dir, dir);
  assert.equal(info.frames, 2);
  assert.equal(info.width, 1280);
  const [a, b] = tour.paths.map((p) => readFileSync(join(dir, p)));
  assert.ok(a.length > 0 && a.equals(b));

  await png('low-light.png', 1000, 625);
  await assert.rejects(encodeAnimatedTour({ ...tour, stops: ['low'] }, dir, dir), /refusing to upscale/);
  await assert.rejects(encodeAnimatedTour({ ...tour, max_bytes: 10 }, dir, dir), /exceeded 10 B budget/);
});

test('encodeAnimatedTour rejects unsafe tour paths before writing anything', async () => {
  await png('p1-light.png', 2880, 1800);
  const base = { stops: ['p1'], theme: 'light', frame_width: 1280, delay_ms: 100, max_bytes: 400000 };
  const good = 'docs/src/assets/axis/ok.webp';
  const bad = [
    join(dir, 'abs-evil.webp'), // absolute
    'docs/src/assets/axis/../../../../escape.webp', // traversal
    'docs/src/assets/axis/not-webp.png', // wrong extension
    'docs/src/other/outside-roots.webp', // inside outRoot but outside the two tour roots
    'docs/src/assets/axis-evil/sibling-prefix.webp', // shares the prefix string, not the directory
    'crates/vox-gui/assets/tours-evil/sibling-prefix.webp',
  ];
  for (const rel of bad) {
    await assert.rejects(
      encodeAnimatedTour({ ...base, paths: [good, rel] }, dir, dir),
      /animated tour path/,
      rel,
    );
  }
  assert.equal(existsSync(join(dir, good)), false, 'the safe path must not be written when a sibling path is rejected');
  assert.equal(existsSync(join(dir, 'escape.webp')), false);
  assert.equal(existsSync(join(dir, 'docs/src/other/outside-roots.webp')), false);
});

test('a retired shot keeps its committed asset records and needs them to exist', () => {
  const shot = { id: 'mercatus', state: 'retired-mercatus', themes: ['light'], outputs: [1280] };
  const rel = 'docs/src/assets/axis/hd/mercatus-light-1280.webp';
  assert.equal(isRetired(shot), true);
  assert.equal(isRetired({ state: 'default' }), false);
  assert.deepEqual(retiredAssetRecords(shot, { [rel]: { bytes: 1 }, other: {} }), { [rel]: { bytes: 1 } });
  assert.throws(() => retiredAssetRecords(shot, {}), /no committed asset record/);
});
