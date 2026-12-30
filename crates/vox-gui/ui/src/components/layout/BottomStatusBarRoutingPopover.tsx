import React, { useEffect, useRef, useState } from 'react';
import {
  localModelDown,
  localModelStatus,
  localModelUp,
  voxTransport,
  type LocalModelStatusDto,
} from '../../transport';
import type { RoutingHealth, RoutingSummary } from '../../types/tauri';
import { routingCardValue, routingHealthProblems } from '../../lib/routingSummary';
import { VoxSelect } from '../ui/Select';
import { Switch } from '../ui/Switch';
import { FreePoolRiskStrip } from './FreePoolRiskStrip';

import { SPOKE_POLICY_OPTIONS } from '../../lib/driveConsole';

export interface BottomStatusBarRoutingPopoverProps {
  panelRef: React.RefObject<HTMLDivElement | null>;
  routingSummary: RoutingSummary | null;
  routingHealth: RoutingHealth | null;
  sessionId?: string | null;
  projectId?: string | null;
  onClose: () => void;
  onOpenModels: () => void;
}

const ROUTE_TIER_OPTIONS = [
  { value: '', label: 'Auto (router decides)' },
  { value: 'local', label: 'Prefer local MENS / Ollama' },
  { value: 'free', label: 'Free tier only' },
  { value: 'cloud', label: 'Frontier cloud allowed' },
];

export function BottomStatusBarRoutingPopover({
  panelRef,
  routingSummary,
  routingHealth,
  sessionId,
  projectId,
  onClose,
  onOpenModels,
}: BottomStatusBarRoutingPopoverProps) {
  const [localStatus, setLocalStatus] = useState<LocalModelStatusDto | null>(null);
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [posture, setPosture] = useState<string>('');
  const [spokePolicy, setSpokePolicy] = useState<string>('auto');
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    let cancelled = false;
    void Promise.allSettled([
      localModelStatus(),
      voxTransport.getGuiPreference('routing.posture_override'),
      voxTransport.getGuiPreference('routing.spoke_policy'),
    ]).then(([statusRes, prefRes, spokeRes]) => {
      if (cancelled || !mountedRef.current) return;
      if (statusRes.status === 'fulfilled') {
        setLocalStatus(statusRes.value);
      } else {
        setErrorMsg(
          statusRes.reason instanceof Error
            ? statusRes.reason.message
            : 'Unable to query local model status',
        );
      }
      if (prefRes.status === 'fulfilled' && typeof prefRes.value === 'string') {
        setPosture(prefRes.value);
      }
      if (spokeRes.status === 'fulfilled' && typeof spokeRes.value === 'string' && spokeRes.value.trim()) {
        setSpokePolicy(spokeRes.value.trim());
      }
    });
    return () => {
      cancelled = true;
      mountedRef.current = false;
    };
  }, []);

  const problems = routingHealthProblems(routingHealth);
  const running = localStatus?.running ?? false;
  const activeModelLabel = routingCardValue(routingSummary);

  const handleToggleRuntime = async (next: boolean) => {
    setBusy(true);
    setErrorMsg(null);
    try {
      const updated = next ? await localModelUp() : await localModelDown();
      if (!mountedRef.current) return;
      setLocalStatus(updated);
      if (next && !updated?.running) {
        setErrorMsg('Local MENS runtime did not start; verify serveable checkpoints or backend.');
      }
    } catch (err) {
      if (!mountedRef.current) return;
      setErrorMsg(err instanceof Error ? err.message : 'Failed to toggle local runtime');
    } finally {
      if (mountedRef.current) setBusy(false);
    }
  };

  const handlePostureChange = async (value: string) => {
    setPosture(value);
    setErrorMsg(null);
    try {
      if (value === '') {
        await voxTransport.setActiveModel('');
      } else if (value === 'local' && localStatus?.active_model) {
        await voxTransport.setActiveModel(localStatus.active_model);
      }
      await voxTransport.setGuiPreference('routing.posture_override', value);
    } catch (err) {
      if (!mountedRef.current) return;
      setErrorMsg(err instanceof Error ? err.message : 'Failed to update routing preference');
    }
  };

  const handleSpokePolicyChange = async (value: string) => {
    setSpokePolicy(value);
    setErrorMsg(null);
    try {
      await voxTransport.setGuiPreference('routing.spoke_policy', value);
      if (typeof window !== 'undefined') {
        window.dispatchEvent(
          new CustomEvent('vox:spoke-policy-change', {
            detail: {
              spokePolicy: value,
              sessionId: sessionId?.trim() || null,
              projectId: projectId ?? null,
            },
          }),
        );
      }
    } catch (err) {
      if (!mountedRef.current) return;
      setErrorMsg(err instanceof Error ? err.message : 'Failed to update spoke policy');
    }
  };

  return (
    <div
      ref={panelRef}
      role="dialog"
      aria-label="Routing and local runtime"
      data-testid="bottom-status-bar-routing-popover"
      className="absolute bottom-full right-24 z-(--z-popover) mb-1 w-72 rounded-lg border border-border-subtle bg-bg-elevated p-3 text-[11px] text-text-secondary shadow-2xl"
    >
      <div className="mb-2 flex items-center justify-between border-b border-border-subtle pb-1.5">
        <span className="font-display text-[11px] font-bold tracking-wider text-brass uppercase">
          Routing & Local Runtime
        </span>
        <span className="font-mono text-[10px] text-text-muted">
          {routingSummary?.resolved_from ?? 'bootstrap'}
        </span>
      </div>

      <dl className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-1">
        <dt className="text-text-muted">Active model</dt>
        <dd className="max-w-[15ch] truncate font-mono text-text-primary" title={activeModelLabel}>
          {activeModelLabel}
        </dd>
        <dt className="text-text-muted">Local serve</dt>
        <dd className="font-mono text-text-primary">
          {running ? `online :${localStatus?.port ?? 'auto'}` : 'stopped'}
        </dd>
        <dt className="text-text-muted">Health</dt>
        <dd className="font-mono text-text-primary">
          {problems === 0 ? 'healthy' : `${problems} alert(s)`}
        </dd>
      </dl>

      <div className="mt-2.5 flex items-center justify-between gap-2 rounded-md border border-border-subtle bg-bg-surface px-2.5 py-1.5">
        <label htmlFor="statusbar-local-runtime-switch" className="text-[11px] text-text-primary">
          Local MENS serve
        </label>
        <Switch
          id="statusbar-local-runtime-switch"
          checked={running}
          disabled={busy}
          onCheckedChange={(checked) => void handleToggleRuntime(checked)}
          aria-label="Toggle local MENS serve runtime"
        />
      </div>

      <div className="mt-2 flex flex-col gap-1">
        <label htmlFor="statusbar-routing-posture" className="text-[10px] uppercase tracking-wider text-text-muted">
          Posture override
        </label>
        <VoxSelect
          id="statusbar-routing-posture"
          size="xs"
          aria-label="Routing posture override"
          value={posture}
          onValueChange={(v) => void handlePostureChange(v)}
          options={ROUTE_TIER_OPTIONS}
        />
      </div>

      <div className="mt-2 flex flex-col gap-1">
        <label htmlFor="statusbar-spoke-policy" className="text-[10px] uppercase tracking-wider text-text-muted">
          Spoke policy
        </label>
        <VoxSelect
          id="statusbar-spoke-policy"
          size="xs"
          aria-label="MENS spoke routing policy"
          data-testid="statusbar-spoke-policy-select"
          value={spokePolicy}
          onValueChange={(v) => void handleSpokePolicyChange(v)}
          options={SPOKE_POLICY_OPTIONS.map((o) => ({ value: o.id, label: o.label }))}
        />
      </div>

      {errorMsg && (
        <p className="mt-2 rounded bg-destructive/15 px-2 py-1 text-[10px] text-destructive">
          {errorMsg}
        </p>
      )}

      <div className="mt-2.5">
        <FreePoolRiskStrip />
      </div>

      <button
        type="button"
        onClick={() => {
          onClose();
          onOpenModels();
        }}
        className="mt-2.5 w-full rounded-lg border border-border-subtle px-2 py-1 text-[11px] text-text-primary hover:bg-overlay-subtle"
      >
        Open Models & Routing
      </button>
    </div>
  );
}
