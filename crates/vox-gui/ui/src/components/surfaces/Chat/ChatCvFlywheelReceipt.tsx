import React, { useEffect, useMemo, useState } from 'react';
import type { TurnEventDto } from '../../../types/dashboard';
import { Slider } from '../../ui/Slider';

export interface ChatCvFlywheelReceiptProps {
  event: TurnEventDto;
  compact?: boolean;
  sessionId?: string | null;
  promoted?: boolean;
  onPlusOnePass?: (surfaceId: string) => void;
  onPromoteBaseline?: (surfaceId: string) => void;
}

export const CV_FLYWHEEL_LATEST_EVENT = 'vox:cv-flywheel-latest';
export const CV_FLYWHEEL_PLUS_ONE_EVENT = 'vox:cv-flywheel-plus-one';
export const CV_FLYWHEEL_PROMOTE_EVENT = 'vox:cv-flywheel-promote-baseline';

const MAX_FRAME_DATA_URI_CHARS = 2_097_152;
const SAFE_FRAME_DATA_URI_RE = /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/;

function sanitizeSurfaceId(raw: unknown): string {
  if (typeof raw !== 'string') return 'surface';
  const cleaned = raw.replace(/[\u0000-\u001f\u007f]/g, '').trim().slice(0, 120);
  return cleaned || 'surface';
}

/**
 * Strictly allow only bounded base64-encoded raster `data:image/(png|jpeg|webp)` URIs (`SEC-C10`).
 * Rejects `http://`, `https://`, `file://`, `javascript:`, `data:image/svg+xml`, and oversized payloads.
 */
export function sanitizeFrameDataUri(raw: unknown): string | null {
  if (typeof raw !== 'string' || raw.length === 0 || raw.length > MAX_FRAME_DATA_URI_CHARS) {
    return null;
  }
  const compact = raw.replace(/\s+/g, '');
  if (!compact || compact.length > MAX_FRAME_DATA_URI_CHARS || !SAFE_FRAME_DATA_URI_RE.test(compact)) {
    return null;
  }
  const commaIdx = compact.indexOf(',');
  if (commaIdx < 0 || compact.length <= commaIdx + 1) {
    return null;
  }
  return compact;
}

function asFiniteNumber(v: unknown, fallback = 0): number {
  return typeof v === 'number' && Number.isFinite(v) ? v : fallback;
}

/**
 * Displays per-pass and terminal In-Chat CV Flywheel convergence receipts with an interactive
 * Before/After wipe loupe slider, pass badges, `+1 CV Pass`, and `Promote Baseline` controls
 * (`CVCHAT-05`).
 */
export function ChatCvFlywheelReceipt({
  event,
  compact = false,
  sessionId = null,
  promoted = false,
  onPlusOnePass,
  onPromoteBaseline,
}: ChatCvFlywheelReceiptProps) {
  const [wipePct, setWipePct] = useState<number>(62);
  const [localPromoted, setLocalPromoted] = useState<boolean>(false);
  const [plusOneQueued, setPlusOneQueued] = useState<boolean>(false);

  const resolvedSessionId =
    typeof sessionId === 'string' && sessionId.trim().length > 0
      ? sessionId.trim()
      : typeof event.session_id === 'string' && event.session_id.trim().length > 0
        ? event.session_id.trim()
        : null;

  useEffect(() => {
    setLocalPromoted(false);
    setPlusOneQueued(false);
  }, [event]);

  useEffect(() => {
    if (
      compact ||
      typeof window === 'undefined' ||
      (event.kind !== 'cv_flywheel_pass' && event.kind !== 'cv_flywheel_verdict')
    ) {
      return;
    }
    const detail: TurnEventDto = resolvedSessionId
      ? { ...event, session_id: resolvedSessionId }
      : event;
    window.dispatchEvent(new CustomEvent(CV_FLYWHEEL_LATEST_EVENT, { detail }));
  }, [compact, event, resolvedSessionId]);

  const isVerdict = event.kind === 'cv_flywheel_verdict';
  const surfaceId = sanitizeSurfaceId(event.surface_id);
  const converged = event.converged === true;
  const model = typeof event.model === 'string' && event.model.trim() ? event.model : null;
  const maxPasses = asFiniteNumber(event.max_passes, 1);

  const passBadge = isVerdict
    ? `${asFiniteNumber(event.passes_run, 1)}/${maxPasses} passes`
    : `Pass ${asFiniteNumber(event.pass, 1)}/${maxPasses} · ${String(event.stage ?? 'stage1_dom')}`;

  const beforeScore = isVerdict
    ? asFiniteNumber(event.visual_before_score, 0)
    : Math.max(0, asFiniteNumber(event.visual_score, 0) - asFiniteNumber(event.visual_delta, 0));
  const afterScore = isVerdict
    ? asFiniteNumber(event.visual_after_score, 0)
    : asFiniteNumber(event.visual_score, 0);
  const delta = asFiniteNumber(event.visual_delta, afterScore - beforeScore);
  const psnrDb =
    typeof event.estimated_psnr_db === 'number' && Number.isFinite(event.estimated_psnr_db)
      ? event.estimated_psnr_db
      : null;

  const canPromote =
    event.promote_baseline_eligible === true || (isVerdict && converged && afterScore >= 0.945);
  const isPromoted = promoted || localPromoted;
  const beforeUri = useMemo(
    () => sanitizeFrameDataUri(event.before_frame_uri),
    [event.before_frame_uri],
  );
  const afterUri = useMemo(
    () => sanitizeFrameDataUri(event.after_frame_uri),
    [event.after_frame_uri],
  );
  const directives = Array.isArray(event.directives)
    ? event.directives.filter((d): d is string => typeof d === 'string' && d.trim().length > 0)
    : [];
  const showActions = !compact || Boolean(onPlusOnePass || onPromoteBaseline);

  return (
    <div
      data-testid={isVerdict ? 'chat-cv-flywheel-verdict' : 'chat-cv-flywheel-pass'}
      data-converged={converged ? 'true' : 'false'}
      data-promoted={isPromoted ? 'true' : 'false'}
      className="flex flex-col gap-1.5 rounded-lg border border-border-subtle bg-overlay-subtle/80 p-2 font-mono text-[11px] text-text-secondary"
    >
      <div className="flex flex-wrap items-center justify-between gap-1.5">
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="font-semibold text-brass">CV Flywheel · {surfaceId}</span>
          <span
            data-testid="cv-flywheel-pass-badge"
            className="rounded-full border border-border-subtle bg-bg-elevated px-2 py-0.5 text-[11px] text-text-primary"
          >
            {passBadge}
          </span>
          <span
            className={`rounded-full border px-2 py-0.5 text-[11px] font-medium ${
              converged
                ? 'border-(--color-status-pass)/40 bg-(--color-status-pass)/12 text-(--color-status-pass)'
                : 'border-(--color-status-warn)/40 bg-(--color-status-warn)/12 text-(--color-status-warn)'
            }`}
          >
            {converged ? 'Converged' : 'Needs Pass'}
          </span>
          {isPromoted && (
            <span
              data-testid="cv-flywheel-promoted-badge"
              className="rounded-full border border-(--color-status-pass)/40 bg-(--color-status-pass)/15 px-2 py-0.5 text-[11px] font-medium text-(--color-status-pass)"
            >
              Baseline Promoted
            </span>
          )}
          {model && <span className="text-[11px] text-text-muted">{model}</span>}
        </div>
        <div className="flex items-center gap-2 tabular-nums text-[11px] text-text-primary">
          <span>
            {beforeScore.toFixed(2)} -&gt; {afterScore.toFixed(2)} ({delta >= 0 ? '+' : ''}
            {delta.toFixed(2)})
          </span>
          {psnrDb !== null && (
            <span className="text-text-muted">{psnrDb.toFixed(1)} dB PSNR</span>
          )}
        </div>
      </div>

      {!compact && (
        <div
          data-testid="cv-flywheel-wipe-loupe"
          className="space-y-1.5 rounded border border-border-subtle bg-bg-base/70 p-2"
        >
          <div className="relative h-14 w-full overflow-hidden rounded border border-border-subtle bg-bg-elevated">
            {beforeUri ? (
              <img
                src={beforeUri}
                alt={`${surfaceId} before pass`}
                className="absolute inset-0 h-full w-full object-cover opacity-80"
              />
            ) : (
              <div className="absolute inset-0 flex items-center justify-start px-2 text-[11px] text-text-muted">
                Before ({beforeScore.toFixed(2)})
              </div>
            )}
            <div
              data-testid="cv-flywheel-wipe-after"
              className="absolute inset-0 overflow-hidden bg-brass/10"
              style={{ clipPath: `inset(0 ${100 - wipePct}% 0 0)` }}
            >
              {afterUri ? (
                <img
                  src={afterUri}
                  alt={`${surfaceId} after pass`}
                  className="h-full w-full object-cover"
                />
              ) : (
                <div className="flex h-full items-center justify-end px-2 text-[11px] font-medium text-brass whitespace-nowrap">
                  After ({afterScore.toFixed(2)})
                </div>
              )}
            </div>
            <div
              aria-hidden="true"
              className="pointer-events-none absolute inset-y-0 w-0.5 bg-brass"
              style={{ left: `${wipePct}%` }}
            />
          </div>
          <div className="flex items-center gap-2">
            <span className="shrink-0 text-[11px] text-text-muted">Wipe {wipePct}%</span>
            <Slider
              ariaLabel="Before and after visual comparison wipe"
              min={0}
              max={100}
              step={1}
              value={[wipePct]}
              onValueChange={([v]) => {
                if (v !== undefined) setWipePct(Math.max(0, Math.min(100, Math.round(v))));
              }}
            />
          </div>
        </div>
      )}

      {directives.length > 0 && (
        <div className="flex flex-wrap gap-1">
          {directives.slice(0, 3).map((d, idx) => (
            <span
              key={`${idx}-${d.slice(0, 16)}`}
              className="rounded border border-border-subtle bg-bg-base/80 px-1.5 py-0.5 text-[11px] text-text-muted"
            >
              {d}
            </span>
          ))}
        </div>
      )}

      {showActions && (
        <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
          <button
            type="button"
            data-testid="cv-flywheel-plus-one-pass"
            onClick={() => {
              setPlusOneQueued(true);
              if (typeof window !== 'undefined') {
                window.dispatchEvent(
                  new CustomEvent(CV_FLYWHEEL_PLUS_ONE_EVENT, {
                    detail: { surfaceId, sessionId: resolvedSessionId },
                  }),
                );
              }
              onPlusOnePass?.(surfaceId);
            }}
            className="rounded border border-brass/35 bg-brass/10 px-2 py-0.5 text-[11px] font-medium text-brass hover:bg-brass/18"
          >
            {plusOneQueued ? '+1 Pass Queued' : '+1 CV Pass'}
          </button>
          <button
            type="button"
            data-testid="cv-flywheel-promote-baseline"
            disabled={!canPromote}
            aria-pressed={isPromoted}
            onClick={() => {
              if (!canPromote) return;
              setLocalPromoted(true);
              if (typeof window !== 'undefined') {
                window.dispatchEvent(
                  new CustomEvent(CV_FLYWHEEL_PROMOTE_EVENT, {
                    detail: { surfaceId, sessionId: resolvedSessionId },
                  }),
                );
              }
              onPromoteBaseline?.(surfaceId);
            }}
            className={`rounded border px-2 py-0.5 text-[11px] font-medium ${
              canPromote
                ? 'border-(--color-status-pass)/40 bg-(--color-status-pass)/12 text-(--color-status-pass) hover:bg-(--color-status-pass)/20'
                : 'cursor-not-allowed border-border-subtle bg-overlay-subtle text-text-muted opacity-60'
            }`}
          >
            {isPromoted ? 'Baseline Promoted' : 'Promote Baseline'}
          </button>
        </div>
      )}
    </div>
  );
}
