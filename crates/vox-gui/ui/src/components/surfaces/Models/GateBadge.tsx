import React, { useId } from 'react';

/** Mirror of `vox_populi::mens::gate_flag::GateFlag` as serialised by `mens_run_reports`. */
type GateFlagDto = { state: string; spoke: string | null; reason: string };

const HEAD: Record<string, string> = {
  failed: 'Gate: FAIL',
  inconclusive: 'Gate: INCONCLUSIVE',
  needs_re_gate: 'Gate: needs re-gate',
  unknown: 'Gate: unknown',
};

const TONE = {
  fail: 'border-(--color-status-fail)/30 bg-(--color-status-fail)/10 text-(--color-status-fail)',
  warn: 'border-(--color-status-warn)/30 bg-(--color-status-warn)/10 text-(--color-status-warn)',
};

/**
 * Validates the IPC value. `null` means no gate flag was sent (workspace mode has no adapter);
 * anything present but not shaped like a gate flag is `'malformed'`, never treated as a pass.
 */
export function parseGateFlag(value: unknown): GateFlagDto | 'malformed' | null {
  if (value === null || value === undefined) return null;
  if (typeof value !== 'object') return 'malformed';
  const { state, spoke, reason } = value as Record<string, unknown>;
  if (typeof state !== 'string' || !(state === 'passed' || Object.prototype.hasOwnProperty.call(HEAD, state))) {
    return 'malformed';
  }
  return {
    state,
    spoke: typeof spoke === 'string' ? spoke : null,
    reason: typeof reason === 'string' ? reason : '',
  };
}

/** One text badge for a failing, inconclusive, stale or unknown adapter gate; nothing for a pass. */
export function GateBadge({ reports }: { reports: object | null | undefined }) {
  const describedBy = useId();
  const loaded = reports as { gate_flag?: unknown } | null | undefined;
  // The backend always sends the key (null in workspace mode), so loaded reports without it
  // come from an older build or a dropped field: unknown, never a silent pass.
  const parsed =
    loaded == null ? null : loaded.gate_flag === undefined ? 'malformed' : parseGateFlag(loaded.gate_flag);
  if (parsed === null) return null;
  const flag: GateFlagDto =
    parsed === 'malformed'
      ? { state: 'unknown', spoke: null, reason: 'gate data is missing or unreadable' }
      : parsed;
  if (flag.state === 'passed') return null;
  const detail = flag.spoke ? `${flag.spoke}: ${flag.reason}` : flag.reason;
  return (
    <>
      <span
        role="status"
        data-testid="gate-flag-badge"
        title={detail}
        aria-describedby={describedBy}
        className={`inline-flex items-center rounded-lg border px-2 py-0.5 text-[11px] font-semibold ${
          flag.state === 'failed' ? TONE.fail : TONE.warn
        }`}
      >
        {HEAD[flag.state]}
      </span>
      <span id={describedBy} className="sr-only">
        {detail}
      </span>
    </>
  );
}
