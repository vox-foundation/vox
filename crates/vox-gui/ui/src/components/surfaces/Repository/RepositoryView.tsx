import React, { useCallback, useEffect, useState } from 'react';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { invokeCmd } from '../../../transport';
import { IsolationPanel } from './IsolationPanel';
import { RepositoryCatalogPanel } from './RepositoryCatalogPanel';
import {
  ISOLATION_STRATEGIES,
  conflictRows,
  defaultStrategy,
  perAgentRows,
  type IsolationStatus,
  type IsolationStrategy,
} from './isolationHelpers';
import { recordGamifyGuiEvent } from '../../../lib/gamifyGuiEvents';
import { useLabel } from '../../../hooks/useLanguage';
import { BentoCard, BentoGrid, BentoScrollRegion } from '../../ui/BentoGrid';
import { RomanSurfaceHeader } from '../../ui/RomanSurfaceHeader';
import { VoxSelect } from '../../ui/Select';
import { Icon } from '../../ui/Icons';
import type { Toast } from '../../../types/tauri';

interface RepositoryViewProps {
  pushToast: (item: Toast) => void;
  gamifyEnabled?: boolean;
  condensed?: boolean;
}

interface ExecuteOutput {
  exit_code: number;
  stdout: string;
  stderr: string;
}

async function run(path: string[], argv: string[] = []): Promise<ExecuteOutput> {
  return invokeCmd<ExecuteOutput>('execute_command', {
    path,
    args: { __argv: argv },
  });
}

export function RepositoryView({ pushToast, gamifyEnabled, condensed }: RepositoryViewProps) {
  const [output, setOutput] = useState('Ready — select a workspace probe above to stream CLI output.');
  const [busy, setBusy] = useState(false);

  // Live VCS isolation state (default strategy + per-agent + active conflicts),
  // bridged from the orchestrator daemon via Tauri invoke.
  const [isolation, setIsolation] = useState<IsolationStatus | null>(null);
  const [isolationBusy, setIsolationBusy] = useState(false);
  const [isolationError, setIsolationError] = useState<string | null>(null);
  const [probeFilter, setProbeFilter] = useState<'all' | 'vcs' | 'check' | 'scripts' | 'ops'>('all');
  const [selectedScript, setSelectedScript] = useState('scripts/setup.vox');
  const [scriptTier, setScriptTier] = useState<'interp' | 'standard' | 'native'>('interp');

  const refetchIsolation = useCallback(async () => {
    try {
      const status = await invokeCmd<IsolationStatus>('get_vcs_isolation');
      setIsolation(status);
      setIsolationError(null);
    } catch (err) {
      setIsolation(null);
      setIsolationError(sanitizeErrorForToast(err));
    }
  }, []);

  // Fetch once on mount. Mutations refetch inline (the daemon also publishes a
  // vcs.isolation.changed topic for future push-driven refresh).
  useEffect(() => {
    void refetchIsolation();
  }, [refetchIsolation]);

  const handleSetDefault = useCallback(
    async (strategy: IsolationStrategy) => {
      setIsolationBusy(true);
      try {
        const status = await invokeCmd<IsolationStatus>('set_vcs_isolation_strategy', {
          default: strategy,
          agentId: null,
          strategy: null,
        });
        setIsolation(status);
        setIsolationError(null);
        pushToast({ tone: 'ok', title: 'Isolation strategy', body: `Default → ${strategy}`, cause: 'backend-ok' });
        void recordGamifyGuiEvent(
          'isolation_strategy_set',
          { strategy, scope: 'default' },
          { enabled: gamifyEnabled },
        );
      } catch (err) {
        setIsolationError(sanitizeErrorForToast(err));
        pushToast({ tone: 'warn', title: 'Isolation strategy', body: sanitizeErrorForToast(err), cause: 'backend-error' });
        // Reconcile against authoritative daemon state after a failed write.
        void refetchIsolation();
      } finally {
        setIsolationBusy(false);
      }
    },
    [pushToast, refetchIsolation, gamifyEnabled],
  );

  const runAction = async (label: string, path: string[], argv: string[] = []) => {
    setBusy(true);
    setOutput(`Running: vox ${path.join(' ')} ${argv.join(' ')}`.trim());
    try {
      const result = await run(path, argv);
      const text = [result.stdout, result.stderr].filter(Boolean).join('\n').trim();
      setOutput(text || '(no output)');
      pushToast({
        tone: result.exit_code === 0 ? 'ok' : 'warn',
        title: label,
        body: result.exit_code === 0 ? 'Completed' : `Failed (exit ${result.exit_code})`,
        cause: 'backend-ok',
      });
      if (result.exit_code === 0) {
        void recordGamifyGuiEvent(
          'isolation_scan_complete',
          { label, path: path.join('/') },
          { enabled: gamifyEnabled },
        );
      }
    } catch (err) {
      setOutput(sanitizeErrorForToast(err));
      pushToast({ tone: 'warn', title: label, body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setBusy(false);
    }
  };

  if (condensed) {
    const conflictCount = conflictRows(isolation).length;
    return (
      <section className="space-y-2 text-[11px] text-text-muted">
        <h2 className="font-display text-xs text-text-primary tracking-wider uppercase">{useLabel('repo-harness')}</h2>
        <div>{conflictCount} active conflict{conflictCount === 1 ? '' : 's'}</div>
      </section>
    );
  }

  const conflictCount = conflictRows(isolation).length;
  const agentRows = perAgentRows(isolation);
  const agentCount = agentRows.length;
  const isolatedCount = agentRows.filter((a) => a.strategy !== 'shared_branch').length;
  const currStrat = defaultStrategy(isolation);
  const stratIdx = Math.max(0, ISOLATION_STRATEGIES.indexOf(currStrat));
  const GitIcon = (Icon as Record<string, any>).git ?? Icon.branch;

  const repoGauges = [
    {
      label: 'Roots',
      valueText: `${agentCount} Lanes`,
      ratio: agentCount > 0 ? isolatedCount / agentCount : 0,
      tone: 'gold' as const,
      purpose: 'Isolated per-agent VCS lanes out of active agent lanes',
      actionHint:
        probeFilter === 'vcs'
          ? 'Click to show all workspace probes'
          : 'Click to filter probes to VCS status and diff',
      active: probeFilter === 'vcs',
      onClick: () => setProbeFilter((f) => (f === 'vcs' ? 'all' : 'vcs')),
    },
    {
      label: 'Modified',
      valueText: conflictCount > 0 ? `${conflictCount} Conf` : 'Clean',
      ratio:
        isolation === null || conflictCount === 0
          ? 0
          : Math.min(1, conflictCount / Math.max(1, conflictCount + agentCount)),
      tone: conflictCount > 0 ? ('crimson' as const) : ('emerald' as const),
      purpose: 'Working tree modifications and active conflict rows',
      actionHint:
        probeFilter === 'check'
          ? 'Click to show all workspace probes'
          : 'Click to filter probes to compiler and workspace checks',
      active: probeFilter === 'check',
      onClick: () => setProbeFilter((f) => (f === 'check' ? 'all' : 'check')),
    },
    {
      label: 'Isolation',
      valueText: currStrat.replace(/_/g, ' '),
      ratio: isolation === null ? 0 : (stratIdx + 1) / ISOLATION_STRATEGIES.length,
      tone: 'gold' as const,
      purpose: 'VCS agent isolation strategy default',
      actionHint: 'Click to cycle default VCS isolation strategy',
      active: currStrat !== 'shared_branch',
      onClick: () => {
        if (!isolationBusy) {
          const next = ISOLATION_STRATEGIES[(stratIdx + 1) % ISOLATION_STRATEGIES.length]!;
          void handleSetDefault(next);
        }
      },
    },
  ];

  return (
    <section className="@container/surface flex min-h-0 min-w-0 flex-col gap-3.5 rounded-xl border border-border-subtle bg-bg-surface p-3.5 @2xl/surface:p-4">
      <RomanSurfaceHeader
        domainTag="WORKSPACE · REPOSITORY"
        title="Repository & Version Control"
        subtitle="Inspect workspace status, branch isolation, .vox scripts, and deployment checks."
        waxSealBadge="SYNCED"
        icon={<GitIcon className="size-5 text-text-primary" />}
        gauges={repoGauges}
      />
      <RepositoryCatalogPanel
        pushToast={pushToast}
        onRepositoryChanged={() => void refetchIsolation()}
      />
      <BentoGrid preset="hero">
        <BentoCard span="hero-main" className="vox-recessed-console-frame gap-3 rounded-[14px]">
          <div className="vox-recessed-tablet flex flex-wrap items-center justify-between gap-2 rounded-xl px-3.5 py-2.5 text-text-primary">
            <h2 className="vox-roman-accent font-display text-xs font-bold tracking-wider uppercase">{useLabel('repo-harness')}</h2>
            <div className="flex flex-wrap items-center gap-2 font-sans text-[11px]">
              <span className="vox-roman-chip rounded-lg border px-2 py-0.5">
                MODE: <strong className="uppercase">{(isolation?.strategy_default ?? 'shared_branch').replace(/_/g, ' ')}</strong>
              </span>
              <span className="vox-roman-chip rounded-lg border px-2 py-0.5">
                AGENT LANES: <strong>{agentCount}</strong>
              </span>
              <span className={`rounded-lg border px-2 py-0.5 ${conflictCount > 0 ? 'border-status-warn/60 bg-bg-surface text-status-warn' : 'border-status-ok/50 bg-bg-surface text-status-ok'}`}>
                CONFLICTS: <strong>{conflictCount}</strong>
              </span>
            </div>
          </div>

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
                onClick={() => runAction('Workspace status', ['status'])}
              >
                <span>Workspace status</span>
                <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox status</span>
              </button>
            )}
            {(probeFilter === 'all' || probeFilter === 'check') && (
              <button
                type="button"
                className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
                disabled={busy}
                onClick={() => runAction('Repository health', ['check', 'workspace'])}
              >
                <span>Repo health check</span>
                <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox check workspace</span>
              </button>
            )}
            {(probeFilter === 'all' || probeFilter === 'check') && (
              <button
                type="button"
                className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
                disabled={busy}
                onClick={() => runAction('Vox check', ['check'])}
              >
                <span>Run Vox Check</span>
                <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">typecheck + lint</span>
              </button>
            )}
            {(probeFilter === 'all' || probeFilter === 'vcs') && (
              <button
                type="button"
                aria-label="Inspect Git Diff (vox diff)"
                className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
                disabled={busy}
                onClick={() => runAction('List changed files', ['diff'])}
              >
                <span>Inspect Git Diff</span>
                <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">working tree</span>
              </button>
            )}
            {(probeFilter === 'all' || probeFilter === 'ops') && (
              <>
                <button
                  type="button"
                  className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
                  disabled={busy}
                  onClick={() => runAction('Lockfile audit', ['lock'], ['--locked'])}
                >
                  <span>Lockfile Audit</span>
                  <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox lock --locked</span>
                </button>
                <button
                  type="button"
                  className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
                  disabled={busy}
                  onClick={() => runAction('Workspace sync', ['sync'])}
                >
                  <span>Workspace Sync</span>
                  <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox sync</span>
                </button>
                <button
                  type="button"
                  className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
                  disabled={busy}
                  onClick={() => runAction('Python environment', ['py', 'doctor'])}
                >
                  <span>Python Environment</span>
                  <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox py doctor</span>
                </button>
                <button
                  type="button"
                  className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
                  disabled={busy}
                  onClick={() => runAction('Deploy preview', ['deploy'], ['--dry-run'])}
                >
                  <span>Deploy Readiness</span>
                  <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox deploy --dry-run</span>
                </button>
                <button
                  type="button"
                  className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
                  disabled={busy}
                  onClick={() => runAction('Contract drift', ['ci', 'ssot-drift'])}
                >
                  <span>Contract Drift</span>
                  <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">vox ci ssot-drift</span>
                </button>
                <button
                  type="button"
                  className="vox-recessed-tablet flex min-w-0 flex-wrap items-center justify-between gap-1.5 rounded-[10px] px-3.5 py-2.5 text-left font-display text-xs font-bold text-text-primary transition hover:border-border-strong"
                  disabled={busy}
                  onClick={() => runAction('Architecture check', ['audit', 'arch'])}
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
                onClick={() => runAction('Workspace Doctor', ['doctor'])}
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
        </BentoCard>

        <BentoCard span="hero-rail" className="vox-recessed-console-frame gap-2 rounded-[14px]">
          <BentoScrollRegion ariaLabel="VCS agent isolation status" className="max-h-[480px]">
            <IsolationPanel
              status={isolation}
              onSetDefault={handleSetDefault}
              busy={isolationBusy}
              unavailableNote={
                isolationError
                  ? `Live isolation status unavailable: ${isolationError}`
                  : 'Live isolation status is loading from the orchestrator daemon…'
              }
            />
          </BentoScrollRegion>
        </BentoCard>
      </BentoGrid>
    </section>
  );
}
