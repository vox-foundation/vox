import React from 'react';
import { Popover as PopoverPrimitive } from 'radix-ui';
import type {
  ChatTurnProvenanceDto,
  ProvenanceCandidateScoreDto,
  ProvenanceFallbackHopDto,
  TurnEventDto,
} from '../../../types/dashboard';
import { isSafeEndpointLabel, modeLabel, modeObjective } from '../../../lib/turnEvents';
import { Icon } from '../../ui/Icons';

export interface ResolvedTurnProvenance {
  tierKey: 'local' | 'mesh' | 'free_cloud' | 'paid_cloud' | 'bootstrap' | 'legacy';
  tierLabel: string;
  modelLabel: string;
  provider: string | null;
  endpointLabel: string | null;
  viaGateway: string | null;
  resolvedFrom: string | null;
  selectionSource: string;
  reason: string;
  mode: string | null;
  objective: string | null;
  topCandidates: ProvenanceCandidateScoreDto[];
  fallbackHops: ProvenanceFallbackHopDto[];
  repairedByModel: string | null;
  ttftMs: number | null;
  tpotMs: number | null;
  latencyMs: number | null;
  tokensIn: number | null;
  tokensOut: number | null;
  costUsd: number | null;
  cacheReadTokens?: number | null;
  retrievalMs?: number | null;
  inferenceMs?: number | null;
  toolsMs?: number | null;
  projectId?: string | null;
  repositoryId?: string | null;
}

const nonEmpty = (v: unknown): string | null =>
  typeof v === 'string' && v.trim().length > 0 ? v.trim() : null;
const finiteNonNeg = (v: unknown): number | null =>
  typeof v === 'number' && Number.isFinite(v) && v >= 0 ? v : null;
const finitePos = (v: unknown): number | null =>
  typeof v === 'number' && Number.isFinite(v) && v > 0 ? v : null;

export function resolveTurnProvenance(input: {
  provenance?: ChatTurnProvenanceDto | null;
  events?: TurnEventDto[];
  modelId?: string;
  selectionReason?: string;
  latencyMs?: number;
}): ResolvedTurnProvenance {
  const routing = [...(input.events ?? [])].reverse().find((e) => e?.kind === 'routing_decision');
  const prov = input.provenance ?? undefined;
  const provRec = prov as Record<string, unknown> | undefined;
  const resolvedFrom = nonEmpty(prov?.resolved_from) ?? nonEmpty(routing?.resolved_from);
  const modelLabel =
    nonEmpty(provRec?.resolved_id) ??
    nonEmpty(provRec?.model_id) ??
    (resolvedFrom === 'bootstrap'
      ? nonEmpty(routing?.family) ?? nonEmpty(routing?.resolved_id)
      : nonEmpty(routing?.resolved_id)) ??
    nonEmpty(input.modelId) ??
    'unrecorded';
  const provider = nonEmpty(prov?.provider) ?? nonEmpty(routing?.provider);
  const rawTier = nonEmpty(prov?.tier) ?? nonEmpty(routing?.tier);
  const p = provider?.toLowerCase() ?? '';
  const m = modelLabel.toLowerCase();
  const [tierKey, tierLabel]: [ResolvedTurnProvenance['tierKey'], string] =
    rawTier === 'local' || resolvedFrom === 'local' || ['ollama', 'vox_local', 'omlx', 'local'].includes(p) || /^(mens|ollama|omlx|local)\//.test(m)
      ? ['local', 'Local']
      : rawTier === 'mesh' || resolvedFrom === 'mesh' || p === 'populi_mesh' || /^(mesh|populi)\//.test(m)
        ? ['mesh', 'Mesh']
        : rawTier === 'free_cloud' || m.endsWith(':free')
          ? ['free_cloud', 'Free Cloud']
          : resolvedFrom === 'bootstrap'
            ? ['bootstrap', 'Offline']
            : rawTier === 'paid_cloud' || resolvedFrom === 'catalog' || modelLabel !== 'unrecorded'
              ? ['paid_cloud', 'Cloud']
              : ['legacy', 'Historical'];
  const rawEndpoint = prov?.endpoint_label ?? routing?.endpoint_label;
  const mode = nonEmpty(prov?.mode) ?? nonEmpty(routing?.mode);
  const rawCandidates = prov?.top_candidates ?? routing?.top_candidates;
  const rawHops = prov?.fallback_hops ?? routing?.fallback_hops;

  return {
    tierKey,
    tierLabel,
    modelLabel,
    provider,
    endpointLabel: isSafeEndpointLabel(rawEndpoint) ? String(rawEndpoint).trim() : null,
    viaGateway: nonEmpty(prov?.via_gateway) ?? nonEmpty(routing?.via_gateway),
    resolvedFrom,
    selectionSource: nonEmpty(prov?.selection_source) ?? nonEmpty(routing?.selection_source) ?? (prov ? 'persisted' : routing ? 'routing_decision' : 'legacy'),
    reason: nonEmpty(prov?.reason) ?? nonEmpty(routing?.reason) ?? nonEmpty(input.selectionReason) ?? 'Historical reply (no routing rationale recorded)',
    mode,
    objective: nonEmpty(routing?.objective) ?? (mode ? modeObjective(mode) || null : null),
    topCandidates: Array.isArray(rawCandidates)
      ? rawCandidates.filter((c): c is ProvenanceCandidateScoreDto => Boolean(c && typeof c === 'object' && typeof c.id === 'string' && typeof c.score === 'number'))
      : [],
    fallbackHops: Array.isArray(rawHops)
      ? rawHops.filter((h): h is ProvenanceFallbackHopDto => Boolean(h && typeof h === 'object' && typeof h.from_model === 'string' && typeof h.to_model === 'string' && typeof h.reason === 'string'))
      : [],
    repairedByModel: nonEmpty(prov?.repaired_by_model) ?? nonEmpty(routing?.repaired_by_model),
    ttftMs: finiteNonNeg(prov?.ttft_ms) ?? finiteNonNeg(routing?.ttft_ms),
    tpotMs: finiteNonNeg(prov?.tpot_ms) ?? finiteNonNeg(routing?.tpot_ms),
    latencyMs: finitePos(input.latencyMs),
    tokensIn: finiteNonNeg(prov?.tokens_in) ?? finiteNonNeg(routing?.tokens_in),
    tokensOut: finiteNonNeg(prov?.tokens_out) ?? finiteNonNeg(routing?.tokens_out),
    costUsd: finiteNonNeg(prov?.cost_usd) ?? finiteNonNeg(routing?.cost_usd),
    cacheReadTokens: finiteNonNeg(provRec?.cache_read_tokens) ?? finiteNonNeg(routing?.cache_read_tokens),
    retrievalMs: finiteNonNeg(provRec?.retrieval_ms) ?? finiteNonNeg(routing?.retrieval_ms),
    inferenceMs: finiteNonNeg(provRec?.inference_ms) ?? finiteNonNeg(routing?.inference_ms),
    toolsMs: finiteNonNeg(provRec?.tools_ms) ?? finiteNonNeg(routing?.tools_ms),
    projectId: nonEmpty(provRec?.project_id) ?? nonEmpty(routing?.project_id),
    repositoryId: nonEmpty(provRec?.repository_id) ?? nonEmpty(routing?.repository_id),
  };
}

const SCORE_AXES = [
  { key: 'quality' as const, label: 'Quality', barClass: 'bg-brass' },
  { key: 'efficiency' as const, label: 'Efficiency', barClass: 'bg-(--color-status-pass)' },
  { key: 'latency' as const, label: 'Latency', barClass: 'bg-(--color-accent-secondary)' },
  { key: 'bonuses' as const, label: 'Bonuses', barClass: 'bg-text-secondary' },
];

export interface ProvenanceHoverPopoverProps {
  id: string;
  provenance: ResolvedTurnProvenance;
  onPointerEnter?: () => void;
  onPointerLeave?: () => void;
  onDismiss?: () => void;
}

export function ProvenanceHoverPopover({
  id,
  provenance,
  onPointerEnter,
  onPointerLeave,
  onDismiss,
}: ProvenanceHoverPopoverProps) {
  const metrics: Array<{ label: string; value: string }> = [];
  if (provenance.ttftMs !== null) metrics.push({ label: 'TTFT', value: `${Math.round(provenance.ttftMs)}ms` });
  if (provenance.tpotMs !== null) metrics.push({ label: 'TPOT', value: `${provenance.tpotMs.toFixed(1)}ms/tok` });
  if (provenance.latencyMs !== null) {
    metrics.push({
      label: 'Latency',
      value: provenance.latencyMs >= 1000 ? `${(provenance.latencyMs / 1000).toFixed(2)}s` : `${Math.round(provenance.latencyMs)}ms`,
    });
  }
  if (provenance.tokensIn !== null || provenance.tokensOut !== null) {
    metrics.push({
      label: 'Tokens',
      value: `${provenance.tokensIn !== null ? Math.round(provenance.tokensIn) : '--'} in / ${provenance.tokensOut !== null ? Math.round(provenance.tokensOut) : '--'} out`,
    });
  }
  if (provenance.costUsd !== null) {
    metrics.push({ label: 'Cost', value: provenance.costUsd === 0 ? '$0.00' : `$${provenance.costUsd.toFixed(4)}` });
  }
  if (typeof provenance.cacheReadTokens === 'number' && Number.isFinite(provenance.cacheReadTokens) && provenance.cacheReadTokens >= 0) {
    metrics.push({ label: 'Cache Read', value: `${Math.round(provenance.cacheReadTokens).toLocaleString()} tok` });
  }
  const hasPhaseLatency =
    (typeof provenance.retrievalMs === 'number' && Number.isFinite(provenance.retrievalMs)) ||
    (typeof provenance.inferenceMs === 'number' && Number.isFinite(provenance.inferenceMs)) ||
    (typeof provenance.toolsMs === 'number' && Number.isFinite(provenance.toolsMs));
  const fmtPhase = (ms: number | null | undefined) =>
    typeof ms === 'number' && Number.isFinite(ms) && ms >= 0 ? `${Math.round(ms)}ms` : '--';
  const scopeParts = [
    provenance.projectId ? `project:${provenance.projectId}` : null,
    provenance.repositoryId ? `repo:${provenance.repositoryId}` : null,
  ].filter((part): part is string => Boolean(part));

  return (
    <PopoverPrimitive.Portal>
      <PopoverPrimitive.Content
        id={id}
        data-slot="provenance-popover"
        data-testid="provenance-hover-popover"
        aria-label={`Turn provenance for ${provenance.modelLabel}`}
        side="bottom"
        align="end"
        sideOffset={6}
        collisionPadding={12}
        onOpenAutoFocus={(e) => e.preventDefault()}
        onCloseAutoFocus={(e) => e.preventDefault()}
        onEscapeKeyDown={() => onDismiss?.()}
        onMouseEnter={onPointerEnter}
        onMouseLeave={onPointerLeave}
        className="z-(--z-popover) w-[min(22rem,calc(100vw-1.5rem))] max-h-[min(28rem,calc(100vh-1.5rem))] overflow-y-auto rounded-xl border border-border-strong bg-bg-elevated p-3 text-left text-xs text-text-primary shadow-xl outline-none"
      >
        <div className="flex items-start justify-between gap-2 border-b border-border-subtle pb-2">
          <div className="min-w-0">
            <div className="font-display text-[11px] font-semibold uppercase tracking-[0.13em] text-text-muted">
              {provenance.tierLabel}{provenance.resolvedFrom ? ` · ${provenance.resolvedFrom}` : ''}
            </div>
            <div data-testid="provenance-model-id" className="mt-0.5 truncate font-mono text-xs font-semibold text-text-primary">
              {provenance.modelLabel}
            </div>
          </div>
          {provenance.mode && (
            <span data-slot="provenance-clutch-mode" data-testid="provenance-clutch-mode" className="shrink-0 rounded-md border border-brass/35 bg-brass/10 px-1.5 py-0.5 font-mono text-[11px] font-medium text-text-primary">
              Mode: {modeLabel(provenance.mode)}
            </span>
          )}
        </div>

        <div data-slot="provenance-endpoint" data-testid="provenance-endpoint-section" className="mt-2 flex flex-wrap items-center justify-between gap-1.5 rounded-lg border border-border-subtle bg-bg-surface px-2.5 py-1.5 font-mono text-[11px]">
          <span className="truncate text-text-secondary">
            {provenance.provider ? `${provenance.provider} · ` : ''}
            <span className="text-text-primary">{provenance.endpointLabel ?? 'unrecorded endpoint'}</span>
          </span>
          {provenance.viaGateway && (
            <span data-slot="provenance-gateway" data-testid="provenance-via-gateway" className="inline-flex items-center gap-1 rounded border border-brass/40 bg-brass/12 px-1.5 py-0.5 text-[11px] text-text-primary">
              via {provenance.viaGateway}
            </span>
          )}
        </div>

        {scopeParts.length > 0 && (
          <div
            data-slot="provenance-repo-scope"
            data-testid="provenance-repo-scope"
            className="mt-1.5 inline-flex max-w-full flex-wrap items-center gap-1.5 rounded-md border border-border-subtle bg-overlay-subtle px-2 py-0.5 font-mono text-[11px] text-text-secondary"
            title="EffectiveRepoContext scope recorded for this turn"
          >
            <span className="text-text-muted">Scope</span>
            <span className="truncate text-text-primary">{scopeParts.join(' · ')}</span>
          </div>
        )}

        <div data-slot="provenance-rationale" data-testid="provenance-why-chosen" className="mt-2 space-y-0.5">
          <div className="font-display text-[11px] font-semibold uppercase tracking-[0.13em] text-text-muted">Why Chosen</div>
          <p className="text-[11.5px] leading-snug text-text-primary">{provenance.reason}</p>
          {provenance.objective && <p className="font-mono text-[11px] text-text-secondary">{provenance.objective}</p>}
        </div>

        {provenance.topCandidates.length > 0 && (
          <div data-slot="provenance-candidates" className="mt-2.5 space-y-1.5">
            <div className="font-display text-[11px] font-semibold uppercase tracking-[0.13em] text-text-muted">
              Top Candidates ({provenance.topCandidates.length})
            </div>
            <div className="space-y-1">
              {provenance.topCandidates.slice(0, 5).map((cand) => {
                const vals = SCORE_AXES.map((a) => (typeof cand.parts?.[a.key] === 'number' && Number.isFinite(cand.parts[a.key]!) ? cand.parts[a.key]! : null));
                const maxAxis = Math.max(1, ...vals.filter((v): v is number => v !== null));
                return (
                  <div key={`${cand.provider}:${cand.id}`} data-slot="provenance-candidate" data-testid="provenance-candidate-row" className="rounded-lg border border-border-subtle bg-overlay-subtle px-2.5 py-1.5">
                    <div className="flex items-center justify-between gap-2 font-mono text-[11px]">
                      <span className="truncate font-medium text-text-primary">{cand.id}</span>
                      <span className="shrink-0 text-text-secondary">{cand.is_free ? 'free · ' : ''}{cand.score.toFixed(2)}</span>
                    </div>
                    {vals.some((v) => v !== null) && (
                      <div data-slot="provenance-score-parts" data-testid="provenance-score-parts" className="mt-1.5 grid grid-cols-2 gap-x-2.5 gap-y-1">
                        {SCORE_AXES.map((axis, idx) => {
                          const val = vals[idx];
                          if (val === null) return null;
                          const pct = val > 0 ? Math.max(4, Math.min(100, Math.round((val / maxAxis) * 100))) : 0;
                          return (
                            <div key={axis.key} className="flex flex-col gap-0.5">
                              <div className="flex items-center justify-between font-mono text-[11px] text-text-muted">
                                <span>{axis.label}</span>
                                <span className="text-text-secondary">{val.toFixed(2)}</span>
                              </div>
                              <div aria-hidden="true" className="h-1 w-full overflow-hidden rounded-full bg-bg-base">
                                <div className={`h-full rounded-full ${axis.barClass}`} style={{ width: `${pct}%` }} />
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        )}

        {(provenance.fallbackHops.length > 0 || provenance.repairedByModel) && (
          <div data-slot="provenance-hops" data-testid="provenance-fallback-hops" className="mt-2.5 space-y-1 border-t border-border-subtle pt-2">
            <div className="font-display text-[11px] font-semibold uppercase tracking-[0.13em] text-text-muted">Fallbacks & Escalation</div>
            {provenance.fallbackHops.map((hop, idx) => (
              <div key={`${hop.from_model}-${hop.to_model}-${idx}`} className="rounded-md border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary">
                <div className="flex items-center gap-1 text-text-primary">
                  <span className="truncate">{hop.from_model}</span>
                  <Icon.arrowRight className="size-3 shrink-0 text-text-muted" aria-hidden="true" />
                  <span className="truncate">{hop.to_model}</span>
                  {typeof hop.latency_ms === 'number' && Number.isFinite(hop.latency_ms) && (
                    <span className="ml-auto shrink-0 text-text-muted">{Math.round(hop.latency_ms)}ms</span>
                  )}
                </div>
                <div className="text-text-muted">{hop.reason}</div>
              </div>
            ))}
            {provenance.repairedByModel && (
              <div data-testid="provenance-repaired-by" className="rounded-md border border-brass/35 bg-brass/10 px-2 py-1 font-mono text-[11px] text-text-primary">
                Repaired by {provenance.repairedByModel}
              </div>
            )}
          </div>
        )}

        {hasPhaseLatency && (
          <div
            data-slot="provenance-phase-latency"
            data-testid="provenance-phase-latency"
            className="mt-2.5 flex items-center justify-between gap-2 rounded-md border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px]"
          >
            <span className="text-text-muted">Phases</span>
            <span className="tabular-nums text-text-primary">
              Retrieval {fmtPhase(provenance.retrievalMs)} / Inference {fmtPhase(provenance.inferenceMs)} / Tools {fmtPhase(provenance.toolsMs)}
            </span>
          </div>
        )}

        {metrics.length > 0 && (
          <dl data-slot="provenance-metrics" data-testid="provenance-metrics" className="mt-2.5 grid grid-cols-2 gap-1.5 border-t border-border-subtle pt-2 font-mono text-[11px]">
            {metrics.map((m) => (
              <div key={m.label} className="flex items-center justify-between gap-1 rounded bg-overlay-subtle px-2 py-1">
                <dt className="text-text-muted">{m.label}</dt>
                <dd className="font-medium text-text-primary">{m.value}</dd>
              </div>
            ))}
          </dl>
        )}
      </PopoverPrimitive.Content>
    </PopoverPrimitive.Portal>
  );
}
