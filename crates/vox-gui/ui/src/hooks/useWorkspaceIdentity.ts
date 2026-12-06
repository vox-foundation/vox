import { useEffect, useState } from 'react';
import { voxTransport } from '../transport';
import { ACCOUNTS_CHANGED_EVENT } from './useAccounts';

const DEFAULT_TITLE = 'Operator';

export function useWorkspaceIdentity(): { workspaceTitle: string } {
  const [workspaceTitle, setWorkspaceTitle] = useState(DEFAULT_TITLE);

  useEffect(() => {
    let cancelled = false;

    const load = async () => {
      try {
        const account = await voxTransport.getActiveAccount();
        if (cancelled) return;
        const name = account.display_name?.trim();
        setWorkspaceTitle(name && name.length > 0 ? name : DEFAULT_TITLE);
      } catch {
        if (!cancelled) setWorkspaceTitle(DEFAULT_TITLE);
      }
    };

    void load();
    const onChanged = () => {
      void load();
    };
    window.addEventListener(ACCOUNTS_CHANGED_EVENT, onChanged);
    return () => {
      cancelled = true;
      window.removeEventListener(ACCOUNTS_CHANGED_EVENT, onChanged);
    };
  }, []);

  return { workspaceTitle };
}
