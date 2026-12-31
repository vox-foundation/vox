import React, { useEffect, useState, useCallback } from 'react';
import { Glass } from '../../ui/Glass';
import { EmptyState } from '../../ui/EmptyState';
import { FeedbackCard } from './FeedbackCard';
import { classifyApprovalRisk, isTaskReviewApproval } from '../Approvals/ApprovalsInspectorPane';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { feedbackList, feedbackResolve, getTaskDiff, listenFeedbackChanged, type FeedbackRow } from '../../../transport';
import { useLabel } from '../../../hooks/useLanguage';
import type { Toast } from '../../../types/tauri';
import { useIsEmbeddedSurface } from '../../dashboard/EmbeddedSurfaceContext';
import type { AttentionInbox } from '../../../hooks/useAttentionInbox';
import { RomanTooltip, RomanMedallion } from '../../ui/RomanTooltip';
import { BentoCard, BentoGrid, BentoScrollRegion } from '../../ui/BentoGrid';
import { RomanSurfaceHeader } from '../../ui/RomanSurfaceHeader';
import { Icon } from '../../ui/Icons';

interface Props {
  onOpenContext: (id: string) => void;
  pushToast: (toast: Toast) => void;
  /** When provided, this surface sources its data from the shared inbox
   *  instead of self-fetching (App owns polling). See Task 6. */
  attention?: AttentionInbox;
  condensed?: boolean;
}

const NO_DIFF_MESSAGE = '(No uncommitted working-tree diff available)';

export function NeedsYouSurface({ onOpenContext, pushToast, attention, condensed }: Props) {
  const embedded = useIsEmbeddedSurface();
  const [needsYou, setNeedsYou] = useState<FeedbackRow[]>([]);
  const [withheld, setWithheld] = useState<FeedbackRow[]>([]);
  const [loading, setLoading] = useState(!attention);
  const [error, setError] = useState<string | null>(null);
  const [diffByApproval, setDiffByApproval] = useState<Record<string, string | null>>({});
  const [selectedLane, setSelectedLane] = useState<'approvals' | 'questions' | 'withheld'>('approvals');
  const [laneFilter, setLaneFilter] = useState<'all' | 'approvals' | 'questions' | 'withheld'>('all');

  const refresh = useCallback(async () => {
    try {
      const data = await feedbackList();
      setNeedsYou(data.needsYou);
      setWithheld(data.withheld);
      setError(null);
    } catch (e: any) {
      setError(sanitizeErrorForToast(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    // Shared-inbox mode: App already owns polling via useAttentionInbox.
    // Skip the self-fetch effect entirely.
    if (attention) return;

    refresh();
    // Embedded mini-render: one initial fetch only — no repeating poll and no
    // pushed feedback-changed subscription.
    if (embedded) return;
    let disposed = false;
    let unlisten: (() => void) | null = null;
    listenFeedbackChanged(() => {
      refresh();
    })
      .then((un) => {
        // Unmount may win the race against the async subscription resolving.
        if (disposed) un();
        else unlisten = un;
      })
      .catch(() => { /* event bridge unavailable (bare browser/tests) — poll still runs */ });

    const timer = setInterval(refresh, 5000);

    return () => {
      disposed = true;
      if (unlisten) unlisten();
      clearInterval(timer);
    };
  }, [refresh, embedded, attention]);

  const approvals = attention?.approvals ?? [];
  const effectiveNeedsYou = attention ? attention.needsYou : needsYou;
  const effectiveWithheld = attention ? attention.withheld : withheld;

  const handleResolve = async (id: string, action: Record<string, any>) => {
    try {
      if (attention) {
        await attention.resolveFeedback(id, action);
      } else {
        await feedbackResolve(id, action);
        refresh();
      }
      pushToast({ tone: 'ok', title: `Feedback ${id} resolved`, cause: 'backend-ok' });
    } catch (e: any) {
      pushToast({ tone: 'warn', title: 'Failed to resolve feedback', body: sanitizeErrorForToast(e), cause: 'backend-error' });
    }
  };

  const handleResolveApproval = async (approvalId: string, summary: string, outcome: 'approved' | 'rejected') => {
    if (!attention) return;
    try {
      await attention.resolveApproval(approvalId, outcome);
      pushToast({
        tone: outcome === 'approved' ? 'ok' : 'warn',
        title: outcome === 'approved' ? 'Approved' : 'Rejected',
        body: summary,
        cause: 'backend-ok',
      });
    } catch (e: any) {
      pushToast({ tone: 'warn', title: 'Resolve failed', body: sanitizeErrorForToast(e), cause: 'backend-error' });
    }
  };

  const handleInspectApprovalDiff = async (approvalId: string) => {
    if (diffByApproval[approvalId] != null) {
      setDiffByApproval((prev) => ({ ...prev, [approvalId]: null }));
      return;
    }
    try {
      const raw = await getTaskDiff();
      const text =
        typeof raw === 'string' && raw.trim().length > 0
          ? `# Shared working-tree diff (not task-scoped)\n${raw}`
          : NO_DIFF_MESSAGE;
      setDiffByApproval((prev) => ({ ...prev, [approvalId]: text }));
    } catch (e: unknown) {
      setDiffByApproval((prev) => ({
        ...prev,
        [approvalId]: `${NO_DIFF_MESSAGE}: ${sanitizeErrorForToast(e)}`,
      }));
    }
  };

  const needsYouTitle = useLabel('needs-you');

  if (condensed) {
    const total = effectiveNeedsYou.length + effectiveWithheld.length + approvals.length;
    return (
      <div className="p-2 text-[11px] text-text-muted">
        <div className="mb-1 text-xs font-semibold uppercase tracking-wider text-text-primary">{needsYouTitle}</div>
        {loading ? <div className="animate-pulse">Loading…</div> : <div>{total} {total === 1 ? 'needs' : 'need'} attention</div>}
      </div>
    );
  }

  if (loading && effectiveNeedsYou.length === 0 && effectiveWithheld.length === 0 && approvals.length === 0) {
    return (
      <div className="flex h-full items-center justify-center p-6 text-text-muted text-xs">
        Loading...
      </div>
    );
  }

  if (error && effectiveNeedsYou.length === 0 && effectiveWithheld.length === 0 && approvals.length === 0) {
    return (
      <div className="p-6">
        <EmptyState variant="error" title="Error loading feedback" description={error} />
      </div>
    );
  }

  const lowRiskApprovals = approvals.filter(
    (a) =>
      !isTaskReviewApproval(a.approval_id, a.tool) &&
      !a.summary.startsWith('[floor:') &&
      classifyApprovalRisk(a.tool, a.approval_id) === 'read_only',
  );
  const doubtItems = effectiveNeedsYou.filter((i) => i.kind === 'doubt');
  const openAttentionTotal = approvals.length + effectiveNeedsYou.length;
  const totalFeedbackItems = openAttentionTotal + effectiveWithheld.length;
  const withheldShare = totalFeedbackItems > 0 ? effectiveWithheld.length / totalFeedbackItems : 0;
  const degradedSources = attention?.degraded ?? [];
  const blockedTasksCount = attention?.blockedTasksCount ?? 0;
  const liveLaneNodes = [
    {
      id: 'approvals' as const,
      role: 'Tool & Review Approvals',
      count: approvals.length,
      detail: `${approvals.filter((a) => a.approval_id.startsWith('REV-')).length} review gate(s)`,
      status: approvals.length > 0 ? 'Pending HITL' : 'Clear',
      tone:
        approvals.length > 0
          ? 'text-[#785312] border-[#C59B27]/55 bg-[#D4AF37]/15 font-semibold'
          : 'text-[#14532D] border-[#1B6B3A]/45 bg-[#1B6B3A]/12 font-semibold',
    },
    {
      id: 'questions' as const,
      role: 'Needs You Clarifications & Doubts',
      count: effectiveNeedsYou.length,
      detail: `${effectiveNeedsYou.filter((i) => i.kind === 'doubt').length} doubt(s)`,
      status: effectiveNeedsYou.length > 0 ? 'Awaiting Input' : 'Clear',
      tone:
        effectiveNeedsYou.length > 0
          ? 'text-[#6B4C12] border-[#B38728]/55 bg-[#F3E5AB]/30 font-semibold'
          : 'text-[#14532D] border-[#1B6B3A]/45 bg-[#1B6B3A]/12 font-semibold',
    },
    {
      id: 'withheld' as const,
      role: 'Auto-Steered (Withheld Digest)',
      count: effectiveWithheld.length,
      detail: `${Math.round(withheldShare * 100)}% of total items`,
      status: effectiveWithheld.length > 0 ? 'Teach Calibrator' : 'None',
      tone: 'text-[#14532D] border-[#1B6B3A]/45 bg-[#1B6B3A]/12 font-semibold',
    },
  ];
  const selectedLaneSummary =
    liveLaneNodes.find((n) => n.id === selectedLane) ?? liveLaneNodes[0];
  const liveTelemetryRows = [
    ...effectiveNeedsYou.map((item) => ({
      id: item.feedbackId,
      surface: 'needs_you',
      channel: item.channel ?? item.kind,
      gain: `${item.infoGainBits.toFixed(2)} bits`,
      gate: item.kind === 'doubt' ? 'Doubt' : 'Needs You',
      tone: 'border-[#C59B27]/55 bg-[#D4AF37]/15 text-[#785312] font-semibold',
    })),
    ...effectiveWithheld.map((item) => ({
      id: item.feedbackId,
      surface: 'withheld',
      channel: item.channel ?? item.kind,
      gain: `${item.infoGainBits.toFixed(2)} bits`,
      gate: item.autoSteered ? 'Auto-Steered' : 'Withheld',
      tone: 'border-[#1B6B3A]/45 bg-[#1B6B3A]/12 text-[#14532D] font-semibold',
    })),
  ];

  return (
    <div className="@container/surface flex h-full min-h-0 min-w-0 flex-col overflow-hidden bg-bg-base">
      {embedded ? (
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#D4AF37]/30 bg-bg-surface px-4 py-2.5">
          <div className="flex items-center gap-2.5">
            <RomanMedallion active size="sm" {...({ icon: 'brazierTorch', tone: 'gold' } as any)}>
              <Icon.brazierTorch className="size-3.5 text-text-primary" aria-hidden="true" />
            </RomanMedallion>
            <h2 className="font-display text-sm font-semibold tracking-wider uppercase text-text-primary">{needsYouTitle}</h2>
            <span className="rounded-full border border-brass/35 bg-brass/10 px-2 py-0.5 font-mono text-[10px] text-brass">
              {openAttentionTotal} open
            </span>
          </div>
        </div>
      ) : (
        <div className="px-4 pt-3">
          <RomanSurfaceHeader
            domainTag="ATTENTION · ORACLE GATE"
            title={needsYouTitle}
            subtitle="Synchronized operator approvals, high-information clarifications, and live attention gate flow"
            waxSealBadge={openAttentionTotal > 0 ? `${openAttentionTotal} OPEN` : 'CLEAR'}
            icon={<Icon.brazierTorch className="size-5 text-[#F3E5AB]" aria-hidden="true" />}
            gauges={[
              {
                label: 'Attention',
                valueText: `${openAttentionTotal} open`,
                ratio: totalFeedbackItems > 0 ? openAttentionTotal / totalFeedbackItems : 0,
                tone: openAttentionTotal > 0 ? 'gold' : 'emerald',
                purpose: 'Open tool approvals and high-information-gain questions awaiting operator input',
                actionHint:
                  laneFilter === 'approvals' || laneFilter === 'questions'
                    ? 'Click to show all attention lanes'
                    : 'Click to isolate active operator items',
                active: laneFilter === 'approvals' || laneFilter === 'questions',
                onClick: () =>
                  setLaneFilter((prev) =>
                    prev === 'all' ? (approvals.length > 0 ? 'approvals' : 'questions') : 'all',
                  ),
              },
              {
                label: 'Auto-Gated',
                valueText:
                  totalFeedbackItems > 0
                    ? `${Math.round(withheldShare * 100)}% (${effectiveWithheld.length})`
                    : '0 withheld',
                ratio: withheldShare,
                tone: 'emerald',
                purpose: 'Share of low-entropy doubts autonomously gated without interrupting focus',
                actionHint:
                  laneFilter === 'withheld'
                    ? 'Click to restore full attention stream'
                    : 'Click to expand policy-withheld items',
                active: laneFilter === 'withheld',
                onClick: () =>
                  setLaneFilter((prev) => (prev === 'withheld' ? 'all' : 'withheld')),
              },
            ]}
          />
        </div>
      )}

      <BentoScrollRegion ariaLabel="Needs You workspace" className="flex-1 p-4 space-y-4">
        {!embedded && (
          <div
            data-testid="needs-you-kpi-strip"
            className="grid grid-cols-1 gap-2.5 @xs/surface:grid-cols-2 @3xl/surface:grid-cols-4"
          >
            {[
              {
                id: 'open-attention',
                label: 'Open Attention',
                value: `${openAttentionTotal} open`,
                badge: `${approvals.length} approvals · ${effectiveNeedsYou.length} questions`,
                badgeTone:
                  openAttentionTotal > 0
                    ? 'text-[#785312] border-[#C59B27]/55 bg-[#D4AF37]/15 font-semibold'
                    : 'text-[#14532D] border-[#1B6B3A]/40 bg-[#1B6B3A]/12 font-semibold',
              },
              {
                id: 'auto-steered',
                label: 'Auto-Steered (Withheld)',
                value: `${effectiveWithheld.length} suppressed`,
                badge: `${Math.round(withheldShare * 100)}% focus saved`,
                badgeTone: 'text-[#14532D] border-[#1B6B3A]/40 bg-[#1B6B3A]/12 font-semibold',
              },
              {
                id: 'blocked-tasks',
                label: 'Blocked Tasks',
                value: `${blockedTasksCount} parked`,
                badge: blockedTasksCount > 0 ? 'Gated' : 'Clear',
                badgeTone:
                  blockedTasksCount > 0
                    ? 'text-[#6B4C12] border-[#B38728]/50 bg-[#F3E5AB]/30 font-semibold'
                    : 'text-[#14532D] border-[#1B6B3A]/40 bg-[#1B6B3A]/12 font-semibold',
              },
              {
                id: 'inbox-health',
                label: 'Inbox Health',
                value: degradedSources.length > 0 ? `${degradedSources.length} degraded` : 'Synchronized',
                badge: degradedSources.length > 0 ? degradedSources.join(', ') : 'Live',
                badgeTone:
                  degradedSources.length > 0
                    ? 'text-rose-700 border-rose-500/40 bg-rose-500/10 font-semibold'
                    : 'text-[#14532D] border-[#1B6B3A]/40 bg-[#1B6B3A]/12 font-semibold',
              },
            ].map((kpi) => (
              <div
                key={kpi.id}
                className="flex flex-col justify-between rounded-xl border border-[#C59B27]/55 bg-bg-surface px-3 py-2.5 shadow-sm"
              >
                <div className="flex items-center justify-between gap-1.5">
                  <span className="font-display text-[10px] font-bold uppercase tracking-wider text-text-secondary">
                    {kpi.label}
                  </span>
                  <span className={`rounded border px-1.5 py-0.5 font-mono text-[9px] ${kpi.badgeTone}`}>
                    {kpi.badge}
                  </span>
                </div>
                <div className="mt-1 flex items-baseline justify-between gap-2">
                  <span className="font-display text-base font-bold text-text-primary">
                    {kpi.value}
                  </span>
                </div>
              </div>
            ))}
          </div>
        )}

        <BentoGrid preset="balanced" className="items-start">
          {(laneFilter === 'all' || laneFilter === 'approvals') && (
            <BentoCard as="section" className="gap-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="ds-section-head">Approvals</h3>
                {lowRiskApprovals.length > 0 ? (
                  <RomanTooltip
                    title="Bulk Approve Low-Risk Actions"
                    purpose="Immediately authorizes only read-only, non-floored, non-review tool calls to proceed without individual confirmation."
                    actionHint="Authorize qualifying read-only pending approvals"
                  >
                    <button
                      type="button"
                      data-testid="needs-you-bulk-approve-low-risk"
                      onClick={async () => {
                        for (const a of lowRiskApprovals) {
                          await handleResolveApproval(a.approval_id, a.summary, 'approved');
                        }
                      }}
                      className="rounded-md border border-[#D4AF37]/50 bg-bg-elevated px-2.5 py-1 font-mono text-[10px] font-semibold uppercase tracking-wider text-text-primary hover:border-[#D4AF37] hover:bg-[#D4AF37]/15"
                    >
                      {`Bulk approve low-risk (${lowRiskApprovals.length})`}
                    </button>
                  </RomanTooltip>
                ) : (
                  <span className="font-mono text-[10px] text-text-muted">{`${approvals.length} pending`}</span>
                )}
              </div>
              <BentoScrollRegion ariaLabel="Pending approvals lane" className="max-h-96 pr-1">
                {approvals.length === 0 ? (
                  <div className="rounded-lg border border-border-subtle bg-overlay-subtle px-3 py-5 text-center font-mono text-[11px] text-text-muted">
                    No pending tool approvals.
                  </div>
                ) : (
                  <ul role="list" className="flex flex-col gap-2.5">
                    {approvals.map((a) => (
                      <li
                        key={a.approval_id}
                        className="flex flex-col gap-2 rounded-xl border border-brass/35 bg-bg-surface/90 p-3 shadow-sm"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div className="flex items-center gap-2 min-w-0">
                            <span className="rounded border border-amber-500/40 bg-amber-500/15 px-1.5 py-0.5 font-mono text-[9px] font-semibold uppercase tracking-wider text-amber-700">
                              Pending Approval
                            </span>
                            <div className="font-mono text-[11px] font-semibold text-text-primary truncate">
                              {a.tool}
                            </div>
                          </div>
                          <span className="font-mono text-[10px] text-text-muted">gate · oversight</span>
                        </div>
                        <div className="rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1.5 font-mono text-[11px] text-text-primary truncate">
                          {a.summary}
                        </div>
                        <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5">
                          <RomanTooltip
                            title="Approve Tool Execution"
                            purpose="Permits the agent to execute this specific command or tool call and proceed with its plan."
                            actionHint="Grant execution authorization"
                          >
                            <button
                              type="button"
                              aria-label={`Approve ${a.summary}`}
                              onClick={() => handleResolveApproval(a.approval_id, a.summary, 'approved')}
                              className="rounded-md border border-amber-400 bg-amber-400 px-3 py-1 font-mono text-[10px] font-bold uppercase tracking-wider text-zinc-950 shadow-[0_0_12px_rgba(251,191,36,0.3)] hover:bg-amber-300"
                            >
                              Approve
                            </button>
                          </RomanTooltip>
                          <div
                            role="group"
                            aria-label="Secondary approval actions"
                            className="inline-flex items-center gap-1.5 rounded-md border border-border-subtle bg-overlay-subtle/60 p-0.5"
                          >
                            <RomanTooltip
                              title="Reject Tool Execution"
                              purpose="Denies execution of this tool call, returning an authorization error back to the agent so it re-plans."
                              actionHint="Halt this command and request an alternate plan"
                            >
                              <button
                                type="button"
                                aria-label={`Reject ${a.summary}`}
                                onClick={() => handleResolveApproval(a.approval_id, a.summary, 'rejected')}
                                className="rounded px-2 py-0.5 font-mono text-[10px] font-semibold uppercase tracking-wider text-rose-700 hover:bg-rose-500/15"
                              >
                                Reject
                              </button>
                            </RomanTooltip>
                            <button
                              type="button"
                              data-testid={`needs-you-inspect-diff-${a.approval_id}`}
                              onClick={() => void handleInspectApprovalDiff(a.approval_id)}
                              className="rounded px-2 py-0.5 font-mono text-[10px] text-text-secondary hover:bg-bg-elevated hover:text-brass"
                            >
                              {diffByApproval[a.approval_id] != null ? 'Hide Diff' : 'Inspect Diff'}
                            </button>
                          </div>
                        </div>
                        {diffByApproval[a.approval_id] != null && (
                          <pre
                            role="region"
                            aria-label={`Approval diff ${a.approval_id}`}
                            tabIndex={0}
                            data-testid={`needs-you-diff-preview-${a.approval_id}`}
                            className="mt-1 max-h-32 overflow-x-auto rounded-md border border-border-subtle bg-bg-elevated p-2 font-mono text-[10px] leading-relaxed text-emerald-700"
                          >
                            {diffByApproval[a.approval_id]}
                          </pre>
                        )}
                      </li>
                    ))}
                  </ul>
                )}
              </BentoScrollRegion>
            </BentoCard>
          )}

          {(laneFilter === 'all' || laneFilter === 'questions') && (
            <BentoCard as="section" className="gap-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="ds-section-head">Questions &amp; doubts</h3>
                <span className="font-mono text-[10px] text-text-muted">{effectiveNeedsYou.length} active</span>
              </div>
              <BentoScrollRegion ariaLabel="Questions and doubts lane" className="max-h-96 pr-1">
                {effectiveNeedsYou.length === 0 ? (
                  <EmptyState
                    variant="no-data"
                    title="Nothing needs you"
                    description="The agent is proceeding autonomously. Check back when questions or doubts arise."
                  />
                ) : (
                  <div className="space-y-2">
                    {effectiveNeedsYou.map((item) => (
                      <FeedbackCard
                        key={item.feedbackId}
                        row={item}
                        onResolve={handleResolve}
                        onOpenContext={onOpenContext}
                      />
                    ))}
                  </div>
                )}
              </BentoScrollRegion>
            </BentoCard>
          )}

          {(laneFilter === 'all' || laneFilter === 'withheld') && (
            <BentoCard as="section" className="gap-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="ds-section-head">Withheld by policy ({effectiveWithheld.length})</h3>
                <span className="font-mono text-[10px] text-text-muted">Auto-Steered &amp; Withheld Digest (Teach Calibrator)</span>
              </div>
              <BentoScrollRegion ariaLabel="Withheld by policy lane" className="max-h-96 pr-1">
                {effectiveWithheld.length === 0 ? (
                  <div className="rounded-lg border border-border-subtle bg-overlay-subtle px-3 py-5 text-center font-mono text-[11px] text-text-muted">
                    No low-entropy items withheld by policy.
                  </div>
                ) : (
                  <div className="space-y-2">
                    {effectiveWithheld.map((item) => (
                      <FeedbackCard
                        key={item.feedbackId}
                        row={item}
                        onResolve={handleResolve}
                        onOpenContext={onOpenContext}
                      />
                    ))}
                  </div>
                )}
              </BentoScrollRegion>
            </BentoCard>
          )}
        </BentoGrid>

        {!embedded && (
          <BentoGrid preset="hero" className="items-stretch">
            <div
              data-testid="needs-you-live-dag"
              className="flex min-w-0 flex-col justify-between rounded-xl border border-[#D4AF37]/30 bg-bg-surface p-3.5 shadow-[inset_0_1px_0_rgba(243,229,171,0.1)] @3xl/surface:col-span-6"
            >
              <div>
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#D4AF37]/25 pb-2">
                  <div className="flex items-center gap-2 min-w-0">
                    <RomanMedallion active size="sm" {...({ icon: 'astrolabeRadar', tone: 'gold' } as any)}>
                      <Icon.astrolabeRadar className="size-3.5 text-text-primary" aria-hidden="true" />
                    </RomanMedallion>
                    <div className="min-w-0">
                      <h3 className="font-display text-xs font-semibold uppercase tracking-wider text-text-primary">
                        Attention Gate Flow
                      </h3>
                      <p className="text-[10px] text-text-secondary">
                        Live counts across approvals, Needs You escalations, and auto-steered suppressions
                      </p>
                    </div>
                  </div>
                  <span className="inline-flex items-center gap-1.5 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2 py-0.5 font-mono text-[9px] text-emerald-700">
                    <span>{`${totalFeedbackItems} tracked`}</span>
                  </span>
                </div>

                <div className="mt-3 space-y-2">
                  {liveLaneNodes.map((node) => (
                    <button
                      key={node.id}
                      type="button"
                      data-testid={`needs-you-dag-node-${node.id}`}
                      onClick={() => {
                        setSelectedLane(node.id);
                        setLaneFilter(node.id);
                      }}
                      className={`flex w-full flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 text-left transition-colors ${
                        selectedLane === node.id
                          ? 'border-brass/55 bg-brass/10'
                          : 'border-border-subtle bg-overlay-subtle hover:border-white/20'
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="font-mono text-[11px] font-semibold text-text-primary">
                            {node.role}
                          </span>
                          <span className={`rounded border px-1.5 py-0.5 font-mono text-[9px] ${node.tone}`}>
                            {node.status}
                          </span>
                        </div>
                        <div className="mt-0.5 font-mono text-[10px] text-text-muted truncate">
                          {node.detail}
                        </div>
                      </div>
                      <span className="font-mono text-[12px] font-semibold text-brass">{node.count}</span>
                    </button>
                  ))}
                </div>
              </div>

              <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border-subtle bg-bg-elevated px-3 py-2 font-mono text-[10px] text-text-secondary">
                <span>
                  Selected: <strong className="text-brass">{selectedLaneSummary.role}</strong>
                </span>
                <span>{`${selectedLaneSummary.count} items · ${selectedLaneSummary.status}`}</span>
              </div>
            </div>

            <div
              data-testid="needs-you-route-telemetry-table"
              className="flex min-w-0 flex-col rounded-xl border border-border-subtle bg-bg-surface/85 p-3.5 @3xl/surface:col-span-6"
            >
              <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
                <span className="font-display text-xs font-semibold uppercase tracking-wider text-text-primary">
                  Calibrator Feedback Stream
                </span>
                <span className="font-mono text-[10px] text-text-muted">{`${liveTelemetryRows.length} live item(s)`}</span>
              </div>
              <BentoScrollRegion ariaLabel="Calibrator feedback stream" className="flex-1">
                {liveTelemetryRows.length === 0 ? (
                  <div className="rounded-lg border border-border-subtle bg-overlay-subtle px-3 py-5 text-center font-mono text-[11px] text-text-muted">
                    No active or withheld feedback items recorded yet.
                  </div>
                ) : (
                  <table className="w-full min-w-[28rem] text-left font-mono text-[11px] tabular-nums">
                    <thead>
                      <tr className="border-b border-border-subtle text-[10px] uppercase tracking-wider text-text-muted">
                        <th className="py-1.5 pl-2.5 pr-3">Feedback ID</th>
                        <th className="py-1.5 pr-3">Channel</th>
                        <th className="py-1.5 pr-3">Info Gain</th>
                        <th className="py-1.5 pr-2.5 text-right">Surface</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border-subtle text-text-secondary">
                      {liveTelemetryRows.map((r) => (
                        <tr key={r.id}>
                          <td className="py-2 pl-2.5 pr-3 text-text-muted">{r.id}</td>
                          <td className="py-2 pr-3 text-brass">{r.channel}</td>
                          <td className="py-2 pr-3">{r.gain}</td>
                          <td className="py-2 pr-2.5 text-right">
                            <span className={`rounded border px-1.5 py-0.5 text-[9px] ${r.tone}`}>{r.gate}</span>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </BentoScrollRegion>
            </div>
          </BentoGrid>
        )}

        <BentoGrid
          preset="balanced"
          data-testid="needs-you-attention-deck"
          className="pt-1"
        >
          <div className="rounded-xl border border-[#D4AF37]/30 bg-bg-surface p-3.5 shadow-sm">
            <div className="flex items-center justify-between">
              <span className="font-display text-[10px] tracking-widest text-brass uppercase">Entropy Gate</span>
              <span className="rounded border border-[#D4AF37]/30 bg-[#D4AF37]/10 px-1.5 py-0.5 font-mono text-[9px] text-text-primary">
                Info Gain
              </span>
            </div>
            <p className="mt-1.5 text-[11px] leading-relaxed text-text-secondary">
              Questions below the information-gain threshold are withheld and resolved autonomously to preserve operator focus.
            </p>
          </div>
          <div className="rounded-xl border border-[#D4AF37]/30 bg-bg-surface p-3.5 shadow-sm">
            <div className="flex items-center justify-between">
              <span className="font-display text-[10px] tracking-widest text-brass uppercase">Doubt Escalation</span>
              <span className="rounded border border-[#D4AF37]/30 bg-[#D4AF37]/10 px-1.5 py-0.5 font-mono text-[9px] text-text-primary">
                {doubtItems.length} active
              </span>
            </div>
            <p className="mt-1.5 text-[11px] leading-relaxed text-text-secondary">
              Agents surface high-impact doubts when verification oracles conflict, allowing one-click <code className="text-text-primary">Overrule</code> or <code className="text-text-primary">Let it verify</code>.
            </p>
            <div className="mt-2.5 flex flex-wrap items-center gap-2 pt-1 border-t border-[#D4AF37]/20">
              <RomanTooltip
                title="Overrule Active Doubt"
                purpose="Bypasses conflicting verification oracles and commands the agent to commit its change and proceed."
                actionHint="Force continuation despite oracle doubts"
              >
                <button
                  type="button"
                  aria-label="Overrule doubt"
                  disabled={doubtItems.length === 0}
                  onClick={() => {
                    const doubtItem = doubtItems[0];
                    if (doubtItem) handleResolve(doubtItem.feedbackId, { action: 'overrule' });
                  }}
                  className="rounded border border-emerald-400/35 bg-emerald-400/10 px-2.5 py-1 font-mono text-[10px] font-semibold uppercase tracking-wider text-emerald-700 hover:bg-emerald-400/20 disabled:opacity-50"
                >
                  Overrule
                </button>
              </RomanTooltip>
              <RomanTooltip
                title="Let Agent Verify"
                purpose="Directs the agent to perform secondary tests and deeper oracle verification before taking action."
                actionHint="Instruct agent to gather deeper verification evidence"
              >
                <button
                  type="button"
                  aria-label="Let it verify"
                  disabled={doubtItems.length === 0}
                  onClick={() => {
                    const doubtItem = doubtItems[0];
                    if (doubtItem) handleResolve(doubtItem.feedbackId, { action: 'let_verify' });
                  }}
                  className="rounded border border-[#D4AF37]/30 bg-bg-elevated px-2.5 py-1 font-mono text-[10px] font-semibold uppercase tracking-wider text-text-secondary hover:border-[#D4AF37]/50 hover:text-text-primary disabled:opacity-50"
                >
                  Let it verify
                </button>
              </RomanTooltip>
            </div>
          </div>
          <div className="rounded-xl border border-[#D4AF37]/30 bg-bg-surface p-3.5 shadow-sm">
            <div className="flex items-center justify-between">
              <span className="font-display text-[10px] tracking-widest text-text-primary uppercase">Shared Inbox</span>
              <span className="font-mono text-[10px] text-emerald-700">
                {approvals.length + effectiveNeedsYou.length} open
              </span>
            </div>
            <p className="mt-1.5 text-[11px] leading-relaxed text-text-secondary">
              Unifies tool approvals, blocking clarifications, and skill proposals in one synchronized attention stream.
            </p>
          </div>
        </BentoGrid>
      </BentoScrollRegion>
    </div>
  );
}
