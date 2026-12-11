// Theme-drift ratchet for voxlang.org (rules: docs/src/architecture/voxlang-reader-theme-ssot-2026.md).
// Colours, font sizes and font families belong in the token blocks at the top of
// src/styles/reader-layout.css; everything else must use var(--…). Each count below may only go
// down: when you remove literals, lower the number in BASELINE in the same commit. Never raise it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const SRC = join(dirname(fileURLToPath(import.meta.url)), '../../src');
const TOKEN_FILE = 'styles/reader-layout.css';

const BASELINE = {
  colorLiterals: 843,
  fontSizeLiterals: 104,
  fontFamilyLiterals: 10,
  important: 57,
};

const RULES = {
  colorLiterals: /#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?|oklch)\(\s*[\d.]/g,
  fontSizeLiterals: /font-size:\s*[\d.]+(?:px|rem|em|pt)\b/g,
  fontFamilyLiterals: /font-family:\s*(?!var\(|inherit)['"A-Za-z]/g,
  important: /!important/g,
};

/** Strips the two token blocks (`:root {…}` and `:root[data-theme='light'] {…}`) and @font-face. */
function stripTokens(css) {
  return css
    .replace(/^:root(?:\[data-theme='light'\])?\s*\{[\s\S]*?^\}/gm, '')
    .replace(/^@font-face\s*\{[\s\S]*?^\}/gm, '');
}

function files() {
  const out = [];
  for (const dir of ['styles', 'components']) {
    for (const f of readdirSync(join(SRC, dir))) {
      if (/\.(css|astro)$/.test(f)) out.push(`${dir}/${f}`);
    }
  }
  return out;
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

test('theme literals never grow past the ratchet baseline', () => {
  const now = measure();
  for (const [k, max] of Object.entries(BASELINE)) {
    assert.ok(
      now[k] <= max,
      `${k}: ${now[k]} > baseline ${max}. Use a token (var(--sl-*), var(--vox-*), var(--font-*), var(--sl-text-*)) ` +
        `instead of a literal; add a new token to the :root blocks in ${TOKEN_FILE} only if no existing one fits.`,
    );
  }
});

test('token blocks define every colour for both themes', () => {
  const css = readFileSync(join(SRC, TOKEN_FILE), 'utf8');
  const block = (sel) => css.match(new RegExp(`^${sel}\\s*\\{([\\s\\S]*?)^\\}`, 'm'))?.[1] ?? '';
  const colourTokens = (b) =>
    new Set(
      [...b.matchAll(/(--[\w-]+):\s*([^;]+);/g)]
        .filter(([, , v]) => /#[0-9a-fA-F]{3,8}\b|rgba?\(|gradient\(/.test(v))
        .map((m) => m[1]),
    );
  const light = colourTokens(block(":root\\[data-theme='light'\\]"));
  const darkOnly = [...colourTokens(block(':root'))].filter((n) => !light.has(n));
  assert.deepEqual(darkOnly, [], `colour tokens missing a light-theme value: ${darkOnly.join(', ')}`);
});
