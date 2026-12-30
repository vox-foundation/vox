import React from 'react';
import { useVoxQuery } from '../../../hooks/useVoxQuery';
import { voxTransport } from '../../../transport';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { BentoCard, BentoGrid, BentoScrollRegion, MasterDetailWorkbench } from '../../ui/BentoGrid';
import { EmptyState } from '../../ui/EmptyState';
import { Icon } from '../../ui/Icons';
import { HarnessHealthVuvDeck } from '../../../generated/vuv/HarnessHealthVuvDeck';
import { vuvText } from '../../../lib/i18n/vuvLabels';

type GateMode = 'eval' | 'audits' | 'learner';

const STATIC_AUDIT_PROBES: ReadonlyArray<{
  id: string;
  label: string;
  command: string;
  path: string[];
  hint: string;
}> = [
  { id: 'audit-code', label: 'Code Policy Audit', command: 'vox audit code', path: ['audit', 'code'], hint: 'Source-policy & anti-stub checks' },
  { id: 'audit-arch', label: 'Architecture Layer Check', command: 'vox audit arch', path: ['audit', 'arch'], hint: 'Layer edges & complexity budgets' },
  { id: 'audit-retirement', label: 'Retirement Parity Audit', command: 'vox audit retirement', path: ['audit', 'retirement'], hint: 'Verify retired feature cleanup' },
  { id: 'audit-effort', label: 'Effort & Churn Audit', command: 'vox audit effort', path: ['audit', 'effort'], hint: 'Commit complexity & churn scoring' },
  { id: 'ci-pre-push', label: 'Pre-Push Gate', command: 'vox ci pre-push', path: ['ci', 'pre-push'], hint: 'Full pre-push CI verification' },
  { id: 'ci-drift', label: 'Contract Drift Gate', command: 'vox ci ssot-drift', path: ['ci', 'ssot-drift'], hint: 'Contract & generated docs parity' },
  { id: 'ci-sync', label: 'Command Sync Check', command: 'vox ci command-sync', path: ['ci', 'command-sync'], hint: 'CLI command catalog vs docs' },
  { id: 'ci-index', label: 'Capability Index Check', command: 'vox ci capability-index', path: ['ci', 'capability-index'], hint: 'CLI, MCP, and GUI index sync' },
  { id: 'ci-gui-cli-claims', label: 'GUI <-> CLI Claims Audit', command: 'vox ci gui-cli-claims', path: ['ci', 'gui-cli-claims'], hint: 'Verify GUI CLI strings, recipes, and execute_command profiles' },
  { id: 'ws-doctor', label: 'Workspace Doctor', command: 'vox doctor', path: ['doctor'], hint: 'Check toolchain, paths, and config' },
  { id: 'secrets-doc', label: 'Secrets Doctor', command: 'vox secrets doctor', path: ['secrets', 'doctor'], hint: 'Keyring & token resolution probe' },
];

export function HarnessHealthView() {
  const [gateMode, setGateMode] = React.useState<GateMode>('eval');
  const [runFilter, setRunFilter] = React.useState<'all' | 'passing' | 'failing'>('all');
  const [categoryFilter, setCategoryFilter] = React.useState<string | null>(null);
  const [searchQuery, setSearchQuery] = React.useState('');
  const [selectedRunId, setSelectedRunId] = React.useState<string | null>(null);
  const [emptyFocusCard, setEmptyFocusCard] = React.useState<'benchmark' | 'regressions' | 'cli' | null>(null);
  const [gateBusy, setGateBusy] = React.useState(false);
  const [gateOutputs, setGateOutputs] = React.useState<Record<'audits' | 'learner', string>>({
    audits: 'Select an audit gate to run diagnostics.',
    learner: 'Run trajectory compaction to seal a local session snapshot.',
  });
  const [learnerWindow, setLearnerWindow] = React.useState<'24h' | '7d' | '30d'>('7d');
  const gateTokenRef = React.useRef(0);
  const mountedRef = React.useRef(true);

  React.useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      gateTokenRef.current += 1;
    };
  }, []);

  const runsQuery = useVoxQuery(
    ['harnessEvalHistory'],
    () => voxTransport.harnessEvalHistory(50),
  );
  const regressionsQuery = useVoxQuery(
    ['harnessEvalRegressions'],
    () => voxTransport.harnessEvalRegressions(),
  );
  const runs = runsQuery.data;
  const isLoading = runsQuery.isLoading;
  const regressions = regressionsQuery.data;
  const queryError = runsQuery.error || regressionsQuery.error;
  const regCount = regressions?.length ?? 0;

  const runGateCommand = async (
    bucket: 'audits' | 'learner',
    label: string,
    path: string[],
    args: Record<string, unknown> = { __argv: [] },
  ) => {
    const token = ++gateTokenRef.current;
    setGateBusy(true);
    setGateOutputs((prev) => ({
      ...prev,
      [bucket]: `Running ${label}: vox ${path.join(' ')}...`,
    }));
    try {
      const res = await voxTransport.executeCommand(path, args);
      if (!mountedRef.current || token !== gateTokenRef.current) return;
      const formatted = [res.stdout, res.stderr].filter(Boolean).join('\n').trim();
      setGateOutputs((prev) => ({
        ...prev,
        [bucket]: formatted || `${label} finished with exit code ${res.exit_code}.`,
      }));
    } catch (err) {
      if (!mountedRef.current || token !== gateTokenRef.current) return;
      setGateOutputs((prev) => ({
        ...prev,
        [bucket]: `Error (${label}): ${sanitizeErrorForToast(err)}`,
      }));
    } finally {
      if (mountedRef.current && token === gateTokenRef.current) {
        setGateBusy(false);
      }
    }
  };

  if (isLoading) {
    return <p className="p-4 text-[12px] text-text-muted">Loading harness eval history…</p>;
  }

  const gateModeTabs = (
    <div className="vox-segmented-brass-bar shrink-0" role="tablist" aria-label="Gatehouse diagnostic modes">
      {(
        [
          ['eval', 'Evaluations & Regressions'],
          ['audits', 'Code Audits & CI'],
          ['learner', 'Session Learning'],
        ] as const
      ).map(([modeId, modeLabel]) => {
        const active = gateMode === modeId;
        return (
          <button
            key={modeId}
            type="button"
            role="tab"
            data-slot="tab"
            aria-selected={active}
            onClick={() => setGateMode(modeId)}
            className="inline-flex h-8 items-center px-3 font-display text-[11px] tracking-wider uppercase"
          >
            {modeLabel}
          </button>
        );
      })}
    </div>
  );

  const auditsPanel = (
    <BentoCard span="full" className="vox-recessed-console-frame gap-3 rounded-[14px] p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="vox-roman-accent font-display text-sm font-bold tracking-wider uppercase">
            Static Audits &amp; CI Parity Gates
          </h3>
          <p className="font-sans text-xs text-text-secondary">
            1-click workspace policy, architecture layer, and SSOT contract gates without CLI memorization.
          </p>
        </div>
        <span className="vox-roman-chip rounded-lg border px-2.5 py-1 font-sans text-[11px]">
          Curated workspace gates
        </span>
      </div>
      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
        {STATIC_AUDIT_PROBES.map((probe) => (
          <button
            key={probe.id}
            type="button"
            disabled={gateBusy}
            onClick={() => void runGateCommand('audits', probe.label, probe.path)}
            className="vox-recessed-tablet flex flex-col items-start justify-between gap-1 rounded-[10px] p-3 text-left transition-colors hover:border-border-strong disabled:opacity-50"
          >
            <span className="font-display text-xs font-semibold text-text-primary">{probe.label}</span>
            <span className="font-sans text-[11px] text-text-muted">{probe.hint}</span>
            <span className="vox-roman-chip mt-1 rounded-lg border px-2 py-0.5 font-sans text-[11px]">
              {probe.command}
            </span>
          </button>
        ))}
      </div>
      <BentoScrollRegion
        ariaLabel="Static audit gate output"
        data-terminal-well="true"
        data-terminal-mono="true"
        className="vox-terminal-well max-h-56"
      >
        <pre aria-label="Gatehouse audit command output" aria-live="polite" className="p-3 text-xs whitespace-pre-wrap">
          {gateOutputs.audits}
        </pre>
      </BentoScrollRegion>
    </BentoCard>
  );

  const learnerPanel = (
    <BentoCard span="full" className="vox-recessed-console-frame gap-3 rounded-[14px] p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="vox-roman-accent font-display text-sm font-bold tracking-wider uppercase">
            Session Trajectory Compaction &amp; Rule Extractor
          </h3>
          <p className="font-sans text-xs text-text-secondary">
            Digest recent CLI &amp; GUI session trajectories into durable rules and low-friction snapshots via Vox Session Learner.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Learner trajectory snapshot preset">
          {(['24h', '7d', '30d'] as const).map((w) => (
            <button
              key={w}
              type="button"
              data-roman-plaque="true"
              aria-pressed={learnerWindow === w}
              onClick={() => setLearnerWindow(w)}
              className="vox-brass-plaque-btn inline-flex h-8 items-center rounded-lg px-2.5 font-display text-[11px]"
            >
              {w}
            </button>
          ))}
          <button
            type="button"
            data-roman-plaque="true"
            disabled={gateBusy}
            onClick={() =>
              void runGateCommand('learner', `Session Learner (${learnerWindow})`, ['learner', 'run'], {
                __argv: ['--repo-root', '.', '--snapshot-id', `session-${learnerWindow}`],
              })
            }
            className="vox-brass-plaque-btn inline-flex h-8 items-center rounded-lg px-3.5 font-display text-[11px] font-bold tracking-wider uppercase disabled:opacity-50"
          >
            Run Trajectory Compaction
          </button>
        </div>
      </div>
      <BentoScrollRegion
        ariaLabel="Session learner output"
        data-terminal-well="true"
        data-terminal-mono="true"
        className="vox-terminal-well max-h-60"
      >
        <pre aria-label="Gatehouse learner command output" aria-live="polite" className="p-3 text-xs whitespace-pre-wrap">
          {gateOutputs.learner}
        </pre>
      </BentoScrollRegion>
    </BentoCard>
  );

  const emptyDeck = (
    <BentoGrid
      preset="triad"
      data-testid="harness-health-architecture-deck"
      className="w-full text-left"
    >
      <BentoCard
        className={`vox-recessed-tablet rounded-[12px] ${emptyFocusCard === 'benchmark' ? 'border-border-strong' : ''}`}
      >
        <div className="flex items-center justify-between gap-2">
          <span className="vox-roman-accent font-display text-[11px] font-semibold tracking-widest uppercase">
            Evaluation Suite Benchmark
          </span>
          <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">
            Standard v1
          </span>
        </div>
        <p className="mt-1.5 font-sans text-xs leading-relaxed text-text-secondary">
          Evaluates chat routing, privacy guards, MCP tool-calling precision, context-window compaction, and latency budgets.
        </p>
        <div className="mt-2.5 flex flex-wrap gap-1 font-sans text-[11px] text-text-muted">
          <span className="vox-roman-chip rounded-lg border px-2 py-0.5">chat</span>
          <span className="vox-roman-chip rounded-lg border px-2 py-0.5">privacy</span>
          <span className="vox-roman-chip rounded-lg border px-2 py-0.5">tool-calling</span>
        </div>
      </BentoCard>

      <BentoCard
        className={`vox-recessed-tablet rounded-[12px] ${emptyFocusCard === 'regressions' ? 'border-border-strong' : ''}`}
      >
        <div className="flex items-center justify-between gap-2">
          <span className="vox-roman-accent font-display text-[11px] font-semibold tracking-widest uppercase">
            Regression Oracles
          </span>
          <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">
            Active
          </span>
        </div>
        <p className="mt-1.5 font-sans text-xs leading-relaxed text-text-secondary">
          Automatically flags pass-rate drops, flipped task IDs, and suspect git commit ranges across consecutive runs.
        </p>
        <div
          className={`mt-2.5 inline-flex items-center gap-1 font-sans text-[11px] ${
            regCount > 0 ? 'text-status-error' : 'text-status-ok'
          }`}
        >
          <Icon.check className="size-3.5 shrink-0" aria-hidden="true" />
          <span>{`${regCount} active ${regCount === 1 ? 'regression' : 'regressions'} in baseline`}</span>
        </div>
      </BentoCard>

      <BentoCard
        className={`vox-recessed-tablet rounded-[12px] ${emptyFocusCard === 'cli' ? 'border-border-strong' : ''}`}
      >
        <div className="flex items-center justify-between gap-2">
          <span className="font-display text-[11px] font-semibold tracking-widest text-text-primary uppercase">
            CLI Quick-Start
          </span>
          <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">
            local / CI
          </span>
        </div>
        <p className="mt-1.5 font-sans text-xs leading-relaxed text-text-secondary">
          Trigger a deterministic smoke pass or full live model sweep from the terminal or Command Studio:
        </p>
        <div data-terminal-well="true" data-terminal-mono="true" className="vox-terminal-well mt-2 px-2.5 py-1.5 text-[11px]">
          <code>$ vox harness eval --live</code>
        </div>
      </BentoCard>
    </BentoGrid>
  );

  const queryErrorBanner = queryError ? (
    <div
      role="alert"
      data-testid="harness-query-error"
      className="rounded-lg border border-status-error/40 bg-bg-elevated p-2.5 font-sans text-xs text-status-error"
    >
      Failed to load harness evaluation telemetry: {sanitizeErrorForToast(queryError)}
    </div>
  ) : null;

  if (!runs || runs.length === 0) {
    return (
      <section aria-label="Harness Health and Static Audit Gatehouse" className="flex min-h-0 w-full min-w-0 flex-1 flex-col gap-2.5 p-3">
        <BentoCard span="full" className="vox-recessed-tablet flex flex-col gap-2 rounded-[12px] p-2.5">
          <HarnessHealthVuvDeck
            domain_tag={vuvText('vuv_harness_health_domain_tag', 'WORKSPACE · QUALITY & AUDITS')}
            title={vuvText('vuv_harness_health_title', 'Quality Checks, Audits & Learning')}
            subtitle={vuvText('vuv_harness_health_subtitle', 'Run automated evaluations, static code audits, CI checks, and session learning.')}
            wax_seal={regCount > 0 ? 'REGRESSIONS' : 'EVAL GATE'}
            runs_label={vuvText('vuv_harness_health_runs_label', 'Runs')}
            runs_purpose={vuvText('vuv_harness_health_runs_purpose', 'Recorded evaluation runs')}
            runs_hint={vuvText('vuv_harness_health_runs_hint', 'Toggle harness evaluation filter')}
            runs_value="0"
            runs_ratio={0}
            runs_active={emptyFocusCard === 'cli'}
            reg_label={vuvText('vuv_harness_health_reg_label', 'Regressions')}
            reg_purpose={vuvText('vuv_harness_health_reg_purpose', 'Active commit-range regression flags')}
            reg_hint={vuvText('vuv_harness_health_reg_hint', 'Inspect regression flags and static audit probes')}
            reg_value={`${regCount}`}
            reg_ratio={regCount > 0 ? 1 : 0}
            reg_tone={regCount > 0 ? 'crimson' : 'emerald'}
            reg_active={emptyFocusCard === 'regressions'}
            cli_aria_label={vuvText('vuv_harness_health_cli_aria_label', 'Harness evaluation CLI command')}
            cli_command="$ vox harness eval --live"
            on_toggle_runs={() => setEmptyFocusCard((prev) => (prev === 'cli' ? null : 'cli'))}
            on_toggle_regressions={() =>
              setEmptyFocusCard((prev) => (prev === 'regressions' ? null : 'regressions'))
            }
          />
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="font-display text-[11px] tracking-wider text-text-muted uppercase">Evaluation Mode</span>
            {gateModeTabs}
          </div>
        </BentoCard>
        {queryErrorBanner}
        {gateMode === 'audits' ? (
          auditsPanel
        ) : gateMode === 'learner' ? (
          learnerPanel
        ) : (
          <BentoCard span="full" className="vox-recessed-console-frame gap-3 rounded-[14px] p-3">
            <EmptyState
              icon={<Icon.bolt className="size-8" />}
              title="No harness eval runs yet"
              headingLevel={2}
              description="Run vox harness eval --live locally, or wait for the nightly scheduled workflow, to see chat harness quality and model-selection trends here."
            />
            {emptyDeck}
          </BentoCard>
        )}
      </section>
    );
  }

  const totalPass = runs.reduce((acc, r) => acc + r.pass_count, 0);
  const totalFail = runs.reduce((acc, r) => acc + r.fail_count, 0);
  const totalAssertions = totalPass + totalFail;
  const observedCategories = Array.from(
    new Set(runs.flatMap((r) => r.category_breakdown.map((c) => c.category))),
  );
  const q = searchQuery.trim().toLowerCase();
  const displayedRuns = runs.filter((r) => {
    if (runFilter === 'passing' && r.fail_count > 0) return false;
    if (runFilter === 'failing' && r.fail_count === 0) return false;
    if (categoryFilter && !r.category_breakdown.some((c) => c.category === categoryFilter)) {
      return false;
    }
    if (
      q &&
      !r.run_id.toLowerCase().includes(q) &&
      !r.git_sha.toLowerCase().includes(q) &&
      !r.triggered_by.toLowerCase().includes(q) &&
      !r.category_breakdown.some((c) => c.category.toLowerCase().includes(q))
    ) {
      return false;
    }
    return true;
  });

  const activeRun = displayedRuns.find((r) => r.run_id === selectedRunId) ?? displayedRuns[0] ?? null;
  const correlatedRegressions = activeRun
    ? (regressions ?? []).filter(
        (reg) => reg.current_run_id === activeRun.run_id || reg.previous_run_id === activeRun.run_id,
      )
    : [];

  const masterPane = (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <input
          type="search"
          aria-label="Filter evaluation runs"
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          placeholder="Filter by run ID, git SHA, trigger, or spoke..."
          className="h-8 min-w-[200px] flex-1 rounded-lg border border-border-strong bg-bg-surface px-3 py-1 font-sans text-xs text-text-primary placeholder:text-text-muted focus:outline-hidden"
        />
        <div className="flex flex-wrap items-center gap-1.5 font-display text-[11px]" role="group" aria-label="Spoke category filters">
          <button
            type="button"
            data-roman-plaque="true"
            aria-pressed={categoryFilter === null}
            onClick={() => setCategoryFilter(null)}
            className="vox-brass-plaque-btn inline-flex h-8 items-center rounded-lg px-2.5"
          >
            All Suites
          </button>
          {observedCategories.map((cat) => (
            <button
              key={cat}
              type="button"
              data-roman-plaque="true"
              aria-pressed={categoryFilter === cat}
              onClick={() => setCategoryFilter((prev) => (prev === cat ? null : cat))}
              className="vox-brass-plaque-btn inline-flex h-8 items-center rounded-lg px-2.5"
            >
              {cat}
            </button>
          ))}
        </div>
      </div>

      <BentoScrollRegion
        ariaLabel="Harness evaluation run roster"
        className="flex-1 rounded-xl border border-border-subtle bg-bg-surface"
      >
        <table className="w-full text-left font-sans text-xs">
          <caption className="sr-only">Recent chat harness eval runs</caption>
          <thead className="border-b border-border-subtle bg-bg-elevated text-text-muted">
            <tr>
              <th scope="col" className="p-2">Run</th>
              <th scope="col" className="p-2">Git SHA</th>
              <th scope="col" className="p-2">Triggered by</th>
              <th scope="col" className="p-2">Pass</th>
              <th scope="col" className="p-2">Fail</th>
              <th scope="col" className="p-2">Skip</th>
              <th scope="col" className="p-2">Cost</th>
              <th scope="col" className="p-2">By category</th>
            </tr>
          </thead>
          <tbody>
            {displayedRuns.map((r) => {
              const isSelected = activeRun?.run_id === r.run_id;
              return (
                <tr
                  key={r.run_id}
                  data-testid={`harness-run-row-${r.run_id}`}
                  data-selected={isSelected ? 'true' : 'false'}
                  tabIndex={0}
                  onClick={() => setSelectedRunId(r.run_id)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault();
                      setSelectedRunId(r.run_id);
                    }
                  }}
                  className={`cursor-pointer border-t border-border-subtle transition-colors focus:outline-hidden focus-visible:bg-overlay-hover ${
                    isSelected ? 'bg-overlay-hover' : 'hover:bg-overlay-subtle'
                  }`}
                >
                  <td className="p-2 font-sans text-text-secondary">{r.run_id}</td>
                  <td className="p-2 font-sans text-text-muted">{r.git_sha}</td>
                  <td className="p-2 text-text-muted">{r.triggered_by}</td>
                  <td className="p-2 font-semibold text-status-ok">{r.pass_count}</td>
                  <td className="p-2 font-semibold text-status-error">{r.fail_count}</td>
                  <td className="p-2 text-text-muted">{r.skip_count}</td>
                  <td className="p-2">${r.total_cost_usd.toFixed(4)}</td>
                  <td className="p-2">
                    <div className="flex flex-wrap gap-1">
                      {r.category_breakdown.map((c) => (
                        <span
                          key={c.category}
                          className={`rounded-lg border px-2 py-0.5 font-sans text-[11px] ${
                            c.fail_count > 0
                              ? 'border-status-error/40 bg-bg-elevated text-status-error'
                              : 'border-status-ok/40 bg-bg-elevated text-status-ok'
                          }`}
                          title={`${c.category}: ${c.pass_count} pass, ${c.fail_count} fail`}
                        >
                          {c.category} {c.pass_count}/{c.pass_count + c.fail_count}
                        </span>
                      ))}
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </BentoScrollRegion>
    </div>
  );

  const detailPane = (
    <BentoScrollRegion
      ariaLabel="Run assertion inspector details"
      data-testid="harness-run-inspector"
      className="flex-1 pr-1"
    >
      {activeRun ? (
        <div className="flex flex-col gap-3">
          <div className="vox-recessed-tablet rounded-[10px] p-3">
            <div className="flex items-center justify-between gap-2">
              <span className="vox-roman-accent font-display text-xs font-bold tracking-wider uppercase">
                {`Selected Run: ${activeRun.run_id}`}
              </span>
              <span
                className={`rounded-lg border px-2 py-0.5 font-sans text-[11px] ${
                  activeRun.fail_count === 0
                    ? 'border-status-ok/40 bg-bg-elevated text-status-ok'
                    : 'border-status-error/40 bg-bg-elevated text-status-error'
                }`}
              >
                {activeRun.fail_count === 0 ? 'VERIFIED' : `${activeRun.fail_count} FAILED`}
              </span>
            </div>
            <div className="mt-2 grid grid-cols-2 gap-2 font-sans text-[11px] text-text-secondary">
              <div>{`Commit: ${activeRun.git_sha}`}</div>
              <div>{`Trigger: ${activeRun.triggered_by}`}</div>
              <div>{`Skipped: ${activeRun.skip_count}`}</div>
              <div>{`Burn: $${activeRun.total_cost_usd.toFixed(4)}`}</div>
            </div>
          </div>

          <div className="vox-recessed-tablet rounded-[10px] p-3">
            <div className="mb-2 flex items-center justify-between">
              <span className="font-display text-[11px] font-bold tracking-widest text-text-primary uppercase">
                Category Breakdown &amp; Assertions
              </span>
              <span className="font-sans text-[11px] text-text-muted">
                {`${activeRun.category_breakdown.length} suites`}
              </span>
            </div>
            <div className="space-y-2.5">
              {activeRun.category_breakdown.map((cat) => {
                const total = cat.pass_count + cat.fail_count;
                const pct = total > 0 ? Math.round((cat.pass_count / total) * 100) : 100;
                return (
                  <div key={cat.category} className="space-y-1">
                    <div className="flex items-center justify-between font-sans text-[11px]">
                      <span className="text-text-primary">{`Suite · ${cat.category}`}</span>
                      <span className={cat.fail_count > 0 ? 'text-status-error' : 'text-status-ok'}>
                        {`${cat.pass_count} pass · ${cat.fail_count} fail (${pct}%)`}
                      </span>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-bg-elevated">
                      <div
                        className={`h-full transition-[width] duration-200 ${
                          cat.fail_count > 0 ? 'bg-status-error' : 'bg-status-ok'
                        }`}
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          <div className="vox-recessed-tablet rounded-[10px] p-3 font-sans text-xs">
            <div className="vox-roman-accent font-display text-[11px] font-bold tracking-widest uppercase">
              Run Summary
            </div>
            <p className="mt-1 text-text-secondary">
              {correlatedRegressions.length > 0
                ? `${correlatedRegressions.length} commit-range regression flag(s) correlated with this run.`
                : 'Zero commit-range regressions correlated with this evaluation run.'}
            </p>
            <div data-terminal-well="true" data-terminal-mono="true" className="vox-terminal-well mt-2 px-3 py-2 text-[11px]">
              <code>$ vox harness eval --live</code>
            </div>
          </div>
        </div>
      ) : (
        <div className="rounded-xl border border-dashed border-border-subtle p-4 text-center font-sans text-xs text-text-muted">
          No evaluation runs match the active filter criteria.
        </div>
      )}
    </BentoScrollRegion>
  );

  return (
    <section
      className="flex min-h-0 w-full min-w-0 flex-1 flex-col gap-2.5 p-3"
      aria-label="Harness Health and Static Audit Gatehouse"
    >
      <BentoCard span="full" className="vox-recessed-tablet flex flex-col gap-2 rounded-[12px] p-2.5">
        <HarnessHealthVuvDeck
          domain_tag={vuvText('vuv_harness_health_domain_tag', 'WORKSPACE · QUALITY & AUDITS')}
          title={vuvText('vuv_harness_health_title', 'Quality Checks, Audits & Learning')}
          subtitle={vuvText('vuv_harness_health_subtitle', 'Run automated evaluations, static code audits, CI checks, and session learning.')}
          wax_seal={
            regCount > 0
              ? 'REGRESSIONS'
              : totalFail === 0
                ? 'ALL PASSING'
                : 'CHECK RUNS'
          }
          runs_label={vuvText('vuv_harness_health_runs_label', 'Runs')}
          runs_purpose={vuvText('vuv_harness_health_runs_purpose', 'Recorded evaluation runs')}
          runs_hint={vuvText('vuv_harness_health_runs_hint', 'Toggle harness evaluation filter')}
          runs_value={`${runs.length}`}
          runs_ratio={totalAssertions > 0 ? totalPass / totalAssertions : 0}
          runs_active={runFilter === 'passing'}
          reg_label={vuvText('vuv_harness_health_reg_label', 'Regressions')}
          reg_purpose={vuvText('vuv_harness_health_reg_purpose', 'Active commit-range regression flags')}
          reg_hint={vuvText('vuv_harness_health_reg_hint', 'Inspect regression flags and static audit probes')}
          reg_value={`${regCount}`}
          reg_ratio={regCount > 0 ? Math.min(1, regCount / Math.max(1, runs.length)) : 0}
          reg_tone={regCount === 0 ? 'emerald' : 'crimson'}
          reg_active={runFilter === 'failing'}
          cli_aria_label={vuvText('vuv_harness_health_cli_aria_label', 'Harness evaluation CLI command')}
          cli_command="$ vox harness eval --live"
          on_toggle_runs={() => setRunFilter((f) => (f === 'passing' ? 'all' : 'passing'))}
          on_toggle_regressions={() => setRunFilter((f) => (f === 'failing' ? 'all' : 'failing'))}
        />
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="font-display text-[11px] tracking-wider text-text-muted uppercase">Evaluation Mode</span>
          {gateModeTabs}
        </div>
      </BentoCard>

      {queryErrorBanner}

      {regressions && regressions.length > 0 && gateMode === 'eval' && (
        <div className="space-y-2" role="alert">
          {regressions.map((r) => (
            <div key={`${r.kind}-${r.previous_run_id}-${r.current_run_id}`} data-slot="bento-card" className="rounded-lg border border-status-error/40 bg-bg-elevated p-2.5 text-xs">
              <p className="font-medium text-status-error">Regression detected ({r.kind === 'CategoryFlip' ? 'Suite Pass-Rate Flip' : r.kind}): {r.detail}</p>
              <p className="mt-1 font-sans text-[11px] text-text-muted">{r.previous_git_sha}..{r.current_git_sha}</p>
              {r.flipped_task_ids.length > 0 && (
                <p className="mt-1 font-sans text-[11px] text-status-error">Flipped tasks: {r.flipped_task_ids.join(', ')}</p>
              )}
              {r.changed_files.length > 0 && (
                <ul className="mt-1 space-y-0.5 font-sans text-[11px] text-text-muted">
                  {r.changed_files.map((f) => <li key={f}>{f}</li>)}
                </ul>
              )}
            </div>
          ))}
        </div>
      )}

      {gateMode === 'audits' ? (
        auditsPanel
      ) : gateMode === 'learner' ? (
        learnerPanel
      ) : (
        <MasterDetailWorkbench
          storageKey="vox.layout.harness-health.v4"
          detailTitle="Run Assertion Inspector"
          detailDescription="Selected evaluation run spoke assertions, pass/fail breakdown, and regression correlation."
          hasActiveDetail={activeRun !== null}
          defaultMasterPct={58}
          master={masterPane}
          detail={detailPane}
        />
      )}
    </section>
  );
}
