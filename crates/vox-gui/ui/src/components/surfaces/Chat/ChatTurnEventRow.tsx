import React, { useId, useState } from 'react';
import type { TurnEventDto } from '../../../types/dashboard';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { navigateToOrchestrationEntity } from '../../../lib/orchestrationDeepLink';
import { getTerminalBridgeState } from '../../../lib/terminalBridge';
import { isKnownTurnEvent, modeLabel, routingModelLabel } from '../../../lib/turnEvents';
import {
  activityQuery,
  invokeCmd,
  voxTransport,
  type ActivityRowDto,
} from '../../../transport';
import { fetchEdges } from '../SubAgents/subAgentClient';
import { isTerminalToolName, openTerminalInConsole } from './ChatTerminalBlockCard';
import { ChatCvFlywheelReceipt } from './ChatCvFlywheelReceipt';
import { ResearchTracePanel, type ResearchTrace } from './ResearchTracePanel';

const CHIP =
  'flex items-center gap-2 self-start rounded-full border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary';

interface ParsedClaim {
  id: string | null;
  verdict: string | null;
  text: string;
  citation: string | null;
}

function parseClaimEntry(entry: unknown): ParsedClaim {
  if (typeof entry === 'string') {
    return { id: null, verdict: null, text: entry, citation: null };
  }
  if (typeof entry === 'number' || typeof entry === 'boolean') {
    return { id: null, verdict: null, text: String(entry), citation: null };
  }
  if (entry != null && typeof entry === 'object') {
    const rec = entry as Record<string, unknown>;
    const id =
      typeof rec.claim_id === 'string'
        ? rec.claim_id
        : typeof rec.id === 'string'
          ? rec.id
          : null;
    const verdict =
      typeof rec.verdict === 'string'
        ? rec.verdict
        : typeof rec.status === 'string'
          ? rec.status
          : null;
    const text =
      typeof rec.text === 'string'
        ? rec.text
        : typeof rec.claim === 'string'
          ? rec.claim
          : typeof rec.statement === 'string'
            ? rec.statement
            : typeof rec.reason === 'string'
              ? rec.reason
              : '';
    const citation =
      typeof rec.citation === 'string'
        ? rec.citation
        : typeof rec.source === 'string'
          ? rec.source
          : typeof rec.evidence === 'string'
            ? rec.evidence
            : typeof rec.receipt_id === 'string'
              ? `receipt:${rec.receipt_id}`
              : null;
    return {
      id,
      verdict,
      text: text || id || verdict || 'claim entry',
      citation,
    };
  }
  return { id: null, verdict: null, text: String(entry), citation: null };
}

function extractReceiptFilePath(args: unknown): string | null {
  if (!args || typeof args !== 'object') return null;
  const rec = args as Record<string, unknown>;
  for (const key of ['path', 'file_path', 'file', 'target_file']) {
    const val = rec[key];
    if (typeof val === 'string' && val.trim().length > 0) {
      return val.trim();
    }
  }
  return null;
}

function formatSafeJson(value: unknown): string {
  if (typeof value === 'string') return value;
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return String(value);
  }
}

function DelegationInspector({
  inspectorId,
  agentId,
  taskId,
  tool,
  receiptSessionId,
  onNavigate,
}: {
  inspectorId: string;
  agentId: string;
  taskId: number | string | null;
  tool: string | null;
  receiptSessionId: string | null;
  onNavigate?: (viewKey: string) => void;
}) {
  const [liveStatusLoading, setLiveStatusLoading] = useState(false);
  const [liveStatusData, setLiveStatusData] = useState<{
    status: string;
    prompt: string | null;
    events: ActivityRowDto[];
  } | null>(null);
  const [liveStatusError, setLiveStatusError] = useState<string | null>(null);

  const handleLoadLiveStatus = async () => {
    setLiveStatusLoading(true);
    setLiveStatusError(null);
    try {
      const [edges, tasks, events] = await Promise.all([
        typeof fetchEdges === 'function'
          ? fetchEdges().catch((err: unknown) => {
              console.warn('DelegationInspector: fetchEdges failed', err);
              return [];
            })
          : Promise.resolve([]),
        typeof voxTransport.listOrchestratorTasks === 'function'
          ? voxTransport.listOrchestratorTasks().catch((err: unknown) => {
              console.warn('DelegationInspector: listOrchestratorTasks failed', err);
              return [];
            })
          : Promise.resolve([]),
        typeof activityQuery === 'function'
          ? activityQuery({
              agent_id: agentId,
              kind: null,
              session_id: receiptSessionId,
              limit: 8,
              before_id: null,
            }).catch((err: unknown) => {
              console.warn('DelegationInspector: activityQuery failed', err);
              return [];
            })
          : Promise.resolve([]),
      ]);
      const numericAgentId = Number(agentId);
      const matchingEdge = Array.isArray(edges)
        ? edges.find((e) => String(e.agent_id) === agentId || e.agent_id === numericAgentId)
        : undefined;
      const matchingTask = Array.isArray(tasks)
        ? (tasks as Array<{ id?: number; agent_id?: number | null; lifecycle?: string; description?: string }>).find(
            (t) =>
              (taskId != null && String(t.id) === String(taskId)) ||
              (t.agent_id != null && String(t.agent_id) === agentId),
          )
        : undefined;
      setLiveStatusData({
        status: matchingTask?.lifecycle ?? (matchingEdge ? 'running' : 'unknown'),
        prompt: matchingTask?.description ?? matchingEdge?.reason ?? null,
        events: Array.isArray(events) ? events : [],
      });
    } catch (err) {
      setLiveStatusError(sanitizeErrorForToast(err));
    } finally {
      setLiveStatusLoading(false);
    }
  };

  return (
    <div
      id={inspectorId}
      data-testid="chat-turn-delegation-inspector"
      className="w-full max-w-xl rounded-lg border border-border-subtle bg-bg-base/90 p-2 font-mono text-[11px] text-text-secondary"
    >
      <div className="flex flex-wrap gap-3 text-text-muted">
        <span>agent: {agentId}</span>
        {taskId != null && <span>task: {taskId}</span>}
        {tool && <span>tool: {tool}</span>}
      </div>
      <div className="mt-1.5 flex flex-wrap items-center gap-3">
        {onNavigate && (
          <button
            type="button"
            onClick={() => {
              navigateToOrchestrationEntity({
                kind: 'agent',
                entityId: agentId,
                sessionId: receiptSessionId,
              });
              onNavigate('sub-agents');
            }}
            className="text-brass hover:underline"
          >
            Open in Sub-Agents
          </button>
        )}
        <button
          type="button"
          data-testid="delegation-load-live-status"
          disabled={liveStatusLoading}
          onClick={() => void handleLoadLiveStatus()}
          className="text-text-secondary hover:text-brass hover:underline disabled:opacity-50"
        >
          {liveStatusLoading ? 'Loading Live Status...' : 'Load Live Status'}
        </button>
      </div>
      {liveStatusError && (
        <div
          role="alert"
          data-testid="delegation-live-status-error"
          className="mt-1.5 rounded border border-(--color-status-fail)/35 bg-(--color-status-fail)/10 px-2 py-1 text-[11px] text-(--color-status-fail)"
        >
          {liveStatusError}
        </div>
      )}
      {liveStatusData != null && (
        <div
          data-testid="delegation-live-status"
          className="mt-1.5 space-y-1.5 rounded bg-bg-elevated p-1.5 text-[11px] text-text-primary"
        >
          <div>status: {liveStatusData.status}</div>
          {liveStatusData.prompt && (
            <div className="text-text-secondary break-words">prompt: {liveStatusData.prompt}</div>
          )}
          {liveStatusData.events.length > 0 ? (
            <ul className="max-h-32 overflow-auto space-y-0.5 text-text-secondary">
              {liveStatusData.events.map((ev) => (
                <li key={ev.id} className="truncate">
                  [{ev.kind}] {ev.summary}
                </li>
              ))}
            </ul>
          ) : (
            <div className="text-text-muted">No recent tool-call events for agent {agentId}.</div>
          )}
        </div>
      )}
    </div>
  );
}

interface ChatTurnEventRowProps {
  event: TurnEventDto;
  /** "not this one" — appends the skill to session-scoped `skill_exclusions`
   *  and re-dispatches the turn. Only rendered for `skill_activated` events. */
  onExcludeSkill?: (skillId: string) => void;
  onNavigate?: (viewKey: string) => void;
  sessionId?: string | null;
}

/**
 * Renders a single chat-turn event derived from a tool call's RESULT (see
 * Rust `turn_event_for_result` and `receipt_turn_event`) — e.g. a chip naming a skill the model
 * loaded or a tool execution receipt chip. This component owns nothing but
 * read-only chips plus the skill-exclusion action.
 *
 * An unrecognized `kind` renders nothing rather than throwing — event shapes
 * are additive and forward compatibility matters more than a hard failure
 * on an unknown one.
 */
export function ChatTurnEventRow({
  event,
  onExcludeSkill,
  onNavigate,
  sessionId = null,
}: ChatTurnEventRowProps) {
  const [expanded, setExpanded] = useState(false);
  const [receiptDiff, setReceiptDiff] = useState<string | null>(null);
  const [receiptDiffLoading, setReceiptDiffLoading] = useState(false);
  const [receiptDiffError, setReceiptDiffError] = useState<string | null>(null);
  const inspectorId = useId();
  if (!isKnownTurnEvent(event)) return null;
  if (event.kind === 'skill_activated') {
    const skillId = typeof event.skill_id === 'string' ? event.skill_id : 'unknown';
    return (
      <div
        data-testid="chat-turn-event-row"
        className="flex items-center gap-2 self-start rounded-full border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary"
      >
        <span>skill activated · {skillId}</span>
        {onExcludeSkill && skillId !== 'unknown' && (
          <button
            type="button"
            className="text-text-muted hover:text-brass"
            onClick={() => onExcludeSkill(skillId)}
          >
            not this one
          </button>
        )}
      </div>
    );
  }
  if (event.kind === 'tool_receipt') {
    if (typeof event.tool !== 'string' || typeof event.receipt_id !== 'string') {
      return null;
    }
    const tool = event.tool;
    const receiptId = event.receipt_id;
    const verified = event.verified === true;
    const receiptSessionId =
      typeof event.session_id === 'string' && event.session_id.length > 0
        ? event.session_id
        : sessionId ?? getTerminalBridgeState().activeSessionId;
    const blockId = typeof event.block_id === 'number' ? event.block_id : null;
    const durationMs =
      typeof event.duration_ms === 'number' && Number.isFinite(event.duration_ms)
        ? event.duration_ms
        : null;
    const repoId = typeof event.repository_id === 'string' ? event.repository_id : null;
    const projectId = typeof event.project_id === 'string' ? event.project_id : null;
    const filePaths = Array.isArray(event.file_paths)
      ? event.file_paths.filter((p): p is string => typeof p === 'string' && p.trim().length > 0)
      : [];
    const errorPayload = event.error_text ?? event.error;
    const hasDetails =
      durationMs != null ||
      repoId != null ||
      projectId != null ||
      filePaths.length > 0 ||
      event.args !== undefined ||
      event.result !== undefined ||
      errorPayload !== undefined;
    return (
      <div className="flex flex-col items-start gap-1 self-start">
        <div
          data-testid="chat-turn-receipt-row"
          data-verified={verified ? 'true' : 'false'}
          className="flex items-center gap-2 self-start rounded-full border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary"
          title={`receipt ${receiptId}`}
        >
          <button
            type="button"
            data-testid="chat-turn-receipt-toggle"
            aria-expanded={expanded}
            aria-controls={expanded ? inspectorId : undefined}
            onClick={() => setExpanded((v) => !v)}
            className="inline-flex items-center gap-1.5 text-left hover:text-text-primary"
          >
            <span>
              receipt · {tool} · {verified ? 'verified' : 'unverified'}
            </span>
            <span className="text-text-muted">{receiptId.slice(0, 8)}</span>
            {durationMs != null && <span className="text-text-muted">{durationMs}ms</span>}
          </button>
          {isTerminalToolName(tool) && (
            <button
              type="button"
              onClick={() => openTerminalInConsole({ sessionId: receiptSessionId, blockId, onNavigate })}
              className="text-brass hover:underline"
            >
              Open in Console
            </button>
          )}
        </div>
        {expanded && (
          <div
            id={inspectorId}
            data-testid="chat-turn-receipt-inspector"
            className="w-full max-w-xl rounded-lg border border-border-subtle bg-bg-base/90 p-2 font-mono text-[11px] text-text-secondary"
          >
            <div className="flex flex-wrap gap-3 text-text-muted">
              <span>tool: {tool}</span>
              <span>id: {receiptId}</span>
              <span>verified: {verified ? 'true' : 'false'}</span>
              {durationMs != null && <span>duration: {durationMs}ms</span>}
              {projectId && <span>project: {projectId}</span>}
              {repoId && <span>repo: {repoId}</span>}
            </div>
            {filePaths.length > 0 && (
              <div className="mt-1 flex flex-wrap gap-1">
                {filePaths.map((fp) => (
                  <span
                    key={fp}
                    data-testid="receipt-file-path-chip"
                    className="rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 text-[11px] text-text-secondary"
                  >
                    {fp}
                  </span>
                ))}
              </div>
            )}
            {event.args !== undefined && (
              <pre className="mt-1.5 max-h-40 overflow-auto rounded bg-bg-elevated p-1.5 text-[11px] text-text-primary">
                {formatSafeJson(event.args)}
              </pre>
            )}
            {event.result !== undefined && (
              <pre className="mt-1.5 max-h-40 overflow-auto rounded bg-bg-elevated p-1.5 text-[11px] text-text-primary">
                {formatSafeJson(event.result)}
              </pre>
            )}
            {errorPayload !== undefined && (
              <pre className="mt-1.5 max-h-40 overflow-auto rounded bg-(--color-status-fail)/10 p-1.5 text-[11px] text-(--color-status-fail)">
                {formatSafeJson(errorPayload)}
              </pre>
            )}
            {!hasDetails && (
              <div className="mt-1 text-text-muted">No structured I/O preview captured for this receipt.</div>
            )}
            {(() => {
              const filePath = extractReceiptFilePath(event.args);
              if (!filePath) return null;
              return (
                <div className="mt-1.5 flex flex-wrap items-center gap-3 border-t border-border-subtle pt-1.5">
                  <button
                    type="button"
                    data-testid="receipt-open-file"
                    onClick={() => {
                      if (typeof window !== 'undefined') {
                        window.dispatchEvent(
                          new CustomEvent('vox://navigate-surface', {
                            detail: { view: 'files', path: filePath, repositoryId: repoId },
                          }),
                        );
                      }
                      onNavigate?.('files');
                    }}
                    className="text-brass hover:underline"
                  >
                    Open File
                  </button>
                  <button
                    type="button"
                    data-testid="receipt-view-diff"
                    disabled={receiptDiffLoading}
                    onClick={async () => {
                      setReceiptDiffLoading(true);
                      setReceiptDiffError(null);
                      try {
                        const diff = await invokeCmd<string>('get_task_diff', {
                          path: filePath,
                          projectId,
                          repositoryId: repoId,
                        });
                        setReceiptDiff(typeof diff === 'string' && diff.trim() ? diff : 'No diff output for file.');
                      } catch (err) {
                        setReceiptDiffError(sanitizeErrorForToast(err));
                      } finally {
                        setReceiptDiffLoading(false);
                      }
                    }}
                    className="text-text-secondary hover:text-brass hover:underline disabled:opacity-50"
                  >
                    {receiptDiffLoading ? 'Loading Diff...' : 'View Diff'}
                  </button>
                </div>
              );
            })()}
            {receiptDiffError && (
              <div className="mt-1 text-(--color-status-fail)">{receiptDiffError}</div>
            )}
            {receiptDiff != null && (
              <pre
                data-testid="receipt-diff-preview"
                className="mt-1.5 max-h-40 overflow-auto rounded bg-bg-elevated p-1.5 text-[11px] text-text-primary"
              >
                {receiptDiff}
              </pre>
            )}
          </div>
        )}
      </div>
    );
  }

  if (event.kind === 'receipt_claims') {
    if (
      typeof event.valid !== 'number' ||
      !Number.isFinite(event.valid) ||
      typeof event.fabricated !== 'number' ||
      !Number.isFinite(event.fabricated) ||
      typeof event.unverified !== 'number' ||
      !Number.isFinite(event.unverified)
    ) {
      return null;
    }
    const valid = event.valid;
    const fabricated = event.fabricated;
    const unverified = event.unverified;
    const flagged = fabricated > 0 || unverified > 0;
    const claimsEntries = Array.isArray(event.claims) ? event.claims : [];
    const verdictEntries = Array.isArray(event.verdicts) ? event.verdicts : [];
    const hasBreakdown = claimsEntries.length > 0 || verdictEntries.length > 0;
    return (
      <div className="flex flex-col items-start gap-1 self-start">
        <div
          data-testid="chat-turn-claims-row"
          data-flagged={flagged ? 'true' : 'false'}
          className={`flex items-center gap-2 self-start rounded-full border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] ${
            flagged ? 'text-(--color-status-warn)' : 'text-text-secondary'
          }`}
        >
          <button
            type="button"
            data-testid="chat-turn-claims-toggle"
            aria-expanded={expanded}
            aria-controls={expanded ? inspectorId : undefined}
            onClick={() => setExpanded((v) => !v)}
            className="inline-flex items-center gap-1.5 text-left hover:text-text-primary"
          >
            <span>
              claims · {valid} valid · {fabricated} fabricated · {unverified} unverified
            </span>
          </button>
        </div>
        {expanded && (
          <div
            id={inspectorId}
            data-testid="chat-turn-claims-inspector"
            className="w-full max-w-xl rounded-lg border border-border-subtle bg-bg-base/90 p-2 font-mono text-[11px] text-text-secondary"
          >
            <div className="flex flex-wrap gap-3 text-text-muted">
              <span>valid: {valid}</span>
              <span>fabricated: {fabricated}</span>
              <span>unverified: {unverified}</span>
            </div>
            {claimsEntries.length > 0 && (
              <div className="mt-1.5">
                <div className="text-text-muted">claims:</div>
                <ul className="mt-1 space-y-1">
                  {claimsEntries.map((entry, idx) => {
                    const parsed = parseClaimEntry(entry);
                    return (
                      <li
                        key={`claim-${idx}`}
                        className="flex flex-wrap items-baseline gap-1.5 rounded bg-bg-elevated px-1.5 py-1 text-[11px] text-text-primary break-words"
                      >
                        {parsed.id && <span className="text-text-muted">[{parsed.id}]</span>}
                        {parsed.verdict && (
                          <span className="rounded border border-border-subtle px-1 text-brass uppercase">
                            {parsed.verdict}
                          </span>
                        )}
                        <span>{parsed.text}</span>
                        {parsed.citation && (
                          <span className="text-text-muted">({parsed.citation})</span>
                        )}
                      </li>
                    );
                  })}
                </ul>
              </div>
            )}
            {verdictEntries.length > 0 && (
              <div className="mt-1.5">
                <div className="text-text-muted">verdicts:</div>
                <ul className="mt-1 space-y-1">
                  {verdictEntries.map((entry, idx) => {
                    const parsed = parseClaimEntry(entry);
                    return (
                      <li
                        key={`verdict-${idx}`}
                        className="flex flex-wrap items-baseline gap-1.5 rounded bg-bg-elevated px-1.5 py-1 text-[11px] text-text-primary break-words"
                      >
                        {parsed.id && <span className="text-text-muted">[{parsed.id}]</span>}
                        {parsed.verdict && (
                          <span className="rounded border border-border-subtle px-1 text-brass uppercase">
                            {parsed.verdict}
                          </span>
                        )}
                        <span>{parsed.text}</span>
                        {parsed.citation && (
                          <span className="text-text-muted">({parsed.citation})</span>
                        )}
                      </li>
                    );
                  })}
                </ul>
              </div>
            )}
            {!hasBreakdown && (
              <div className="mt-1 text-text-muted">
                No per-claim breakdown captured for this turn.
              </div>
            )}
          </div>
        )}
      </div>
    );
  }

  if (event.kind === 'delegation_spawned') {
    const taskId =
      typeof event.task_id === 'number' && Number.isFinite(event.task_id)
        ? event.task_id
        : typeof event.task_id === 'string' && event.task_id.length > 0
          ? event.task_id
          : null;
    const tool = typeof event.tool === 'string' && event.tool.length > 0 ? event.tool : null;
    const receiptSessionId =
      typeof event.session_id === 'string' && event.session_id.length > 0
        ? event.session_id
        : sessionId ?? getTerminalBridgeState().activeSessionId;
    return (
      <div className="flex flex-col items-start gap-1 self-start">
        <div data-testid="chat-turn-delegation-row" className={CHIP}>
          <button
            type="button"
            data-testid="chat-turn-delegation-toggle"
            aria-expanded={expanded}
            aria-controls={expanded ? inspectorId : undefined}
            onClick={() => setExpanded((v) => !v)}
            className="inline-flex items-center gap-1.5 text-left hover:text-text-primary"
          >
            <span>
              delegated · agent {String(event.agent_id)}
              {taskId != null ? ` · task ${taskId}` : ''}
            </span>
          </button>
        </div>
        {expanded && (
          <DelegationInspector
            inspectorId={inspectorId}
            agentId={String(event.agent_id)}
            taskId={taskId}
            tool={tool}
            receiptSessionId={receiptSessionId}
            onNavigate={onNavigate}
          />
        )}
      </div>
    );
  }

  if (event.kind === 'research_milestone') {
    // `query` is model-supplied and never rendered; counts only.
    return (
      <div data-testid="chat-turn-research-row" className={CHIP}>
        <span>
          research · {String(event.waves_executed)} waves · {String(event.claims_verified)} claims
          verified · {String(event.contradictions_resolved)} contradictions resolved
        </span>
      </div>
    );
  }

  if (event.kind === 'routing_decision') {
    const mode = typeof event.mode === 'string' ? event.mode : null;
    return (
      <div
        data-testid="chat-turn-routing-row"
        data-resolved-from={String(event.resolved_from)}
        title={typeof event.objective === 'string' ? event.objective : undefined}
        className={CHIP}
      >
        <span>
          routed to {routingModelLabel(event)}
          {mode ? ` · ${modeLabel(mode)}` : ''} — {String(event.reason)}
        </span>
      </div>
    );
  }

  if (event.kind === 'research_trace') {
    return <ResearchTracePanel trace={event as unknown as ResearchTrace} />;
  }
  if (event.kind === 'cv_flywheel_pass' || event.kind === 'cv_flywheel_verdict') {
    const resolvedSessionId =
      sessionId ?? (typeof event.session_id === 'string' ? event.session_id : null);
    return <ChatCvFlywheelReceipt event={event} sessionId={resolvedSessionId} />;
  }
  return null;
}


