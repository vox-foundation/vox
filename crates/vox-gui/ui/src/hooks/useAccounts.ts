import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { voxTransport, type AccountSummary, type AuthProviderStatus } from '../transport';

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
  session_status: 'local_offline',
  active: true,
  db_path: '',
};

const DEFAULT_PROVIDER_STATUSES: AuthProviderStatus[] = [
  { id: 'local_offline', display_name: 'Local Offline Profile', configured: true, supports_device_flow: false, hint: null },
  { id: 'google', display_name: 'Google', configured: false, supports_device_flow: false, hint: null },
  { id: 'github', display_name: 'GitHub', configured: false, supports_device_flow: true, hint: null },
];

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

function useAccountsState() {
  const [activeAccount, setActiveAccount] = useState<AccountSummary>(FALLBACK_LOCAL_ACCOUNT);
  const [accounts, setAccounts] = useState<AccountSummary[]>([FALLBACK_LOCAL_ACCOUNT]);
  const [providers, setProviders] = useState<AuthProviderStatus[]>(DEFAULT_PROVIDER_STATUSES);
  const [loading, setLoading] = useState(true);
  const requestSeqRef = useRef(0);

  const refresh = useCallback(async () => {
    const seq = ++requestSeqRef.current;
    try {
      const provList = await voxTransport.listAuthProviders();
      if (seq !== requestSeqRef.current) return;
      if (Array.isArray(provList) && provList.length > 0) {
        setProviders(provList);
      }
    } catch {
      // Narrow tests may omit list_auth_providers mock
    }
    if (seq !== requestSeqRef.current) return;

    try {
      const list = await voxTransport.listAccounts();
      if (seq !== requestSeqRef.current) return;
      if (list && Array.isArray(list.accounts) && list.accounts.length > 0) {
        setAccounts(list.accounts);
        const active =
          list.accounts.find(a => a.active || a.id === list.active_account_id) ?? list.accounts[0];
        setActiveAccount(active);
        setLoading(false);
        return;
      }
    } catch {
      // Fallback to getActiveAccount when listAccounts isn't mocked in narrow tests
    }
    if (seq !== requestSeqRef.current) return;

    try {
      const active = await voxTransport.getActiveAccount();
      if (seq !== requestSeqRef.current) return;
      if (active && active.display_name) {
        setActiveAccount(active);
        setAccounts([active]);
      }
    } catch {
      // Keep fallback local profile
    } finally {
      if (seq === requestSeqRef.current) {
        setLoading(false);
      }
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
      if (params?.all) {
        await voxTransport.signOutAllAccounts();
      } else {
        await voxTransport.signOutAccount(params);
      }
      notifyAccountsChanged();
      await refresh();
    },
    [refresh],
  );

  const startOAuthSignIn = useCallback(
    async (provider: 'google' | 'github') => {
      const signedIn = await voxTransport.startOAuthSignIn(provider);
      setActiveAccount(signedIn);
      notifyAccountsChanged();
      await refresh();
      return signedIn;
    },
    [refresh],
  );

  const startEmailOtp = useCallback(async (email: string) => {
    return await voxTransport.startEmailOtp(email);
  }, []);

  const verifyEmailOtp = useCallback(
    async (challengeId: string, code: string) => {
      const signedIn = await voxTransport.verifyEmailOtp(challengeId, code);
      setActiveAccount(signedIn);
      notifyAccountsChanged();
      await refresh();
      return signedIn;
    },
    [refresh],
  );

  const startEmailMagicLink = useCallback(
    async (email: string) => {
      const signedIn = await voxTransport.startEmailMagicLink(email);
      setActiveAccount(signedIn);
      notifyAccountsChanged();
      await refresh();
      return signedIn;
    },
    [refresh],
  );

  return useMemo(
    () => ({
      activeAccount,
      accounts,
      providers,
      loading,
      refresh,
      createLocalAccount,
      switchAccount,
      signOutAccount,
      startOAuthSignIn,
      startEmailOtp,
      verifyEmailOtp,
      startEmailMagicLink,
    }),
    [
      activeAccount,
      accounts,
      providers,
      loading,
      refresh,
      createLocalAccount,
      switchAccount,
      signOutAccount,
      startOAuthSignIn,
      startEmailOtp,
      verifyEmailOtp,
      startEmailMagicLink,
    ],
  );
}

export type AccountsContextValue = ReturnType<typeof useAccountsState>;

const AccountsContext = createContext<AccountsContextValue | null>(null);

export const AccountsProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const value = useAccountsState();
  return React.createElement(AccountsContext.Provider, { value }, children);
};

export function useAccounts(): AccountsContextValue {
  const ctx = useContext(AccountsContext);
  if (ctx) return ctx;
  return useAccountsState();
}
