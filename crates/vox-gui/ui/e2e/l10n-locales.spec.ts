import { test, expect } from '@playwright/test';

const TIER1_LOCALES = [
  'en',
  'zh-Hans',
  'ja',
  'ko',
  'es',
  'pt-BR',
  'de',
  'fr',
] as const;

test.describe('Vox Axis unified localization (v12.2)', () => {
  test('switches document lang, persists vox.locale, and avoids horizontal overflow across 8 Tier-1 locales', async ({
    page,
  }) => {
    await page.addInitScript(() => {
      localStorage.setItem('vox_sidebar_mode', 'default');
      (window as any).__TAURI_CALLS__ = [];
      (window as any).__TAURI_INTERNALS__ = {
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          (window as any).__TAURI_CALLS__.push({ cmd, args: args ?? null });
          if (cmd === 'get_initial_view') return 'settings';
          if (cmd === 'get_build_info') return { version: '0.7.0', display: '0.7.0+e2e' };
          if (cmd === 'get_command_catalog') return { generated_from: 'e2e-mock', entries: [] };
          if (cmd === 'get_action_manifest') {
            return { x_vox_version: 2, schema_version: 1, generated_from: 'e2e-mock', actions: [] };
          }
          if (cmd === 'get_routing_summary_live') return { decision_preview: null };
          if (cmd === 'get_gui_preference') return args?.key === 'gui.theme' ? 'dark' : null;
          if (cmd === 'set_gui_preference') return null;
          if (cmd === 'get_orchestrator_status_bin') return new Uint8Array([0x80]);
          if (cmd === 'list_secret_status') return [];
          if (cmd === 'inference_provider_status') return [];
          return null;
        },
      };
    });

    await page.goto('/');
    const displayNav = page.getByRole('button', { name: /display/i });
    if (await displayNav.count()) {
      await displayNav.first().click();
    }

    const switcher = page.getByTestId('locale-switcher');
    await expect(switcher).toBeVisible({ timeout: 15_000 });

    for (const locale of TIER1_LOCALES) {
      await switcher.selectOption(locale);
      await expect
        .poll(() => page.evaluate(() => document.documentElement.lang))
        .toBe(locale);
      await expect
        .poll(() => page.evaluate(() => document.documentElement.dir))
        .toBe('ltr');
      await expect
        .poll(() => page.evaluate(() => localStorage.getItem('vox.locale')))
        .toBe(locale);

      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth
      );
      expect(overflow, `horizontal overflow detected for locale ${locale}`).toBeLessThanOrEqual(1);
    }
  });
});
