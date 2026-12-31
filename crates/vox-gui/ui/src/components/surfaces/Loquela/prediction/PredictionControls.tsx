import React, { useEffect, useRef, useState } from 'react';
import type { PredictKind, PredictStatusDto } from '../../../../transport';
import { Icon } from '../../../ui/Icons';
import { Popover } from '../../../ui/Popover';
import { D664_FLOOR_MARGIN, meetsD664Floor } from './useComposerPrediction';

export interface PredictionControlsProps {
  status: PredictStatusDto | null;
  toggles: Record<PredictKind, boolean>;
  onToggleKind: (kind: PredictKind, next: boolean) => void;
}

const KIND_META: Array<{ kind: PredictKind; label: string; hint: string }> = [
  {
    kind: 'reply_chips',
    label: 'Reply chips',
    hint: 'Quick follow-up chips above the composer',
  },
  {
    kind: 'next_prompt',
    label: 'Next prompt (experimental)',
    hint: 'Full-line turn-end draft suggestion',
  },
  {
    kind: 'live_ghost',
    label: 'Live ghost (experimental)',
    hint: 'Inline suffix completion while typing (Tab to accept)',
  },
];

function formatKindRate(entry: PredictStatusDto['kinds'][number] | undefined): string {
  if (!entry) return 'No offline measurement yet';
  if (!entry.offline) {
    return entry.refusal ? `Paused (${entry.refusal})` : 'No offline measurement yet';
  }
  const passPct = Math.round(entry.offline.pass_rate * 100);
  const echoPct = Math.round(entry.offline.echo_pass_rate * 100);
  const margin = entry.offline.pass_rate - entry.offline.echo_pass_rate;
  const marginMet = margin >= D664_FLOOR_MARGIN - 1e-9;
  const marginPct = Math.round(margin * 100);
  const minMarginPct = Math.round(D664_FLOOR_MARGIN * 100);
  const metrics = `${entry.offline.passed}/${entry.offline.n} (${passPct}% vs ${echoPct}% echo · ${marginPct >= 0 ? '+' : ''}${marginPct}% ${marginMet ? `>= ${minMarginPct}%` : `< ${minMarginPct}%`})`;
  return entry.refusal ? `${metrics} · Paused (${entry.refusal})` : metrics;
}

export function PredictionControls({
  status,
  toggles,
  onToggleKind,
}: PredictionControlsProps) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    const onPointerDown = (e: PointerEvent) => {
      const inPortaledPopover =
        e.target instanceof Element && Boolean(e.target.closest('[data-slot="popover-content"]'));
      if (!inPortaledPopover && !rootRef.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener('keydown', onKey);
    document.addEventListener('pointerdown', onPointerDown);
    return () => {
      window.removeEventListener('keydown', onKey);
      document.removeEventListener('pointerdown', onPointerDown);
    };
  }, [open]);

  const activeCount = Number(toggles.reply_chips) + Number(toggles.next_prompt) + Number(toggles.live_ghost);

  return (
    <div ref={rootRef} className="relative shrink-0">
      <button
        type="button"
        data-loquela-toolbar-item="true"
        data-testid="loquela-prediction-controls-trigger"
        data-cv-popover-trigger="loquela-prediction"
        aria-expanded={open}
        aria-label={`Predict ${activeCount}/3: Prediction settings`}
        onClick={() => setOpen((prev) => !prev)}
        className={`inline-flex h-7 shrink-0 items-center gap-1 rounded-full border px-2 text-[11px] transition ${
          open || activeCount > 0
            ? 'border-brass/35 bg-brass/10 text-brass hover:border-brass/55'
            : 'border-border-subtle bg-overlay-subtle text-text-secondary hover:border-brass/40 hover:text-text-primary'
        }`}
      >
        <Icon.spark className="size-3 shrink-0" aria-hidden="true" />
        <span className="@max-[520px]:hidden">Predict</span>
        {' '}
        <span className="font-mono text-[11px] text-text-muted">{activeCount}/3</span>
      </button>

      <Popover open={open}>
        <div
          data-testid="loquela-prediction-controls-popover"
          role="dialog"
          aria-label="Composer prediction settings"
          className="w-80 space-y-2 p-1 text-[11px] whitespace-normal"
        >
          <div className="flex items-center justify-between border-b border-border-subtle pb-1.5">
            <span className="font-display text-[11px] font-semibold uppercase tracking-[0.13em] text-brass">
              Suggestions
            </span>
            <span className="font-mono text-[11px] text-text-muted">
              {status ? `${status.tier} · ${status.model.served_model}` : 'Rules active'}
            </span>
          </div>

          <div className="space-y-1.5">
            {KIND_META.map(({ kind, label, hint }) => {
              const entry = status?.kinds.find((k) => k.kind === kind);
              const enabled = toggles[kind];
              const floorMet = meetsD664Floor(entry);
              return (
                <div
                  key={kind}
                  className="flex items-start justify-between gap-2 rounded-md border border-border-subtle bg-overlay-subtle px-2.5 py-1.5"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <span className="font-medium text-text-primary">{label}</span>
                      {entry && (
                        <span
                          className={`rounded-full border px-1.5 py-0.5 font-mono text-[11px] ${
                            floorMet
                              ? 'border-(--color-status-pass)/35 bg-(--color-status-pass)/10 text-(--color-status-pass)'
                              : 'border-border-subtle bg-bg-surface text-text-muted'
                          }`}
                        >
                          {floorMet ? 'default on' : 'opt-in'}
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] text-text-secondary">{hint}</div>
                    <div
                      data-testid={`prediction-rate-${kind}`}
                      className="mt-0.5 font-mono text-[11px] text-text-muted"
                    >
                      {formatKindRate(entry)}
                    </div>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={enabled}
                    aria-label={label}
                    data-testid={`prediction-toggle-${kind}`}
                    onClick={() => onToggleKind(kind, !enabled)}
                    className={`mt-0.5 inline-flex h-5 w-9 shrink-0 items-center rounded-full border p-0.5 transition ${
                      enabled
                        ? 'justify-end border-brass/50 bg-brass'
                        : 'justify-start border-border-subtle bg-bg-surface'
                    }`}
                  >
                    <span
                      aria-hidden="true"
                      className={`size-3.5 rounded-full transition ${
                        enabled ? 'bg-bg-base' : 'bg-text-muted'
                      }`}
                    />
                  </button>
                </div>
              );
            })}
          </div>
        </div>
      </Popover>
    </div>
  );
}
