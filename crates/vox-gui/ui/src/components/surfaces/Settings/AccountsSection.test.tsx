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

describe('AccountsSection (SURF-01)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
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
      if (cmd === 'sign_out_account') {
        return Promise.resolve(null);
      }
      return Promise.resolve(null);
    });
  });

  it('lists accounts, creates a new local profile, switches, and signs out', async () => {
    const pushToast = vi.fn();
    render(<AccountsSection pushToast={pushToast} />);

    await waitFor(() => {
      expect(screen.getByTestId('accounts-active-name').textContent).toBe('Local Operator');
    });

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

    fireEvent.click(screen.getByTestId('accounts-signout-active'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('sign_out_account', {
        accountId: 'acc_work',
        all: false,
      });
    });
  });
});
