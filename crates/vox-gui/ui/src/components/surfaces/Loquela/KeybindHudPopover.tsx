import React from 'react';
import { Popover } from '../../ui/Popover';

export interface KeybindHudPopoverProps {
  open: boolean;
  onToggle: () => void;
  clutch: string;
  risk: string;
  tierLabel: string;
  executionMode: string;
  oversightLevel: string;
  kbScope: string;
  onCycleClutch: () => void;
  onCycleRisk: () => void;
  onCycleTier: () => void;
  onCycleTrack: () => void;
  onCycleOversight: () => void;
  onCycleKb: () => void;
}

export function KeybindHudPopover({
  open,
  onToggle,
  clutch,
  risk,
  tierLabel,
  executionMode,
  oversightLevel,
  kbScope,
  onCycleClutch,
  onCycleRisk,
  onCycleTier,
  onCycleTrack,
  onCycleOversight,
  onCycleKb,
}: KeybindHudPopoverProps) {
  const rows: ReadonlyArray<readonly [string, string, string, () => void]> = [
    ['loquela-hud-cycle-clutch', 'Mode (Alt+1..4 / Alt+C)', clutch, onCycleClutch],
    ['loquela-hud-cycle-risk', 'Risk Posture (Alt+R)', risk, onCycleRisk],
    ['loquela-hud-cycle-tier', 'Runtime Tier (Alt+T)', tierLabel, onCycleTier],
    ['loquela-hud-cycle-track', 'Send Track (Alt+M)', executionMode, onCycleTrack],
    ['loquela-hud-cycle-oversight', 'Oversight (Alt+O)', oversightLevel, onCycleOversight],
    ['loquela-hud-cycle-kb', '@kb Scope (Alt+K)', `@${kbScope}`, onCycleKb],
  ];

  return (
    <div className="relative">
      <button
        type="button"
        data-testid="loquela-keybind-hud-toggle"
        data-keybind="Alt+/"
        aria-keyshortcuts="Alt+/"
        aria-expanded={open}
        aria-label="Session posture keyboard shortcuts"
        onClick={onToggle}
        className="inline-flex h-6 items-center gap-1 rounded-full border border-border-subtle bg-overlay-subtle px-2 font-mono text-[11px] text-text-secondary transition hover:border-brass/50 hover:text-brass"
      >
        <span>Keys</span>
        <span className="text-text-muted">Alt+/</span>
      </button>
      <Popover open={open}>
        <div
          data-testid="loquela-keybind-hud-panel"
          role="dialog"
          aria-label="Real-time session posture shortcuts"
          className="w-72 space-y-1.5 p-1 font-mono text-[11px]"
        >
          <div className="flex items-center justify-between border-b border-border-subtle pb-1 text-[11px] uppercase tracking-[0.08em] text-text-muted">
            <span>Real-Time Session Knobs</span>
            <span className="text-brass">Persisted</span>
          </div>
          {rows.map(([testId, label, value, onClick]) => (
            <button
              key={testId}
              type="button"
              data-testid={testId}
              onClick={onClick}
              className="flex w-full items-center justify-between rounded px-1.5 py-1 text-left hover:bg-overlay-subtle"
            >
              <span className="text-text-secondary">{label}</span>
              <span className="rounded-full border border-brass/30 bg-brass/10 px-2 py-0.5 text-[11px] text-brass">
                {value}
              </span>
            </button>
          ))}
        </div>
      </Popover>
    </div>
  );
}
