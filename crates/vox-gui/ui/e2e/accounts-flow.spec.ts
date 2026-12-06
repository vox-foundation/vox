import { test, expect } from '@playwright/test';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';

test.describe('Account Flows & Isolation (E2E-02, Phase 601)', () => {
  test('first-run local profile -> add Google/GitHub -> switch + isolation -> sign out -> offline', async ({ browser }) => {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await ctx.newPage();
    const pageErrors: string[] = [];
    page.on('pageerror', err => pageErrors.push(err.message));

    await addMockInitScript(page, installTauriMock, 'dashboard');
    await page.goto('/');

    // 1. First-run mounts local offline profile in the sidebar row & status bar
    const trigger = page.getByTestId('sidebar-account-trigger');
    await expect(trigger).toContainText('tester@vox');
    await expect(trigger).toContainText('Local');

    // Open account menu and navigate to Settings -> Accounts
    await trigger.click();
    await expect(page.getByTestId('sidebar-account-menu')).toBeVisible();
    await page.getByTestId('sidebar-account-settings').click();

    await expect(page.getByTestId('accounts-active-name')).toHaveText('tester@vox');
    // Email sign-in UI must stay hidden when no auth relay is configured
    await expect(page.getByTestId('accounts-email-section')).toHaveCount(0);

    // 2. Add Google account via mocked OAuth flow
    await page.getByTestId('accounts-provider-google').click();
    await expect(page.getByTestId('accounts-active-name')).toHaveText('Ada Lovelace');
    await expect(trigger).toContainText('Ada Lovelace');
    await expect(trigger).toContainText('Google');

    // Store per-account preference while Google account is active
    await page.evaluate(async () => {
      await (window as any).__TAURI_INTERNALS__.invoke('set_gui_preference', {
        key: 'e2e_account_note',
        value: 'google-only-secret',
      });
    });

    // 3. Add GitHub account via mocked OAuth flow
    await page.getByTestId('accounts-provider-github').click();
    await expect(page.getByTestId('accounts-active-name')).toHaveText('Octocat');

    // 4. Switch back to local offline profile and verify isolation
    await page.getByTestId('accounts-switch-acc_tester').click();
    await expect(page.getByTestId('accounts-active-name')).toHaveText('tester@vox');

    const localNote = await page.evaluate(async () => {
      return await (window as any).__TAURI_INTERNALS__.invoke('get_gui_preference', {
        key: 'e2e_account_note',
      });
    });
    expect(localNote).toBeNull();

    // Switching back to Google restores Google's isolated preference
    await page.getByTestId('accounts-switch-acc_google_1').click();
    await expect(page.getByTestId('accounts-active-name')).toHaveText('Ada Lovelace');
    const googleNote = await page.evaluate(async () => {
      return await (window as any).__TAURI_INTERNALS__.invoke('get_gui_preference', {
        key: 'e2e_account_note',
      });
    });
    expect(googleNote).toBe('google-only-secret');

    // Simulate expired/revoked session -> shows clear re-auth prompt
    await page.evaluate(() => {
      const store = (window as any).__VOX_MOCK_ACCOUNTS__;
      const google = store.accounts.find((a: any) => a.id === 'acc_google_1');
      google.session_status = 'needs_reauth';
      window.dispatchEvent(new Event('vox-accounts-changed'));
    });
    await expect(page.getByTestId('accounts-reauth-banner')).toBeVisible();
    await page.getByTestId('accounts-reauth-action').click();
    await expect(page.getByTestId('accounts-reauth-banner')).toHaveCount(0);

    // 5. Sign out all accounts and return cleanly to local offline profile
    await page.getByTestId('accounts-signout-all').click();
    await page.getByTestId('accounts-switch-acc_tester').click();
    await expect(page.getByTestId('accounts-active-name')).toHaveText('tester@vox');
    await expect(trigger).toContainText('Local');

    expect(pageErrors).toEqual([]);
    await ctx.close();
  });

  test('email OTP sign-in works end-to-end when auth relay is configured', async ({ browser }) => {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await ctx.newPage();
    await page.addInitScript(() => {
      (window as any).__VOX_MOCK_EMAIL_RELAY__ = true;
    });
    await addMockInitScript(page, installTauriMock, 'settings');
    await page.goto('/');

    await page.getByRole('button', { name: /Accounts/i }).click();
    await expect(page.getByTestId('accounts-email-section')).toBeVisible();
    await page.getByTestId('accounts-email-input').fill('grace@example.com');
    await page.getByTestId('accounts-email-send-otp').click();
    await expect(page.getByTestId('accounts-email-otp-input')).toBeVisible();
    await page.getByTestId('accounts-email-otp-input').fill('123456');
    await page.getByTestId('accounts-email-verify-otp').click();

    await expect(page.getByTestId('accounts-active-name')).toHaveText('grace');
    await expect(page.getByTestId('sidebar-account-trigger')).toContainText('Email');
    await ctx.close();
  });
});
