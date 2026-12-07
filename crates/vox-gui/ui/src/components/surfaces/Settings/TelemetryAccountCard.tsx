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
    return () => window.removeEventListener(ACCOUNTS_CHANGED_EVENT, onChanged);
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

  return (
    <div
      className="mt-4 space-y-3 rounded-xl border border-border-subtle bg-overlay-subtle p-3"
      data-testid="telemetry-account-card"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="min-w-0">
          <div className="font-display text-[12px] text-text-primary">
            Account Pseudonymous Attribution & Consent SSOT
          </div>
          <div className="text-[11px] text-text-muted">
            Shared CLI/GUI consent:{' '}
            <span className="font-mono font-semibold" data-testid="telemetry-consent-badge">
              {state.consent_state}
            </span>{' '}
            · Pending spool:{' '}
            <span className="font-mono" data-testid="telemetry-pending-count">
              {state.pending_spool_count}
            </span>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={busy}
            data-testid="telemetry-attribution-toggle"
            onClick={() => void handleToggleAttribution(!state.attribution_enabled)}
            className={`rounded-lg border px-2.5 py-1 text-xs font-semibold transition-colors ${
              state.attribution_enabled
                ? 'border-brass/60 bg-brass/20 text-text-primary'
                : 'border-border-subtle bg-bg-base text-text-secondary hover:bg-bg-surface'
            } disabled:opacity-50`}
          >
            {state.attribution_enabled ? 'Disable attribution' : 'Enable attribution'}
          </button>
          <button
            type="button"
            disabled={busy}
            data-testid="telemetry-rotate-id"
            onClick={() => void handleRotateId()}
            className="rounded-lg border border-border-subtle bg-bg-base px-2.5 py-1 text-xs text-text-secondary hover:bg-bg-surface disabled:opacity-50"
          >
            Rotate ID &amp; purge spool
          </button>
          <button
            type="button"
            disabled={busy}
            data-testid="telemetry-preview-btn"
            onClick={() => void handlePreview()}
            className="rounded-lg border border-border-subtle bg-bg-base px-2.5 py-1 text-xs text-text-secondary hover:bg-bg-surface disabled:opacity-50"
          >
            Preview upload
          </button>
        </div>
      </div>

      <div className="rounded-md border border-border-subtle bg-bg-base px-2.5 py-1.5 font-mono text-[10px] text-text-muted">
        <div>
          Active account: <span className="text-text-primary">{state.account_display_name}</span> (
          {state.account_id})
        </div>
        <div data-testid="telemetry-subject-id">
          Pseudonymous subject ID:{' '}
          {state.attribution_enabled && state.telemetry_subject_id
            ? state.telemetry_subject_id
            : '(disabled — random ID generated on opt-in; never derived from email)'}
        </div>
      </div>

      {preview && (
        <pre
          data-testid="telemetry-preview-json"
          className="max-h-48 overflow-auto rounded-md border border-border-subtle bg-bg-base p-2 font-mono text-[10px] text-text-secondary"
        >
          {JSON.stringify(preview.payload, null, 2)}
        </pre>
      )}
    </div>
  );
}
