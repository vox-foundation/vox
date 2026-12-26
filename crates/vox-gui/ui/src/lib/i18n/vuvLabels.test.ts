import { afterEach, describe, expect, it } from 'vitest';
import { changeLocale } from './localeController';
import { vuvText } from './vuvLabels';

describe('vuvText', () => {
  afterEach(() => {
    changeLocale('en');
  });

  it('returns fallback for English default locale', () => {
    expect(vuvText('vuv_common_mode', 'MODE')).toBe('MODE');
    expect(vuvText('vuv_nonexistent_key', 'Fallback')).toBe('Fallback');
  });

  it('resolves real translated VUV strings for ja, zh-Hans, and de instead of English fallback', () => {
    changeLocale('ja');
    expect(vuvText('vuv_common_mode', 'MODE')).toBe('モード');
    changeLocale('zh-Hans');
    expect(vuvText('vuv_common_mode', 'MODE')).toBe('模式');
    changeLocale('de');
    expect(vuvText('vuv_common_mode', 'MODE')).toBe('MODUS');
  });
});
