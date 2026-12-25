import { afterEach, describe, expect, it } from 'vitest';
import { SURFACE_REGISTRY } from '../../generated/surfaceRegistry.generated';
import { changeLocale } from './localeController';
import { SURFACE_NAV_LABEL_KEYS, getLocalizedSurfaceLabel } from './surfaceLabels';

describe('surfaceLabels', () => {
  afterEach(() => {
    changeLocale('en');
  });

  it('covers all 33 non-null viewKey entries in SURFACE_REGISTRY', () => {
    const viewKeys = SURFACE_REGISTRY.filter((e) => e.viewKey !== null).map((e) => e.viewKey as string);
    expect(viewKeys.length).toBeGreaterThanOrEqual(33);
    for (const key of viewKeys) {
      expect(SURFACE_NAV_LABEL_KEYS[key]).toBeTruthy();
      expect(getLocalizedSurfaceLabel(key, 'Fallback')).toBeTruthy();
    }
  });

  it('returns fallback for unknown viewKey', () => {
    expect(getLocalizedSurfaceLabel('unknown-surface', 'My Fallback')).toBe('My Fallback');
  });

  it('resolves real translated labels for ja, zh-Hans, and de instead of English fallback', () => {
    changeLocale('ja');
    expect(getLocalizedSurfaceLabel('settings', 'Settings')).toBe('設定');
    changeLocale('zh-Hans');
    expect(getLocalizedSurfaceLabel('settings', 'Settings')).toBe('设置');
    changeLocale('de');
    expect(getLocalizedSurfaceLabel('settings', 'Settings')).toBe('Einstellungen');
  });
});
