import React from 'react';
import { RomanTooltip, RomanBrassGauge as BaseBrassGauge } from '../ui/RomanTooltip';
import { Icon } from '../ui/Icons';

export interface RomanBrassGaugeProps {
  label: string;
  valueText?: string;
  value?: string;
  ratio?: number;
  percent?: number;
  tone?: 'gold' | 'emerald' | 'crimson';
  accent?: 'gold' | 'emerald' | 'amber' | 'crimson';
  purpose?: string;
  onClick?: () => void;
}

/**
 * Animated Semicircular Brass Gauge matching Concept Art Plate 2 dials.
 */
export const RomanBrassGauge: React.FC<RomanBrassGaugeProps> = ({
  label,
  valueText,
  value,
  ratio,
  percent,
  tone,
  accent,
  purpose,
  onClick,
}) => {
  const displayVal = valueText ?? value ?? '';
  const effRatio =
    ratio !== undefined
      ? ratio
      : percent !== undefined
        ? percent / 100
        : 0.5;
  const effTone =
    tone ?? (accent === 'emerald' ? 'emerald' : accent === 'crimson' ? 'crimson' : 'gold');

  return (
    <BaseBrassGauge
      label={label}
      valueText={displayVal}
      ratio={effRatio}
      tone={effTone}
      purpose={purpose}
      onClick={onClick}
    />
  );
};

export interface HudPanelsProps {
  /** Real LLM spend USD (from get_llm_spend); null = unknown, renders em-dash. */
  treasuryUsd?: number | null;
  spendUsd?: number | null;
  energy: number;
  maxEnergy: number;
  /** Animation speed multiplier: 0 = paused. View-only; not a simulation. */
  speed?: number;
  simSpeed?: number;
  simPaused?: boolean;
  onSetSpeed: (speed: number) => void;
  embedded?: boolean;
  onNavigate?: (viewKey: string) => void;
}

export const HudPanels: React.FC<HudPanelsProps> = ({
  treasuryUsd,
  spendUsd,
  energy,
  maxEnergy,
  speed,
  simSpeed,
  simPaused = false,
  onSetSpeed,
  embedded = false,
  onNavigate,
}) => {
  const rawSpend = spendUsd !== undefined ? spendUsd : (treasuryUsd ?? null);
  const spendText = rawSpend === null ? '—' : `$${rawSpend.toFixed(2)}`;
  const currentSpeed = simPaused ? 0 : (simSpeed !== undefined ? simSpeed : (speed ?? 1));
  const isPaused = currentSpeed === 0;
  const nextCycledSpeed = currentSpeed === 0 ? 1 : currentSpeed === 1 ? 3 : 0;

  if (embedded) {
    return (
      <div
        data-testid="urbs-hud-embedded"
        className="flex max-w-full flex-nowrap items-center gap-1.5 overflow-x-auto no-scrollbar rounded-lg border border-border-subtle bg-bg-surface/94 px-2 py-0.5 text-[10px] text-text-primary pointer-events-auto select-none shadow-sm"
      >
        <RomanTooltip
          title="Session Budget Spend"
          purpose="Live cumulative LLM token spend across cloud and local MENS inference."
          actionHint="Click to open Cost & Token Analytics"
        >
          <button
            type="button"
            onClick={() => onNavigate?.('mercatus')}
            className="flex shrink-0 items-center gap-1 border-r border-border-subtle pr-1.5 hover:text-brass transition"
          >
            <Icon.denariusCoin className="size-2.5 text-brass" aria-hidden="true" />
            <span className="text-text-muted font-display text-[11px] font-semibold uppercase tracking-wider">Budget</span>
            <span data-testid="hud-value" className="text-status-pass font-bold font-display text-[11px] tabular-nums">
              {spendText}
            </span>
          </button>
        </RomanTooltip>

        <RomanTooltip
          title="Agent Capacity & Energy"
          purpose="Remaining execution capacity before attention budget throttling activates."
          actionHint="Click to inspect Arena & Agent Capacity"
        >
          <button
            type="button"
            onClick={() => onNavigate?.('tasks')}
            className="flex shrink-0 items-center gap-1 border-r border-border-subtle pr-1.5 hover:text-brass transition"
          >
            <Icon.brazierTorch className="size-2.5 text-brass" aria-hidden="true" />
            <span className="text-text-muted font-display text-[11px] font-semibold uppercase tracking-wider">Energy</span>
            <span data-testid="hud-energy" className="text-text-primary font-bold font-display text-[11px] tabular-nums">
              {energy}/{maxEnergy}
            </span>
          </button>
        </RomanTooltip>

        <div className="flex shrink-0 items-center gap-0.5">
          {[0, 1, 3].map((s) => (
            <RomanTooltip
              key={s}
              title={s === 0 ? 'Pause simulation' : `${s}x speed`}
              purpose={s === 0 ? 'Pause map animations and particle flow.' : `Run workspace map activity animations at ${s}x speed.`}
              actionHint={`Click to set animation speed to ${s}x`}
            >
              <button
                type="button"
                title={s === 0 ? 'Pause simulation' : `${s}x speed`}
                onClick={() => onSetSpeed(s)}
                className={`px-1.5 py-0.5 rounded-md font-display text-[11px] transition-colors ${
                  currentSpeed === s
                    ? 'border border-accent-default bg-accent-default/15 text-text-primary font-bold'
                    : 'border border-border-subtle bg-bg-elevated text-text-secondary hover:border-border-strong'
                }`}
              >
                {s}x
              </button>
            </RomanTooltip>
          ))}
        </div>
      </div>
    );
  }

  return (
    <div
      data-testid="urbs-stone-telemetry-console"
      className="flex flex-nowrap items-center gap-2 rounded-lg border border-border-subtle bg-bg-surface/94 px-2.5 py-1 text-xs text-text-primary pointer-events-auto select-none whitespace-nowrap shadow-sm"
    >
      {/* Budget Spend */}
      <div className="relative">
        <RomanTooltip
          title="Session Budget Spend"
          purpose="Live cumulative LLM token spend across cloud providers and local MENS models."
          actionHint="Click to open Cost & Token Analytics"
        >
          <div>
            <RomanBrassGauge
              label="Budget"
              value={spendText}
              valueText={spendText}
              percent={rawSpend === null ? 12 : Math.min(100, Math.max(12, rawSpend * 20))}
              accent="gold"
              onClick={() => onNavigate?.('mercatus')}
            />
          </div>
        </RomanTooltip>
        <span data-testid="hud-value" className="sr-only">
          {spendText}
        </span>
      </div>

      {/* Energy Capacity */}
      <div className="relative">
        <RomanTooltip
          title="Agent Capacity & Energy"
          purpose="Available execution stamina and concurrency pool for autonomous agent work before throttling."
          actionHint="Click to inspect Arena & Agent Capacity"
        >
          <div>
            <RomanBrassGauge
              label="Energy"
              value={`${energy}/${maxEnergy}`}
              valueText={`${energy}/${maxEnergy}`}
              percent={maxEnergy > 0 ? (energy / maxEnergy) * 100 : 80}
              accent="emerald"
              tone="emerald"
              onClick={() => onNavigate?.('tasks')}
            />
          </div>
        </RomanTooltip>
        <span data-testid="hud-energy" className="sr-only">
          {energy}/{maxEnergy}
        </span>
      </div>

      {/* Clock Speed */}
      <div className="flex items-center gap-1.5">
        <RomanTooltip
          title="Simulation Clock Speed"
          purpose="Simulation clock speed for architectural animations, citizen movement, and hydraulic particle flows."
          actionHint="Click chip to cycle speed (0x, 1x, 3x) or use buttons beside it"
        >
          <div>
            <RomanBrassGauge
              label="Speed"
              value={isPaused ? '0x' : `${currentSpeed}x`}
              valueText={isPaused ? '0x' : `${currentSpeed}x`}
              percent={isPaused ? 5 : currentSpeed === 1 ? 50 : 95}
              accent="amber"
              onClick={() => onSetSpeed(nextCycledSpeed)}
            />
          </div>
        </RomanTooltip>
        <div className="flex items-center gap-0.5">
          {[0, 1, 3].map((s) => (
            <RomanTooltip
              key={s}
              title={s === 0 ? 'Pause simulation' : `${s}x speed`}
              purpose={s === 0 ? 'Pause map animations and hydraulic flow.' : `Run live architectural map animations at ${s}x speed.`}
              actionHint={`Click to set speed to ${s}x`}
            >
              <button
                type="button"
                title={s === 0 ? 'Pause simulation' : `${s}x speed`}
                onClick={() => onSetSpeed(s)}
                className={`px-1.5 py-0.5 rounded-md font-display text-[11px] transition-colors ${
                  currentSpeed === s
                    ? 'border border-accent-default bg-accent-default/15 text-text-primary font-bold'
                    : 'border border-border-subtle bg-bg-elevated text-text-secondary hover:border-border-strong'
                }`}
              >
                {s}x
              </button>
            </RomanTooltip>
          ))}
        </div>
      </div>
    </div>
  );
};

export const ResourceBar = HudPanels;
