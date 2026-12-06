import React, { useState } from 'react';
import { Glass } from '../../ui/Glass';
import { formatProviderLabel, useAccounts } from '../../../hooks/useAccounts';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import type { Toast } from '../../../types/tauri';

interface AccountsSectionProps {
  pushToast: (t: Toast) => void;
}

export function AccountsSection({ pushToast }: AccountsSectionProps) {
  const { activeAccount, accounts, loading, createLocalAccount, switchAccount, signOutAccount } =
    useAccounts();
  const [displayName, setDisplayName] = useState('');
  const [handle, setHandle] = useState('');
  const [email, setEmail] = useState('');
  const [busy, setBusy] = useState(false);

  const handleCreateLocal = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = displayName.trim();
    if (!trimmed) {
      pushToast({ tone: 'warn', title: 'Name required', body: 'Enter a profile name.', cause: 'validation' });
      return;
    }
    setBusy(true);
    try {
      const created = await createLocalAccount({
        displayName: trimmed,
        handle: handle.trim() || null,
        email: email.trim() || null,
      });
      setDisplayName('');
      setHandle('');
      setEmail('');
      pushToast({ tone: 'ok', title: 'Profile created', body: created.display_name, cause: 'backend-ok' });
    } catch (err) {
      pushToast({
        tone: 'warn',
        title: 'Create profile failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    } finally {
      setBusy(false);
    }
  };

  const handleSwitch = async (id: string, label: string) => {
    setBusy(true);
    try {
      await switchAccount(id);
      pushToast({ tone: 'ok', title: 'Switched account', body: label, cause: 'backend-ok' });
    } catch (err) {
      pushToast({
        tone: 'warn',
        title: 'Switch failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    } finally {
      setBusy(false);
    }
  };

  const handleSignOut = async (accountId: string | null, all = false) => {
    setBusy(true);
    try {
      await signOutAccount({ accountId, all });
      pushToast({
        tone: 'ok',
        title: all ? 'Signed out all accounts' : 'Signed out',
        body: all ? 'Cleared all keychain sessions.' : activeAccount.display_name,
        cause: 'backend-ok',
      });
    } catch (err) {
      pushToast({
        tone: 'warn',
        title: 'Sign out failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div id="accounts-section" className="space-y-4">
      <div>
        <h2 className="font-display text-[18px] font-semibold tracking-tight text-text-primary">
          Accounts & Profiles
        </h2>
        <p className="mt-0.5 text-[11px] text-text-muted">
          Each account isolates its own VoxDb, preferences, and keychain session tokens.
        </p>
      </div>

      <Glass className="p-4 space-y-2">
        <div className="flex items-center justify-between gap-2">
          <div>
            <div className="text-[11px] uppercase tracking-wider text-text-muted">Active account</div>
            <div className="text-sm font-semibold text-text-primary" data-testid="accounts-active-name">
              {activeAccount.display_name}
            </div>
            <div className="text-[11px] font-mono text-text-muted">
              {formatProviderLabel(activeAccount.provider)}
              {activeAccount.handle ? ` · @${activeAccount.handle}` : ''}
              {activeAccount.email ? ` · ${activeAccount.email}` : ''}
            </div>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={busy}
              data-testid="accounts-signout-active"
              onClick={() => void handleSignOut(activeAccount.id, false)}
              className="rounded-lg border border-border-subtle bg-bg-surface px-3 py-1.5 text-xs text-text-secondary hover:bg-overlay-subtle disabled:opacity-50"
            >
              Sign out
            </button>
            <button
              type="button"
              disabled={busy}
              data-testid="accounts-signout-all"
              onClick={() => void handleSignOut(null, true)}
              className="rounded-lg border border-border-subtle bg-bg-surface px-3 py-1.5 text-xs text-text-muted hover:bg-overlay-subtle disabled:opacity-50"
            >
              Sign out all
            </button>
          </div>
        </div>
        {activeAccount.db_path && (
          <div className="rounded-md border border-border-subtle bg-bg-base px-2.5 py-1.5 font-mono text-[10px] text-text-muted truncate" title={activeAccount.db_path}>
            DB: {activeAccount.db_path}
          </div>
        )}
      </Glass>

      <Glass className="p-4 space-y-2">
        <div className="text-xs font-semibold text-text-primary">Registered accounts</div>
        {loading && <div className="text-xs text-text-muted">Loading accounts…</div>}
        <div className="space-y-1.5">
          {accounts.map(acc => {
            const isCurrent = acc.active || acc.id === activeAccount.id;
            return (
              <div
                key={acc.id}
                data-testid={`accounts-row-${acc.id}`}
                className="flex items-center justify-between gap-2 rounded-lg border border-border-subtle bg-bg-base px-3 py-2"
              >
                <div className="min-w-0">
                  <div className="text-xs font-semibold text-text-primary truncate">
                    {acc.display_name}
                    {acc.handle ? <span className="ml-1.5 font-mono text-[10px] text-text-muted">@{acc.handle}</span> : null}
                  </div>
                  <div className="font-mono text-[10px] text-text-muted truncate">
                    {formatProviderLabel(acc.provider)} · {acc.id}
                  </div>
                </div>
                {isCurrent ? (
                  <span className="rounded-full border border-brass/50 bg-brass/15 px-2 py-0.5 text-[10px] font-semibold text-text-primary">
                    Active
                  </span>
                ) : (
                  <button
                    type="button"
                    disabled={busy}
                    data-testid={`accounts-switch-${acc.id}`}
                    onClick={() => void handleSwitch(acc.id, acc.display_name)}
                    className="rounded-lg border border-border-subtle bg-bg-surface px-2.5 py-1 text-xs text-text-primary hover:bg-overlay-subtle disabled:opacity-50"
                  >
                    Switch
                  </button>
                )}
              </div>
            );
          })}
        </div>
      </Glass>

      <Glass className="p-4 space-y-3">
        <div className="text-xs font-semibold text-text-primary">Add local offline profile</div>
        <form onSubmit={handleCreateLocal} className="grid grid-cols-1 gap-2 @xl/surface:grid-cols-3">
          <input
            type="text"
            aria-label="Profile display name"
            placeholder="Display name (e.g. Work)"
            value={displayName}
            onChange={e => setDisplayName(e.target.value)}
            className="rounded-lg border border-border-subtle bg-bg-base px-2.5 py-1.5 text-xs text-text-primary"
          />
          <input
            type="text"
            aria-label="Profile handle"
            placeholder="Handle (optional, e.g. work)"
            value={handle}
            onChange={e => setHandle(e.target.value)}
            className="rounded-lg border border-border-subtle bg-bg-base px-2.5 py-1.5 text-xs text-text-primary"
          />
          <div className="flex gap-2">
            <input
              type="email"
              aria-label="Profile email"
              placeholder="Email (optional)"
              value={email}
              onChange={e => setEmail(e.target.value)}
              className="flex-1 min-w-0 rounded-lg border border-border-subtle bg-bg-base px-2.5 py-1.5 text-xs text-text-primary"
            />
            <button
              type="submit"
              disabled={busy}
              data-testid="accounts-create-local"
              className="rounded-lg border border-brass/60 bg-brass/15 px-3 py-1.5 text-xs font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
            >
              Add
            </button>
          </div>
        </form>
      </Glass>

      <Glass className="p-4 space-y-2">
        <div className="text-xs font-semibold text-text-primary">Remote sign-in providers</div>
        <div className="grid grid-cols-1 gap-2 @xl/surface:grid-cols-3">
          {[
            { id: 'google', label: 'Google (OAuth PKCE)', note: 'Wired in Phase 601' },
            { id: 'github', label: 'GitHub (OAuth / Device)', note: 'Wired in Phase 601' },
            { id: 'email', label: 'Email (OTP / Magic Link)', note: 'Wired in Phase 602' },
          ].map(p => (
            <button
              key={p.id}
              type="button"
              disabled
              data-testid={`accounts-provider-${p.id}`}
              className="flex flex-col items-start rounded-lg border border-border-subtle bg-bg-base px-3 py-2 text-left opacity-65 cursor-not-allowed"
            >
              <span className="text-xs font-semibold text-text-primary">{p.label}</span>
              <span className="text-[10px] text-text-muted">{p.note}</span>
            </button>
          ))}
        </div>
      </Glass>
    </div>
  );
}
