import { test, expect } from '@playwright/test';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';

test.describe('Gigme-style Sidebar (Phase 598)', () => {
  test('drag-resizes and snaps between 56px rail and 220px full width', async ({ browser }) => {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await ctx.newPage();
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await page.goto('/');

    const aside = page.locator('aside[aria-label="Sidebar"]');
    const handle = page.getByTestId('sidebar-resize-handle');
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');
    await expect(aside).toHaveCSS('width', '220px');

    const box = await handle.boundingBox();
    expect(box).not.toBeNull();
    const startX = box!.x + box!.width / 2;
    const startY = box!.y + box!.height / 2;

    // Drag left past 138px midpoint -> snaps to 56px rail
    await page.mouse.move(startX, startY);
    await page.mouse.down();
    await page.mouse.move(80, startY, { steps: 10 });
    await page.mouse.up();

    await expect(aside).toHaveAttribute('data-sidebar-mode', 'rail');
    await expect(aside).toHaveCSS('width', '56px');

    const railBox = await handle.boundingBox();
    expect(railBox).not.toBeNull();
    const railX = railBox!.x + railBox!.width / 2;

    // Drag right past 138px midpoint -> snaps to 220px full
    await page.mouse.move(railX, startY);
    await page.mouse.down();
    await page.mouse.move(200, startY, { steps: 10 });
    await page.mouse.up();

    await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');
    await expect(aside).toHaveCSS('width', '220px');
    await ctx.close();
  });

  test('double-click separator and single Gigme header toggle collapse/expand; never hides', async ({ browser }) => {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await ctx.newPage();
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await page.goto('/');

    const aside = page.locator('aside[aria-label="Sidebar"]');
    const handle = page.getByTestId('sidebar-resize-handle');
    const toggleBtn = page.getByTestId('sidebar-toggle-button');

    await expect(page.getByTestId('sidebar-hide-button')).toHaveCount(0);
    await expect(page.getByTestId('sidebar-restore-button')).toHaveCount(0);
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');

    await handle.dblclick();
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'rail');
    await expect(aside).toHaveCSS('width', '56px');

    await handle.dblclick();
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');
    await expect(aside).toHaveCSS('width', '220px');

    await toggleBtn.click();
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'rail');

    await toggleBtn.click();
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');
    await ctx.close();
  });

  test('supports keyboard resize on separator and Mod+B toggle', async ({ browser }) => {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await ctx.newPage();
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await page.goto('/');

    const aside = page.locator('aside[aria-label="Sidebar"]');
    const handle = page.getByTestId('sidebar-resize-handle');

    await handle.focus();
    await expect(handle).toHaveAttribute('aria-valuenow', '220');

    await page.keyboard.press('ArrowLeft');
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'rail');
    await expect(handle).toHaveAttribute('aria-valuenow', '56');

    await page.keyboard.press('ArrowRight');
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');
    await expect(handle).toHaveAttribute('aria-valuenow', '220');

    await page.keyboard.press('Enter');
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'rail');

    const modB = process.platform === 'darwin' ? 'Meta+b' : 'Control+b';
    await page.keyboard.press(modB);
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');

    await page.keyboard.press(modB);
    await expect(aside).toHaveAttribute('data-sidebar-mode', 'rail');
    await ctx.close();
  });

  test('migrates legacy hidden/default/wide persisted modes and survives reload', async ({ browser }) => {
    // Legacy "hidden" -> "rail"
    {
      const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const page = await ctx.newPage();
      await addMockInitScript(page, installTauriMock, 'dashboard');
      await page.addInitScript(() => localStorage.setItem('vox_sidebar_mode', JSON.stringify('hidden')));
      await page.goto('/');
      const aside = page.locator('aside[aria-label="Sidebar"]');
      await expect(aside).toHaveAttribute('data-sidebar-mode', 'rail');
      await expect(aside).toHaveCSS('width', '56px');
      await ctx.close();
    }

    // Legacy "wide" -> "full"
    {
      const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const page = await ctx.newPage();
      await addMockInitScript(page, installTauriMock, 'dashboard');
      await page.addInitScript(() => localStorage.setItem('vox_sidebar_mode', JSON.stringify('wide')));
      await page.goto('/');
      const aside = page.locator('aside[aria-label="Sidebar"]');
      await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');
      await expect(aside).toHaveCSS('width', '220px');
      await ctx.close();
    }

    // Legacy raw "default" -> "full", toggle to rail, reload preserves rail
    {
      const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const page = await ctx.newPage();
      await addMockInitScript(page, installTauriMock, 'dashboard');
      await page.addInitScript(() => {
        if (!sessionStorage.getItem('__seeded_legacy')) {
          localStorage.setItem('vox_sidebar_mode', 'default');
          sessionStorage.setItem('__seeded_legacy', '1');
        }
      });
      await page.goto('/');
      const aside = page.locator('aside[aria-label="Sidebar"]');
      await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');
      await expect(aside).toHaveCSS('width', '220px');

      await page.getByTestId('sidebar-toggle-button').click();
      await expect(aside).toHaveAttribute('data-sidebar-mode', 'rail');

      await page.reload();
      await expect(aside).toHaveAttribute('data-sidebar-mode', 'rail');
      await expect(aside).toHaveCSS('width', '56px');
      await ctx.close();
    }
  });

  test('recolors sidebar across arcane, slate, travertine, and high-contrast themes via tokens', async ({ browser }) => {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await ctx.newPage();
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await page.goto('/');

    const aside = page.locator('aside[aria-label="Sidebar"]');
    await expect(aside).toBeVisible();

    const themes = ['arcane', 'slate', 'travertine', 'high-contrast'] as const;
    const expectedPolarity = [true, false, true, false] as const;
    const colors: string[] = [];
    for (let i = 0; i < themes.length; i++) {
      const theme = themes[i]!;
      await page.evaluate(t => {
        document.documentElement.dataset.theme = t;
      }, theme);
      const { sidebarBg, mainBg } = await page.evaluate(() => {
        const asideEl = document.querySelector('aside[aria-label="Sidebar"]') as HTMLElement;
        const mainEl = document.querySelector('main') as HTMLElement;
        return {
          sidebarBg: getComputedStyle(asideEl).backgroundColor,
          mainBg: getComputedStyle(mainEl).backgroundColor,
        };
      });
      colors.push(sidebarBg);

      const parseRgb = (rgbStr: string) => {
        const m = rgbStr.match(/\d+/g);
        if (!m || m.length < 3) return 0;
        const [r, g, b] = [Number(m[0]), Number(m[1]), Number(m[2])].map((c) => c / 255);
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      const sidebarLight = parseRgb(sidebarBg) > 0.35;
      const mainLight = parseRgb(mainBg) > 0.35;
      expect(sidebarLight).toBe(expectedPolarity[i]);
      expect(mainLight).toBe(expectedPolarity[i]);
    }

    expect(new Set(colors).size).toBe(4);
    expect(colors[0]).toBe('rgb(245, 239, 226)'); // #F5EFE2 light Carrara
    expect(colors[1]).toBe('rgb(11, 17, 32)');    // #0b1120 dark slate
    expect(colors[2]).toBe('rgb(244, 238, 225)'); // #F4EEE1 light travertine
    expect(colors[3]).toBe('rgb(0, 0, 0)');       // #000000 dark high-contrast
    await ctx.close();
  });
});
