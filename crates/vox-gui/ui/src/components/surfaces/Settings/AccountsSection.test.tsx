import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import React from 'react';

const { invokeMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
}));

import { AccountsSection } from './AccountsSection';

describe('AccountsSection (SURF-01 / AUTH-03)', () => {
  let emailRelayConfigured = false;

  beforeEach(() => {
    vi.clearAllMocks();
    emailRelayConfigured = false;
    let activeId = 'acc_local';
    const accounts = [
      {
        id: 'acc_local',
        provider: 'local_offline',
        display_name: 'Local Operator',
        handle: 'local',
        email: null,
        in_place_db: true,
        has_session: false,
        active: true,
        db_path: '/tmp/vox.db',
      },
    ];
    invokeMock.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
      if (cmd === 'list_accounts') {
        return Promise.resolve({
          active_account_id: activeId,
          accounts: accounts.map(a => ({ ...a, active: a.id === activeId })),
        });
      }
      if (cmd === 'get_active_account') {
        const found = accounts.find(a => a.id === activeId) ?? accounts[0];
        return Promise.resolve({ ...found, active: true });
      }
      if (cmd === 'create_local_account') {
        const created = {
          id: 'acc_work',
          provider: 'local_offline',
          display_name: String(args?.displayName ?? 'Work'),
          handle: args?.handle ? String(args.handle) : null,
          email: args?.email ? String(args.email) : null,
          in_place_db: false,
          has_session: false,
          active: false,
          db_path: '/tmp/accounts/acc_work/vox.db',
        };
        accounts.push(created);
        return Promise.resolve(created);
      }
      if (cmd === 'switch_account') {
        activeId = String(args?.target ?? 'acc_local');
        const found = accounts.find(a => a.id === activeId) ?? accounts[0];
        return Promise.resolve({ ...found, active: true });
      }
      if (cmd === 'list_auth_providers') {
        const list = [
          { id: 'local_offline', display_name: 'Local Offline Profile', configured: true, supports_device_flow: false, hint: null },
          { id: 'google', display_name: 'Google', configured: true, supports_device_flow: false, hint: null },
          { id: 'github', display_name: 'GitHub', configured: true, supports_device_flow: true, hint: null },
        ];
        if (emailRelayConfigured) {
          list.push({ id: 'email_relay', display_name: 'Email', configured: true, supports_device_flow: false, hint: null });
        }
        return Promise.resolve(list);
      }
      if (cmd === 'start_email_otp') {
        return Promise.resolve({
          challenge_id: 'chal_test_1',
          delivery: 'otp',
          expires_in_secs: 300,
        });
      }
      if (cmd === 'verify_email_otp') {
        const created = {
          id: 'acc_email_1',
          provider: 'email_relay',
          display_name: 'grace',
          handle: 'grace',
          email: 'grace@example.com',
          in_place_db: false,
          has_session: true,
          session_status: 'active',
          active: true,
          db_path: '/tmp/accounts/acc_email_1/vox.db',
        };
        accounts.push(created);
        activeId = created.id;
        return Promise.resolve(created);
      }
      if (cmd === 'start_oauth_sign_in') {
        const prov = String(args?.provider ?? 'google');
        const created = {
          id: `acc_${prov}_1`,
          provider: prov,
          display_name: prov === 'google' ? 'Ada Lovelace' : 'Octocat',
          handle: prov === 'google' ? 'ada' : 'octocat',
          email: prov === 'google' ? 'ada@example.com' : null,
          in_place_db: false,
          has_session: true,
          session_status: 'active',
          active: true,
          db_path: `/tmp/accounts/acc_${prov}_1/vox.db`,
        };
        accounts.push(created);
        activeId = created.id;
        return Promise.resolve(created);
      }
      if (cmd === 'sign_out_account') {
        return Promise.resolve(null);
      }
      if (cmd === 'sign_out_all_accounts') {
        return Promise.resolve(accounts.length);
      }
      return Promise.resolve(null);
    });
  });

  it('lists accounts, creates a new local profile, switches, signs in via OAuth, and hides unconfigured email relay', async () => {
    const pushToast = vi.fn();
    render(<AccountsSection pushToast={pushToast} />);

    await waitFor(() => {
      expect(screen.getByTestId('accounts-active-name').textContent).toBe('Local Operator');
    });
    expect(screen.queryByTestId('accounts-email-section')).toBeNull();

    fireEvent.change(screen.getByLabelText('Profile display name'), {
      target: { value: 'Work' },
    });
    fireEvent.change(screen.getByLabelText('Profile handle'), {
      target: { value: 'work' },
    });
    fireEvent.click(screen.getByTestId('accounts-create-local'));

    await waitFor(() => {
      expect(screen.getByTestId('accounts-switch-acc_work')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('accounts-switch-acc_work'));
    await waitFor(() => {
      expect(screen.getByTestId('accounts-active-name').textContent).toBe('Work');
    });

    expect(screen.getByTestId('accounts-provider-github')).toHaveTextContent(
      'GitHub (System Browser PKCE)',
    );
    expect(screen.queryByTestId('accounts-signout-active')).toBeNull();

    fireEvent.click(screen.getByTestId('accounts-provider-google'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('start_oauth_sign_in', { provider: 'google' });
      expect(screen.getByTestId('accounts-active-name').textContent).toBe('Ada Lovelace');
    });

    fireEvent.click(screen.getByTestId('accounts-signout-active'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('sign_out_account', {
        accountId: 'acc_google_1',
        all: false,
      });
    });

    fireEvent.click(screen.getByTestId('accounts-signout-all'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('sign_out_all_accounts');
    });
  });

  it('completes email OTP sign-in when auth relay is configured', async () => {
    emailRelayConfigured = true;
    const pushToast = vi.fn();
    render(<AccountsSection pushToast={pushToast} />);

    await waitFor(() => {
      expect(screen.getByTestId('accounts-email-section')).toBeInTheDocument();
    });

    fireEvent.change(screen.getByTestId('accounts-email-input'), {
      target: { value: 'grace@example.com' },
    });
    fireEvent.click(screen.getByTestId('accounts-email-send-otp'));

    await waitFor(() => {
      expect(screen.getByTestId('accounts-email-otp-input')).toBeInTheDocument();
    });

    fireEvent.change(screen.getByTestId('accounts-email-otp-input'), {
      target: { value: '123456' },
    });
    fireEvent.click(screen.getByTestId('accounts-email-verify-otp'));

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('verify_email_otp', {
        challengeId: 'chal_test_1',
        code: '123456',
      });
      expect(screen.getByTestId('accounts-active-name').textContent).toBe('grace');
    });
  });

  it('offers re-authentication action for email_relay accounts when session expires', async () => {
    emailRelayConfigured = true;
    const defaultImpl = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
      if (cmd === 'list_accounts') {
        return Promise.resolve({
          active_account_id: 'acc_email_expired',
          accounts: [
            {
              id: 'acc_email_expired',
              provider: 'email_relay',
              display_name: 'grace',
              handle: 'grace',
              email: 'grace@example.com',
              in_place_db: false,
              has_session: true,
              session_status: 'expired',
              active: true,
              db_path: '/tmp/accounts/acc_email_expired/vox.db',
            },
          ],
        });
      }
      return defaultImpl(cmd, args);
    });

    const pushToast = vi.fn();
    render(<AccountsSection pushToast={pushToast} />);

    await waitFor(() => {
      expect(screen.getByTestId('accounts-reauth-banner')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('accounts-reauth-action'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('start_email_otp', { email: 'grace@example.com' });
      expect(screen.getByTestId('accounts-email-otp-input')).toBeInTheDocument();
    });
  });
});
