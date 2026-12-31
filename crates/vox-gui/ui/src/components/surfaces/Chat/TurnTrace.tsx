import React, { useEffect, useId, useMemo, useState } from 'react';
import type { TurnEventDto } from '../../../types/dashboard';
import type { ChatVerbosity } from '../../../hooks/useChatVerbosity';
import { useTerminalPendingApprovals } from '../../../hooks/useTerminalPendingApprovals';
import { buildTurnTrace, summaryText } from '../../../lib/turnTrace';
import { Icon } from '../../ui/Icons';
import { TERMINAL_MONO_STYLE } from '../Console/terminalTheme';
import { TerminalApprovalCard } from '../Console/TerminalApprovalCard';
import { ChatTerminalBlockCard, isTerminalBlockToolName } from './ChatTerminalBlockCard';
import { ChatTurnEventRow } from './ChatTurnEventRow';

export interface InFlightToolTrace {
  callId: string;
  tool: string;
  startedAtMs: number;
  repositoryId?: string | null;
  targetPath?: string | null;
}

interface TurnTraceProps {
  events?: TurnEventDto[];
  verbosity: ChatVerbosity;
  latencyMs?: number;
  /** The reply's model id; shown plainly only when the turn has no routing decision. */
  modelId?: string;
  /** "not this one" on a skill-activation chip - see `ChatTurnEventRow`. */
  onExcludeSkill?: (skillId: string) => void;
  onNavigate?: (viewKey: string) => void;
  /** Live in-flight tool calls with elapsed timer and scope badges (`TURN-OBS-03`). */
  inFlightTools?: readonly InFlightToolTrace[];
}

/**
 * One assistant turn's account: inline skill chips and interrupts (things a human must act on),
 * then one summary row that expands into the ordered steps. Default expansion follows the
 * verbosity control (`buildTurnTrace`). Every row is built from server-derived event fields.
 */
function formatElapsedMs(elapsedMs: number): string {
  const safe = Math.max(0, Math.round(elapsedMs));
  if (safe < 1000) return `${safe}ms`;
  return `${(safe / 1000).toFixed(1)}s`;
}

export function TurnTrace({
  events,
  verbosity,
  latencyMs,
  modelId,
  onExcludeSkill,
  onNavigate,
  inFlightTools,
}: TurnTraceProps) {
  const activeInFlight = useMemo(() => inFlightTools ?? [], [inFlightTools]);
  const [nowMs, setNowMs] = useState(() => Date.now());
  useEffect(() => {
    if (activeInFlight.length === 0) return;
    setNowMs(Date.now());
    const id = window.setInterval(() => setNowMs(Date.now()), 250);
    return () => window.clearInterval(id);
  }, [activeInFlight.length]);
  const trace = useMemo(
    () => buildTurnTrace(events, verbosity, { latencyMs, modelId }),
    [events, verbosity, latencyMs, modelId],
  );
  const terminalEvents = useMemo(() => {
    const byKey = new Map<string, TurnEventDto>();
    (events ?? []).forEach((ev, idx) => {
      if (ev.kind !== 'tool_receipt' || !isTerminalBlockToolName(ev.tool)) {
        return;
      }
      const key =
        ev.block_id !== undefined && ev.block_id !== null
          ? `block:${String(ev.block_id)}`
          : typeof ev.receipt_id === 'string' && ev.receipt_id.length > 0
            ? `receipt:${ev.receipt_id}`
            : `idx:${idx}`;
      const prev = byKey.get(key);
      byKey.set(key, prev ? { ...prev, ...ev } : ev);
    });
    return Array.from(byKey.entries());
  }, [events]);
  const hasTerminalTool = useMemo(
    () => (events ?? []).some((ev) => isTerminalBlockToolName(ev.tool)),
    [events],
  );
  const terminalSessionId = useMemo(() => {
    for (const ev of events ?? []) {
      if (isTerminalBlockToolName(ev.tool) && typeof ev.session_id === 'string' && ev.session_id.length > 0) {
        return ev.session_id;
      }
    }
    return undefined;
  }, [events]);
  const { approvals, resolvingId, resolveApproval } = useTerminalPendingApprovals({
    sessionId: terminalSessionId,
    enabled: hasTerminalTool,
  });
  const [expanded, setExpanded] = useState(trace.defaultExpanded);
  useEffect(() => setExpanded(trace.defaultExpanded), [trace.defaultExpanded]);
  const stepsId = useId();
  const summary = summaryText(trace.summary);

  if (
    activeInFlight.length === 0 &&
    trace.steps.length === 0 &&
    trace.interrupts.length === 0 &&
    trace.inline.length === 0 &&
    terminalEvents.length === 0 &&
    approvals.length === 0 &&
    summary === ''
  ) {
    return null;
  }

  return (
    <div data-testid="chat-trace" className="mt-1 flex flex-col items-start gap-1">
      {activeInFlight.map((item) => {
        const badgeParts = [item.repositoryId?.trim(), item.targetPath?.trim()].filter(
          (part): part is string => Boolean(part),
        );
        return (
          <div
            key={item.callId}
            data-testid="chat-trace-inflight-tool"
            className="flex flex-wrap items-center gap-2 rounded-md border border-brass/35 bg-brass/10 px-2 py-1 font-mono text-[11px] text-text-primary"
          >
            <span
              aria-hidden="true"
              className="size-3 shrink-0 animate-spin rounded-full border border-text-muted border-t-brass"
            />
            <span className="font-medium">{item.tool}</span>
            <span className="tabular-nums text-text-secondary">
              {formatElapsedMs(nowMs - item.startedAtMs)}
            </span>
            {badgeParts.length > 0 && (
              <span className="rounded border border-border-subtle bg-overlay-subtle px-1.5 py-0.5 text-[11px] text-text-secondary">
                {badgeParts.join(' · ')}
              </span>
            )}
          </div>
        );
      })}
      {trace.inline.map((event, i) => (
        <ChatTurnEventRow key={`inline-${i}`} event={event} onExcludeSkill={onExcludeSkill} onNavigate={onNavigate} />
      ))}
      {trace.interrupts.map((item, i) => (
        <ChatTurnEventRow key={`interrupt-${i}`} event={item.event} onNavigate={onNavigate} />
      ))}
      {terminalEvents.map(([key, ev]) => (
        <ChatTerminalBlockCard
          key={`term-${key}`}
          event={ev}
          pendingApprovals={approvals}
          resolvingApprovalId={resolvingId}
          onResolveApproval={resolveApproval}
          onNavigate={onNavigate}
        />
      ))}
      {terminalEvents.length === 0 && approvals[0] ? (
        <TerminalApprovalCard
          key={approvals[0].approval_id}
          compact
          approval={approvals[0]}
          resolving={resolvingId === approvals[0].approval_id}
          queueTotal={approvals.length}
          onResolve={resolveApproval}
        />
      ) : null}
      {trace.steps.length > 0 ? (
        <>
          <button
            type="button"
            data-testid="chat-trace-summary"
            data-terminal-mono="true"
            style={TERMINAL_MONO_STYLE}
            aria-expanded={expanded}
            aria-controls={stepsId}
            onClick={() => setExpanded((v) => !v)}
            className="flex items-center gap-1 rounded-md px-1 py-1 font-mono text-[11px] text-text-muted hover:text-text-secondary"
          >
            {expanded ? (
              <Icon.chevronDown className="size-3 shrink-0" aria-hidden="true" />
            ) : (
              <Icon.chevR className="size-3 shrink-0" aria-hidden="true" />
            )}
            <span>{summary || `${trace.steps.length} steps`}</span>
          </button>
          <ol
            id={stepsId}
            data-testid="chat-trace-steps"
            hidden={!expanded}
            className="space-y-1 border-l border-border-subtle pl-3"
          >
            {trace.steps.map((item, i) => (
              <li
                key={i}
                data-testid="chat-trace-step"
                data-kind={item.event.kind}
                data-status={item.status}
                className="flex items-center gap-2"
              >
                <ChatTurnEventRow event={item.event} onNavigate={onNavigate} />
                {item.count > 1 && (
                  <span data-terminal-mono="true" style={TERMINAL_MONO_STYLE} className="font-mono text-[11px] text-text-muted">
                    {item.count}×
                  </span>
                )}
              </li>
            ))}
          </ol>
        </>
      ) : summary !== '' ? (
        <div data-testid="chat-trace-summary" data-terminal-mono="true" style={TERMINAL_MONO_STYLE} className="px-1 py-1 font-mono text-[11px] text-text-muted">
          {summary}
        </div>
      ) : null}
    </div>
  );
}
