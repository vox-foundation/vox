import { describe, it, expect } from 'vitest';
import { BASALT, TRAVERTINE, contrastRatio } from '../contrastTokens';
import arcaneTokens from '../../../tokens/semantic.json';
import slateTokens from '../../../tokens/semantic.slate.json';
import travertineTokens from '../../../tokens/semantic.travertine.json';
import contrastTokens from '../../../tokens/semantic.contrast.json';

const PAIRS: Array<[string, 'text' | 'ui']> = [
  ['textPrimaryOnBase', 'text'], ['textSecondaryOnSurface', 'text'],
  ['accentOnBase', 'ui'], ['accentSecondaryOnSurface', 'ui'],
];

describe.each([['basalt', BASALT], ['travertine', TRAVERTINE]] as const)('%s contrast', (_name, scope) => {
  it.each(PAIRS)('%s meets AA', (key, kind) => {
    const ratio = contrastRatio(scope[key].fg, scope[key].bg);
    expect(ratio).toBeGreaterThanOrEqual(kind === 'text' ? 4.5 : 3.0);
  });
});

const NAV_THEMES = [
  ['arcane', arcaneTokens.color.nav],
  ['slate', slateTokens.color.nav],
  ['travertine', travertineTokens.color.nav],
  ['high-contrast', contrastTokens.color.nav],
] as const;

describe.each(NAV_THEMES)('%s sidebar nav contrast', (_theme, nav) => {
  it('nav.text meets AA on nav.bg and nav.active', () => {
    expect(contrastRatio(nav.text.value, nav.bg.value)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(nav.text.value, nav.active.value)).toBeGreaterThanOrEqual(4.5);
  });

  it('nav.text-dim meets AA on nav.bg and nav.active', () => {
    expect(contrastRatio(nav['text-dim'].value, nav.bg.value)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(nav['text-dim'].value, nav.active.value)).toBeGreaterThanOrEqual(4.5);
  });
});
