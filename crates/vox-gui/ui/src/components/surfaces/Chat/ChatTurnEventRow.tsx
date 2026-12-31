import React from 'react';
import type { TurnEventDto } from '../../../types/dashboard';
import { getTerminalBridgeState } from '../../../lib/terminalBridge';
import { isKnownTurnEvent, modeLabel, routingModelLabel } from '../../../lib/turnEvents';
import { isTerminalToolName, openTerminalInConsole } from './ChatTerminalBlockCard';
import { ChatCvFlywheelReceipt } from './ChatCvFlywheelReceipt';
import { ResearchTracePanel, type ResearchTrace } from './ResearchTracePanel';

const CHIP =
  'flex items-center gap-2 self-start rounded-full border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary';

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
    const sessionId =
      typeof event.session_id === 'string' && event.session_id.length > 0
        ? event.session_id
        : getTerminalBridgeState().activeSessionId;
    const blockId = typeof event.block_id === 'number' ? event.block_id : null;
    return (
      <div
        data-testid="chat-turn-receipt-row"
        data-verified={verified ? 'true' : 'false'}
        className="flex items-center gap-2 self-start rounded-full border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary"
        title={`receipt ${receiptId}`}
      >
        <span>
          receipt · {tool} · {verified ? 'verified' : 'unverified'}
        </span>
        <span className="text-text-muted">{receiptId.slice(0, 8)}</span>
        {isTerminalToolName(tool) && (
          <button
            type="button"
            onClick={() => openTerminalInConsole({ sessionId, blockId, onNavigate })}
            className="text-brass hover:underline"
          >
            Open in Console
          </button>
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
    return (
      <div
        data-testid="chat-turn-claims-row"
        data-flagged={flagged ? 'true' : 'false'}
        className={`flex items-center gap-2 self-start rounded-full border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] ${
          flagged ? 'text-(--color-status-warn)' : 'text-text-secondary'
        }`}
      >
        <span>
          claims · {valid} valid · {fabricated} fabricated · {unverified} unverified
        </span>
      </div>
    );
  }

  if (event.kind === 'delegation_spawned') {
    const taskId = typeof event.task_id === 'number' ? event.task_id : null;
    return (
      <div data-testid="chat-turn-delegation-row" className={CHIP}>
        <span>
          delegated · agent {String(event.agent_id)}
          {taskId != null ? ` · task ${taskId}` : ''}
        </span>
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
  if (event.kind === 'pester_auto_steered') {
    const kindLabel = String(event.pester_kind).replace(/_/g, ' ');
    const levelLabel = String(event.oversight_level);
    return (
      <div
        data-testid="chat-turn-pester-steered-row"
        title={typeof event.reason === 'string' ? event.reason : undefined}
        className={CHIP}
      >
        <span>
          auto-steered · {kindLabel} suppressed ({levelLabel}) · continued
        </span>
        {onNavigate && (
          <button
            type="button"
            className="text-brass hover:underline"
            onClick={() => onNavigate('needs-you')}
          >
            Review in Needs You
          </button>
        )}
      </div>
    );
  }
  return null;
}


