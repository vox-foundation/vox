import React, { useState } from 'react';
import { GitBranch, Globe, KeyRound } from 'lucide-react';
import { Glass } from '../../ui/Glass';
import { formatProviderLabel, useAccounts } from '../../../hooks/useAccounts';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import type { Toast } from '../../../types/tauri';

import type { EmailChallengeDto } from '../../../transport';

interface AccountsSectionProps {
  pushToast: (t: Toast) => void;
}

export function AccountsSection({ pushToast }: AccountsSectionProps) {
  const {
    activeAccount,
    accounts,
    providers,
    loading,
    createLocalAccount,
    switchAccount,
    signOutAccount,
    startOAuthSignIn,
    startEmailOtp,
    verifyEmailOtp,
    startEmailMagicLink,
  } = useAccounts();
  const [displayName, setDisplayName] = useState('');
  const [handle, setHandle] = useState('');
  const [email, setEmail] = useState('');
  const [relayEmail, setRelayEmail] = useState('');
  const [otpCode, setOtpCode] = useState('');
  const [emailChallenge, setEmailChallenge] = useState<EmailChallengeDto | null>(null);
  const [busy, setBusy] = useState(false);

  const emailProviderConfigured = Boolean(
    providers.find(p => p.id === 'email_relay')?.configured,
  );
  const isLocalOfflineOnly =
    activeAccount.provider === 'local_offline' && !activeAccount.has_session;
  const needsReauth =
    activeAccount.session_status === 'needs_reauth' ||
    activeAccount.session_status === 'revoked' ||
    activeAccount.session_status === 'expired';

  const handleEmailReauth = async () => {
    const targetEmail = (activeAccount.email ?? relayEmail).trim();
    if (!targetEmail) {
      document.querySelector<HTMLInputElement>('[data-testid="accounts-email-input"]')?.focus();
      pushToast({
        tone: 'info',
        title: 'Email required',
        body: 'Enter your email address below to re-authenticate.',
        cause: 'validation',
      });
      return;
    }
    setRelayEmail(targetEmail);
    setBusy(true);
    try {
      const challenge = await startEmailOtp(targetEmail);
      setEmailChallenge(challenge);
      pushToast({ tone: 'ok', title: 'Verification code sent', body: targetEmail, cause: 'backend-ok' });
    } catch (err) {
      pushToast({
        tone: 'warn',
        title: 'Email code request failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    } finally {
      setBusy(false);
    }
  };

  const handleSendEmailOtp = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = relayEmail.trim();
    if (!trimmed) {
      pushToast({ tone: 'warn', title: 'Email required', body: 'Enter your email address.', cause: 'validation' });
      return;
    }
    setBusy(true);
    try {
      const challenge = await startEmailOtp(trimmed);
      setEmailChallenge(challenge);
      pushToast({ tone: 'ok', title: 'Verification code sent', body: trimmed, cause: 'backend-ok' });
    } catch (err) {
      pushToast({ tone: 'warn', title: 'Email code request failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setBusy(false);
    }
  };

  const handleVerifyEmailOtp = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!emailChallenge) return;
    const trimmedCode = otpCode.trim();
    if (!trimmedCode) {
      pushToast({ tone: 'warn', title: 'Code required', body: 'Enter the one-time code.', cause: 'validation' });
      return;
    }
    setBusy(true);
    try {
      const signedIn = await verifyEmailOtp(emailChallenge.challenge_id, trimmedCode);
      setEmailChallenge(null);
      setOtpCode('');
      setRelayEmail('');
      pushToast({ tone: 'ok', title: 'Signed in with Email', body: signedIn.display_name, cause: 'backend-ok' });
    } catch (err) {
      pushToast({ tone: 'warn', title: 'Email verification failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setBusy(false);
    }
  };

  const handleEmailMagicLink = async () => {
    const trimmed = relayEmail.trim();
    if (!trimmed) {
      pushToast({ tone: 'warn', title: 'Email required', body: 'Enter your email address.', cause: 'validation' });
      return;
    }
    setBusy(true);
    try {
      const signedIn = await startEmailMagicLink(trimmed);
      setEmailChallenge(null);
      setRelayEmail('');
      pushToast({ tone: 'ok', title: 'Signed in via magic link', body: signedIn.display_name, cause: 'backend-ok' });
    } catch (err) {
      pushToast({ tone: 'warn', title: 'Magic-link sign-in failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setBusy(false);
    }
  };

  const handleOAuthSignIn = async (provider: 'google' | 'github') => {
    setBusy(true);
    try {
      const signedIn = await startOAuthSignIn(provider);
      pushToast({
        tone: 'ok',
        title: `Signed in with ${formatProviderLabel(provider)}`,
        body: signedIn.display_name,
        cause: 'backend-ok',
      });
    } catch (err) {
      pushToast({
        tone: 'warn',
        title: `${formatProviderLabel(provider)} sign-in failed`,
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    } finally {
      setBusy(false);
    }
  };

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

      <Glass className="p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3 min-w-0">
            <div className="size-10 shrink-0 rounded-full border border-brass/55 bg-brass/15 grid place-items-center font-display text-sm font-bold text-text-primary">
              {activeAccount.display_name.trim().slice(0, 1).toUpperCase() || 'V'}
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <span className="text-[10px] font-mono uppercase tracking-wider text-text-muted">
                  Active account
                </span>
                <span className="rounded-full border border-brass/50 bg-brass/15 px-2 py-0 text-[9px] font-mono font-semibold text-text-primary">
                  {activeAccount.session_status ?? 'local_offline'}
                </span>
              </div>
              <div className="text-sm font-semibold text-text-primary truncate" data-testid="accounts-active-name">
                {activeAccount.display_name}
              </div>
              <div className="text-[11px] font-mono text-text-muted truncate">
                {formatProviderLabel(activeAccount.provider)}
                {activeAccount.handle ? ` · @${activeAccount.handle}` : ''}
                {activeAccount.email ? ` · ${activeAccount.email}` : ''}
              </div>
            </div>
          </div>
          <div className="flex items-center gap-2">
            {!isLocalOfflineOnly && (
              <button
                type="button"
                disabled={busy}
                data-testid="accounts-signout-active"
                onClick={() => void handleSignOut(activeAccount.id, false)}
                className="rounded-lg border border-border-subtle bg-bg-surface px-3 py-1.5 text-xs text-text-secondary hover:bg-overlay-subtle disabled:opacity-50"
              >
                Sign out
              </button>
            )}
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
        {needsReauth && (
          <div
            role="alert"
            data-testid="accounts-reauth-banner"
            className="flex items-center justify-between gap-2 rounded-lg border border-brass/50 bg-brass/10 px-2.5 py-1.5 text-[11px] text-text-primary"
          >
            <span>Session expired or revoked. Sign in again to restore cloud access.</span>
            {(activeAccount.provider === 'google' || activeAccount.provider === 'github') && (
              <button
                type="button"
                disabled={busy}
                data-testid="accounts-reauth-action"
                onClick={() =>
                  void handleOAuthSignIn(activeAccount.provider as 'google' | 'github')
                }
                className="shrink-0 rounded border border-brass/60 bg-brass/20 px-2 py-0.5 text-[10px] font-semibold hover:bg-brass/30 disabled:opacity-50"
              >
                Re-authenticate
              </button>
            )}
            {activeAccount.provider === 'email_relay' && emailProviderConfigured && (
              <button
                type="button"
                disabled={busy}
                data-testid="accounts-reauth-action"
                onClick={() => void handleEmailReauth()}
                className="shrink-0 rounded border border-brass/60 bg-brass/20 px-2 py-0.5 text-[10px] font-semibold hover:bg-brass/30 disabled:opacity-50"
              >
                Re-authenticate
              </button>
            )}
          </div>
        )}
        {activeAccount.db_path && (
          <div className="rounded-md border border-border-subtle bg-bg-base px-2.5 py-1.5 font-mono text-[10px] text-text-muted truncate" title={activeAccount.db_path}>
            DB: {activeAccount.db_path}
          </div>
        )}
      </Glass>

      <Glass className="p-4 space-y-2">
        <div className="text-xs font-semibold text-text-primary">Registered accounts</div>
        {loading && <div className="text-xs text-text-muted">Loading accounts…</div>}
        <div className="space-y-2">
          {accounts.map(acc => {
            const isCurrent = acc.active || acc.id === activeAccount.id;
            const initial = acc.display_name.trim().slice(0, 1).toUpperCase() || 'V';
            return (
              <div
                key={acc.id}
                data-testid={`accounts-row-${acc.id}`}
                className={`flex items-center justify-between gap-3 rounded-lg border px-3 py-2 transition-colors ${
                  isCurrent
                    ? 'border-brass/55 bg-brass/10'
                    : 'border-border-subtle bg-bg-base'
                }`}
              >
                <div className="flex items-center gap-2.5 min-w-0">
                  <span className="size-7 shrink-0 rounded-full border border-border-subtle bg-bg-surface grid place-items-center text-[11px] font-semibold text-text-primary">
                    {initial}
                  </span>
                  <div className="min-w-0">
                    <div className="text-xs font-semibold text-text-primary truncate">
                      {acc.display_name}
                      {acc.handle ? <span className="ml-1.5 font-mono text-[10px] font-normal text-text-muted">@{acc.handle}</span> : null}
                    </div>
                    <div className="font-mono text-[10px] text-text-muted truncate">
                      {formatProviderLabel(acc.provider)} · {acc.id}
                    </div>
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
        <div className="grid grid-cols-1 gap-2.5 @xl/surface:grid-cols-2">
          {(['google', 'github'] as const).map(providerId => {
            const desc = providers.find(p => p.id === providerId);
            const configured = desc?.configured ?? false;
            const title = providerId === 'google' ? 'Google (System Browser PKCE)' : 'GitHub (System Browser PKCE)';
            const note = configured
              ? `Sign in with ${desc?.display_name ?? providerId}`
              : (desc?.hint ?? 'Configure provider Client ID in Clavis.');
            const ProviderIcon = providerId === 'google' ? Globe : GitBranch;
            return (
              <button
                key={providerId}
                type="button"
                disabled={busy || !configured}
                data-testid={`accounts-provider-${providerId}`}
                onClick={() => void handleOAuthSignIn(providerId)}
                className={`flex items-start justify-between gap-3 rounded-lg border px-3 py-2.5 text-left transition-colors ${
                  configured
                    ? 'border-brass/50 bg-bg-surface hover:bg-overlay-subtle cursor-pointer'
                    : 'border-border-subtle bg-bg-base opacity-65 cursor-not-allowed'
                } disabled:opacity-60`}
              >
                <div className="flex items-start gap-2.5 min-w-0">
                  <span className="mt-0.5 size-7 shrink-0 rounded-md border border-border-subtle bg-bg-base grid place-items-center text-text-secondary">
                    <ProviderIcon className="size-3.5" aria-hidden="true" />
                  </span>
                  <div className="min-w-0">
                    <span className="block text-xs font-semibold text-text-primary">{title}</span>
                    <span className="block text-[10px] text-text-muted">{note}</span>
                  </div>
                </div>
                <span className="shrink-0 inline-flex items-center gap-1 rounded-full border border-border-subtle bg-bg-base px-2 py-0.5 font-mono text-[9px] text-text-secondary">
                  <KeyRound className="size-2.5" aria-hidden="true" />
                  {configured ? 'Ready' : 'Setup'}
                </span>
              </button>
            );
          })}
        </div>
      </Glass>

      {emailProviderConfigured && (
        <Glass className="p-4 space-y-3" data-testid="accounts-email-section">
          <div>
            <div className="text-xs font-semibold text-text-primary">Sign in with Email</div>
            <div className="text-[10px] text-text-muted">
              One-time verification code or browser loopback magic link via Vox auth relay.
            </div>
          </div>
          <form onSubmit={handleSendEmailOtp} className="flex flex-wrap gap-2">
            <input
              type="email"
              aria-label="Sign-in email address"
              placeholder="you@example.com"
              data-testid="accounts-email-input"
              value={relayEmail}
              onChange={e => setRelayEmail(e.target.value)}
              className="flex-1 min-w-44 rounded-lg border border-border-subtle bg-bg-base px-2.5 py-1.5 text-xs text-text-primary"
            />
            <button
              type="submit"
              disabled={busy}
              data-testid="accounts-email-send-otp"
              className="rounded-lg border border-brass/60 bg-brass/15 px-3 py-1.5 text-xs font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
            >
              Send code
            </button>
            <button
              type="button"
              disabled={busy}
              data-testid="accounts-email-magic-link"
              onClick={() => void handleEmailMagicLink()}
              className="rounded-lg border border-border-subtle bg-bg-surface px-3 py-1.5 text-xs text-text-secondary hover:bg-overlay-subtle disabled:opacity-50"
            >
              Send magic link
            </button>
          </form>
          {emailChallenge && (
            <form
              onSubmit={handleVerifyEmailOtp}
              className="flex flex-wrap items-center gap-2 rounded-lg border border-brass/40 bg-brass/10 p-2.5"
            >
              <input
                type="text"
                aria-label="One-time verification code"
                placeholder="6-digit code"
                data-testid="accounts-email-otp-input"
                value={otpCode}
                onChange={e => setOtpCode(e.target.value)}
                className="w-40 rounded-lg border border-border-subtle bg-bg-base px-2.5 py-1.5 font-mono text-xs text-text-primary"
              />
              <button
                type="submit"
                disabled={busy}
                data-testid="accounts-email-verify-otp"
                className="rounded-lg border border-brass/60 bg-brass/15 px-3 py-1.5 text-xs font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
              >
                Verify code
              </button>
            </form>
          )}
        </Glass>
      )}
    </div>
  );
}
