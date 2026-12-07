import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  voxTransport,
  type TelemetryAccountStateDto,
  type TelemetryPreviewDto,
} from '../../../transport';
import { ACCOUNTS_CHANGED_EVENT } from '../../../hooks/useAccounts';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import type { Toast } from '../../../types/tauri';

interface TelemetryAccountCardProps {
  pushToast: (t: Toast) => void;
  onConsentSynced?: (consentState: string) => void;
}

export function TelemetryAccountCard({ pushToast, onConsentSynced }: TelemetryAccountCardProps) {
  const [state, setState] = useState<TelemetryAccountStateDto | null>(null);
  const [preview, setPreview] = useState<TelemetryPreviewDto | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const onConsentSyncedRef = useRef(onConsentSynced);
  onConsentSyncedRef.current = onConsentSynced;

  const loadState = useCallback(async () => {
    try {
      const next = await voxTransport.getAccountTelemetryState();
      if (next && typeof next.account_id === 'string') {
        setState(next);
        setLoadError(null);
        onConsentSyncedRef.current?.(next.consent_state);
      }
    } catch (err) {
      setLoadError(sanitizeErrorForToast(err));
    }
  }, []);

  useEffect(() => {
    void loadState();
    const onChanged = () => {
      void loadState();
    };
    window.addEventListener(ACCOUNTS_CHANGED_EVENT, onChanged);
    window.addEventListener('vox-telemetry-consent-changed', onChanged);
    return () => {
      window.removeEventListener(ACCOUNTS_CHANGED_EVENT, onChanged);
      window.removeEventListener('vox-telemetry-consent-changed', onChanged);
    };
  }, [loadState]);

  const handleToggleAttribution = async (enabled: boolean) => {
    setBusy(true);
    try {
      const next = await voxTransport.setAccountTelemetryOptIn(enabled);
      setState(next);
      setPreview(null);
      pushToast({
        tone: 'ok',
        title: enabled ? 'Account telemetry attribution enabled' : 'Attribution disabled & spool purged',
        body: next.telemetry_subject_id
          ? `Pseudonymous ID: ${next.telemetry_subject_id}`
          : 'No events carry account attribution.',
        cause: 'backend-ok',
      });
    } catch (err) {
      pushToast({
        tone: 'warn',
        title: 'Update telemetry attribution failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    } finally {
      setBusy(false);
    }
  };

  const handleRotateId = async () => {
    setBusy(true);
    try {
      const next = await voxTransport.rotateAccountTelemetryId();
      setState(next);
      setPreview(null);
      pushToast({
        tone: 'ok',
        title: 'Telemetry ID rotated & spool purged',
        body: next.telemetry_subject_id ?? '',
        cause: 'backend-ok',
      });
    } catch (err) {
      pushToast({
        tone: 'warn',
        title: 'Rotate telemetry ID failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    } finally {
      setBusy(false);
    }
  };

  const handlePreview = async () => {
    setBusy(true);
    try {
      const next = await voxTransport.previewTelemetrySpool(50);
      setPreview(next);
    } catch (err) {
      pushToast({
        tone: 'warn',
        title: 'Preview spool failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    } finally {
      setBusy(false);
    }
  };

  if (!state) {
    if (!loadError) return null;
    return (
      <div
        role="alert"
        data-testid="telemetry-account-error"
        className="mt-4 flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border-subtle bg-overlay-subtle p-3 text-xs text-text-secondary"
      >
        <span>Unable to load account telemetry state: {loadError}</span>
        <button
          type="button"
          onClick={() => void loadState()}
          data-testid="telemetry-account-retry"
          className="rounded-lg border border-border-subtle bg-bg-base px-2.5 py-1 text-xs text-text-primary hover:bg-bg-surface"
        >
          Retry
        </button>
      </div>
    );
  }

  const statusTone =
    state.consent_state === 'granted'
      ? 'border-emerald-500/40 bg-emerald-500/10 text-emerald-600 dark:text-emerald-300'
      : 'border-brass/40 bg-brass/10 text-text-secondary';

  return (
    <div
      className="mt-4 space-y-3 rounded-xl border border-border-subtle bg-overlay-subtle p-4"
      data-testid="telemetry-account-card"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 space-y-1">
          <div className="font-display text-[13px] font-semibold tracking-tight text-text-primary">
            Account Pseudonymous Attribution &amp; Consent SSOT
          </div>
          <p className="text-[11px] text-text-muted">
            Opt-in attaches a random, rotatable <code className="font-mono">tsub_*</code> ID never derived from your email or OAuth subject.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5 text-[10px] font-mono">
          <span className={`rounded-full border px-2 py-0.5 font-semibold ${statusTone}`}>
            consent: <span data-testid="telemetry-consent-badge">{state.consent_state}</span>
          </span>
          <span className="rounded-full border border-border-subtle bg-bg-base px-2 py-0.5 text-text-secondary">
            spool: <span data-testid="telemetry-pending-count">{state.pending_spool_count}</span>
          </span>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-2 rounded-lg border border-border-subtle bg-bg-base p-2.5 font-mono text-[11px] text-text-muted @lg/surface:grid-cols-2">
        <div className="min-w-0">
          <div className="text-[9px] uppercase tracking-wider text-text-muted">Active account</div>
          <div className="mt-0.5 truncate text-text-primary">
            {state.account_display_name}{' '}
            <span className="text-[10px] text-text-muted">({state.account_id})</span>
          </div>
        </div>
        <div className="min-w-0">
          <div className="text-[9px] uppercase tracking-wider text-text-muted">Pseudonymous subject ID</div>
          <div
            data-testid="telemetry-subject-id"
            className={`mt-0.5 truncate ${
              state.attribution_enabled && state.telemetry_subject_id
                ? 'font-semibold text-brass'
                : 'text-text-muted'
            }`}
          >
            {state.attribution_enabled && state.telemetry_subject_id
              ? state.telemetry_subject_id
              : '(disabled — random ID generated on opt-in; never derived from email)'}
          </div>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          disabled={busy}
          data-testid="telemetry-attribution-toggle"
          onClick={() => void handleToggleAttribution(!state.attribution_enabled)}
          className={`rounded-lg border px-3 py-1.5 text-xs font-semibold transition-colors ${
            state.attribution_enabled
              ? 'border-brass/65 bg-brass/20 text-text-primary hover:bg-brass/30'
              : 'border-brass/50 bg-brass/10 text-text-primary hover:bg-brass/20'
          } disabled:opacity-50`}
        >
          {state.attribution_enabled ? 'Disable attribution' : 'Enable attribution'}
        </button>
        <button
          type="button"
          disabled={busy}
          data-testid="telemetry-rotate-id"
          onClick={() => void handleRotateId()}
          className="rounded-lg border border-border-subtle bg-bg-base px-3 py-1.5 text-xs text-text-secondary hover:bg-bg-surface disabled:opacity-50"
        >
          Rotate ID &amp; purge spool
        </button>
        <button
          type="button"
          disabled={busy}
          data-testid="telemetry-preview-btn"
          onClick={() => void handlePreview()}
          className="rounded-lg border border-border-subtle bg-bg-base px-3 py-1.5 text-xs text-text-secondary hover:bg-bg-surface disabled:opacity-50"
        >
          Preview upload
        </button>
      </div>

      {preview && (
        <div className="overflow-hidden rounded-lg border border-border-subtle bg-bg-base">
          <div className="flex items-center justify-between border-b border-border-subtle bg-bg-surface px-3 py-1.5 text-[10px] font-mono text-text-muted">
            <span>Dry-run OTLP upload preview · 0 network calls made</span>
            <span>{preview.pending_count} pending</span>
          </div>
          <pre
            data-testid="telemetry-preview-json"
            className="max-h-48 overflow-auto p-2.5 font-mono text-[10px] text-text-secondary"
          >
            {JSON.stringify(preview.payload, null, 2)}
          </pre>
        </div>
      )}
    </div>
  );
}
