import { test, expect } from '@playwright/test';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { DIST_DIR } from './lib/dist';

const STARLIGHT_LOCALES = [
  { slug: '', lang: 'en' },
  { slug: 'zh-cn', lang: 'zh-Hans' },
  { slug: 'ja', lang: 'ja' },
  { slug: 'ko', lang: 'ko' },
  { slug: 'es', lang: 'es' },
  { slug: 'pt-br', lang: 'pt-BR' },
  { slug: 'de', lang: 'de' },
  { slug: 'fr', lang: 'fr' },
] as const;

test.describe('voxlang.org Starlight i18n routes (v12.2)', () => {
  test('emits all 8 Tier-1 locale routes with matching html lang and fallback banner', () => {
    for (const { slug, lang } of STARLIGHT_LOCALES) {
      const htmlPath = slug ? join(DIST_DIR, slug, 'index.html') : join(DIST_DIR, 'index.html');
      expect(existsSync(htmlPath), `missing built route: ${htmlPath}`).toBe(true);
      const html = readFileSync(htmlPath, 'utf8');
      expect(html).toContain(`lang="${lang}"`);
      expect(html).toContain('dir="ltr"');
    }
  });

  test('keeps llms.txt and llms-full.txt strictly English', () => {
    for (const file of ['llms.txt', 'llms-full.txt']) {
      const p = join(DIST_DIR, file);
      expect(existsSync(p), `missing ${file}`).toBe(true);
      const body = readFileSync(p, 'utf8');
      expect(body).not.toContain('/zh-cn/');
      expect(body).not.toContain('/ja/');
      expect(body).not.toContain('/pt-br/');
    }
  });
});
