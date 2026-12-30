import React from 'react';
import { BentoScrollRegion } from '../../ui/BentoGrid';
import { VoxSelect } from '../../ui/Select';

export type ProbeFilter = 'all' | 'vcs' | 'check' | 'scripts' | 'ops';
export type ScriptTier = 'interp' | 'standard' | 'native';

export interface RepositoryProbeGridProps {
  probeFilter: ProbeFilter;
  setProbeFilter: (filter: ProbeFilter) => void;
  selectedScript: string;
  setSelectedScript: (script: string) => void;
  scriptTier: ScriptTier;
  setScriptTier: (tier: ScriptTier) => void;
  busy: boolean;
  output: string;
  runAction: (label: string, path: string[], argv?: string[]) => Promise<void>;
}

/**
 * Workspace probe lane buttons, Fabrica `.vox` script runner, and terminal
 * output well extracted from `RepositoryView.tsx` to keep the surface compact.
 */
export function RepositoryProbeGrid({
  probeFilter,
  setProbeFilter,
  selectedScript,
  setSelectedScript,
  scriptTier,
  setScriptTier,
  busy,
  output,
  runAction,
}: RepositoryProbeGridProps) {
  return (
    <>
      <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Workspace probe lanes">
        {(
          [
            ['all', 'All'],
            ['check', 'Health & Check'],
            ['vcs', 'VCS & Diff'],
            ['scripts', '.vox Scripts'],
            ['ops', 'Packages & Deploy'],
          ] as const
        ).map(([laneId, laneLabel]) => (
          <button
            key={laneId}
            type="button"
            data-roman-plaque="true"
            aria-pressed={probeFilter === laneId}
            onClick={() => setProbeFilter(laneId)}
            className="vox-brass-plaque-btn inline-flex h-8 items-center rounded-lg px-3 font-display text-[11px] tracking-wider uppercase"
          >
            {laneLabel}
          </button>
        ))}
      </div>

      <div className="grid grid-cols-1 gap-2 @lg/surface:grid-cols-2">
        {(probeFilter === 'all' || probeFilter === 'vcs') && (
          <button
            type="button"
            className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
            disabled={busy}
            onClick={() => void runAction('Workspace status', ['repo', 'status'], ['--json'])}
          >
            <span>Workspace status</span>
            <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox repo status --json</span>
          </button>
        )}
        {(probeFilter === 'all' || probeFilter === 'check') && (
          <button
            type="button"
            className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
            disabled={busy}
            onClick={() => void runAction('Repository health', ['audit', 'core'])}
          >
            <span>Repo health check</span>
            <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox audit core</span>
          </button>
        )}
        {(probeFilter === 'all' || probeFilter === 'check') && (
          <button
            type="button"
            className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
            disabled={busy}
            onClick={() => void runAction('Vox check', ['doctor'])}
          >
            <span>Run Workspace Doctor</span>
            <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox doctor</span>
          </button>
        )}
        {(probeFilter === 'all' || probeFilter === 'vcs') && (
          <button
            type="button"
            aria-label="Inspect VCS Status (vox repo status)"
            className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
            disabled={busy}
            onClick={() => void runAction('VCS status', ['repo', 'status'])}
          >
            <span>Inspect VCS Status</span>
            <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox repo status</span>
          </button>
        )}
        {(probeFilter === 'all' || probeFilter === 'ops') && (
          <>
            <button
              type="button"
              className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
              disabled={busy}
              onClick={() => void runAction('Lockfile audit', ['lock'], ['--locked'])}
            >
              <span>Lockfile Audit</span>
              <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox lock --locked</span>
            </button>
            <button
              type="button"
              className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
              disabled={busy}
              onClick={() => void runAction('Workspace sync', ['sync'])}
            >
              <span>Workspace Sync</span>
              <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox sync</span>
            </button>
            <button
              type="button"
              className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
              disabled={busy}
              onClick={() => void runAction('Python environment', ['py', 'doctor'])}
            >
              <span>Python Environment</span>
              <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox py doctor</span>
            </button>
            <button
              type="button"
              className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
              disabled={busy}
              onClick={() => void runAction('Deploy preview', ['deploy'], ['--dry-run'])}
            >
              <span>Deploy Readiness</span>
              <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox deploy --dry-run</span>
            </button>
            <button
              type="button"
              className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
              disabled={busy}
              onClick={() => void runAction('Contract drift', ['ci', 'ssot-drift'])}
            >
              <span>Contract Drift</span>
              <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox ci ssot-drift</span>
            </button>
            <button
              type="button"
              className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
              disabled={busy}
              onClick={() => void runAction('Architecture check', ['audit', 'arch'])}
            >
              <span>Architecture Check</span>
              <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox audit arch</span>
            </button>
          </>
        )}
        {(probeFilter === 'all' || probeFilter === 'check') && (
          <button
            type="button"
            className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
            disabled={busy}
            onClick={() => void runAction('Workspace Doctor', ['doctor'])}
          >
            <span>Workspace Doctor</span>
            <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox doctor</span>
          </button>
        )}
      </div>

      {(probeFilter === 'all' || probeFilter === 'scripts') && (
        <div className="vox-recessed-tablet space-y-2.5 rounded-[12px] p-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="vox-roman-accent font-display text-xs font-bold tracking-wider uppercase">
              Fabrica .vox Script Runner
            </span>
            <span className="font-sans text-[11px] text-text-muted">VoxLang-first automation without memorizing flags</span>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <VoxSelect
              id="fabrica-script-select"
              aria-label="Fabrica automation script"
              value={selectedScript}
              onValueChange={setSelectedScript}
              options={[
                { value: 'scripts/setup.vox', label: 'scripts/setup.vox (Hooks & Binaries)' },
                { value: 'scripts/sync-superpowers-skills.vox', label: 'scripts/sync-superpowers-skills.vox (Skill Sync)' },
                { value: 'scripts/ci-proximity-drift.vox', label: 'scripts/ci-proximity-drift.vox (CI Proximity Check)' },
              ]}
              className="h-8 min-w-[240px] flex-1 rounded-lg border border-border-strong bg-bg-surface px-2.5 font-sans text-xs text-text-primary"
            />
            <div className="flex items-center gap-1" role="group" aria-label="Script execution tier">
              {(
                [
                  ['interp', 'Fast (--interp)'],
                  ['standard', 'Standard'],
                  ['native', 'Native (--mode script)'],
                ] as const
              ).map(([tierId, tierLabel]) => (
                <button
                  key={tierId}
                  type="button"
                  data-roman-plaque="true"
                  aria-pressed={scriptTier === tierId}
                  onClick={() => setScriptTier(tierId)}
                  className="vox-brass-plaque-btn inline-flex h-8 items-center rounded-lg px-2.5 font-display text-[11px]"
                >
                  {tierLabel}
                </button>
              ))}
            </div>
            <button
              type="button"
              data-roman-plaque="true"
              disabled={busy}
              onClick={() => {
                const tierArgs =
                  scriptTier === 'interp'
                    ? ['--interp']
                    : scriptTier === 'native'
                      ? ['--mode', 'script']
                      : [];
                void runAction(`Script ${selectedScript}`, ['run'], [...tierArgs, selectedScript]);
              }}
              className="vox-brass-plaque-btn inline-flex h-8 items-center rounded-lg px-3.5 font-display text-[11px] font-bold tracking-wider uppercase disabled:opacity-50"
            >
              Run Script
            </button>
          </div>
        </div>
      )}

      <BentoScrollRegion
        ariaLabel="Workspace probe stream"
        data-terminal-well="true"
        data-terminal-mono="true"
        className="vox-terminal-well max-h-[380px]"
      >
        <pre
          aria-label="Command output"
          aria-live="polite"
          aria-busy={busy}
          className="p-3 text-xs whitespace-pre-wrap break-words"
        >
          {output}
        </pre>
      </BentoScrollRegion>
    </>
  );
}
