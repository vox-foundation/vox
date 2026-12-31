import React, { useEffect, useMemo, useRef, useState } from 'react';
import { Glass } from '../../ui/Glass';
import { Icon, PlanStepGlyph } from '../../ui/Icons';
import { VoxSelect, type VoxSelectOption } from '../../ui/Select';
import { ContextWindowMeter } from './ContextWindowMeter';
import {
  CapabilitiesPanel,
  type CapabilityMcpItem,
  type CapabilityPrecedence,
  type CapabilitySkillItem,
  type CapabilitySpokeItem,
  type CapabilityTriggerMode,
} from './CapabilitiesPanel';
import { useLabel } from '../../../hooks/useLanguage';
import { useMetricSeries, type MetricPoint } from '../../../hooks/useMetricSeries';
import {
  getContextBudget,
  invokeCmd,
  setContextBudgetStrategy,
  clearSessionToolResults,
  getSessionContextPins,
  setSessionContextPins,
  getSessionChatPosture,
  hopperSubmit,
  hopperRename,
  hopperSetRepository,
  hopperCancel,
  hopperMarkDone,
  hopperReopen,
  hopperReprioritize,
  editOrchestratorTask,
  setOrchestratorTaskRepository,
  reorderOrchestratorTask,
  cancelOrchestratorTask,
  doubtOrchestratorTask,
  forceOrchestratorVerify,
  getActiveTransportRouteStatus,
  vcsCheckpointCapture,
  vcsCheckpointList,
  vcsCheckpointRestore,
  type ContextBudgetPayload,
  type VcsCheckpointRecordDto,
} from '../../../transport';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { navigateToOrchestrationEntity } from '../../../lib/orchestrationDeepLink';
import { formatTaskHandle } from '../../../lib/taskHandle';
import { priorityLabel, TASK_PRIORITY_WIRE } from '../../../lib/taskPriority';
import { SessionInteropModal } from './SessionInteropModal';
import { PromptEnvelopeInspectorModal } from './PromptEnvelopeInspectorModal';
import type { ChatMessage } from '../../../lib/chatCorrelation';
import { modelStateHint, type RailRouting } from '../../../lib/routingSummary';
import {
  getTaskLedgerSnapshot,
  makeTaskLedgerScopeKey,
  recordTaskLedgerOp,
  TASK_LEDGER_DELTA_EVENT,
  type TaskLedgerDeltaEventDetail,
} from '../../../lib/taskLedgerSync';
import type { CompactionAuditDto, PostureAuditDto, SessionChatPostureDto } from '../../../types/tauri';
import type { TurnEventDto } from '../../../types/dashboard';
import {
  ChatCvFlywheelReceipt,
  CV_FLYWHEEL_LATEST_EVENT,
  CV_FLYWHEEL_PLUS_ONE_EVENT,
  CV_FLYWHEEL_PROMOTE_EVENT,
} from './ChatCvFlywheelReceipt';

export interface SessionContextPin {
  id: string;
  label: string;
  kind?: string;
  value?: string;
  scope?: string;
}

function inferContextPinMeta(label: string): { kind: 'kb' | 'rule' | 'file'; value: string } {
  if (label.startsWith('@kb:')) return { kind: 'kb', value: label.slice(4) };
  if (label.startsWith('@rule:')) return { kind: 'rule', value: label.slice(6) };
  if (label.startsWith('@file:')) return { kind: 'file', value: label.slice(6) };
  if (label.startsWith('@')) return { kind: 'rule', value: label.slice(1) };
  return { kind: 'file', value: label };
}

export const DEFAULT_SESSION_CONTEXT_PINS: SessionContextPin[] = [];

export interface ChatExecutionTask {
  id: string;
  title: string;
  status?: string;
  priority?: number;
  origin?: 'hopper' | 'orchestrator' | 'plan';
  handle?: string;
  orchTaskId?: number | null;
  /** Target repository id scoped to this task, when assigned. */
  repositoryId?: string | null;
  /** Derived from orchestrator lock activity, Phase 5 D-13. */
  lock?: { resourceId: string; state: 'holding' | 'waiting' };
}

const isTaskTerminal = (task: ChatExecutionTask): boolean => {
  const st = (task.status ?? '').toLowerCase();
  return st === 'completed' || st === 'done' || st === 'cancelled' || st === 'failed';
};

const isTaskHiddenDone = (task: ChatExecutionTask): boolean => {
  const st = (task.status ?? '').toLowerCase();
  return st === 'completed' || st === 'done' || st === 'cancelled';
};

const taskKey = (task: Pick<ChatExecutionTask, 'id' | 'handle'>): string =>
  task.handle ?? task.id;

const resolveOrchTaskId = (task: ChatExecutionTask): number | null => {
  if (task.orchTaskId != null && Number.isFinite(task.orchTaskId) && Number.isInteger(task.orchTaskId) && task.orchTaskId >= 0) {
    return task.orchTaskId;
  }
  if (task.origin === 'orchestrator') {
    const trimmed = task.id.trim();
    if (!trimmed) return null;
    const parsed = Number(trimmed);
    if (Number.isFinite(parsed) && Number.isInteger(parsed) && parsed >= 0) {
      return parsed;
    }
  }
  return null;
};

const cyclePriorityWire = (current: number): number => {
  if (current === TASK_PRIORITY_WIRE.background) return TASK_PRIORITY_WIRE.normal;
  if (current === TASK_PRIORITY_WIRE.normal) return TASK_PRIORITY_WIRE.urgent;
  return TASK_PRIORITY_WIRE.background;
};

export type ChatCompactionAudit = Partial<CompactionAuditDto> & {
  compacted?: boolean;
  summarizer_model?: string | null;
  summarizer_fallback?: boolean;
  prefix_stable?: boolean;
};

const COMPACTION_STRATEGY_OPTIONS: readonly VoxSelectOption[] = [
  { value: 'balanced', label: 'Balanced' },
  { value: 'aggressive', label: 'Compact' },
  { value: 'conservative', label: 'Keep more' },
];

const POSTURE_AUDIT_CHIP_KEYS: readonly (readonly [string, string])[] = [
  ['tier', 'tier'],
  ['mode', 'mode'],
  ['strategy', 'strategy'],
  ['oversight_level', 'oversight'],
];

function readStringField(obj: object | null | undefined, key: string): string | null {
  if (!obj || typeof obj !== 'object') return null;
  const val = (obj as Record<string, unknown>)[key];
  return typeof val === 'string' && val.trim().length > 0 ? val.trim() : null;
}

export interface ChatLiveAgentRow {
  id: number;
  codename: string;
  paused?: boolean;
  in_progress?: boolean;
  current_phase?: string | null;
  project_id?: string | null;
  repository_id?: string | null;
  session_id?: string | null;
  task_id?: string | null;
}

export interface ChatFileLockRow {
  repository_id?: string;
  path: string;
  agent_id?: string | number;
}

export interface ChatResourceLockRow {
  resource_id: string;
  holder?: string;
}

export type ChatTransportMode = 'local_daemon' | 'remote_gateway' | 'replaying';

const TRANSPORT_MODE_LABELS: Record<ChatTransportMode, string> = {
  local_daemon: 'Local Daemon',
  remote_gateway: 'Remote Gateway',
  replaying: 'Replaying...',
};

export interface ChatExecutionRailProps {
  tasks: ChatExecutionTask[];
  /** The engine's routing pick for the next turn (App's one routing query); the section is hidden when null. */
  routing?: RailRouting | null;
  /** This session's spend — the one money figure the rail owns (global spend lives in the status bar). */
  sessionSpentUsd?: number | null;
  /** Active project capsule id — partitions task ledger and event scopes. */
  projectId?: string | null;
  /** Active chat session id — passed to get_context_budget so the meter shows real token usage. */
  sessionId?: string | null;
  /** Opens the inline Routing panel (folded Matrix surface — gui-ia-blueprint: matrix → chat rail). */
  onOpenRouting?: () => void;
  /** Optional navigation handler for quick surface links in the session audit deck. */
  onNavigate?: (viewKey: string) => void;
  /** Completed assistant turns in this session (`countCompletedTurns`); each change re-reads the context budget. */
  turnsCompleted?: number;
  /** Optional turn-level BPE compaction audit receipt from `vox_chat_message`. */
  compactionAudit?: ChatCompactionAudit | null;
  /** Optional turn-level session posture audit receipt from `vox_chat_message`. */
  postureAudit?: PostureAuditDto | Record<string, unknown> | null;
  /** Optional latest CV Flywheel receipt for the active session. */
  cvFlywheelReceipt?: TurnEventDto | null;
  /** Active target repository id within the current capsule. */
  activeRepoId?: string | null;
  /** Repositories attached to the active capsule for quick target-repo switching. */
  capsuleRepos?: readonly { repository_id: string; access_mode: string }[];
  /** Called when the user selects a target repository from the rail. */
  onSelectRepo?: (repositoryId: string) => void;
  /** Called when the user changes a task's target repository inline in the task list. */
  onSetTaskRepo?: (task: ChatExecutionTask, repositoryId: string | null) => void | Promise<void>;
  /** Active orchestrator agents surfaced in the collapsible Live Activity & Locks deck. */
  liveAgents?: readonly ChatLiveAgentRow[];
  /** Active file locks surfaced in the Live Activity & Locks deck. */
  fileLocks?: readonly ChatFileLockRow[];
  /** Active resource locks surfaced in the Live Activity & Locks deck. */
  resourceLocks?: readonly ChatResourceLockRow[];
  /** Current live transport mode surfaced in the Live Activity & Locks deck pill. */
  transportMode?: ChatTransportMode;
  /** Called when the user clicks Pause on an active agent row. */
  onPauseAgent?: (agentId: number) => void;
  /** Called when the user clicks Resume on a paused agent row. */
  onResumeAgent?: (agentId: number) => void;
}

/** Finished assistant replies (done or failed): the rail re-reads the context budget when this grows. */
export function countCompletedTurns(messages: ChatMessage[]): number {
  return messages.filter((m) => m.role === 'assistant' && (m.status === 'done' || m.status === 'failed')).length;
}

export function sessionSpendSeriesKey(sessionId?: string | null): string {
  return sessionId ? `chat.session-spend.${sessionId}` : 'chat.session-spend';
}

function formatOpenRouterSpend(usd: number): string {
  return `$${usd.toFixed(2)}`;
}

function SessionSpendSpark({ series }: { series: MetricPoint[] }) {
  const width = 40;
  const height = 16;
  const values = series.map((p) => p.v);
  const min = Math.min(...values);
  const max = Math.max(...values);
  const range = max - min;
  const pad = 1;
  const innerW = width - pad * 2;
  const innerH = height - pad * 2;
  const d = values
    .map((v, i) => {
      const x = pad + (values.length === 1 ? innerW / 2 : (i / (values.length - 1)) * innerW);
      const y = range === 0 ? height / 2 : pad + innerH - ((v - min) / range) * innerH;
      return `${i === 0 ? 'M' : 'L'}${x.toFixed(2)},${y.toFixed(2)}`;
    })
    .join(' ');

  return (
    <svg
      data-testid="execution-rail-spend-spark"
      width={40}
      height={16}
      viewBox="0 0 40 16"
      aria-hidden="true"
      className="shrink-0 text-brass"
    >
      <path d={d} fill="none" stroke="currentColor" strokeWidth="1" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

function Segment({
  testId,
  label,
  value,
  onClick,
  trailing,
}: {
  testId: string;
  label: string;
  value: string;
  onClick?: () => void;
  trailing?: React.ReactNode;
}) {
  const className =
    'inline-flex w-full items-center justify-between gap-2 rounded-sm px-2 py-1 text-[11px] text-text-muted transition hover:bg-overlay-subtle hover:text-text-secondary';

  const body = (
    <>
      <span className="uppercase tracking-[0.08em] text-text-muted">{label}</span>
      <span className="flex min-w-0 items-center gap-1">
        {trailing}
        <span className="font-mono tabular-nums text-text-secondary">{value}</span>
      </span>
    </>
  );

  if (onClick) {
    return (
      <button type="button" data-testid={testId} onClick={onClick} className={className}>
        {body}
      </button>
    );
  }

  return (
    <div data-testid={testId} className={className}>
      {body}
    </div>
  );
}

function SessionSpendTrack({
  sessionId,
  sessionSpentUsd,
}: {
  sessionId?: string | null;
  sessionSpentUsd: number;
}) {
  const { series, append } = useMetricSeries(sessionSpendSeriesKey(sessionId), []);
  const prev = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (prev.current !== sessionSpentUsd) {
      prev.current = sessionSpentUsd;
      append(sessionSpentUsd);
    }
  }, [sessionSpentUsd, append]);
  return (
    <Segment
      testId="execution-rail-session"
      label="Session"
      value={formatOpenRouterSpend(sessionSpentUsd)}
      trailing={
        series.length >= 2 ? <SessionSpendSpark series={series} /> : null
      }
    />
  );
}

export function ChatExecutionRail({
  tasks,
  routing = null,
  sessionSpentUsd,
  projectId = null,
  sessionId,
  onOpenRouting,
  onNavigate,
  turnsCompleted = 0,
  compactionAudit = null,
  postureAudit = null,
  cvFlywheelReceipt = null,
  activeRepoId = null,
  capsuleRepos,
  onSelectRepo,
  onSetTaskRepo,
  liveAgents = [],
  fileLocks = [],
  resourceLocks = [],
  transportMode = 'local_daemon',
  onPauseAgent,
  onResumeAgent,
}: ChatExecutionRailProps) {
  const [liveActivityOpen, setLiveActivityOpen] = useState(true);
  const validSessionId = sessionId?.trim() || '';
  const scopeKey = makeTaskLedgerScopeKey(projectId, validSessionId);
  const scopeGenRef = useRef(0);
  const [liveCvReceipt, setLiveCvReceipt] = useState<TurnEventDto | null>(null);
  const [cvActionNotice, setCvActionNotice] = useState<string | null>(null);
  const [promotedCvSurfaces, setPromotedCvSurfaces] = useState<Record<string, boolean>>({});

  useEffect(() => {
    setLiveCvReceipt(null);
    setCvActionNotice(null);
    setPromotedCvSurfaces({});
  }, [sessionId]);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const sanitizeCvSurface = (raw: unknown): string => {
      if (typeof raw !== 'string') return 'surface';
      const cleaned = raw.replace(/[\u0000-\u001f\u007f]/g, '').trim().slice(0, 120);
      return cleaned || 'surface';
    };
    const matchesActiveSession = (evSessionId: unknown): boolean => {
      if (typeof sessionId !== 'string' || !sessionId.trim()) return true;
      if (typeof evSessionId !== 'string' || !evSessionId.trim()) return false;
      return evSessionId.trim() === sessionId.trim();
    };
    const onCvEvent = (ev: Event) => {
      const detail = (ev as CustomEvent<TurnEventDto>).detail;
      if (
        detail &&
        (detail.kind === 'cv_flywheel_pass' || detail.kind === 'cv_flywheel_verdict') &&
        matchesActiveSession(detail.session_id)
      ) {
        setLiveCvReceipt(detail);
      }
    };
    const onPlusOne = (ev: Event) => {
      const detail = (ev as CustomEvent<{ surfaceId?: string; sessionId?: string | null }>).detail;
      if (!matchesActiveSession(detail?.sessionId)) return;
      const surface = sanitizeCvSurface(detail?.surfaceId);
      setCvActionNotice(`Queued +1 CV pass prompt for ${surface}`);
      window.dispatchEvent(
        new CustomEvent('vox:dispatch-prompt', {
          detail: {
            prompt: `Run +1 CV Flywheel verification pass on ${surface} and repair any remaining visual layout or contrast findings.`,
            autoSubmit: false,
          },
        }),
      );
    };
    const onPromote = (ev: Event) => {
      const detail = (ev as CustomEvent<{ surfaceId?: string; sessionId?: string | null }>).detail;
      if (!matchesActiveSession(detail?.sessionId)) return;
      const surface = sanitizeCvSurface(detail?.surfaceId);
      setPromotedCvSurfaces((prev) => ({ ...prev, [surface]: true }));
      setCvActionNotice(`Baseline promoted for ${surface}`);
    };
    window.addEventListener(CV_FLYWHEEL_LATEST_EVENT, onCvEvent);
    window.addEventListener(CV_FLYWHEEL_PLUS_ONE_EVENT, onPlusOne);
    window.addEventListener(CV_FLYWHEEL_PROMOTE_EVENT, onPromote);
    return () => {
      window.removeEventListener(CV_FLYWHEEL_LATEST_EVENT, onCvEvent);
      window.removeEventListener(CV_FLYWHEEL_PLUS_ONE_EVENT, onPlusOne);
      window.removeEventListener(CV_FLYWHEEL_PROMOTE_EVENT, onPromote);
    };
  }, [sessionId]);
  const effectiveCvReceipt = cvFlywheelReceipt ?? liveCvReceipt;
  const [budget, setBudget] = useState<ContextBudgetPayload | null>(null);
  const [strategyNotice, setStrategyNotice] = useState<{ kind: 'saving' | 'saved' | 'error'; text: string } | null>(null);
  const strategyReqSeqRef = useRef(0);
  const pinReqSeqRef = useRef(0);
  const repoReqSeqRef = useRef<Map<string, number>>(new Map());
  const [reclaimedToolTokens, setReclaimedToolTokens] = useState<number>(0);
  const budgetSessionRef = useRef(sessionId);
  const [sessionPosture, setSessionPosture] = useState<SessionChatPostureDto | null>(null);
  const [ledgerRev, setLedgerRev] = useState<number>(() => getTaskLedgerSnapshot(scopeKey).rev);
  const [pendingDeltasCount, setPendingDeltasCount] = useState<number>(
    () => getTaskLedgerSnapshot(scopeKey).pendingDeltas.length,
  );
  const [gitCheckpoints, setGitCheckpoints] = useState<VcsCheckpointRecordDto[]>([]);
  const [restoredRefBanner, setRestoredRefBanner] = useState<string | null>(null);
  const [sessionInteropOpen, setSessionInteropOpen] = useState(false);
  const [envelopeModalOpen, setEnvelopeModalOpen] = useState(false);
  const [capSkills, setCapSkills] = useState<CapabilitySkillItem[]>([]);
  const [capMcpServers, setCapMcpServers] = useState<CapabilityMcpItem[]>([]);
  const [capSpokes, setCapSpokes] = useState<CapabilitySpokeItem[]>([]);
  const activeRouteStatus = useMemo(() => getActiveTransportRouteStatus(), []);

  useEffect(() => {
    let cancelled = false;
    const callMcp = (tool: string, args: Record<string, unknown> = {}) => {
      if (typeof invokeCmd !== 'function') {
        return Promise.resolve(null);
      }
      return invokeCmd<{ result?: unknown }>('invoke_mcp_tool', { tool, args })
        .then((res) => {
          const inner = res?.result;
          if (inner && typeof inner === 'object' && 'data' in inner) {
            return (inner as { data?: unknown }).data ?? null;
          }
          return inner ?? null;
        })
        .catch((err) => {
          console.warn(`ChatExecutionRail capability fetch failed for ${tool}:`, err);
          return null;
        });
    };

    const classifyPrecedence = (id: string): CapabilityPrecedence => {
      const norm = id.trim().replace(/^superpowers:/i, '').toLowerCase();
      if (norm.startsWith('gsd-')) return 'gsd_primary';
      if (norm === 'brainstorming') return 'brainstorm_upstream';
      if (
        [
          'writing-plans',
          'executing-plans',
          'subagent-driven-development',
          'dispatching-parallel-agents',
          'verification-before-completion',
          'requesting-code-review',
          'finishing-a-development-branch',
        ].includes(norm)
      ) {
        return 'shadowed_by_gsd';
      }
      return 'standard';
    };

    void Promise.all([
      callMcp('vox_skill_list'),
      callMcp('vox_list_mcp_servers'),
      callMcp('vox_local_model_status'),
    ]).then(([skillRaw, mcpRaw, spokeRaw]) => {
      if (cancelled) return;
      if (Array.isArray(skillRaw)) {
        const mappedSkills: CapabilitySkillItem[] = skillRaw
          .filter((item): item is Record<string, unknown> => Boolean(item && typeof item === 'object'))
          .map((item) => {
            const id = String(item.id ?? item.name ?? '');
            const name = String(item.name ?? id);
            const desc = String(item.description ?? '');
            return {
              id,
              name,
              precedence: classifyPrecedence(id),
              triggerMode: 'auto_trigger',
              syncState: 'local_only',
              active: false,
              estimatedTokens: Math.max(16, Math.ceil(desc.length / 4)),
              passRateLiftPct: null,
              suggestedTweak: null,
              instructions: desc,
            };
          });
        setCapSkills(mappedSkills);
      }
      if (mcpRaw && typeof mcpRaw === 'object' && Array.isArray((mcpRaw as { mcps?: unknown }).mcps)) {
        const mcps = (mcpRaw as { mcps: Array<Record<string, unknown>> }).mcps;
        setCapMcpServers(
          mcps.map((m) => {
            const name = String(m.mcp_name ?? m.alias ?? 'mcp');
            const toolCount = Number(m.tool_count ?? 0);
            return {
              id: name,
              name,
              toolCount,
              estimatedTokens: toolCount * 120,
              active: toolCount > 0,
            };
          }),
        );
      }
      if (spokeRaw && typeof spokeRaw === 'object') {
        const s = spokeRaw as Record<string, unknown>;
        const activeModel = typeof s.active_model === 'string' && s.active_model.trim() ? s.active_model.trim() : null;
        if (activeModel) {
          setCapSpokes([
            {
              id: activeModel,
              vramMb: Number(s.vram_mb ?? 0),
              active: Boolean(s.running ?? true),
            },
          ]);
        }
      }
    });

    return () => {
      cancelled = true;
    };
  }, [sessionId]);

  useEffect(() => {
    if (!validSessionId) {
      setGitCheckpoints([]);
      return;
    }
    let cancelled = false;
    const capturedGen = scopeGenRef.current;
    void vcsCheckpointList(validSessionId)
      .then((rows) => {
        if (!cancelled && scopeGenRef.current === capturedGen) setGitCheckpoints(rows);
      })
      .catch((err) => {
        if (!cancelled && scopeGenRef.current === capturedGen) {
          console.warn('ChatExecutionRail checkpoint list failed:', err);
          setRestoredRefBanner(`Checkpoint load error: ${sanitizeErrorForToast(err)}`);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [validSessionId, turnsCompleted]);

  const handleCaptureCheckpoint = () => {
    if (!validSessionId) return;
    const capturedGen = scopeGenRef.current;
    void vcsCheckpointCapture(validSessionId)
      .then((rec) => {
        if (scopeGenRef.current !== capturedGen) return;
        setGitCheckpoints((prev) => [...prev, rec]);
        setRestoredRefBanner(`Captured ${rec.ref_name}`);
      })
      .catch((err) => {
        if (scopeGenRef.current !== capturedGen) return;
        setRestoredRefBanner(
          `Checkpoint error: ${err instanceof Error ? err.message : 'failed'}`,
        );
      });
  };

  const handleRestoreCheckpoint = (targetTurn: number) => {
    if (!validSessionId) return;
    const capturedGen = scopeGenRef.current;
    void vcsCheckpointRestore(validSessionId, targetTurn)
      .then((res) => {
        if (scopeGenRef.current !== capturedGen) return;
        setGitCheckpoints((prev) => prev.filter((c) => c.turn_count <= targetTurn));
        setRestoredRefBanner(`Restored ${res.ref_name}`);
      })
      .catch((err) => {
        if (scopeGenRef.current !== capturedGen) return;
        setRestoredRefBanner(
          `Restore error: ${err instanceof Error ? err.message : 'failed'}`,
        );
      });
  };

  useEffect(() => {
    if (!validSessionId) {
      setSessionPosture(null);
      return;
    }
    let cancelled = false;
    const capturedGen = scopeGenRef.current;
    void getSessionChatPosture(validSessionId)
      .then((dto) => {
        if (!cancelled && scopeGenRef.current === capturedGen && dto && typeof dto === 'object') {
          setSessionPosture(dto);
        }
      })
      .catch((err) => {
        if (!cancelled && scopeGenRef.current === capturedGen) {
          console.warn('ChatExecutionRail session posture load failed:', err);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [validSessionId, turnsCompleted]);

  useEffect(() => {
    const onPostureSync = (ev: Event) => {
      const custom = ev as CustomEvent<{
        posture?: SessionChatPostureDto;
        sessionId?: string | null;
        projectId?: string | null;
      }>;
      const evSid = typeof custom.detail?.sessionId === 'string' ? custom.detail.sessionId.trim() : '';
      if (!validSessionId || !evSid || evSid !== validSessionId) {
        return;
      }
      if (
        custom.detail?.projectId !== undefined &&
        (custom.detail.projectId ?? null) !== (projectId ?? null)
      ) {
        return;
      }
      if (custom.detail?.posture) {
        setSessionPosture(custom.detail.posture);
      }
    };
    window.addEventListener('vox:session-posture-change', onPostureSync);
    return () => window.removeEventListener('vox:session-posture-change', onPostureSync);
  }, [validSessionId, projectId]);

  const [addedTasks, setAddedTasks] = useState<ChatExecutionTask[]>([]);
  const [taskEdits, setTaskEdits] = useState<
    Record<string, { title?: string; status?: string; priority?: number; repositoryId?: string | null }>
  >({});
  const [removedTaskIds, setRemovedTaskIds] = useState<Set<string>>(new Set());
  const [editingTaskId, setEditingTaskId] = useState<string | null>(null);
  const [editingTaskDraft, setEditingTaskDraft] = useState<string>('');
  const [newTaskTitle, setNewTaskTitle] = useState<string>('');
  const [taskError, setTaskError] = useState<string | null>(null);
  const [showDoneTasks, setShowDoneTasks] = useState<boolean>(false);
  const tasksRef = useRef(tasks);
  tasksRef.current = tasks;

  const [contextPins, setContextPins] = useState<SessionContextPin[]>([]);
  const [pinError, setPinError] = useState<string | null>(null);
  const [editingPinId, setEditingPinId] = useState<string | null>(null);
  const [editingPinDraft, setEditingPinDraft] = useState<string>('');
  const [newPinLabel, setNewPinLabel] = useState<string>('');

  const prevScopeKeyRef = useRef<string>(scopeKey);
  useEffect(() => {
    if (prevScopeKeyRef.current === scopeKey) return;
    prevScopeKeyRef.current = scopeKey;
    scopeGenRef.current += 1;
    strategyReqSeqRef.current += 1;
    pinReqSeqRef.current += 1;
    repoReqSeqRef.current.clear();
    setAddedTasks([]);
    setTaskEdits({});
    setRemovedTaskIds(new Set());
    setEditingTaskId(null);
    setTaskError(null);
    setContextPins([]);
    setPinError(null);
    setEditingPinId(null);
    setSessionPosture(null);
    setGitCheckpoints([]);
    setRestoredRefBanner(null);
    setReclaimedToolTokens(0);
    setBudget(null);
    setStrategyNotice(null);
    const snap = getTaskLedgerSnapshot(scopeKey);
    setLedgerRev(snap.rev);
    setPendingDeltasCount(snap.pendingDeltas.length);
  }, [scopeKey]);

  const reportTaskError = (err: unknown) => {
    setTaskError(sanitizeErrorForToast(err));
  };

  useEffect(() => {
    const onLedgerDelta = (ev: Event) => {
      const custom = ev as CustomEvent<TaskLedgerDeltaEventDetail>;
      const detail = custom.detail;
      if (!detail || detail.scopeKey !== scopeKey) return;
      setLedgerRev(detail.snapshot.rev);
      setPendingDeltasCount(detail.snapshot.pendingDeltas.length);
      const { delta } = detail;
      if (!delta) return;
      if (delta.origin === 'plan') return;
      if (delta.sessionId !== undefined && (delta.sessionId ?? null) !== (sessionId ?? null)) {
        return;
      }
      const deltaOrigin: 'hopper' | 'orchestrator' =
        delta.origin === 'orchestrator' ? 'orchestrator' : 'hopper';
      const numericId = Number(delta.taskId);
      const hasNumericId = Number.isInteger(numericId) && numericId >= 0;
      const deltaHandle =
        deltaOrigin === 'orchestrator' && hasNumericId
          ? formatTaskHandle({ origin: 'orchestrator', taskId: numericId })
          : formatTaskHandle({ origin: 'hopper', itemId: delta.taskId });
      const existing = tasksRef.current.find(
        (t) => t.id === delta.taskId && (delta.origin == null || (t.origin ?? 'hopper') === deltaOrigin),
      );
      const key = existing ? taskKey(existing) : deltaHandle;
      if (delta.kind === 'add' && delta.title) {
        setAddedTasks((prev) =>
          prev.some((t) => taskKey(t) === key || t.id === delta.taskId)
            ? prev
            : [
                ...prev,
                {
                  id: delta.taskId,
                  title: delta.title!,
                  status: delta.status ?? 'pending',
                  priority: delta.priority ?? TASK_PRIORITY_WIRE.normal,
                  origin: deltaOrigin,
                  handle: deltaHandle,
                  orchTaskId: deltaOrigin === 'orchestrator' && hasNumericId ? numericId : null,
                },
              ],
        );
      } else if (delta.kind === 'edit' && delta.title) {
        setTaskEdits((prev) => ({
          ...prev,
          [key]: { ...prev[key], title: delta.title },
        }));
      } else if (delta.kind === 'status' && delta.status) {
        setTaskEdits((prev) => ({
          ...prev,
          [key]: { ...prev[key], status: delta.status },
        }));
      } else if (delta.kind === 'priority' && delta.priority != null) {
        setTaskEdits((prev) => ({
          ...prev,
          [key]: { ...prev[key], priority: delta.priority },
        }));
      } else if (delta.kind === 'remove') {
        setRemovedTaskIds((prev) => {
          const next = new Set(prev);
          next.add(key);
          return next;
        });
      }
    };
    window.addEventListener(TASK_LEDGER_DELTA_EVENT, onLedgerDelta);
    return () => window.removeEventListener(TASK_LEDGER_DELTA_EVENT, onLedgerDelta);
  }, [sessionId, scopeKey]);

  useEffect(() => {
    const onPinsSync = (ev: Event) => {
      const custom = ev as CustomEvent<{
        pins?: SessionContextPin[];
        source?: string;
        sessionId?: string | null;
        projectId?: string | null;
      }>;
      const evSid = typeof custom.detail?.sessionId === 'string' ? custom.detail.sessionId.trim() : '';
      if (!validSessionId || !evSid || evSid !== validSessionId) {
        return;
      }
      if (
        custom.detail?.projectId !== undefined &&
        (custom.detail.projectId ?? null) !== (projectId ?? null)
      ) {
        return;
      }
      if (custom.detail?.source !== 'rail' && Array.isArray(custom.detail?.pins)) {
        setContextPins(custom.detail.pins);
      }
    };
    window.addEventListener('vox:context-pins-change', onPinsSync);
    return () => window.removeEventListener('vox:context-pins-change', onPinsSync);
  }, [validSessionId, projectId]);

  useEffect(() => {
    if (!validSessionId) {
      setContextPins([]);
      return;
    }
    let cancelled = false;
    const capturedGen = scopeGenRef.current;
    void getSessionContextPins(validSessionId)
      .then((pins) => {
        if (!cancelled && scopeGenRef.current === capturedGen && Array.isArray(pins)) {
          setContextPins(pins);
        }
      })
      .catch((err) => {
        if (!cancelled && scopeGenRef.current === capturedGen) {
          console.warn('ChatExecutionRail context pins load failed:', err);
          setPinError(sanitizeErrorForToast(err) || 'Failed to load context pins');
        }
      });
    return () => {
      cancelled = true;
    };
  }, [validSessionId]);

  const broadcastPins = async (next: SessionContextPin[]) => {
    const prevPins = contextPins;
    setPinError(null);
    setContextPins(next);
    if (!validSessionId) return;
    const capturedGen = scopeGenRef.current;
    const reqSeq = ++pinReqSeqRef.current;
    try {
      await setSessionContextPins(validSessionId, next);
      if (scopeGenRef.current !== capturedGen || pinReqSeqRef.current !== reqSeq) return;
      if (typeof window !== 'undefined') {
        window.dispatchEvent(
          new CustomEvent('vox:context-pins-change', {
            detail: {
              pins: next,
              source: 'rail',
              sessionId: validSessionId,
              projectId: projectId ?? null,
            },
          }),
        );
      }
    } catch (err) {
      if (scopeGenRef.current !== capturedGen || pinReqSeqRef.current !== reqSeq) return;
      setContextPins(prevPins);
      setPinError(sanitizeErrorForToast(err) || 'Failed to save context pins');
    }
  };

  const displayTasks = useMemo(() => {
    const existingKeys = new Set(tasks.map(taskKey));
    const merged = [...tasks, ...addedTasks.filter((a) => !existingKeys.has(taskKey(a)))];
    return merged
      .filter((t) => !removedTaskIds.has(taskKey(t)))
      .map((t) => {
        const patch = taskEdits[taskKey(t)];
        if (!patch) return t;
        return {
          ...t,
          title: patch.title ?? t.title,
          status: patch.status ?? t.status,
          priority: patch.priority ?? t.priority,
          repositoryId: 'repositoryId' in patch ? patch.repositoryId : t.repositoryId,
        };
      });
  }, [tasks, addedTasks, taskEdits, removedTaskIds]);

  const handleAddTask = async () => {
    const trimmed = newTaskTitle.trim();
    if (!trimmed) return;
    const capturedScopeKey = scopeKey;
    const capturedGen = scopeGenRef.current;
    const tempId = `pending-${crypto.randomUUID()}`;
    const initialRepoId = activeRepoId?.trim() || null;
    setTaskError(null);
    setAddedTasks((prev) => [
      ...prev,
      {
        id: tempId,
        title: trimmed,
        status: 'pending',
        priority: TASK_PRIORITY_WIRE.normal,
        origin: 'hopper',
        ...(initialRepoId ? { repositoryId: initialRepoId } : {}),
      },
    ]);
    setNewTaskTitle('');
    try {
      const created = await hopperSubmit(
        trimmed,
        [],
        validSessionId || undefined,
        undefined,
        projectId ?? null,
        initialRepoId,
      );
      const realId = created?.item_id;
      if (!realId) {
        throw new Error('Task created without server item_id');
      }
      const finalTitle = created.intent ?? trimmed;
      const finalPriority = created.priority ?? TASK_PRIORITY_WIRE.normal;
      const createdRepoId = created.repository_id ?? initialRepoId;
      if (scopeGenRef.current === capturedGen) {
        setAddedTasks((prev) =>
          prev.map((t) =>
            t.id === tempId
              ? {
                  ...t,
                  id: realId,
                  title: finalTitle,
                  priority: finalPriority,
                  origin: 'hopper',
                  handle: formatTaskHandle({ origin: 'hopper', itemId: realId }),
                  orchTaskId: created.orch_task_id ?? null,
                  ...(createdRepoId !== null ? { repositoryId: createdRepoId } : {}),
                }
              : t,
          ),
        );
      }
      recordTaskLedgerOp(
        {
          kind: 'add',
          taskId: realId,
          title: finalTitle,
          status: 'pending',
          priority: finalPriority,
          origin: 'hopper',
          sessionId: validSessionId || null,
          actor: 'human',
        },
        capturedScopeKey,
      );
    } catch (err) {
      if (scopeGenRef.current !== capturedGen) return;
      setAddedTasks((prev) => prev.filter((t) => t.id !== tempId));
      reportTaskError(err);
    }
  };

  const restoreTaskEdit = (
    key: string,
    prevPatch:
      | { title?: string; status?: string; priority?: number; repositoryId?: string | null }
      | undefined,
  ) => {
    setTaskEdits((prev) => {
      if (prevPatch === undefined) {
        const next = { ...prev };
        delete next[key];
        return next;
      }
      return { ...prev, [key]: prevPatch };
    });
  };

  useEffect(() => {
    setTaskEdits((prev) => {
      let changed = false;
      const next: typeof prev = { ...prev };
      for (const task of tasks) {
        const key = taskKey(task);
        const patch = next[key];
        if (!patch || !('repositoryId' in patch)) continue;
        if ((task.repositoryId ?? null) === (patch.repositoryId ?? null)) {
          const { repositoryId: _dropped, ...rest } = patch;
          changed = true;
          if (Object.keys(rest).length === 0) {
            delete next[key];
          } else {
            next[key] = rest;
          }
        }
      }
      return changed ? next : prev;
    });
  }, [tasks]);

  const handleSetTaskRepo = (task: ChatExecutionTask, nextValue: string) => {
    setTaskError(null);
    const repositoryId = nextValue.trim() ? nextValue : null;
    const key = taskKey(task);
    const capturedGen = scopeGenRef.current;
    const reqSeq = (repoReqSeqRef.current.get(key) ?? 0) + 1;
    repoReqSeqRef.current.set(key, reqSeq);
    const prevPatch = taskEdits[key];
    setTaskEdits((prev) => ({
      ...prev,
      [key]: { ...prev[key], repositoryId },
    }));
    const onFail = (err: unknown) => {
      if (scopeGenRef.current !== capturedGen || repoReqSeqRef.current.get(key) !== reqSeq) {
        return;
      }
      restoreTaskEdit(key, prevPatch);
      reportTaskError(err);
    };
    try {
      let req: Promise<unknown>;
      if (onSetTaskRepo) {
        req = Promise.resolve(onSetTaskRepo(task, repositoryId));
      } else if (task.origin === 'orchestrator') {
        const orchId = resolveOrchTaskId(task);
        if (orchId == null) {
          throw new Error('Task is missing a numeric orchestrator id');
        }
        req = setOrchestratorTaskRepository(orchId, repositoryId);
      } else {
        req = hopperSetRepository(task.id, repositoryId);
      }
      void req.catch(onFail);
    } catch (err) {
      onFail(err);
    }
  };

  const handleToggleTaskStatus = (task: ChatExecutionTask) => {
    setTaskError(null);
    if (task.origin === 'orchestrator') {
      reportTaskError(new Error('Use Verify or Remove for orchestrator tasks'));
      return;
    }
    const capturedScopeKey = scopeKey;
    const capturedGen = scopeGenRef.current;
    const key = taskKey(task);
    const cur = (task.status ?? 'pending').toLowerCase();
    const reopening = cur === 'completed' || cur === 'done' || cur === 'cancelled' || cur === 'failed';
    const nextStatus = reopening ? 'pending' : 'completed';
    const prevPatch = taskEdits[key];
    setTaskEdits((prev) => ({
      ...prev,
      [key]: { ...prev[key], status: nextStatus },
    }));
    const req = reopening ? hopperReopen(task.id) : hopperMarkDone(task.id);
    void req
      .then(() => {
        recordTaskLedgerOp(
          {
            kind: 'status',
            taskId: task.id,
            title: task.title,
            status: nextStatus,
            origin: task.origin ?? 'hopper',
            sessionId: validSessionId || null,
            actor: 'human',
          },
          capturedScopeKey,
        );
      })
      .catch((err) => {
        if (scopeGenRef.current !== capturedGen) return;
        restoreTaskEdit(key, prevPatch);
        reportTaskError(err);
      });
  };

  const handleReopenTask = (task: ChatExecutionTask) => {
    if (task.origin === 'orchestrator') return;
    setTaskError(null);
    const capturedScopeKey = scopeKey;
    const capturedGen = scopeGenRef.current;
    const key = taskKey(task);
    const prevPatch = taskEdits[key];
    setTaskEdits((prev) => ({
      ...prev,
      [key]: { ...prev[key], status: 'pending' },
    }));
    void hopperReopen(task.id)
      .then(() => {
        recordTaskLedgerOp(
          {
            kind: 'status',
            taskId: task.id,
            title: task.title,
            status: 'pending',
            origin: task.origin ?? 'hopper',
            sessionId: validSessionId || null,
            actor: 'human',
          },
          capturedScopeKey,
        );
      })
      .catch((err) => {
        if (scopeGenRef.current !== capturedGen) return;
        restoreTaskEdit(key, prevPatch);
        reportTaskError(err);
      });
  };

  const handleCycleTaskPriority = (task: ChatExecutionTask) => {
    setTaskError(null);
    const capturedScopeKey = scopeKey;
    const capturedGen = scopeGenRef.current;
    const curPriority = task.priority ?? TASK_PRIORITY_WIRE.normal;
    const nextPriority = cyclePriorityWire(curPriority);
    const key = taskKey(task);
    if (task.origin === 'orchestrator') {
      const orchId = resolveOrchTaskId(task);
      if (orchId == null) {
        reportTaskError(new Error('Task is missing a numeric orchestrator id'));
        return;
      }
      const prevPatch = taskEdits[key];
      setTaskEdits((prev) => ({
        ...prev,
        [key]: { ...prev[key], priority: nextPriority },
      }));
      void reorderOrchestratorTask(orchId, priorityLabel(nextPriority))
        .then(() => {
          recordTaskLedgerOp(
            {
              kind: 'priority',
              taskId: task.id,
              title: task.title,
              priority: nextPriority,
              origin: 'orchestrator',
              sessionId: validSessionId || null,
              actor: 'human',
            },
            capturedScopeKey,
          );
        })
        .catch((err) => {
          if (scopeGenRef.current !== capturedGen) return;
          restoreTaskEdit(key, prevPatch);
          reportTaskError(err);
        });
      return;
    }
    const prevPatch = taskEdits[key];
    setTaskEdits((prev) => ({
      ...prev,
      [key]: { ...prev[key], priority: nextPriority },
    }));
    void hopperReprioritize(task.id, nextPriority)
      .then(() => {
        recordTaskLedgerOp(
          {
            kind: 'priority',
            taskId: task.id,
            title: task.title,
            priority: nextPriority,
            origin: 'hopper',
            sessionId: validSessionId || null,
            actor: 'human',
          },
          capturedScopeKey,
        );
      })
      .catch((err) => {
        if (scopeGenRef.current !== capturedGen) return;
        restoreTaskEdit(key, prevPatch);
        reportTaskError(err);
      });
  };

  const handleDoubtTask = (task: ChatExecutionTask) => {
    setTaskError(null);
    const orchId = resolveOrchTaskId(task);
    if (orchId == null) {
      reportTaskError(new Error('Doubt review requires a linked orchestrator task'));
      return;
    }
    const capturedScopeKey = scopeKey;
    const capturedGen = scopeGenRef.current;
    const key = taskKey(task);
    const prevPatch = taskEdits[key];
    setTaskEdits((prev) => ({
      ...prev,
      [key]: { ...prev[key], status: 'doubted' },
    }));
    void doubtOrchestratorTask(orchId, 'Flagged from Execution Rail')
      .then(() => {
        recordTaskLedgerOp(
          {
            kind: 'doubt',
            taskId: task.id,
            title: task.title,
            status: 'doubted',
            reason: 'Flagged from Execution Rail',
            origin: task.origin ?? 'orchestrator',
            sessionId: validSessionId || null,
            actor: 'human',
          },
          capturedScopeKey,
        );
      })
      .catch((err) => {
        if (scopeGenRef.current !== capturedGen) return;
        restoreTaskEdit(key, prevPatch);
        reportTaskError(err);
      });
  };

  const handleVerifyTask = (task: ChatExecutionTask) => {
    setTaskError(null);
    const orchId = resolveOrchTaskId(task);
    if (orchId == null) {
      reportTaskError(new Error('Verification requires a linked orchestrator task'));
      return;
    }
    const capturedScopeKey = scopeKey;
    const capturedGen = scopeGenRef.current;
    const key = taskKey(task);
    const prevPatch = taskEdits[key];
    setTaskEdits((prev) => ({
      ...prev,
      [key]: { ...prev[key], status: 'verifying' },
    }));
    void forceOrchestratorVerify(orchId)
      .then(() => {
        recordTaskLedgerOp(
          {
            kind: 'verify',
            taskId: task.id,
            title: task.title,
            status: 'verifying',
            origin: task.origin ?? 'orchestrator',
            sessionId: validSessionId || null,
            actor: 'human',
          },
          capturedScopeKey,
        );
      })
      .catch((err) => {
        if (scopeGenRef.current !== capturedGen) return;
        restoreTaskEdit(key, prevPatch);
        reportTaskError(err);
      });
  };

  const handleStartEditTask = (task: ChatExecutionTask) => {
    setEditingTaskId(taskKey(task));
    setEditingTaskDraft(task.title);
  };

  const handleCommitEditTask = (target: ChatExecutionTask) => {
    const trimmed = editingTaskDraft.trim();
    if (trimmed) {
      setTaskError(null);
      const capturedScopeKey = scopeKey;
      const capturedGen = scopeGenRef.current;
      const key = taskKey(target);
      const prevPatch = taskEdits[key];
      if (target.origin === 'orchestrator') {
        const orchId = resolveOrchTaskId(target);
        if (orchId == null) {
          reportTaskError(new Error('Task is missing a numeric orchestrator id'));
          setEditingTaskId(null);
          return;
        }
        setTaskEdits((prev) => ({
          ...prev,
          [key]: { ...prev[key], title: trimmed },
        }));
        void editOrchestratorTask(orchId, trimmed)
          .then(() => {
            recordTaskLedgerOp(
              {
                kind: 'edit',
                taskId: target.id,
                title: trimmed,
                origin: 'orchestrator',
                sessionId: validSessionId || null,
                actor: 'human',
              },
              capturedScopeKey,
            );
          })
          .catch((err) => {
            if (scopeGenRef.current !== capturedGen) return;
            restoreTaskEdit(key, prevPatch);
            reportTaskError(err);
          });
      } else {
        setTaskEdits((prev) => ({
          ...prev,
          [key]: { ...prev[key], title: trimmed },
        }));
        void hopperRename(target.id, trimmed)
          .then(() => {
            recordTaskLedgerOp(
              {
                kind: 'edit',
                taskId: target.id,
                title: trimmed,
                origin: 'hopper',
                sessionId: validSessionId || null,
                actor: 'human',
              },
              capturedScopeKey,
            );
          })
          .catch((err) => {
            if (scopeGenRef.current !== capturedGen) return;
            restoreTaskEdit(key, prevPatch);
            reportTaskError(err);
          });
      }
    }
    setEditingTaskId(null);
  };

  const handleRemoveTask = (task: ChatExecutionTask) => {
    setTaskError(null);
    const capturedScopeKey = scopeKey;
    const capturedGen = scopeGenRef.current;
    const key = taskKey(task);
    if (task.origin === 'orchestrator') {
      const orchId = resolveOrchTaskId(task);
      if (orchId == null) {
        reportTaskError(new Error('Task is missing a numeric orchestrator id'));
        return;
      }
      setRemovedTaskIds((prev) => {
        const next = new Set(prev);
        next.add(key);
        return next;
      });
      void cancelOrchestratorTask(orchId)
        .then(() => {
          recordTaskLedgerOp(
            {
              kind: 'remove',
              taskId: task.id,
              title: task.title,
              origin: 'orchestrator',
              sessionId: validSessionId || null,
              actor: 'human',
            },
            capturedScopeKey,
          );
        })
        .catch((err) => {
          if (scopeGenRef.current !== capturedGen) return;
          setRemovedTaskIds((prev) => {
            const next = new Set(prev);
            next.delete(key);
            return next;
          });
          reportTaskError(err);
        });
      return;
    }
    setRemovedTaskIds((prev) => {
      const next = new Set(prev);
      next.add(key);
      return next;
    });
    void hopperCancel(task.id)
      .then(() => {
        recordTaskLedgerOp(
          {
            kind: 'remove',
            taskId: task.id,
            title: task.title,
            origin: 'hopper',
            sessionId: validSessionId || null,
            actor: 'human',
          },
          capturedScopeKey,
        );
      })
      .catch((err) => {
        if (scopeGenRef.current !== capturedGen) return;
        setRemovedTaskIds((prev) => {
          const next = new Set(prev);
          next.delete(key);
          return next;
        });
        reportTaskError(err);
      });
  };

  const handleAddContextPin = () => {
    const trimmed = newPinLabel.trim();
    if (!trimmed) return;
    const formatted =
      trimmed.startsWith('@') || trimmed.includes('/') || trimmed.includes('.')
        ? trimmed
        : `@kb:${trimmed}`;
    const { kind, value } = inferContextPinMeta(formatted);
    const next = [
      ...contextPins,
      { id: `ctx-${Date.now()}`, label: formatted, kind, value, scope: 'pinned' },
    ];
    void broadcastPins(next);
    setNewPinLabel('');
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('vox:atlas-mention', { detail: { token: formatted } }));
    }
  };

  const handleCommitPinEdit = (pinId: string) => {
    const trimmed = editingPinDraft.trim();
    if (trimmed) {
      const { kind, value } = inferContextPinMeta(trimmed);
      void broadcastPins(
        contextPins.map((p) => (p.id === pinId ? { ...p, label: trimmed, kind, value } : p)),
      );
    }
    setEditingPinId(null);
  };

  const handleRemovePin = (pinId: string) => {
    void broadcastPins(contextPins.filter((p) => p.id !== pinId));
  };

  useEffect(() => {
    let cancelled = false;
    if (budgetSessionRef.current !== sessionId) {
      budgetSessionRef.current = sessionId;
      setBudget(null);
    }
    getContextBudget(sessionId)
      .then((next) => {
        if (!cancelled) setBudget(next);
      })
      .catch((err) => {
        console.warn('ChatExecutionRail context budget load failed:', err);
        if (!cancelled) setBudget(null);
      });
    return () => {
      cancelled = true;
    };
  }, [sessionId, turnsCompleted]);

  const [activeInspectorTab, setActiveInspectorTab] = useState<'all' | 'tasks' | 'context' | 'routing'>('all');
  const completedTaskCount = useMemo(
    () =>
      displayTasks.filter((t) => {
        const st = (t.status ?? '').toLowerCase();
        return st === 'completed' || st === 'done';
      }).length,
    [displayTasks],
  );
  const failedTaskCount = useMemo(
    () => displayTasks.filter((t) => (t.status ?? '').toLowerCase() === 'failed').length,
    [displayTasks],
  );
  const doneTaskCount = useMemo(
    () => displayTasks.filter(isTaskHiddenDone).length,
    [displayTasks],
  );
  const activeTaskCount = useMemo(
    () => displayTasks.filter((t) => !isTaskTerminal(t)).length,
    [displayTasks],
  );
  const handleCompactionStrategyChange = (nextStrategy: string) => {
    const prevStrategy = budget?.strategy;
    setBudget((prev) => (prev ? { ...prev, strategy: nextStrategy } : prev));
    if (!validSessionId) {
      setStrategyNotice(null);
      return;
    }
    const capturedGen = scopeGenRef.current;
    const reqSeq = ++strategyReqSeqRef.current;
    setStrategyNotice({ kind: 'saving', text: 'Saving...' });
    void setContextBudgetStrategy(validSessionId, nextStrategy)
      .then((updated) => {
        if (scopeGenRef.current !== capturedGen || strategyReqSeqRef.current !== reqSeq) return;
        if (updated && typeof updated.strategy === 'string') {
          setBudget(updated);
        }
        const label =
          COMPACTION_STRATEGY_OPTIONS.find((o) => o.value === nextStrategy)?.label ?? nextStrategy;
        setStrategyNotice({ kind: 'saved', text: `Saved: ${label}` });
      })
      .catch((err) => {
        if (scopeGenRef.current !== capturedGen || strategyReqSeqRef.current !== reqSeq) return;
        if (prevStrategy !== undefined) {
          setBudget((prev) => (prev ? { ...prev, strategy: prevStrategy } : prev));
        }
        setStrategyNotice({
          kind: 'error',
          text: sanitizeErrorForToast(err) || 'Strategy save failed',
        });
      });
  };
  const visibleTasks = useMemo(
    () => (showDoneTasks ? displayTasks : displayTasks.filter((t) => !isTaskHiddenDone(t))),
    [displayTasks, showDoneTasks],
  );
  const stateHint = modelStateHint(routing?.state);
  const routingLine = routing
    ? `Routes to ${routing.model}${routing.reason ? ` — ${routing.reason}` : ''}`
    : '';

  return (
    <aside aria-label="Execution rail" className="@container flex h-full w-full min-w-0 flex-col">
      <Glass className="flex h-full flex-col gap-2 overflow-y-auto custom-scrollbar p-2 pb-4">
        <div className="flex shrink-0 flex-wrap items-center justify-between gap-1">
          <div className="flex items-center gap-1.5">
            <h2 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-text-primary">{useLabel('chat-execution')}</h2>
            {displayTasks.length > 0 && (
              <svg
                data-testid="execution-rail-progress-ring"
                width="14"
                height="14"
                viewBox="0 0 16 16"
                className="shrink-0"
                aria-hidden="true"
              >
                <circle cx="8" cy="8" r="6" fill="none" stroke="var(--color-border-subtle)" strokeWidth="2" />
                <circle
                  cx="8"
                  cy="8"
                  r="6"
                  fill="none"
                  style={{ stroke: 'rgb(var(--brass))' }}
                  strokeWidth="2"
                  strokeDasharray={`${Math.round((completedTaskCount / Math.max(1, displayTasks.length)) * 37.7)} 37.7`}
                  transform="rotate(-90 8 8)"
                />
              </svg>
            )}
          </div>
          <div className="flex items-center gap-1">
            <span
              data-testid="execution-rail-cas-rev"
              title={`Task list version v${ledgerRev} (${pendingDeltasCount} recent edits synced with assistant)`}
              className="whitespace-nowrap rounded-lg border border-border-subtle bg-overlay-subtle px-1.5 py-0.5 font-mono text-[11px] text-text-primary"
            >
              <span className="@max-[280px]:hidden">Synced · </span>v{ledgerRev}
            </span>
            <span className="whitespace-nowrap rounded-lg border border-border-subtle bg-overlay-subtle px-1.5 py-0.5 font-mono text-[11px] text-text-secondary">
              {activeTaskCount === 0 ? 'IDLE' : `${activeTaskCount} ACTIVE`}
            </span>
          </div>
        </div>

        <div
          role="tablist"
          aria-label="Session inspector sections"
          data-testid="execution-rail-segmented-tabs"
          className="grid shrink-0 grid-cols-2 @xs:grid-cols-4 gap-1 border-b border-border-subtle bg-overlay-solid/90 px-1 py-1 font-mono text-[11px]"
        >
          {(
            [
              { id: 'all', label: 'All' },
              { id: 'tasks', label: 'Tasks' },
              { id: 'context', label: 'Context' },
              { id: 'routing', label: 'Routing' },
            ] as const
          ).map((tab) => (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-label={tab.id === 'tasks' ? 'Plan & Tasks' : tab.label}
              data-cv-subsurface={`rail-tab-${tab.id}`}
              data-testid={`execution-rail-tab-${tab.id}`}
              aria-selected={activeInspectorTab === tab.id}
              onClick={() => setActiveInspectorTab(tab.id)}
              className={`min-w-0 whitespace-nowrap rounded-lg px-1.5 py-1 text-center tracking-normal transition ${
                activeInspectorTab === tab.id
                  ? 'border-b-2 border-brass bg-brass/12 text-text-primary font-semibold'
                  : 'border-b-2 border-transparent text-text-secondary hover:text-text-primary'
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>

        <section
          role="region"
          aria-label="Live Activity & Locks"
          data-testid="execution-rail-live-activity"
          className={`flex shrink-0 flex-col gap-1.5 rounded-lg border border-border-subtle bg-overlay-subtle p-2 ${
            activeInspectorTab !== 'all' && activeInspectorTab !== 'tasks' ? 'sr-only' : ''
          }`}
        >
          <div className="flex items-center justify-between gap-1.5">
            <button
              type="button"
              aria-expanded={liveActivityOpen}
              data-testid="execution-rail-live-activity-toggle"
              onClick={() => setLiveActivityOpen((v) => !v)}
              className="flex min-w-0 items-center gap-1 text-left font-display text-[11px] font-semibold uppercase tracking-[0.13em] text-text-secondary transition hover:text-text-primary"
            >
              {liveActivityOpen ? (
                <Icon.chevronDown className="size-3 shrink-0" aria-hidden="true" />
              ) : (
                <Icon.chevronUp className="size-3 shrink-0" aria-hidden="true" />
              )}
              <span className="truncate">Live Activity &amp; Locks</span>
            </button>
            <span
              data-testid="execution-rail-transport-pill"
              data-transport-mode={transportMode}
              className={`shrink-0 whitespace-nowrap rounded-full border px-1.5 py-0.5 font-mono text-[11px] leading-tight ${
                transportMode === 'replaying'
                  ? 'border-(--color-status-warn)/40 bg-(--color-status-warn)/10 text-(--color-status-warn)'
                  : transportMode === 'remote_gateway'
                    ? 'border-brass/40 bg-brass/10 text-brass'
                    : 'border-(--color-status-pass)/40 bg-(--color-status-pass)/10 text-text-primary'
              }`}
            >
              {TRANSPORT_MODE_LABELS[transportMode]}
            </span>
          </div>

          {liveActivityOpen && (
            <div className="flex flex-col gap-1.5">
              {liveAgents.length === 0 && fileLocks.length === 0 && resourceLocks.length === 0 ? (
                <p className="text-[11px] text-text-muted">No active agents or locks.</p>
              ) : null}

              {liveAgents.length > 0 && (
                <ul className="flex flex-col gap-1" aria-label="Live agent activity">
                  {liveAgents.map((agent) => {
                    const isPaused = Boolean(agent.paused);
                    const phaseLabel = isPaused
                      ? 'paused'
                      : agent.current_phase?.trim()
                        ? agent.current_phase.trim()
                        : agent.in_progress
                          ? 'running'
                          : 'idle';
                    return (
                      <li
                        key={agent.id}
                        data-testid={`execution-rail-live-agent-${agent.id}`}
                        className="flex items-center justify-between gap-1.5 rounded-md border border-border-subtle bg-bg-elevated px-2 py-1 text-[11px]"
                      >
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-1.5">
                            <span className="truncate font-medium text-text-primary">
                              {agent.codename}
                            </span>
                            <span className="shrink-0 font-mono text-[11px] text-text-muted">
                              #{agent.id}
                            </span>
                          </div>
                          <div className="truncate font-mono text-[11px] text-text-secondary">
                            {phaseLabel}
                            {agent.repository_id ? ` · ${agent.repository_id}` : ''}
                            {agent.task_id ? ` · task ${agent.task_id}` : ''}
                          </div>
                        </div>
                        {isPaused ? (
                          <button
                            type="button"
                            data-testid={`execution-rail-agent-resume-${agent.id}`}
                            aria-label={`Resume agent ${agent.codename}`}
                            disabled={!onResumeAgent}
                            onClick={() => onResumeAgent?.(agent.id)}
                            className="inline-flex shrink-0 items-center gap-1 rounded border border-(--color-status-pass)/40 bg-(--color-status-pass)/10 px-1.5 py-0.5 font-mono text-[11px] text-text-primary transition hover:bg-(--color-status-pass)/20 disabled:cursor-not-allowed disabled:opacity-40"
                          >
                            <Icon.play className="size-3 shrink-0" aria-hidden="true" />
                            <span>Resume</span>
                          </button>
                        ) : (
                          <button
                            type="button"
                            data-testid={`execution-rail-agent-pause-${agent.id}`}
                            aria-label={`Pause agent ${agent.codename}`}
                            disabled={!onPauseAgent}
                            onClick={() => onPauseAgent?.(agent.id)}
                            className="inline-flex shrink-0 items-center gap-1 rounded border border-border-subtle bg-bg-surface px-1.5 py-0.5 font-mono text-[11px] text-text-secondary transition hover:border-brass/40 hover:text-text-primary disabled:cursor-not-allowed disabled:opacity-40"
                          >
                            <Icon.pause className="size-3 shrink-0" aria-hidden="true" />
                            <span>Pause</span>
                          </button>
                        )}
                      </li>
                    );
                  })}
                </ul>
              )}

              {(fileLocks.length > 0 || resourceLocks.length > 0) && (
                <ul className="flex flex-col gap-1" aria-label="Active locks">
                  {fileLocks.map((lock, idx) => (
                    <li
                      key={`file:${lock.repository_id ?? ''}:${lock.path}:${idx}`}
                      data-testid="execution-rail-file-lock-row"
                      className="flex items-center justify-between gap-1.5 rounded-md border border-border-subtle bg-bg-surface px-2 py-0.5 font-mono text-[11px] text-text-secondary"
                    >
                      <span className="truncate" title={lock.path}>
                        {lock.repository_id ? `${lock.repository_id}:` : ''}
                        {lock.path}
                      </span>
                      {lock.agent_id != null && (
                        <span className="shrink-0 text-text-muted">agent {lock.agent_id}</span>
                      )}
                    </li>
                  ))}
                  {resourceLocks.map((lock, idx) => (
                    <li
                      key={`res:${lock.resource_id}:${idx}`}
                      data-testid="execution-rail-resource-lock-row"
                      className="flex items-center justify-between gap-1.5 rounded-md border border-border-subtle bg-bg-surface px-2 py-0.5 font-mono text-[11px] text-text-secondary"
                    >
                      <span className="truncate" title={lock.resource_id}>
                        {lock.resource_id}
                      </span>
                      {lock.holder && (
                        <span className="shrink-0 text-text-muted">{lock.holder}</span>
                      )}
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </section>

        <section
          role="region"
          aria-label="Active tasks"
          className={`flex shrink-0 flex-col gap-1.5 ${
            activeInspectorTab !== 'all' && activeInspectorTab !== 'tasks' ? 'sr-only' : ''
          }`}
        >
          {displayTasks.length > 0 && (
            <div className="flex items-center justify-between gap-2 rounded-lg border border-border-subtle bg-overlay-subtle px-2.5 py-1.5">
              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between gap-1.5">
                  <span className="font-display text-[11px] font-semibold uppercase tracking-[0.13em] text-text-secondary">
                    Plan & Execution Steps
                  </span>
                  <span className="font-mono text-[11px] font-semibold text-text-primary">
                    {completedTaskCount}/{displayTasks.length} done
                  </span>
                </div>
                <svg
                  data-testid="execution-rail-progress-svg"
                  viewBox="0 0 240 8"
                  className="mt-1 h-1.5 w-full shrink-0 overflow-visible"
                  aria-label="Task completion progress bar"
                >
                  {displayTasks.map((t, idx) => {
                    const count = displayTasks.length;
                    const gap = count > 20 ? 1 : count > 1 ? 3 : 0;
                    const segW = Math.max(2, (240 - gap * (count - 1)) / count);
                    const x = idx * (segW + gap);
                    const st = (t.status ?? 'pending').toLowerCase();
                    const fill =
                      st === 'completed' || st === 'done'
                        ? 'var(--color-status-pass)'
                        : st === 'running' || st === 'verifying'
                          ? 'rgb(var(--brass))'
                          : st === 'doubted'
                            ? 'var(--color-status-warn)'
                            : st === 'failed'
                              ? 'var(--color-status-fail)'
                              : 'var(--color-border-subtle)';
                    return (
                      <rect
                        key={taskKey(t)}
                        x={x}
                        y="1"
                        width={segW}
                        height="6"
                        rx="2"
                        style={{ fill }}
                      />
                    );
                  })}
                </svg>
              </div>
              <div className="relative flex size-8 shrink-0 items-center justify-center">
                <svg viewBox="0 0 32 32" className="size-8 -rotate-90" aria-hidden="true">
                  <circle cx="16" cy="16" r="12" fill="none" stroke="var(--color-border-subtle)" strokeWidth="3" />
                  <circle
                    cx="16"
                    cy="16"
                    r="12"
                    fill="none"
                    style={{ stroke: 'var(--color-status-pass)' }}
                    strokeWidth="3"
                    strokeLinecap="round"
                    strokeDasharray={`${Math.round((completedTaskCount / Math.max(1, displayTasks.length)) * 75.4)} 75.4`}
                  />
                </svg>
                <span className="absolute font-mono text-[11px] font-semibold text-text-primary">
                  {completedTaskCount}/{displayTasks.length}
                </span>
              </div>
            </div>
          )}
          {taskError && (
            <div
              role="alert"
              data-testid="execution-rail-task-error"
              className="rounded-lg border border-(--color-status-fail)/40 bg-(--color-status-fail)/10 px-2 py-1 text-[11px] text-(--color-status-fail)"
            >
              {taskError}
            </div>
          )}
          {(doneTaskCount > 0 || showDoneTasks) && (
            <button
              type="button"
              data-testid="execution-rail-show-done-toggle"
              aria-pressed={showDoneTasks}
              onClick={() => setShowDoneTasks((v) => !v)}
              className={`self-start rounded-full border px-2 py-0.5 font-mono text-[11px] transition ${
                showDoneTasks
                  ? 'border-brass/40 bg-brass/10 text-brass'
                  : 'border-border-subtle bg-overlay-subtle text-text-muted hover:text-text-secondary'
              }`}
            >
              Done / Cancelled ({doneTaskCount})
            </button>
          )}
          {visibleTasks.length === 0 ? (
            <p className="text-[11px] text-text-muted">No active tasks for this session.</p>
          ) : (
            <ul className="flex max-h-52 flex-col gap-1 overflow-y-auto custom-scrollbar">
              {visibleTasks.map((task) => {
                const statusLower = task.status?.toLowerCase() ?? 'pending';
                const isDone = statusLower === 'completed' || statusLower === 'done';
                const isCancelled = statusLower === 'cancelled';
                const isFailed = statusLower === 'failed';
                const isRunning = statusLower === 'running' || statusLower === 'verifying';
                const key = taskKey(task);
                const isEditing = editingTaskId === key;
                const taskPriority = task.priority ?? TASK_PRIORITY_WIRE.normal;
                const orchTaskId = resolveOrchTaskId(task);
                const canReopen = (isDone || isCancelled) && task.origin !== 'orchestrator';
                return (
                  <li
                    key={key}
                    className={`group rounded-lg border px-2 py-1.5 transition ${
                      isFailed
                        ? 'border-(--color-status-fail)/40 bg-(--color-status-fail)/8'
                        : isRunning
                          ? 'border-brass/45 bg-brass/8 shadow-xs'
                          : 'border-border-subtle bg-overlay-subtle hover:border-brass/30'
                    }`}
                  >
                    <div className="flex items-start justify-between gap-1.5">
                      <button
                        type="button"
                        data-testid={`execution-rail-task-toggle-${task.id}`}
                        aria-label={`Toggle task ${task.title}`}
                        aria-pressed={isDone}
                        onClick={() => handleToggleTaskStatus(task)}
                        className={`mt-0.5 inline-flex size-4 shrink-0 items-center justify-center rounded-full border font-mono text-[11px] font-bold transition ${
                          isDone
                            ? 'border-(--color-status-pass)/60 bg-(--color-status-pass)/20 text-text-primary'
                            : isFailed
                              ? 'border-(--color-status-fail)/60 bg-(--color-status-fail)/20 text-(--color-status-fail)'
                              : isRunning
                                ? 'border-brass/60 bg-brass/15 text-text-primary'
                                : 'border-border-subtle bg-overlay-subtle text-text-secondary hover:text-text-primary'
                        }`}
                      >
                        <PlanStepGlyph
                          state={isDone ? 'completed' : isFailed ? 'failed' : isRunning ? 'running' : 'pending'}
                          className="size-3 shrink-0"
                        />
                      </button>
                      <div className="min-w-0 flex-1">
                        {isEditing ? (
                          <input
                            autoFocus
                            data-testid="execution-rail-task-edit-input"
                            aria-label={`Edit task title ${task.title}`}
                            value={editingTaskDraft}
                            onChange={(e) => setEditingTaskDraft(e.target.value)}
                            onBlur={() => handleCommitEditTask(task)}
                            onKeyDown={(e) => {
                              if (e.key === 'Enter') handleCommitEditTask(task);
                              if (e.key === 'Escape') setEditingTaskId(null);
                            }}
                            className="w-full rounded-lg border border-brass/40 bg-surface-base/70 px-1.5 py-0.5 text-xs text-text-primary outline-hidden"
                          />
                        ) : (
                          <p
                            className={`text-xs leading-snug truncate whitespace-normal line-clamp-2 wrap-break-word ${
                              isDone ? 'text-text-primary font-medium' : 'text-text-secondary'
                            }`}
                            title={task.title}
                            onDoubleClick={() => handleStartEditTask(task)}
                          >
                            {task.title}
                          </p>
                        )}
                        {task.status && (
                          <p className={`mt-0.5 text-[11px] uppercase tracking-[0.08em] ${isFailed ? 'text-(--color-status-fail)' : 'text-text-muted'}`}>
                            {task.status}
                          </p>
                        )}
                      </div>
                      <div className="flex shrink-0 items-center gap-0.5 whitespace-nowrap opacity-0 transition group-hover:opacity-100 focus-within:opacity-100">
                        {canReopen && (
                          <button
                            type="button"
                            data-testid={`execution-rail-task-reopen-${task.id}`}
                            aria-label={`Reopen task ${task.title}`}
                            onClick={() => handleReopenTask(task)}
                            className="whitespace-nowrap rounded-lg border border-border-subtle bg-surface-base/60 px-1.5 py-0.5 font-mono text-[11px] text-text-muted transition hover:border-brass/40 hover:text-brass"
                          >
                            Reopen
                          </button>
                        )}
                        <button
                          type="button"
                          data-testid={`execution-rail-task-priority-${task.id}`}
                          aria-label={`Cycle priority for ${task.title} (P${taskPriority} ${priorityLabel(taskPriority)})`}
                          title={`Priority P${taskPriority} (${priorityLabel(taskPriority)}) — click to cycle`}
                          onClick={() => handleCycleTaskPriority(task)}
                          className="whitespace-nowrap rounded-lg border border-border-subtle bg-surface-base/60 px-1 py-0.5 font-mono text-[11px] text-text-muted transition hover:border-brass/40 hover:text-brass"
                        >
                          P{taskPriority}
                        </button>
                        <button
                          type="button"
                          data-testid={`execution-rail-task-doubt-${task.id}`}
                          aria-label={`Flag doubt on ${task.title}`}
                          disabled={orchTaskId == null}
                          title={orchTaskId == null ? 'Requires a linked orchestrator task' : 'Flag for review'}
                          onClick={() => handleDoubtTask(task)}
                          className="whitespace-nowrap rounded-lg px-1 py-0.5 font-mono text-[11px] text-text-muted transition hover:bg-overlay-medium hover:text-(--color-status-warn) disabled:cursor-not-allowed disabled:opacity-40"
                        >
                          ?
                        </button>
                        <button
                          type="button"
                          data-testid={`execution-rail-task-verify-${task.id}`}
                          aria-label={`Force verify on ${task.title}`}
                          disabled={orchTaskId == null}
                          title={orchTaskId == null ? 'Requires a linked orchestrator task' : 'Verify step'}
                          onClick={() => handleVerifyTask(task)}
                          className="inline-flex items-center justify-center whitespace-nowrap rounded-lg px-1 py-0.5 font-mono text-[11px] text-text-muted transition hover:bg-overlay-medium hover:text-(--color-status-pass) disabled:cursor-not-allowed disabled:opacity-40"
                        >
                          <PlanStepGlyph state="completed" className="size-3 shrink-0" />
                        </button>
                        <button
                          type="button"
                          data-testid={`execution-rail-task-edit-${task.id}`}
                          aria-label={`Edit task ${task.title}`}
                          onClick={() => handleStartEditTask(task)}
                          className="inline-flex items-center justify-center whitespace-nowrap rounded-lg px-1 py-0.5 font-mono text-[11px] text-text-muted transition hover:bg-overlay-medium hover:text-brass"
                        >
                          <Icon.penQuill className="size-3 shrink-0" aria-hidden="true" />
                        </button>
                        <button
                          type="button"
                          data-testid={`execution-rail-task-remove-${task.id}`}
                          aria-label={`Remove task ${task.title}`}
                          onClick={() => handleRemoveTask(task)}
                          className="whitespace-nowrap rounded-lg px-1 py-0.5 font-mono text-[11px] text-text-muted transition hover:bg-overlay-medium hover:text-(--color-status-fail)"
                        >
                          ×
                        </button>
                      </div>
                    </div>
                    {capsuleRepos && capsuleRepos.length > 0 && (
                      <div className="mt-1 flex items-center gap-1.5">
                        <span className="shrink-0 font-mono text-[11px] text-text-muted">Repo</span>
                        <VoxSelect
                          aria-label={`Target repository for ${task.title}`}
                          data-testid={`execution-rail-task-repo-${task.id}`}
                          size="xs"
                          placeholder="Any repo"
                          className="h-6 min-w-0 flex-1 font-mono text-[11px]"
                          value={task.repositoryId ?? ''}
                          options={[
                            { value: '', label: 'Any repo' },
                            ...capsuleRepos.map((repo) => ({
                              value: repo.repository_id,
                              label: repo.repository_id,
                            })),
                          ]}
                          onValueChange={(nextRepo) => handleSetTaskRepo(task, nextRepo)}
                        />
                      </div>
                    )}
                    {task.lock && (
                      <span
                        data-testid="execution-rail-lock-chip"
                        data-lock-state={task.lock.state}
                        title={task.lock.resourceId}
                        className="mt-1 inline-flex items-center gap-1 rounded-full border border-border-subtle bg-overlay-subtle px-2 py-0.5 font-mono text-[11px] text-text-secondary max-w-full truncate"
                      >
                        {task.lock.state === 'holding' ? `holding ${task.lock.resourceId}` : `waiting on ${task.lock.resourceId}`}
                      </span>
                    )}
                    <div className="mt-1 flex items-center justify-end">
                      <button
                        type="button"
                        data-testid={`execution-rail-task-open-${task.id}`}
                        aria-label={`Open ${task.title} in Tasks`}
                        onClick={() =>
                          navigateToOrchestrationEntity({
                            kind: 'task',
                            entityId: taskKey(task),
                            projectId,
                            repositoryId: task.repositoryId ?? activeRepoId,
                            sessionId,
                          })
                        }
                        className="rounded border border-border-subtle bg-bg-surface px-1.5 py-0.5 font-mono text-[11px] text-text-secondary transition hover:border-brass/40 hover:text-brass"
                      >
                        Open in Tasks
                      </button>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
          <div className="flex items-center gap-1 pt-0.5">
            <input
              type="text"
              data-testid="execution-rail-add-task-input"
              aria-label="Add session task"
              placeholder="+ Add task or step…"
              value={newTaskTitle}
              onChange={(e) => setNewTaskTitle(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void handleAddTask();
              }}
              className="w-0 min-w-0 flex-1 rounded-lg border border-border-subtle bg-overlay-subtle px-2 py-1 text-[11px] text-text-primary placeholder:text-text-muted focus:border-brass/40 focus:outline-hidden"
            />
            <button
              type="button"
              data-testid="execution-rail-add-task-btn"
              aria-label="Submit new session task"
              onClick={() => {
                void handleAddTask();
              }}
              className="shrink-0 rounded-lg border border-brass/30 bg-brass/10 px-2.5 py-1 font-mono text-[11px] font-medium text-text-primary transition hover:bg-brass/20"
            >
              Add
            </button>
          </div>
        </section>

        {routing && (
          <section
            role="region"
            aria-label="Routing"
            className={`flex shrink-0 flex-col gap-1 pt-1 ${
              activeInspectorTab !== 'all' && activeInspectorTab !== 'routing' ? 'sr-only' : ''
            }`}
          >
            <div className="mb-0.5 flex items-baseline justify-between gap-2 border-b border-border-subtle pb-1">
              <span className="font-display text-[11px] uppercase tracking-[0.13em] text-text-muted">Routing</span>
              <span
                data-testid="execution-rail-routing-scope"
                title="The engine's current pick for the next turn; each reply's own routing is in its trace"
                className="text-[11px] text-text-muted"
              >
                next turn
              </span>
            </div>
            <button
              type="button"
              data-testid="execution-rail-routing"
              data-allow-ellipsis="true"
              title={routingLine}
              onClick={() => onOpenRouting?.()}
              className="w-full max-w-full truncate whitespace-normal line-clamp-2 wrap-break-word rounded-lg px-2 py-0.5 text-left text-[11px] leading-snug text-text-secondary transition hover:bg-overlay-subtle hover:text-brass"
            >
              {routingLine}
            </button>
            <button
              type="button"
              data-testid="execution-rail-mens-spoke"
              data-allow-ellipsis="true"
              title="Active MENS Spoke & Hub Base routed by DomainRouter (click to open MENS Crucible)"
              onClick={() => {
                if (onNavigate) {
                  onNavigate('mens');
                } else {
                  window.location.hash = '#view=mens';
                }
              }}
              className="flex flex-wrap items-center justify-between gap-1.5 rounded-lg border border-border-subtle bg-overlay-subtle px-2 py-0.5 text-left text-[11px] text-text-secondary transition hover:border-brass/40 hover:text-brass"
            >
              <span className="uppercase tracking-[0.08em] text-text-muted">Spoke</span>
              <span className="truncate font-mono text-[11px] font-medium text-text-primary">
                {(() => {
                  const activeModelLabel = routing?.model ?? 'Auto';
                  const spoke = readStringField(postureAudit, 'classified_spoke');
                  if (spoke) return `${spoke} · ${activeModelLabel}`;
                  const wsTarget = readStringField(postureAudit, 'workspace_target');
                  if (wsTarget && wsTarget !== 'auto') {
                    return `${wsTarget} (base) · ${activeModelLabel}`;
                  }
                  return `auto · ${activeModelLabel}`;
                })()}
              </span>
            </button>
            {(routing.state || routing.alternatives.length > 0) && (
              <details className="px-2 text-[11px] text-text-muted">
                <summary className="cursor-pointer select-none">Why this model</summary>
                {routing.state && (
                  <p className="mt-1">
                    State:{' '}
                    <span
                      data-testid="execution-rail-routing-state"
                      title={stateHint ?? undefined}
                      className="underline decoration-dotted"
                    >
                      {routing.state}
                    </span>
                  </p>
                )}
                {routing.alternatives.length > 0 && (
                  <p className="mt-0.5">Alternatives: {routing.alternatives.join(', ')}</p>
                )}
              </details>
            )}
          </section>
        )}

        {capsuleRepos && capsuleRepos.length > 0 && (
          <section
            role="region"
            aria-label="Target repository"
            data-testid="execution-rail-repo-section"
            className={`flex shrink-0 items-center justify-between gap-2 pt-1 ${
              activeInspectorTab !== 'all' &&
              activeInspectorTab !== 'routing' &&
              activeInspectorTab !== 'context'
                ? 'sr-only'
                : ''
            }`}
          >
            <span className="shrink-0 font-display text-[11px] uppercase tracking-[0.13em] text-text-muted">
              Target Repo
            </span>
            <VoxSelect
              aria-label="Target repository"
              data-testid="execution-rail-repo-select"
              size="xs"
              placeholder="Select repository"
              className="min-w-0 flex-1 font-mono text-[11px]"
              value={activeRepoId ?? ''}
              options={capsuleRepos.map((repo) => ({
                value: repo.repository_id,
                label: `${repo.repository_id} (${repo.access_mode})`,
              }))}
              onValueChange={(nextId) => {
                if (nextId) onSelectRepo?.(nextId);
              }}
            />
          </section>
        )}

        {sessionSpentUsd != null && !Number.isNaN(sessionSpentUsd) && (
          <section aria-label="Session spend" className="flex shrink-0 flex-col gap-1 pt-1">
            <SessionSpendTrack
              key={sessionId ?? 'none'}
              sessionId={sessionId}
              sessionSpentUsd={sessionSpentUsd}
            />
          </section>
        )}

        {budget && (
          <div className="flex shrink-0 flex-col gap-1">
            <ContextWindowMeter
              usedTokens={budget.used_tokens}
              maxTokens={budget.max_context_tokens}
              thresholdTokens={budget.threshold_tokens}
              strategy={budget.strategy}
              activeSpoke={readStringField(postureAudit, 'spoke_policy') ?? sessionPosture?.spoke_policy ?? null}
              reclaimedToolTokens={reclaimedToolTokens || compactionAudit?.reclaimed_tool_tokens}
              onInspectEnvelope={validSessionId ? () => setEnvelopeModalOpen(true) : undefined}
              onClearToolOutputs={
                validSessionId
                  ? () => {
                      const capturedGen = scopeGenRef.current;
                      setStrategyNotice({ kind: 'saving', text: 'Clearing...' });
                      void clearSessionToolResults(validSessionId, 2)
                        .then((outcome) => {
                          if (scopeGenRef.current !== capturedGen) return;
                          setReclaimedToolTokens((prev) => prev + outcome.reclaimed_tool_tokens);
                          setBudget((prev) =>
                            prev
                              ? {
                                  ...prev,
                                  used_tokens: outcome.updated_used_tokens,
                                }
                              : prev,
                          );
                          setStrategyNotice({ kind: 'saved', text: 'Cleared' });
                        })
                        .catch((err) => {
                          if (scopeGenRef.current !== capturedGen) return;
                          setStrategyNotice({ kind: 'error', text: sanitizeErrorForToast(err) });
                        });
                    }
                  : undefined
              }
              onStrategyChange={undefined}
            />
            <div className="flex flex-wrap items-center justify-between gap-1.5 px-2">
              <span className="shrink-0 font-mono text-[11px] text-text-muted">
                Compaction
              </span>
              <VoxSelect
                aria-label="Compaction strategy"
                data-testid="execution-rail-compaction-strategy"
                size="xs"
                className="min-w-0 max-w-[140px] font-mono text-[11px]"
                value={budget.strategy}
                options={COMPACTION_STRATEGY_OPTIONS}
                onValueChange={handleCompactionStrategyChange}
              />
              {strategyNotice && (
                <span
                  role="status"
                  data-testid="execution-rail-compaction-notice"
                  className={`font-mono text-[11px] ${
                    strategyNotice.kind === 'error'
                      ? 'text-(--color-status-fail)'
                      : strategyNotice.kind === 'saved'
                        ? 'text-(--color-status-pass)'
                        : 'text-text-muted'
                  }`}
                >
                  {strategyNotice.text}
                </span>
              )}
            </div>
          </div>
        )}

        <CapabilitiesPanel
          skills={capSkills}
          mcpServers={capMcpServers}
          spokes={capSpokes}
          onUnloadSkill={(id) => {
            setCapSkills((prev) => prev.map((s) => (s.id === id ? { ...s, active: false } : s)));
          }}
          onTriggerModeChange={(id: string, mode: CapabilityTriggerMode) => {
            const capturedGen = scopeGenRef.current;
            const prevSkills = capSkills;
            setCapSkills((prev) => prev.map((s) => (s.id === id ? { ...s, triggerMode: mode } : s)));
            if (typeof invokeCmd === 'function') {
              void invokeCmd('invoke_mcp_tool', {
                tool: 'vox_gui_preference_set',
                args: { key: `gui.skill_trigger.${id}`, value: mode },
              }).catch((err) => {
                if (scopeGenRef.current !== capturedGen) return;
                setCapSkills(prevSkills);
                reportTaskError(err);
              });
            }
          }}
          onSaveOverlay={(id, instructions, scopeFilter) => {
            const capturedGen = scopeGenRef.current;
            const prevSkills = capSkills;
            setCapSkills((prev) =>
              prev.map((s) => (s.id === id ? { ...s, instructions, scopeFilter } : s)),
            );
            if (typeof invokeCmd === 'function') {
              void invokeCmd('invoke_mcp_tool', {
                tool: 'vox_gui_preference_set',
                args: {
                  key: `gui.skill_overlay.${id}`,
                  value: JSON.stringify({ instructions, scopeFilter }),
                },
              }).catch((err) => {
                if (scopeGenRef.current !== capturedGen) return;
                setCapSkills(prevSkills);
                reportTaskError(err);
              });
            }
          }}
          onUnloadMcp={(id) => {
            setCapMcpServers((prev) => prev.map((m) => (m.id === id ? { ...m, active: false } : m)));
          }}
          onEvictSpoke={(id) => {
            const capturedGen = scopeGenRef.current;
            const prevSpokes = capSpokes;
            setCapSpokes((prev) => prev.filter((sp) => sp.id !== id));
            if (typeof invokeCmd === 'function') {
              void invokeCmd('invoke_mcp_tool', {
                tool: 'vox_local_model_down',
                args: { model: id },
              }).catch((err) => {
                if (scopeGenRef.current !== capturedGen) return;
                setCapSpokes(prevSpokes);
                reportTaskError(err);
              });
            }
          }}
        />

        {(budget || compactionAudit || postureAudit || sessionPosture) && (() => {
          const effStrategy =
            readStringField(compactionAudit, 'strategy') ??
            budget?.strategy ??
            sessionPosture?.compaction_strategy ??
            null;
          const effBudgetTokens =
            compactionAudit != null && typeof compactionAudit.budget_tokens === 'number'
              ? compactionAudit.budget_tokens
              : null;
          const anchorPreserved =
            compactionAudit != null && typeof compactionAudit.head_anchor_preserved === 'boolean'
              ? compactionAudit.head_anchor_preserved
              : null;
          const hasMsgCounts =
            compactionAudit != null &&
            typeof compactionAudit.kept_messages === 'number' &&
            typeof compactionAudit.total_loaded === 'number';
          const compactionParts: string[] = [];
          if (anchorPreserved !== null) {
            compactionParts.push(`Goal Anchor: ${anchorPreserved ? 'Kept' : 'Recency'}`);
          }
          if (effBudgetTokens !== null) {
            compactionParts.push(`${effBudgetTokens.toLocaleString()} BPE`);
          }
          const compactionSummary =
            compactionParts.length > 0
              ? `${compactionParts.join(' · ')}${hasMsgCounts ? ` (${compactionAudit.kept_messages}/${compactionAudit.total_loaded} msgs)` : ''}`
              : hasMsgCounts
                ? `${compactionAudit.kept_messages}/${compactionAudit.total_loaded} msgs`
                : effStrategy
                  ? `Compaction: defaults (${effStrategy})`
                  : 'Compaction: defaults';
          const effClutch = readStringField(postureAudit, 'clutch') ?? sessionPosture?.clutch ?? null;
          const effRisk = readStringField(postureAudit, 'risk') ?? sessionPosture?.risk ?? null;
          const effKb = readStringField(postureAudit, 'kb_scope') ?? sessionPosture?.kb_scope ?? null;
          const effTarget = readStringField(postureAudit, 'workspace_target') ?? sessionPosture?.target_profile ?? null;
          const effSpokePolicy = readStringField(postureAudit, 'spoke_policy') ?? sessionPosture?.spoke_policy ?? null;
          const postureParts: string[] = [];
          if (effClutch && effRisk) {
            postureParts.push(`${effClutch}/${effRisk}`);
          } else if (effClutch) {
            postureParts.push(effClutch);
          } else if (effRisk) {
            postureParts.push(effRisk);
          }
          if (effKb) postureParts.push(`@${effKb}`);
          if (effTarget) postureParts.push(effTarget);
          const postureSummary =
            postureParts.length > 0
              ? `${postureParts.join(' · ')}${effSpokePolicy && effSpokePolicy !== 'auto' ? ` (${effSpokePolicy})` : ''}`
              : effSpokePolicy && effSpokePolicy !== 'auto'
                ? effSpokePolicy
                : 'Posture: defaults';
          const detectionReason = readStringField(postureAudit, 'detection_reason') ?? undefined;
          return (
            <div
              data-testid="chat-turn-receipt-badge"
              aria-label="Turn compaction and posture receipt"
              title={detectionReason}
              className="flex flex-wrap items-center justify-between gap-1 rounded-lg border border-border-subtle bg-overlay-subtle/80 px-2 py-1 font-mono text-[11px] text-text-muted"
            >
              <span className="truncate text-text-secondary">
                {compactionSummary}
              </span>
              <span className="shrink-0 font-medium text-text-primary">
                {postureSummary}
              </span>
            </div>
          );
        })()}
        {effectiveCvReceipt && (
          <div className="flex flex-col gap-1">
            <ChatCvFlywheelReceipt
              event={effectiveCvReceipt}
              sessionId={sessionId}
              promoted={Boolean(
                promotedCvSurfaces[
                  typeof effectiveCvReceipt.surface_id === 'string'
                    ? effectiveCvReceipt.surface_id
                    : 'surface'
                ],
              )}
              compact
            />
            {cvActionNotice && (
              <div
                role="status"
                data-testid="cv-flywheel-rail-notice"
                className="rounded-lg border border-brass/30 bg-brass/10 px-2 py-0.5 font-mono text-[11px] text-text-primary"
              >
                {cvActionNotice}
              </div>
            )}
          </div>
        )}

        <section
          role="region"
          aria-label="Session context"
          data-testid="execution-rail-context-pins"
          className={`flex shrink-0 flex-col gap-1 border-t border-border-subtle pt-1.5 ${
            activeInspectorTab !== 'all' && activeInspectorTab !== 'context' ? 'sr-only' : ''
          }`}
        >
          <div className="flex items-center justify-between">
            <span className="font-display text-[11px] uppercase tracking-[0.13em] text-text-muted">
              Pinned Context
            </span>
            <span className="font-mono text-[11px] text-text-muted">
              {contextPins.length} {contextPins.length === 1 ? 'pin' : 'pins'}
            </span>
          </div>
          {contextPins.length === 0 ? (
            <p className="text-[11px] text-text-muted">No pinned context items.</p>
          ) : (
            <ul className="flex flex-col gap-1">
              {contextPins.map((pin) => {
                const isEditingPin = editingPinId === pin.id;
                return (
                  <li
                    key={pin.id}
                    className="flex items-center justify-between gap-1.5 rounded-lg border border-border-subtle bg-overlay-subtle px-2 py-1"
                  >
                    {isEditingPin ? (
                      <input
                        autoFocus
                        data-testid="execution-rail-context-edit-input"
                        aria-label={`Edit context pin ${pin.label}`}
                        value={editingPinDraft}
                        onChange={(e) => setEditingPinDraft(e.target.value)}
                        onBlur={() => handleCommitPinEdit(pin.id)}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') handleCommitPinEdit(pin.id);
                          if (e.key === 'Escape') setEditingPinId(null);
                        }}
                        className="min-w-0 flex-1 rounded-lg border border-brass/40 bg-surface-base/70 px-1.5 py-0.5 font-mono text-[11px] text-text-primary outline-hidden"
                      />
                    ) : (
                      <span
                        className="min-w-0 flex-1 line-clamp-2 break-all font-mono text-[11px] leading-snug text-text-primary"
                        title={pin.label}
                        onDoubleClick={() => {
                          setEditingPinId(pin.id);
                          setEditingPinDraft(pin.label);
                        }}
                      >
                        {pin.label}
                        {pin.scope ? (
                          <span className="ml-1.5 text-text-muted">· {pin.scope}</span>
                        ) : null}
                      </span>
                    )}
                    <div className="flex shrink-0 items-center gap-0.5">
                      <button
                        type="button"
                        data-testid={`execution-rail-context-edit-${pin.id}`}
                        aria-label={`Edit context ${pin.label}`}
                        onClick={() => {
                          setEditingPinId(pin.id);
                          setEditingPinDraft(pin.label);
                        }}
                        className="inline-flex items-center justify-center rounded-lg px-1 py-0.5 font-mono text-[11px] text-text-muted transition hover:bg-overlay-medium hover:text-brass"
                      >
                        <Icon.penQuill className="size-3 shrink-0" aria-hidden="true" />
                      </button>
                      <button
                        type="button"
                        data-testid={`execution-rail-context-remove-${pin.id}`}
                        aria-label={`Remove context ${pin.label}`}
                        onClick={() => handleRemovePin(pin.id)}
                        className="rounded-lg px-1 py-0.5 font-mono text-[11px] text-text-muted transition hover:bg-overlay-medium hover:text-(--color-status-fail)"
                      >
                        ×
                      </button>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
          <div className="flex items-center gap-1 pt-0.5">
            <input
              type="text"
              data-testid="execution-rail-add-context-input"
              aria-label="Add session context pin"
              placeholder="+ Pin @kb, file, or rule…"
              value={newPinLabel}
              onChange={(e) => setNewPinLabel(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') handleAddContextPin();
              }}
              className="w-0 min-w-0 flex-1 rounded-lg border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-primary placeholder:text-text-muted focus:border-brass/40 focus:outline-hidden"
            />
            <button
              type="button"
              data-testid="execution-rail-add-context-btn"
              aria-label="Pin session context"
              onClick={handleAddContextPin}
              className="shrink-0 rounded-lg border border-brass/30 bg-brass/10 px-2 py-1 font-mono text-[11px] font-medium text-text-primary transition hover:bg-brass/20"
            >
              Pin
            </button>
          </div>
          {pinError && (
            <div
              role="alert"
              data-testid="execution-rail-context-error"
              className="rounded-lg border border-(--color-status-fail)/40 bg-(--color-status-fail)/10 px-2 py-1 text-[11px] text-(--color-status-fail)"
            >
              {pinError}
            </div>
          )}
        </section>

        <section
          data-testid="chat-git-checkpoints-panel"
          aria-label="Git checkpoints and session interop"
          className="flex shrink-0 flex-col gap-1.5 border-t border-border-subtle pt-1.5"
        >
          <div className="flex flex-wrap items-center justify-between gap-1">
            <span className="font-display text-[11px] uppercase tracking-[0.13em] text-text-muted">
              Git Checkpoints
            </span>
            <div className="flex flex-wrap items-center gap-1">
              <button
                type="button"
                data-testid="chat-checkpoint-capture-btn"
                onClick={handleCaptureCheckpoint}
                className="rounded-lg border border-brass/30 bg-brass/10 px-1.5 py-0.5 font-mono text-[11px] font-medium text-text-primary hover:bg-brass/20"
              >
                + Capture
              </button>
              <button
                type="button"
                data-testid="execution-rail-session-interop-btn"
                onClick={() => setSessionInteropOpen((o) => !o)}
                className="inline-flex items-center gap-1 rounded-lg border border-border-subtle bg-overlay-subtle px-1.5 py-0.5 font-mono text-[11px] text-text-secondary hover:border-brass/40 hover:text-brass"
              >
                <Icon.arrowLeftRight className="size-3 shrink-0" aria-hidden="true" />
                <span>CLI Import</span>
              </button>
            </div>
          </div>
          {restoredRefBanner && (
            <div
              data-testid="chat-checkpoint-status-banner"
              className="rounded-lg border border-brass/30 bg-brass/10 px-2 py-0.5 font-mono text-[11px] text-text-primary"
            >
              {restoredRefBanner}
            </div>
          )}
          {gitCheckpoints.length > 0 && (
            <ul className="flex flex-col gap-1">
              {gitCheckpoints.slice(-3).map((ckpt) => (
                <li
                  key={ckpt.ref_name}
                  data-testid={`chat-checkpoint-row-${ckpt.turn_count}`}
                  className="flex items-center justify-between gap-1.5 rounded-lg border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary"
                >
                  <span className="truncate">
                    Turn #{ckpt.turn_count} · {ckpt.commit_oid.slice(0, 8)}
                  </span>
                  <button
                    type="button"
                    data-testid={`chat-checkpoint-restore-${ckpt.turn_count}`}
                    onClick={() => handleRestoreCheckpoint(ckpt.turn_count)}
                    className="shrink-0 rounded-lg border border-border-subtle bg-bg-base px-1.5 py-0.5 text-[11px] font-medium text-text-primary hover:bg-brass/15"
                  >
                    Restore
                  </button>
                </li>
              ))}
            </ul>
          )}
          {sessionInteropOpen && validSessionId && (
            <SessionInteropModal
              sessionId={validSessionId}
              onClose={() => setSessionInteropOpen(false)}
            />
          )}
        </section>

        <section
          data-testid="execution-rail-audit-deck"
          aria-label="Turn Audit"
          className="mt-auto flex shrink-0 flex-col gap-1.5 border-t border-border-subtle pt-2"
        >
          <div className="flex flex-wrap items-center justify-between gap-1">
            <span className="font-display text-[11px] uppercase tracking-[0.13em] text-text-muted">
              Turn Audit
            </span>
            <span
              data-testid="execution-rail-route-tier"
              className="rounded-lg border border-brass/30 bg-brass/10 px-1.5 py-0.5 font-mono text-[11px] text-text-primary"
            >
              Route: {activeRouteStatus.activeTier}
            </span>
          </div>
          {validSessionId && (
            <button
              type="button"
              data-testid="turn-audit-inspect-envelope-btn"
              onClick={() => setEnvelopeModalOpen(true)}
              className="self-start rounded-lg border border-border-subtle bg-bg-elevated px-2 py-0.5 text-[11px] font-medium text-text-secondary transition hover:bg-brass/15 hover:text-text-primary"
            >
              Inspect Envelope
            </button>
          )}
          {validSessionId && (
            <PromptEnvelopeInspectorModal
              open={envelopeModalOpen}
              onClose={() => setEnvelopeModalOpen(false)}
              sessionId={validSessionId}
              projectId={projectId}
              repositoryId={activeRepoId}
            />
          )}

          <div className="flex flex-col gap-1 rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1.5">
            <div
              data-testid="execution-rail-audit-tasks"
              className="font-mono text-[11px] text-text-secondary"
            >
              {displayTasks.length === 0
                ? 'No tasks yet'
                : `${completedTaskCount} done · ${failedTaskCount} failed · ${activeTaskCount} active`}
            </div>
            {displayTasks.length > 0 && (() => {
              const progressDenom = completedTaskCount + failedTaskCount + activeTaskCount;
              const progressPct =
                progressDenom > 0 ? Math.round((completedTaskCount / progressDenom) * 100) : 0;
              return (
                <div
                  role="progressbar"
                  aria-label="Task completion progress"
                  aria-valuenow={progressPct}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  data-testid="execution-rail-audit-progress"
                  className="h-1.5 w-full overflow-hidden rounded-full bg-overlay-subtle"
                >
                  <div
                    className={`h-full rounded-full transition-[width] duration-300 ${
                      failedTaskCount > 0
                        ? 'bg-(--color-status-warn)'
                        : 'bg-(--color-status-pass)'
                    }`}
                    style={{ width: `${progressPct}%` }}
                  />
                </div>
              );
            })()}
          </div>

          <div
            data-testid="execution-rail-audit-compaction"
            className="flex flex-wrap items-center gap-1 rounded-md border border-border-subtle bg-bg-elevated px-2 py-1 font-mono text-[11px] text-text-secondary"
          >
            {compactionAudit ? (() => {
              const isCompacted =
                typeof compactionAudit.compacted === 'boolean'
                  ? compactionAudit.compacted
                  : typeof compactionAudit.dropped_messages === 'number'
                    ? compactionAudit.dropped_messages > 0
                    : false;
              const summarizerModel =
                typeof compactionAudit.summarizer_model === 'string' &&
                compactionAudit.summarizer_model.trim().length > 0
                  ? compactionAudit.summarizer_model.trim()
                  : null;
              const hasMsgCounts =
                typeof compactionAudit.kept_messages === 'number' &&
                typeof compactionAudit.total_loaded === 'number';
              return (
                <>
                  <span
                    className={`rounded border px-1.5 py-0.5 text-[11px] font-medium ${
                      isCompacted
                        ? 'border-(--color-status-info)/40 bg-(--color-status-info)/10 text-text-primary'
                        : 'border-border-subtle bg-overlay-subtle text-text-primary'
                    }`}
                  >
                    {isCompacted ? 'Compacted' : 'Verbatim'}
                  </span>
                  {summarizerModel && (
                    <span className="truncate text-text-primary" title={summarizerModel}>
                      {summarizerModel}
                    </span>
                  )}
                  {compactionAudit.summarizer_fallback === true && (
                    <span
                      data-testid="execution-rail-audit-fallback"
                      className="rounded border border-(--color-status-warn)/40 bg-(--color-status-warn)/10 px-1.5 py-0.5 text-[11px] font-medium text-(--color-status-warn)"
                    >
                      Fallback
                    </span>
                  )}
                  {typeof compactionAudit.prefix_stable === 'boolean' && (
                    <span
                      data-testid="execution-rail-audit-prefix"
                      className={`rounded border px-1.5 py-0.5 text-[11px] ${
                        compactionAudit.prefix_stable
                          ? 'border-(--color-status-pass)/40 bg-(--color-status-pass)/10 text-(--color-status-pass)'
                          : 'border-(--color-status-warn)/40 bg-(--color-status-warn)/10 text-(--color-status-warn)'
                      }`}
                    >
                      {compactionAudit.prefix_stable ? 'Prefix stable' : 'Prefix shifted'}
                    </span>
                  )}
                  {hasMsgCounts && (
                    <span className="text-text-muted">
                      {compactionAudit.kept_messages}/{compactionAudit.total_loaded} msgs
                    </span>
                  )}
                </>
              );
            })() : (
              <span className="text-text-muted">No turn audit yet</span>
            )}
          </div>

          {postureAudit && (() => {
            const chips = POSTURE_AUDIT_CHIP_KEYS.flatMap(([key, label]) => {
              const value = readStringField(postureAudit, key);
              return value ? [{ key, label, value }] : [];
            });
            if (chips.length === 0) return null;
            return (
              <div
                data-testid="execution-rail-audit-posture"
                className="flex flex-wrap items-center gap-1"
              >
                {chips.map((chip) => (
                  <span
                    key={chip.key}
                    className="rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 font-mono text-[11px] text-text-secondary"
                  >
                    {chip.label}: <span className="text-text-primary">{chip.value}</span>
                  </span>
                ))}
              </div>
            );
          })()}

          <div className="grid grid-cols-3 gap-1 pt-0.5">
            <button
              type="button"
              onClick={() => onNavigate?.('console')}
              className="inline-flex items-center justify-center whitespace-nowrap rounded-lg border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary transition hover:border-brass/40 hover:text-brass"
            >
              Terminal
            </button>
            <button
              type="button"
              onClick={() => onNavigate?.('browser')}
              className="inline-flex items-center justify-center whitespace-nowrap rounded-lg border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary transition hover:border-brass/40 hover:text-brass"
            >
              Browser
            </button>
            <button
              type="button"
              onClick={() => onNavigate?.('research')}
              className="inline-flex items-center justify-center whitespace-nowrap rounded-lg border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-secondary transition hover:border-brass/40 hover:text-brass"
            >
              Research
            </button>
          </div>
        </section>
      </Glass>
    </aside>
  );
}
