import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const manifest = JSON.parse(readFileSync(`${root}docs-astro/src/data/tour-manifest.v1.json`, 'utf8'));
const readme = readFileSync(`${root}README.md`, 'utf8');

test('README top image is the manifest hero shot, light 2x file at its 1x width', () => {
  const outputs = manifest.shots.find((s) => s.id === 'hero').outputs;
  const x1 = Math.min(...outputs);
  const x2 = Math.max(...outputs);
  assert.ok(x2 >= 2 * x1, `hero outputs ${outputs} must include a 2x of the 1x width`);
  const img = readme.split('\n').find((l) => l.includes(`docs/src/assets/axis/hd/hero-light-${x2}.webp`));
  assert.ok(img, `README must show hero-light-${x2}.webp`);
  assert.match(img, new RegExp(`width="${x1}"`), 'width must be the 1x pixel width, not a percentage');
  assert.ok(!readme.includes('vox_hero_banner'), 'README must not show the old collage');
});
