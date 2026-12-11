// Theme-drift ratchet for voxlang.org (rules: docs/src/architecture/voxlang-reader-theme-ssot-2026.md).
// Colours, font sizes and font families belong in the two token blocks at the top of
// src/styles/reader-layout.css; everything else must use var(--…). Each count must EQUAL its
// baseline: adding a literal fails, and removing one also fails until BASELINE is lowered in the
// same commit, so freed headroom can never be spent silently. Never raise a baseline.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const SRC = join(dirname(fileURLToPath(import.meta.url)), '../../src');
const TOKEN_FILE = 'styles/reader-layout.css';
const SCANNED_DIRS = ['styles', 'components', 'pages'];

const BASELINE = {
  colorLiterals: 843,
  fontSizeLiterals: 105,
  fontFamilyLiterals: 11,
  important: 57,
};

const NAMED_COLOURS = 'white|black|red|green|blue|gray|grey|orange|yellow|purple|pink|brown|silver|gold|navy|teal|maroon|olive|lime|aqua|fuchsia';
export const COLOUR =
  /(?<![&\w])#[0-9a-fA-F]{3,8}\b(?![\w-])|\b(?:rgba?|hsla?|oklch)\(\s*[\d.]|\b(?:hwb|lab|lch|oklab|color)\(/g;
const RULES = {
  colorLiterals: new RegExp(`${COLOUR.source}|:\\s*(?:${NAMED_COLOURS})\\b`, 'g'),
  fontSizeLiterals: /\bfont(?:-size)?:\s*[^;{}]*?\d[\d.]*(?:px|rem|em|pt|vw|vh|%|ch)\b/g,
  fontFamilyLiterals:
    /\bfont-family:\s*(?!var\(|inherit)['"A-Za-z]|\bfont:[^;{}]*(?:['"][A-Za-z]|\b(?:serif|sans-serif|monospace|system-ui)\b)/g,
  important: /!\s*important/g,
};

const DARK = /^:root\s*\{[\s\S]*?^\}/m;
const LIGHT = /^:root\[data-theme='light'\]\s*\{[\s\S]*?^\}/m;

/** Strips the FIRST dark and FIRST light token block (the two the parity test reads) and @font-face. */
function stripTokens(css) {
  return css.replace(DARK, '').replace(LIGHT, '').replace(/^@font-face\s*\{[\s\S]*?^\}/gm, '');
}

function files() {
  return SCANNED_DIRS.flatMap((dir) =>
    readdirSync(join(SRC, dir), { recursive: true })
      .filter((f) => /\.(css|astro)$/.test(f))
      .map((f) => `${dir}/${f}`),
  );
}

export function measure() {
  const totals = Object.fromEntries(Object.keys(RULES).map((k) => [k, 0]));
  for (const rel of files()) {
    let text = readFileSync(join(SRC, rel), 'utf8');
    if (rel === TOKEN_FILE) text = stripTokens(text);
    for (const [k, re] of Object.entries(RULES)) totals[k] += (text.match(re) ?? []).length;
  }
  return totals;
}

test('theme literal counts equal the ratchet baseline', () => {
  const now = measure();
  for (const [k, base] of Object.entries(BASELINE)) {
    assert.ok(
      now[k] <= base,
      `${k}: ${now[k]} > baseline ${base}. Use a token (var(--sl-*), var(--vox-*), var(--font-*), var(--sl-text-*)) ` +
        `instead of a literal; add a new token to the two token blocks in ${TOKEN_FILE} only if no existing one fits.`,
    );
    assert.ok(now[k] >= base, `${k}: ${now[k]} < baseline ${base}. Nice cleanup: lower BASELINE.${k} to ${now[k]}.`);
  }
});

test('token blocks define every colour for both themes', () => {
  const css = readFileSync(join(SRC, TOKEN_FILE), 'utf8');
  const colourTokens = (block) =>
    new Set(
      [...(block ?? '').matchAll(/(--[\w-]+):\s*([^;]+);/g)]
        .filter(([, , v]) => new RegExp(`${COLOUR.source}|gradient\\(`).test(v))
        .map((m) => m[1]),
    );
  const light = colourTokens(css.match(LIGHT)?.[0]);
  const darkOnly = [...colourTokens(css.match(DARK)?.[0])].filter((n) => !light.has(n));
  assert.deepEqual(darkOnly, [], `colour tokens missing a light-theme value: ${darkOnly.join(', ')}`);
});
