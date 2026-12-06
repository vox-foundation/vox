import { useCallback, useEffect, useState } from 'react';
import { voxTransport, type AccountSummary } from '../transport';

export const ACCOUNTS_CHANGED_EVENT = 'vox-accounts-changed';

export const FALLBACK_LOCAL_ACCOUNT: AccountSummary = {
  id: 'local',
  provider: 'local_offline',
  display_name: 'Local Operator',
  email: null,
  handle: 'local',
  avatar_url: null,
  in_place_db: true,
  has_session: false,
  active: true,
  db_path: '',
};

export function formatProviderLabel(provider: string): string {
  switch (provider) {
    case 'local_offline':
      return 'Local';
    case 'google':
      return 'Google';
    case 'github':
      return 'GitHub';
    case 'email_relay':
      return 'Email';
    default:
      return provider;
  }
}

export function notifyAccountsChanged(): void {
  if (typeof window !== 'undefined') {
    window.dispatchEvent(new Event(ACCOUNTS_CHANGED_EVENT));
  }
}

export function useAccounts() {
  const [activeAccount, setActiveAccount] = useState<AccountSummary>(FALLBACK_LOCAL_ACCOUNT);
  const [accounts, setAccounts] = useState<AccountSummary[]>([FALLBACK_LOCAL_ACCOUNT]);
  const [loading, setLoading] = useState(true);

  const refresh = useCallback(async () => {
    try {
      const list = await voxTransport.listAccounts();
      if (list && Array.isArray(list.accounts) && list.accounts.length > 0) {
        setAccounts(list.accounts);
        const active =
          list.accounts.find(a => a.active || a.id === list.active_account_id) ?? list.accounts[0];
        setActiveAccount(active);
        return;
      }
    } catch {
      // Fallback to getActiveAccount when listAccounts isn't mocked in narrow tests
    }

    try {
      const active = await voxTransport.getActiveAccount();
      if (active && active.display_name) {
        setActiveAccount(active);
        setAccounts([active]);
      }
    } catch {
      // Keep fallback local profile
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      await refresh();
      if (!cancelled) setLoading(false);
    })();
    const onChanged = () => {
      void refresh();
    };
    window.addEventListener(ACCOUNTS_CHANGED_EVENT, onChanged);
    return () => {
      cancelled = true;
      window.removeEventListener(ACCOUNTS_CHANGED_EVENT, onChanged);
    };
  }, [refresh]);

  const createLocalAccount = useCallback(
    async (params: { displayName: string; handle?: string | null; email?: string | null }) => {
      const created = await voxTransport.createLocalAccount(params);
      notifyAccountsChanged();
      await refresh();
      return created;
    },
    [refresh],
  );

  const switchAccount = useCallback(
    async (target: string) => {
      const switched = await voxTransport.switchAccount(target);
      setActiveAccount(switched);
      notifyAccountsChanged();
      await refresh();
      return switched;
    },
    [refresh],
  );

  const signOutAccount = useCallback(
    async (params?: { accountId?: string | null; all?: boolean }) => {
      await voxTransport.signOutAccount(params);
      notifyAccountsChanged();
      await refresh();
    },
    [refresh],
  );

  return {
    activeAccount,
    accounts,
    loading,
    refresh,
    createLocalAccount,
    switchAccount,
    signOutAccount,
  };
}
