import React, { useEffect, useRef, useState } from 'react';
import { MoreHorizontal } from 'lucide-react';
import { Glass } from '../../ui/Glass';
import { Icon } from '../../ui/Icons';
import { Tooltip } from '../../ui/Tooltip';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '../../ui/DropdownMenu';
import { TurnProvenancePill } from './TurnProvenancePill';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import type { ChatMessage } from '../../../lib/chatCorrelation';
import type { StreamItem } from '../../../types/dashboard';
import { buildChatOnlyTimeline } from '../../../lib/chatTranscriptTimeline';
import { StatusLine } from './StatusLine';
import { TurnTrace } from './TurnTrace';
import {
  ChatTerminalBlockCard,
  findActiveAgentBlock,
  isTerminalBlockToolName,
} from './ChatTerminalBlockCard';
import { ChatVerbosityControl } from './ChatVerbosityControl';
import { ArenaComparisonCard, renderStructuredMessageText } from './ArenaComparisonCard';
import { useChatVerbosity, type ChatVerbosity } from '../../../hooks/useChatVerbosity';
import { getTerminalBridgeState, subscribeTerminalBridge } from '../../../lib/terminalBridge';
import { listHarnessIssuesForSession, type HarnessIssueRow } from '../Scientia/harnessIssuesApi';
import {
  chatArenaCompare,
  chatArenaVote,
  chatConsensusRun,
  chatForkSession,
  chatRewindToTurn,
  compactChatUpTo,
  editChatMessageInPlace,
  regenerateChatTurn,
  vcsMusePoolAdopt,
  type ArenaTurnComparisonDto,
  type ArenaVoteOutcomeDto,
  type TermBlockDto,
} from '../../../transport';
import { ConsensusGridView, type ConsensusLegViewDto } from './ConsensusGridView';
import { BranchComparisonModal } from './BranchComparisonModal';
import {
  buildMessageTree,
  computeDivergencePoint,
  type BranchDivergenceResult,
  type BranchMessageNode,
} from '../../../lib/chat/branchTree';
import {
  CHUNK_SIZE,
  computeChunkedThreadWindow,
  shouldPersistThreadMutation,
} from '../../../lib/chat/chunkedThreadLoader';

export { renderStructuredMessageText };

interface ChatTranscriptProps {
  messages: ChatMessage[];
  agentStreamItems?: StreamItem[];
  sessionId?: string;
  /** Active project/repo scope forwarded to edit/regenerate/compact RPCs and terminalBridge. */
  projectId?: string | null;
  repositoryId?: string | null;
  repoRoot?: string | null;
  /** "not this one" on a skill-activation chip — see `ChatTurnEventRow`. */
  onExcludeSkill?: (skillId: string) => void;
  /** Optional activeArenaComparison injected for testing or parent control. */
  initialArenaComparison?: ArenaTurnComparisonDto | null;
  /** Optional parent session ID when this session was branched from an earlier turn. */
  parentSessionId?: string | null;
  /** Optional message ID where this session branched from `parentSessionId`. */
  forkFromMessageId?: number | null;
  /** Callback when a session is branched from a turn (`BRANCH-REWIND-01`). */
  onSessionBranched?: (newSessionId: string, fromMessageId: number) => void;
  /** Callback when a session is rewound to a turn (`BRANCH-REWIND-03`). */
  onSessionRewound?: (toMessageId: number, checkpointOpId: string) => void;
  onNavigate?: (viewKey: string) => void;
}

export function MessageBubble({
  message,
  projectId,
  onExcludeSkill,
  onNavigate,
  verbosity = 'normal',
  onForkTurn,
  onRewindTurn,
  onEditInPlace,
  onEditAndRegenerate,
  onRegenerateTurn,
  onCompactUpTo,
}: {
  message: ChatMessage;
  projectId?: string | null;
  onExcludeSkill?: (skillId: string) => void;
  onNavigate?: (viewKey: string) => void;
  verbosity?: ChatVerbosity;
  onForkTurn?: (message: ChatMessage) => void;
  onRewindTurn?: (message: ChatMessage) => void;
  onEditInPlace?: (message: ChatMessage, newContent: string) => Promise<boolean> | boolean | void;
  onEditAndRegenerate?: (message: ChatMessage, newContent: string) => Promise<boolean> | boolean | void;
  onRegenerateTurn?: (message: ChatMessage) => void;
  onCompactUpTo?: (message: ChatMessage) => void;
}) {
  const isUser = message.role === 'user';
  const isSystem = message.role === 'system';
  const streaming = message.status === 'streaming' || message.status === 'pending';
  const failed = message.status === 'failed';
  const shouldWatchLiveTerm = !isSystem && !isUser && streaming;
  const [activeAgentBlock, setActiveAgentBlock] = useState<TermBlockDto | null>(() =>
    shouldWatchLiveTerm ? findActiveAgentBlock(getTerminalBridgeState(projectId).blocks) : null,
  );
  useEffect(() => {
    if (!shouldWatchLiveTerm) {
      setActiveAgentBlock(null);
      return;
    }
    setActiveAgentBlock(findActiveAgentBlock(getTerminalBridgeState(projectId).blocks));
    return subscribeTerminalBridge((state) => {
      setActiveAgentBlock(findActiveAgentBlock(state.blocks));
    });
  }, [shouldWatchLiveTerm, projectId]);
  const [editing, setEditing] = useState(false);
  const [draftText, setDraftText] = useState(message.text ?? '');
  const [editedText, setEditedText] = useState<string | null>(null);
  const displayContent = editedText ?? message.text ?? '';

  const tone = isSystem
    ? 'self-center border-(--color-status-warn)/30 bg-(--color-status-warn)/10 text-text-primary text-center max-w-full'
    : isUser
      ? 'self-end border-brass/30 bg-brass/8 text-text-primary'
      : 'self-start border-border-subtle bg-overlay-subtle text-text-primary';

  return (
    <div
      id={`msg-${message.id}`}
      className={`group relative max-w-[94%] rounded-xl border px-3.5 py-2.5 text-[12.5px] leading-relaxed whitespace-pre-wrap wrap-break-word transition-colors ${tone}`}
    >
      {!isSystem && isUser && (
        <div className="sr-only mb-0.5 font-mono text-[11px] uppercase tracking-[0.08em] text-text-muted">
          You
        </div>
      )}
      {!isSystem && !isUser && (
        <div className="mb-1 flex flex-wrap items-center justify-between gap-2 font-mono text-[11px] uppercase tracking-[0.08em] text-text-secondary">
          <span className="inline-flex flex-wrap items-center gap-1.5">
            Assistant
            <TurnProvenancePill
              messageId={message.id}
              provenance={message.provenance}
              events={message.events}
              modelId={message.modelId}
              selectionReason={message.selectionReason}
              latencyMs={message.latencyMs}
            />
            {editedText != null && (
              <span
                data-testid={`chat-turn-edited-badge-${message.id}`}
                className="rounded-md border border-border-strong bg-bg-elevated px-1.5 py-0.5 font-mono text-[11px] normal-case text-text-primary"
              >
                [Edited]
              </span>
            )}
          </span>
          {(() => {
            const hasLatency = typeof message.latencyMs === 'number' && message.latencyMs > 0;
            const toolCount = message.events?.filter((e) => e.kind === 'tool_receipt').length ?? 0;
            if (!hasLatency && toolCount === 0) return null;
            return (
              <span className="inline-flex items-center gap-1 rounded-full border border-border-strong bg-bg-elevated px-2 py-0.5 font-mono text-[11px] normal-case tracking-normal text-text-primary">
                <span>
                  {hasLatency ? `Thought for ${(message.latencyMs! / 1000).toFixed(1)}s` : ''}
                  {toolCount > 0 ? `${hasLatency ? ' · ' : ''}${toolCount} tool calls` : ''}
                </span>
                {toolCount > 0 && <Icon.chevR className="size-3 shrink-0" aria-hidden="true" />}
              </span>
            );
          })()}
        </div>
      )}
      {editing ? (
        <div className="my-1 flex flex-col gap-1.5">
          <textarea
            data-testid={`chat-turn-edit-textarea-${message.id}`}
            value={draftText}
            onChange={(e) => setDraftText(e.target.value)}
            rows={3}
            className="w-full rounded border border-brass/40 bg-bg-base/90 p-1.5 font-mono text-[11px] text-text-primary focus:outline-none"
          />
          <div className="flex justify-end gap-1.5">
            <button
              type="button"
              onClick={() => setEditing(false)}
              className="rounded-lg border border-border-subtle px-2.5 py-1 font-mono text-[11px] text-text-muted transition hover:text-text-primary"
            >
              Cancel
            </button>
            <button
              type="button"
              data-testid={`chat-turn-edit-save-btn-${message.id}`}
              onClick={() => {
                const prevText = editedText;
                const nextText = draftText;
                setEditedText(nextText);
                setEditing(false);
                if (!onEditInPlace) return;
                void Promise.resolve(onEditInPlace(message, nextText))
                  .then((ok) => {
                    if (ok === false) {
                      setEditedText(prevText);
                    }
                  })
                  .catch(() => {
                    setEditedText(prevText);
                  });
              }}
              className="rounded-lg border border-brass/50 bg-brass/20 px-2.5 py-1 font-mono text-[11px] font-medium text-text-primary transition hover:bg-brass/30"
            >
              Save edit
            </button>
            {isUser && onEditAndRegenerate && (
              <button
                type="button"
                data-testid={`chat-turn-edit-regen-btn-${message.id}`}
                onClick={() => {
                  const nextText = draftText;
                  setEditing(false);
                  void onEditAndRegenerate(message, nextText);
                }}
                className="rounded-lg border border-brass/60 bg-brass/25 px-2.5 py-1 font-mono text-[11px] font-medium text-text-primary transition hover:bg-brass/35"
              >
                Edit &amp; Regenerate
              </button>
            )}
          </div>
        </div>
      ) : displayContent.startsWith('LLM error:') ? (
        <div className="my-1 rounded-xl border border-brass/45 bg-bg-base/80 px-3 py-2 text-[11px] text-text-primary">
          <div className="mb-1 flex items-center justify-between gap-2 font-display text-[11px] font-bold uppercase tracking-[0.13em] text-text-primary">
            <span className="inline-flex items-center gap-1">
              <Icon.bolt className="size-3.5 text-brass" aria-hidden="true" />
              <span>
                {/127\.0\.0\.1|localhost|11434|11435|mens serve|ollama|connection refused/i.test(
                  displayContent,
                )
                  ? 'Local Inference Endpoint Offline'
                  : 'Model Request Failed'}
              </span>
            </span>
            {onRegenerateTurn && (
              <button
                type="button"
                onClick={() => onRegenerateTurn(message)}
                className="inline-flex items-center gap-1 rounded-lg border border-brass/55 bg-brass/15 px-2.5 py-1 font-mono text-[11px] font-medium text-text-primary hover:bg-brass/25"
              >
                <Icon.refresh className="size-3 shrink-0" aria-hidden="true" />
                <span>Retry on Auto Router</span>
              </button>
            )}
          </div>
          <div className="text-[11px] text-text-secondary">
            {renderStructuredMessageText(displayContent)}
          </div>
        </div>
      ) : (
        renderStructuredMessageText(displayContent)
      )}
      {streaming && (
        <span className="ml-1 inline-flex items-center gap-1 text-[11px] text-(--color-status-info)">
          <span className="size-1.5 animate-pulse rounded-full bg-(--color-status-info)" />
          {message.text ? 'streaming…' : 'thinking…'}
        </span>
      )}
      {shouldWatchLiveTerm &&
        activeAgentBlock &&
        !(message.events ?? []).some(
          (e) =>
            e.kind === 'tool_receipt' &&
            isTerminalBlockToolName(e.tool) &&
            e.block_id !== undefined &&
            e.block_id !== null &&
            Number(e.block_id) === activeAgentBlock.id,
        ) && (
          <div className="mt-2">
            <ChatTerminalBlockCard liveBlock={activeAgentBlock} onNavigate={onNavigate} />
          </div>
        )}
      {failed && (
        <div className="mt-1 font-mono text-[11px] text-(--color-status-fail)">
          error: {message.error ?? 'task failed'}
        </div>
      )}
      {message.role === 'assistant' && message.groundingFlagged && (
        <div className="mt-1 flex justify-end">
          <span className="rounded-sm border border-(--color-status-warn)/30 bg-(--color-status-warn)/8 px-1.5 py-0.5 font-mono text-[11px] text-(--color-status-warn)">
            low confidence — unverified
          </span>
        </div>
      )}
      {message.role === 'assistant' &&
        ((message.events?.length ?? 0) > 0 || (message.status === 'done' && !!message.modelId)) && (
          <TurnTrace
            events={message.events}
            verbosity={verbosity}
            latencyMs={message.latencyMs}
            modelId={message.modelId}
            onExcludeSkill={onExcludeSkill}
            onNavigate={onNavigate}
          />
        )}
      {!isSystem && (onForkTurn || onRewindTurn || onEditInPlace || onRegenerateTurn || onCompactUpTo) && (
        <div className="mt-1.5 flex items-center justify-end gap-1 opacity-85 sm:opacity-0 transition-opacity duration-150 sm:group-hover:opacity-100 sm:group-focus-within:opacity-100">
          {onEditInPlace && (
            <Tooltip content="Edit message in-place without rewinding subsequent turns" side="top">
              <button
                type="button"
                data-testid={`chat-turn-edit-btn-${message.id}`}
                onClick={() => {
                  setDraftText(displayContent);
                  setEditing(true);
                }}
                className="relative inline-flex size-6 items-center justify-center rounded-lg border border-border-subtle bg-bg-elevated/90 text-text-muted transition hover:border-brass/45 hover:text-brass"
              >
                <Icon.penQuill className="size-3 shrink-0" aria-hidden="true" />
                <span className="sr-only">Edit</span>
              </button>
            </Tooltip>
          )}
          {onRegenerateTurn && (
            <Tooltip content="Truncate transcript from this message and regenerate the assistant turn" side="top">
              <button
                type="button"
                data-testid={`chat-turn-regenerate-btn-${message.id}`}
                onClick={() => onRegenerateTurn(message)}
                className="relative inline-flex size-6 items-center justify-center rounded-lg border border-border-subtle bg-bg-elevated/90 text-text-muted transition hover:border-brass/45 hover:text-brass"
              >
                <Icon.refresh className="size-3 shrink-0" aria-hidden="true" />
                <span className="sr-only">Regenerate</span>
              </button>
            </Tooltip>
          )}
          {(onCompactUpTo || onForkTurn || onRewindTurn) && (
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <button
                  type="button"
                  aria-label="More turn actions"
                  data-testid={`chat-turn-more-actions-btn-${message.id}`}
                  className="relative inline-flex size-6 items-center justify-center rounded-lg border border-border-subtle bg-bg-elevated/90 text-text-muted transition hover:border-brass/45 hover:text-brass"
                >
                  <MoreHorizontal className="size-3.5 shrink-0" aria-hidden="true" />
                  <span className="sr-only">More turn actions</span>
                </button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                {onCompactUpTo && (
                  <DropdownMenuItem
                    data-testid={`chat-turn-compact-btn-${message.id}`}
                    onSelect={() => onCompactUpTo(message)}
                  >
                    <Icon.scissors className="size-3 shrink-0" aria-hidden="true" />
                    <span>Compact Here</span>
                  </DropdownMenuItem>
                )}
                {onForkTurn && (
                  <DropdownMenuItem
                    data-testid={`chat-turn-fork-btn-${message.id}`}
                    onSelect={() => onForkTurn(message)}
                  >
                    <Icon.branch className="size-3 shrink-0" aria-hidden="true" />
                    <span>Branch here</span>
                  </DropdownMenuItem>
                )}
                {onRewindTurn && (
                  <DropdownMenuItem
                    data-testid={`chat-turn-rewind-btn-${message.id}`}
                    onSelect={() => onRewindTurn(message)}
                  >
                    <Icon.rotateCcw className="size-3 shrink-0" aria-hidden="true" />
                    <span>Rewind</span>
                  </DropdownMenuItem>
                )}
              </DropdownMenuContent>
            </DropdownMenu>
          )}
        </div>
      )}
    </div>
  );
}

function HarnessIssueSummary({ issue }: { issue: HarnessIssueRow }) {
  const statusTone =
    issue.status === 'dismissed' ? 'text-text-muted line-through' : 'text-(--color-status-warn)';
  return (
    <div
      data-testid={`transcript-harness-issue-${issue.id}`}
      className={`self-center rounded-sm border border-(--color-status-warn)/30 bg-(--color-status-warn)/8 px-2 py-1 text-center text-[11px] ${statusTone}`}
    >
      Issue detected ({issue.status}): {issue.summary}
    </div>
  );
}

const CHAT_EXAMPLE_QUESTIONS: ReadonlyArray<{
  id: string;
  title: string;
  subtitle: string;
  prompt: string;
  icon: 'spark' | 'brain' | 'catalog' | 'bolt';
}> = [
  {
    id: 'mens-routing',
    title: 'MENS Routing',
    subtitle: 'Inspect hybrid model tiers & offline research fallback',
    prompt: 'Explain how Vox routes chat turns across local MENS models, tools, and research fallbacks without failing when web search is offline.',
    icon: 'brain',
  },
  {
    id: 'compiler-arch',
    title: 'Compiler Layers',
    subtitle: 'Summarize crate layers & vox check invariants',
    prompt: 'Audit crates/vox-compiler architecture boundaries and summarize the primary verification checks in vox check.',
    icon: 'catalog',
  },
  {
    id: 'mens-readiness',
    title: 'Local Models',
    subtitle: 'Review active Qwen & MENS adapters on disk',
    prompt: 'Summarize which local MENS runs and Qwen checkpoints are ready on this machine and how vox-ml-cli serves them.',
    icon: 'spark',
  },
  {
    id: 'axis-cli-map',
    title: 'Axis Commands',
    subtitle: 'Explore mapped commands & dock controls',
    prompt: 'What are the core CLI commands surfaced across Vox Axis panels and how do I inspect live session execution?',
    icon: 'bolt',
  },
];

export function ChatExampleQuestionCards({ compact = false }: { compact?: boolean }) {
  const dispatchExample = (prompt: string) => {
    if (typeof window === 'undefined') return;
    window.dispatchEvent(
      new CustomEvent('vox:dispatch-prompt', { detail: { prompt, autoSubmit: true } }),
    );
  };

  return (
    <div className="grid w-full grid-cols-1 gap-2 sm:grid-cols-2">
      {CHAT_EXAMPLE_QUESTIONS.map((q, idx) => {
        const Glyph = Icon[q.icon];
        return (
          <button
            key={q.id}
            type="button"
            data-testid={`chat-example-question-${q.id}`}
            onClick={() => dispatchExample(q.prompt)}
            style={{ animationDelay: `${idx * 45}ms` }}
            className={`vox-animate-sanctuary-card group flex items-center gap-2.5 rounded-xl border border-brass/30 bg-bg-elevated/88 text-left shadow-xs backdrop-blur-xs transition hover:-translate-y-0.5 hover:border-brass/65 hover:bg-brass/10 ${
              compact ? 'px-2.5 py-2' : 'px-3 py-2.5'
            }`}
          >
            <span className="inline-flex size-7 shrink-0 items-center justify-center rounded-lg border border-brass/35 bg-brass/12 text-brass transition group-hover:scale-105 group-hover:bg-brass/20">
              <Glyph className="size-3.5 shrink-0" aria-hidden="true" />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate font-display text-[11px] font-semibold uppercase tracking-[0.13em] text-text-primary group-hover:text-brass">
                {q.title}
              </span>
              {!compact && (
                <span className="mt-0.5 block line-clamp-1 font-mono text-[11px] text-text-muted">
                  {q.subtitle}
                </span>
              )}
            </span>
          </button>
        );
      })}
    </div>
  );
}

/** Merged chat bubbles + inline agent execution rows for the active session. */
export function ChatTranscript({
  messages,
  agentStreamItems,
  sessionId,
  projectId = null,
  repositoryId = null,
  repoRoot = null,
  onExcludeSkill,
  initialArenaComparison = null,
  parentSessionId = null,
  forkFromMessageId = null,
  onSessionBranched,
  onSessionRewound,
  onNavigate,
}: ChatTranscriptProps) {
  const [verbosity, setVerbosity] = useChatVerbosity();
  const timeline = buildChatOnlyTimeline(messages, agentStreamItems ?? [], { verbosity });
  const [harnessIssues, setHarnessIssues] = useState<HarnessIssueRow[]>([]);
  const [arenaModeEnabled, setArenaModeEnabled] = useState(Boolean(initialArenaComparison));
  const [arenaComparison, setArenaComparison] = useState<ArenaTurnComparisonDto | null>(
    initialArenaComparison,
  );
  const [arenaVoteOutcome, setArenaVoteOutcome] = useState<ArenaVoteOutcomeDto | null>(null);
  const [arenaBusy, setArenaBusy] = useState(false);
  const [consensusLegs, setConsensusLegs] = useState<ConsensusLegViewDto[] | null>(null);
  const [consensusSynthesis, setConsensusSynthesis] = useState<string | null>(null);
  const [consensusError, setConsensusError] = useState<string | null>(null);
  const [consensusBusy, setConsensusBusy] = useState(false);
  const [branchComparison, setBranchComparison] = useState<BranchDivergenceResult | null>(null);
  const [chunksLoaded, setChunksLoaded] = useState(1);
  const [branchBanner, setBranchBanner] = useState<string | null>(
    parentSessionId
      ? `Branched from ${parentSessionId}${forkFromMessageId != null ? ` @ turn #${forkFromMessageId}` : ''}`
      : null,
  );
  const scrollRef = useRef<HTMLDivElement>(null);
  const [pinnedToBottom, setPinnedToBottom] = useState(true);
  const [isScrollable, setIsScrollable] = useState(false);
  const lastMsgText = messages.length > 0 ? messages[messages.length - 1]?.text : '';

  const chunkedWindow = computeChunkedThreadWindow(timeline, chunksLoaded, CHUNK_SIZE);
  const visibleTimeline = chunkedWindow.visibleItems;
  const persistEligible = shouldPersistThreadMutation({
    turnCount: messages.length,
    hasActiveTurn: messages.some((m) => m.status === 'streaming' || m.status === 'pending'),
    hasAttachedFiles: false,
  });

  const lastUserPrompt =
    [...messages].reverse().find((m) => m.role === 'user')?.text ?? 'Evaluate current architecture';

  const handleRunConsensus = () => {
    if (consensusBusy) return;
    setConsensusBusy(true);
    setConsensusError(null);
    void chatConsensusRun({
      prompt: lastUserPrompt,
      models: ['anthropic/claude-sonnet', 'openai/gpt', 'mens/qwen3-8b'],
    })
      .then((res) => {
        setConsensusLegs(res.legs);
        setConsensusSynthesis(res.synthesis ?? null);
      })
      .catch((err: unknown) => {
        setConsensusLegs(null);
        setConsensusError(sanitizeErrorForToast(err));
      })
      .finally(() => setConsensusBusy(false));
  };

  const handleAdoptConsensusVariant = (modelId: string) => {
    if (!sessionId) {
      setBranchBanner('Cannot adopt consensus variant: no active session');
      return;
    }
    if (typeof vcsMusePoolAdopt === 'function') {
      void vcsMusePoolAdopt(sessionId, modelId)
        .then((res) => {
          setBranchBanner(
            `Adopted variant ${res.adopted_variant_id} (${res.adopted_branch_name})`,
          );
        })
        .catch((err: unknown) => {
          setBranchBanner(`Failed to adopt variant: ${sanitizeErrorForToast(err)}`);
        });
    }
  };

  const handleOpenBranchComparison = () => {
    const baseNodes: BranchMessageNode[] = messages.map((m, idx) => ({
      id: m.id,
      parentMessageId: idx === 0 ? null : (messages[idx - 1]?.id ?? null),
      role: m.role,
      content: m.text,
      modelId: m.modelId,
    }));
    const anchorId = baseNodes[Math.max(0, baseNodes.length - 2)]?.id ?? null;
    const altLeafId = `${baseNodes[baseNodes.length - 1]?.id ?? 'msg-1'}-alt-branch`;
    const altNode: BranchMessageNode = {
      id: altLeafId,
      parentMessageId: anchorId,
      role: 'assistant',
      content: `Alternative branch candidate synthesized from LCA (${anchorId ?? 'root'}).`,
      modelId: 'mens/qwen3-8b',
    };
    const tree = buildMessageTree([...baseNodes, altNode]);
    const primaryLeafId = baseNodes[baseNodes.length - 1]?.id ?? altLeafId;
    setBranchComparison(computeDivergencePoint(tree, primaryLeafId, altLeafId));
  };

  const handleRunArenaCompare = () => {
    if (!sessionId || arenaBusy) return;
    setArenaBusy(true);
    setArenaVoteOutcome(null);
    void chatArenaCompare({
      session_id: sessionId,
      prompt: lastUserPrompt,
    })
      .then((cmp) => {
        setArenaComparison(cmp);
      })
      .catch((err: unknown) => {
        setBranchBanner(`Arena comparison failed: ${sanitizeErrorForToast(err)}`);
      })
      .finally(() => setArenaBusy(false));
  };

  const handleArenaVote = (winner: 'a' | 'b' | 'tie') => {
    if (!arenaComparison || arenaBusy) return;
    setArenaBusy(true);
    void chatArenaVote({
      session_id: arenaComparison.session_id,
      prompt: arenaComparison.prompt,
      winner,
      model_a: arenaComparison.arm_a.model_id,
      content_a: arenaComparison.arm_a.content,
      latency_ms_a: arenaComparison.arm_a.latency_ms,
      model_b: arenaComparison.arm_b.model_id,
      content_b: arenaComparison.arm_b.content,
      latency_ms_b: arenaComparison.arm_b.latency_ms,
    })
      .then((outcome) => {
        setArenaVoteOutcome(outcome);
      })
      .catch((err: unknown) => {
        setBranchBanner(`Arena vote failed: ${sanitizeErrorForToast(err)}`);
      })
      .finally(() => setArenaBusy(false));
  };

  const parseNumericTurnId = (rawId: string): number => {
    const num = Number.parseInt(rawId.replace(/\D+/g, ''), 10);
    return Number.isFinite(num) && num > 0 ? num : 1;
  };

  const handleForkTurn = (msg: ChatMessage) => {
    if (!sessionId) {
      setBranchBanner('Cannot branch session: no active session');
      return;
    }
    const msgNum = parseNumericTurnId(msg.id);
    void chatForkSession(sessionId, msgNum, `Branch @${msgNum}`)
      .then((forked) => {
        setBranchBanner(`Branched new session ${forked.session_id} from turn #${msgNum}`);
        onSessionBranched?.(forked.session_id, msgNum);
      })
      .catch((err: unknown) => {
        setBranchBanner(`Fork failed: ${sanitizeErrorForToast(err)}`);
      });
  };

  const handleRewindTurn = (msg: ChatMessage) => {
    if (!sessionId) {
      setBranchBanner('Cannot rewind session: no active session');
      return;
    }
    const msgNum = parseNumericTurnId(msg.id);
    void chatRewindToTurn(sessionId, msgNum, true)
      .then((rewound) => {
        setBranchBanner(
          `Rewound to turn #${rewound.rewound_to_message_id} (${rewound.vcs_checkpoint_op_id})`,
        );
        onSessionRewound?.(rewound.rewound_to_message_id, rewound.vcs_checkpoint_op_id);
      })
      .catch((err: unknown) => {
        setBranchBanner(`Rewind failed: ${sanitizeErrorForToast(err)}`);
      });
  };

  const handleEditInPlace = async (msg: ChatMessage, newContent: string): Promise<boolean> => {
    if (!sessionId) {
      setBranchBanner('Cannot edit message: no active session');
      return false;
    }
    try {
      await editChatMessageInPlace({
        sessionId,
        messageId: msg.id,
        newContent,
        projectId,
        repositoryId,
        repoRoot,
      });
      setBranchBanner(`Edited message #${msg.id} in-place`);
      return true;
    } catch (err: unknown) {
      setBranchBanner(`Edit failed: ${sanitizeErrorForToast(err)}`);
      return false;
    }
  };

  const handleEditAndRegenerate = async (msg: ChatMessage, newContent: string): Promise<boolean> => {
    if (!sessionId) {
      setBranchBanner('Cannot regenerate turn: no active session');
      return false;
    }
    try {
      const res = await regenerateChatTurn({
        sessionId,
        fromMessageId: msg.id,
        promptOverride: newContent,
        execute: true,
        projectId,
        repositoryId,
        repoRoot,
      });
      setBranchBanner(
        `Regenerating from #${msg.id} (${res.removed_turns ?? 1} turn(s) truncated)`,
      );
      return true;
    } catch (err: unknown) {
      setBranchBanner(`Edit & regenerate failed: ${sanitizeErrorForToast(err)}`);
      return false;
    }
  };

  const handleRegenerateTurn = (msg: ChatMessage) => {
    if (!sessionId) {
      setBranchBanner('Cannot regenerate turn: no active session');
      return;
    }
    void regenerateChatTurn({
      sessionId,
      fromMessageId: msg.id,
      execute: true,
      projectId,
      repositoryId,
      repoRoot,
    })
      .then((res) => {
        setBranchBanner(
          `Regenerating from #${msg.id} (${res.removed_turns ?? 1} turn(s) truncated)`,
        );
      })
      .catch((err: unknown) => {
        setBranchBanner(`Regenerate failed: ${sanitizeErrorForToast(err)}`);
      });
  };

  const handleCompactUpTo = (msg: ChatMessage) => {
    if (typeof compactChatUpTo !== 'function') return;
    if (!sessionId) {
      setBranchBanner('Cannot compact thread: no active session');
      return;
    }
    void compactChatUpTo({
      sessionId,
      messageId: msg.id,
      direction: 'up_to',
      projectId,
      repositoryId,
      repoRoot,
    })
      .then((res) => {
        setBranchBanner(
          `Compacted up to #${msg.id} (${res.preserved_thought_signatures?.length ?? 0} signature(s) preserved)`,
        );
      })
      .catch((err: unknown) => {
        setBranchBanner(`Compaction failed: ${sanitizeErrorForToast(err)}`);
      });
  };

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const scroller = el.parentElement ?? el;
    setIsScrollable(scroller.scrollHeight - scroller.clientHeight > 48);
    if (!pinnedToBottom) return;
    if (typeof scroller.scrollTo === 'function') {
      scroller.scrollTo({ top: scroller.scrollHeight });
    } else {
      scroller.scrollTop = scroller.scrollHeight;
    }
    if (typeof el.scrollTo === 'function') {
      el.scrollTo({ top: el.scrollHeight });
    } else {
      el.scrollTop = el.scrollHeight;
    }
  }, [timeline.length, lastMsgText, pinnedToBottom]);

  useEffect(() => {
    if (!sessionId) {
      setHarnessIssues([]);
      return;
    }
    let cancelled = false;
    const fetchIssues = () => {
      Promise.resolve(listHarnessIssuesForSession(sessionId))
        .then((rows) => {
          // Defend against a mocked/misbehaving backend resolving null/undefined
          // instead of rejecting — harnessIssues.length below assumes an array.
          if (!cancelled) setHarnessIssues(rows ?? []);
        })
        .catch(() => {
          if (!cancelled) setHarnessIssues([]);
        });
    };
    fetchIssues();
    // Poll (not fetch-once) so an issue detected mid-session appears without
    // requiring a session switch — matches the cadence used elsewhere for
    // this same data (App.tsx's 8s poll, HarnessIssuesPanel's 10s poll).
    const id = window.setInterval(fetchIssues, 8_000);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [sessionId]);

  if (timeline.length === 0 && harnessIssues.length === 0) return null;

  const handleScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    const scrollable = el.scrollHeight - el.clientHeight > 48;
    setIsScrollable(scrollable);
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    setPinnedToBottom(!scrollable || distanceFromBottom <= 140);
  };

  return (
    // `inset={false}`: Glass's decorative inset ring is `absolute inset-0`, and
    // inside this scroller it only spans the first viewport of content — a
    // tall reply (e.g. an expanded research trace) scrolled past it showed the
    // ring's bottom edge as a line cutting through the content. The Glass
    // border already frames the transcript.
    <Glass
      inset={false}
      role="log"
      aria-live="polite"
      aria-relevant="additions text"
      aria-label="Chat transcript"
      onScroll={handleScroll}
      className="@container relative mb-2 min-h-0 flex-1 overflow-y-auto custom-scrollbar p-2.5 pb-4"
    >
      <div
        ref={scrollRef}
        onScroll={handleScroll}
        data-persist-eligible={String(persistEligible)}
        className="mx-auto flex w-full max-w-[900px] flex-col gap-2 pb-3"
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <ChatVerbosityControl value={verbosity} onChange={setVerbosity} />
          <div className="inline-flex items-center gap-1.5 rounded-xl border border-border-subtle bg-overlay-subtle/80 p-0.5">
            {branchBanner && (
              <span
                data-testid="chat-session-branch-badge"
                className="inline-flex items-center gap-1 rounded-lg border border-brass/35 bg-brass/10 px-2 py-0.5 font-mono text-[11px] font-semibold text-accent-default"
              >
                <Icon.branch className="size-3 shrink-0" aria-hidden="true" />
                <span>{branchBanner}</span>
              </span>
            )}
            <Tooltip content="Consensus Comparison (2–4 models)" side="bottom">
              <button
                type="button"
                data-testid="chat-consensus-trigger"
                disabled={consensusBusy}
                onClick={handleRunConsensus}
                className="relative inline-flex size-7 items-center justify-center rounded-lg border border-transparent text-text-muted transition hover:border-brass/40 hover:bg-brass/10 hover:text-brass"
              >
                <Icon.users className="size-3.5 shrink-0" aria-hidden="true" />
                <span className="sr-only">Consensus (2–4)</span>
              </button>
            </Tooltip>
            <Tooltip content="Compare Divergent Branches" side="bottom">
              <button
                type="button"
                data-testid="chat-branch-compare-trigger"
                onClick={handleOpenBranchComparison}
                className="relative inline-flex size-7 items-center justify-center rounded-lg border border-transparent text-text-muted transition hover:border-brass/40 hover:bg-brass/10 hover:text-brass"
              >
                <Icon.branch className="size-3.5 shrink-0" aria-hidden="true" />
                <span className="sr-only">Compare Branches</span>
              </button>
            </Tooltip>
            <Tooltip content="Toggle Side-by-Side Arena Comparison" side="bottom">
              <button
                type="button"
                data-testid="chat-arena-compare-toggle"
                aria-pressed={arenaModeEnabled}
                onClick={() => {
                  const next = !arenaModeEnabled;
                  setArenaModeEnabled(next);
                  if (next && !arenaComparison) {
                    handleRunArenaCompare();
                  }
                }}
                className={`relative inline-flex size-7 items-center justify-center rounded-lg border transition ${
                  arenaModeEnabled
                    ? 'border-brass/50 bg-brass/20 text-brass shadow-xs'
                    : 'border-transparent text-text-muted hover:border-brass/40 hover:bg-brass/10 hover:text-brass'
                }`}
              >
                <Icon.gladiusShield className="size-3.5 shrink-0" aria-hidden="true" />
                <span className="sr-only">Arena Compare</span>
              </button>
            </Tooltip>
          </div>
        </div>
        {chunkedWindow.hasMoreOlder && (
          <div className="flex justify-center">
            <button
              type="button"
              data-testid="chat-load-older-chunks"
              onClick={() => setChunksLoaded((c) => c + 1)}
              className="rounded-lg border border-border-subtle bg-overlay-subtle px-3 py-1 font-mono text-[11px] text-text-muted transition hover:border-brass/40 hover:text-brass"
            >
              Load older turns ({chunkedWindow.totalItems - chunkedWindow.loadedCount} earlier)
            </button>
          </div>
        )}
        {harnessIssues.length > 0 && (
          <div className="mb-1 flex flex-col gap-1 border-b border-border-subtle pb-2">
            {harnessIssues.map((issue) => (
              <HarnessIssueSummary key={issue.id} issue={issue} />
            ))}
          </div>
        )}
        {visibleTimeline.map((row) => {
          if (row.kind === 'message') {
            return (
              <MessageBubble
                key={row.id}
                message={row.message}
                projectId={projectId}
                onExcludeSkill={onExcludeSkill}
                onNavigate={onNavigate}
                verbosity={verbosity}
                onForkTurn={sessionId ? handleForkTurn : undefined}
                onRewindTurn={sessionId ? handleRewindTurn : undefined}
                onEditInPlace={handleEditInPlace}
                onEditAndRegenerate={handleEditAndRegenerate}
                onRegenerateTurn={handleRegenerateTurn}
                onCompactUpTo={handleCompactUpTo}
              />
            );
          }
          if (row.kind === 'status') {
            return <StatusLine key={row.id} phase={row.phase} elapsedMs={row.elapsedMs} />;
          }
          return (
            <div key={row.id} className="self-start px-1 font-mono text-[11px] text-text-muted">
              Done · ${row.costUsd.toFixed(4)}
            </div>
          );
        })}

        {consensusError && (
          <div
            role="alert"
            data-testid="consensus-error-banner"
            className="rounded-lg border border-danger/40 bg-danger/10 px-3 py-2 font-mono text-xs text-danger"
          >
            Consensus run failed: {consensusError}
          </div>
        )}

        {consensusLegs && consensusLegs.length >= 2 && (
          <ConsensusGridView
            legs={consensusLegs}
            synthesis={consensusSynthesis}
            onAdoptVariant={handleAdoptConsensusVariant}
          />
        )}

        {branchComparison && (
          <BranchComparisonModal
            title="LCA Branch Divergence Inspector"
            leftLabel="Active Thread Branch"
            rightLabel="Divergent Candidate Branch"
            divergence={branchComparison}
            onClose={() => setBranchComparison(null)}
          />
        )}

        {arenaModeEnabled && arenaComparison && (
          <ArenaComparisonCard
            comparison={arenaComparison}
            voteOutcome={arenaVoteOutcome}
            busy={arenaBusy}
            onVote={handleArenaVote}
            renderContent={renderStructuredMessageText}
          />
        )}

        {timeline.length <= 2 && (
          <div
            data-testid="chat-session-brief-deck"
            className="mt-3 flex flex-col gap-2.5 rounded-2xl border border-brass/25 bg-bg-elevated/70 p-3 backdrop-blur-xs"
          >
            <div className="flex items-center justify-between gap-2">
              <span className="inline-flex items-center gap-2 font-display text-[11px] font-semibold uppercase tracking-[0.13em] text-accent-default">
                <Icon.spark className="size-3.5 shrink-0" aria-hidden="true" />
                <span>Ask the Sanctuary Orchestrator</span>
              </span>
              <span className="font-mono text-[11px] text-text-muted">Click any prompt to run</span>
            </div>
            <ChatExampleQuestionCards compact />
          </div>
        )}

        {!pinnedToBottom && isScrollable && (
          <div className="pointer-events-none sticky bottom-2 flex justify-end pr-2">
            <button
              type="button"
              data-testid="chat-scroll-latest"
              onClick={() => {
                setPinnedToBottom(true);
                const el = scrollRef.current;
                const scroller = el?.parentElement ?? el;
                if (scroller) scroller.scrollTop = scroller.scrollHeight;
              }}
              className="pointer-events-auto inline-flex items-center gap-1 rounded-full border border-brass/50 bg-bg-elevated/95 px-3 py-1 font-mono text-[11px] font-semibold text-text-primary shadow-lg transition hover:bg-brass/15"
            >
              <Icon.arrowDown className="size-3 shrink-0" aria-hidden="true" />
              <span>Latest</span>
            </button>
          </div>
        )}
      </div>
    </Glass>
  );
}
