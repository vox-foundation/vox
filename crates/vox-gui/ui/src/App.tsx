import React, { useCallback, useEffect, useMemo, useReducer, useRef, useState } from 'react';
import {
  sanitizeErrorForToast,
  isBudgetExceededError,
  isRateLimitedError,
  isContextExceededError,
  stripRateLimitedPrefix,
} from './lib/backendGuard';
import { AppShell } from './components/layout/AppShell';
import { ProjectTabProvider, useProjectTabs } from './components/project-tabs/ProjectTabContext';
import type { ActiveRepoBadgeSummary, CatalogItemDto } from './components/layout/RepoSwitcherPill';
import { setActiveTerminalBridgeProject } from './lib/terminalBridge';
import { SidebarMode, normalizeSidebarMode } from './lib/sidebarMode';
import { renderSurfaceContent } from './components/layout/surfaceComponents';
import { resolveNavigation, parseViewFromLocation, syncViewToLocation, seedDiscoveryPresetForLegacyKey, labelForNavKey, DEFAULT_CHILD_BY_PARENT } from './lib/navigation';
import { useActiveView } from './hooks/useActiveView';
import { useDocViewer } from './hooks/useDocViewer';
import { TaskDiffDialog } from './components/surfaces/Chat/TaskDiffDialog';
import { DocViewerDrawer } from './components/layout/DocViewerDrawer';
import { ExplainDrawer } from './components/layout/ExplainDrawer';
import { RunOutputDialog } from './components/layout/RunOutputDialog';
import { ConfirmRunDialog } from './components/layout/ConfirmRunDialog';
import { runCliVerb } from './lib/capabilityRun';
import { useCapabilityIndex } from './hooks/useCapabilityIndex';
import { getLoadedCapabilityIndex } from './lib/capabilityIndexLoader';
import { InspectorDrawer } from './debugger/InspectorDrawer';
import { ResearchEngineDrawer } from './components/surfaces/Research/ResearchEngineDrawer';
import { Omnibar } from './components/layout/Omnibar';
import { redirectSearchViewToOmnibar } from './components/layout/omnibarRedirect';
import { Loquela } from './components/surfaces/Loquela/Loquela';
import { AxisDriveHost } from './components/drive/AxisDriveHost';
import { GroundingCheckToggle } from './components/surfaces/Chat/GroundingCheckToggle';
import { ResearchModeDropdown, type ResearchMode } from './components/surfaces/Chat/ResearchModeDropdown';
import { useGroundingCheck } from './hooks/useGroundingCheck';
import { Toasts, ToastItem } from './components/ui/Toasts';
import { coalesceToast } from './lib/toastQueue';
import { scrollAndFocusAnchor } from './lib/anchorFocus';
import { BackendBanner } from './components/ui/BackendBanner';
import { VersionMismatchBanner } from './components/layout/VersionMismatchBanner';
import { OnboardingWizard } from './components/surfaces/Onboarding/OnboardingWizard';
import { userAppendInput } from './lib/composerSubmit';
import { type McpInvokeResult } from './lib/mcpToolResult';
import {
  assistantMessagesReadyToPersist,
  assistantPersistContent,
  chatReducer,
  PENDING_TIMEOUT_MS,
  type TurnCompactionAudit,
  type TurnPostureAudit,
} from './lib/chatCorrelation';
import {
  clearAgentMappingsForTask,
  getSessionMessages,
  initialSessionChatStore,
  resolveSessionForEvent,
  sessionChatReducer,
  type SessionChatAction,
  type SessionChatStore,
} from './lib/sessionChatStore';
import { mapAgentEvent, normalizeAgentEventFrame } from './lib/mapAgentEvent';
import type {
  ChatFileLockRow,
  ChatLiveAgentRow,
  ChatResourceLockRow,
  ChatTransportMode,
} from './components/surfaces/Chat/ChatExecutionRail';
import { parseSendReply } from './lib/chatSend';
import type { ChatTurnDto } from './lib/chatSend';
import { buildChatTurn } from './lib/buildChatTurn';
import {
  acknowledgeTaskLedgerDeltas,
  formatTaskLedgerDeltaBlock,
  getTaskLedgerSnapshot,
  makeTaskLedgerScopeKey,
  setActiveTaskLedgerScope,
} from './lib/taskLedgerSync';
import { contextRefsFromPayload } from './lib/loquelaContext';
import { overallWorst, worstCount } from './components/surfaces/Policies/policyTree';
import type { PolicyRow, PolicyStatus, BranchInfo, RunStatus } from './components/surfaces/Policies/types';
import { invokeCmd, voxTransport, listenAgentEvents, chatTurn as sendChatTurnRaw, type AgentEventFrame, type ExecuteOutput, type UnlistenFn } from './transport';
import { useQuery } from '@tanstack/react-query';
import { railRoutingFromSummary } from './lib/routingSummary';
import { useAttentionInbox } from './hooks/useAttentionInbox';
import { useNoticeCenter } from './hooks/useNoticeCenter';
import { noticeFromToast, noticeFromAgentEvent, type SeverityFrame } from './lib/notices';
import { useKeybinds, useKeybindings, useShortcutHelpKey } from './hooks/useKeybinds';
import { isMacPlatform, paletteActionRows } from './lib/keybinds';
import { ShortcutSheet } from './components/layout/ShortcutSheet';
import { useLocalStorage } from './hooks/useLocalStorage';
import { SHELL_PREFERENCE_KEYS } from './lib/shellPersistence';
import {
  forgetDiscardedPlan,
  isPlanDiscarded,
  rememberDiscardedPlan,
} from './lib/discardedPlans';
import { usePersistedSparkWindow } from './hooks/useSparkWindow';
import { useOrchestratorStatus, meshKpiFromStatus, useOrchestratorFirstConnectGamify } from './hooks/useOrchestratorStatus';
import { useInstalledSkills } from './hooks/useInstalledSkills';
import { useLlmSpend } from './hooks/useLlmSpend';
import { useChatExecutionData } from './hooks/useChatExecutionData';
import { useHudTilesConfig } from './hooks/useHudTilesConfig';
import { useMeshNodes } from './hooks/useMeshNodes';
import { useGamifySettings } from './hooks/useGamifySettings';
import { useAchievementToasts } from './hooks/useAchievementToasts';
import { recordGamifyGuiEvent, setGamifyGuiEventResultListener } from './lib/gamifyGuiEvents';
import { AchievementToast } from './components/gamify/AchievementToast';
import { installedSkillToCatalogEntry } from './lib/installedSkills';
import { handleSubmitTaskAction } from './lib/commandPaletteActions';
import { DashboardData, Agent, StreamItem, LudusAlert, Peer } from './types/dashboard';
import type {
  ActiveSkill,
  ChatPayload,
  ChatSubmitResult,
  CommandCatalog,
  CommandPaletteAction,
  ContextChip,
  OrchestratorStatus,
  RawAgentSummary,
  RawLudusAlert,
  RawStreamEvent,
  Session,
  Toast,
} from './types/tauri';
import { INITIAL_DATA, INITIAL_KPIS } from './data/initialState';
import {
  POLICY_BADGE_POLL_MS,
  STREAM_CAP,
  LIVE_EVENT_FRESH_MS,
  MODEL_LIST_LIMIT,
} from './config/constants';
import { budgetStateFromStatus, DEFAULT_BUDGET_CAP_USD } from './config/budget';
import { nextId, nextGuiRunId, newBackgroundSessionId } from './lib/ids';
import { slashCommandBase, isGsdSlashCommand } from './lib/slashRouter';
import { viewKeyForLocator } from './lib/locatorNavigation';
import { AchievementsDrawer } from './components/gamify/AchievementsDrawer';
import type { LudusProfile } from './lib/ludus';
import { useChatSessions, type ChatSession } from './lib/useChatSessions';
import { listHarnessIssues } from './components/surfaces/Scientia/harnessIssuesApi';
import {
  isModelSelectable,
  normalizeModelCard,
  type ProviderStatus,
} from './lib/modelPicker';

type View =
  | 'dashboard'
  | 'flow'
  | 'gsd'
  | 'catalog'
  | 'matrix'
  | 'memory'
  | 'models'
  | 'runs'
  | 'repository'
  | 'mesh'
  | 'gamify'
  | 'harness'
  | 'harness-health'
  | 'browser'
  | 'console'
  | 'coderabbit'
  | 'scientia'
  | 'discovery-review'
  | 'discovery-inbox'
  | 'archive-panel'
  | 'claims'
  | 'mens'
  | 'populi'
  | 'research'
  | 'oratio'
  | 'approvals'
  | 'needs-you'
  | 'activity'
  | 'policies'
  | 'skills'
  | 'settings'
  | 'coverage'
  | 'explorer'
  | 'publications'
  | 'search'
  | 'vox-search'
  | 'chat'
  | 'agents'
  | 'workspace'
  | 'commands'
  | 'knowledge'
  | 'compute'
  | 'mercatus'
  | 'sub-agents';

const LEGACY_VIEWS: string[] = [
  'dashboard', 'flow', 'catalog', 'matrix', 'memory', 'models', 'runs', 'repository',
  'mesh', 'gamify', 'harness', 'harness-health', 'browser', 'console', 'coderabbit', 'scientia', 'discovery-review', 'discovery-inbox', 'archive-panel', 'claims', 'mens',
  'populi', 'research', 'oratio', 'approvals', 'policies', 'skills', 'settings', 'coverage', 'explorer',
  'publications', 'search', 'vox-search', 'chat', 'agents', 'workspace', 'commands', 'knowledge', 'compute', 'mercatus',
  'review', 'tasks', 'sub-agents',
];

// Single source of truth for valid view ids (deep-link validation + initial-view).
const KNOWN_VIEWS: string[] = LEGACY_VIEWS;

function isKnownView(v: unknown): v is View {
  return typeof v === 'string' && KNOWN_VIEWS.includes(v);
}

/**
 * Task C1: `chat_turn`'s typed `ChatTurnError` (see `dispatchErrorToast`
 * below) carries the human-readable text in its `message` field, not in
 * raw stringification of `err` (which would stringify the whole `{kind, message}` object to
 * `"[object Object]"`). Used both by `dispatchErrorToast` and by the
 * chat-store `error:` field so the failed transcript bubble shows the same
 * text as the toast.
 */
function chatTurnErrorMessage(err: unknown): string {
  if (typeof err === 'object' && err !== null && 'kind' in err) {
    const message = (err as { message?: unknown }).message;
    if (typeof message === 'string') return message;
  }
  return sanitizeErrorForToast(err);
}

/**
 * Both chat lifecycles (the synchronous reply and the background task — one
 * `chat_turn` command, two store lifecycles; see the two catch blocks in
 * `handleLoquelaSubmit` below) funnel through
 * `vox-orchestrator-mcp`'s budget guard. A budget-exceeded failure is
 * actionable in a way a generic backend error isn't (the user can raise
 * their cap in Settings), so it gets a distinct title/body instead of the
 * generic dispatch-failure toast — same `pushToast` shape, just a
 * budget-aware title/body when `isBudgetExceededError` matches.
 *
 * Task 12b: the same two dispatch mechanisms also funnel through the live LLM
 * egress paths (`vox-actor-runtime`'s `llm_chat` and `vox-orchestrator-mcp`'s
 * `mcp_infer_tool_completion`), both of which now prepend `RATE_LIMITED_PREFIX`
 * to a rate-limited (e.g. OpenRouter free-tier 50/day cap) terminal failure.
 * That's actionable too (add your own API key, or wait for the cap to reset),
 * so it gets its own distinct toast — checked alongside (not instead of) the
 * budget check, since the two conditions are mutually exclusive.
 *
 * Task C1: `chat_turn` (crates/vox-gui/src/commands/chat_turn.rs) now returns
 * `Result<ChatTurnDto, ChatTurnError>` — a `#[serde(tag = "kind", ...)]`
 * enum — so Tauri v2 rejects the invoke() promise with the deserialized
 * `{kind, message}` object itself, not a display string. `err` is matched on
 * `kind` first; the string-pattern checks below are a fallback for the
 * (still-`Result<_, String>`) other commands and for non-chat_turn error
 * shapes. `sanitizeErrorForToast` is only invoked on the fully-unrecognized
 * fallthrough — every known kind above is an already-safe, app-authored
 * string (never raw IPC internals), so there's nothing to strip.
 */
function dispatchErrorToast(err: unknown, fallbackTitle: string): Toast {
  if (typeof err === 'object' && err !== null && 'kind' in err) {
    const { kind, message } = err as { kind: string; message?: string };
    const text = typeof message === 'string' ? message : sanitizeErrorForToast(err);
    switch (kind) {
      case 'budget_exceeded':
        return {
          tone: 'warn',
          title: 'Budget limit reached',
          body: `${text} Adjust your daily/session budget caps in Settings.`,
          cause: 'backend-error',
        };
      case 'rate_limited':
        return {
          tone: 'warn',
          title: 'Free tier limit reached',
          body: `${stripRateLimitedPrefix(text)} Add your own API key or wait for the limit to reset.`,
          cause: 'backend-error',
        };
      case 'context_exceeded':
        return {
          tone: 'warn',
          title: 'Message too long',
          body: `${text} Trim your context or start a new session.`,
          cause: 'backend-error',
        };
      default:
        return { tone: 'warn', title: fallbackTitle, body: sanitizeErrorForToast(text), cause: 'backend-error' };
    }
  }
  const errorText = sanitizeErrorForToast(err);
  if (isBudgetExceededError(errorText)) {
    return {
      tone: 'warn',
      title: 'Budget limit reached',
      body: `${errorText} Adjust your daily/session budget caps in Settings.`,
      cause: 'backend-error',
    };
  }
  if (isRateLimitedError(errorText)) {
    return {
      tone: 'warn',
      title: 'Free tier limit reached',
      body: `${stripRateLimitedPrefix(errorText)} Add your own API key or wait for the limit to reset.`,
      cause: 'backend-error',
    };
  }
  if (isContextExceededError(errorText)) {
    return {
      tone: 'warn',
      title: 'Message too long',
      body: `${errorText} Trim your context or start a new session.`,
      cause: 'backend-error',
    };
  }
  return { tone: 'warn', title: fallbackTitle, body: sanitizeErrorForToast(err), cause: 'backend-error' };
}

// ─── Agent mapper — shared between EventBus and polling fallback ─────────────
function mapAgent(a: RawAgentSummary): Agent {
  const inProgress = a.in_progress ?? false;
  const rawProgress = a.progress;
  const progress =
    typeof rawProgress === 'number' && Number.isFinite(rawProgress)
      ? rawProgress
      : inProgress
        ? null
        : 0;
  const rawBudget = a.budget;
  const budget =
    typeof rawBudget === 'number' && Number.isFinite(rawBudget) ? rawBudget : null;
  return {
    id: `A-${String(a.id).padStart(2, '0')}`,
    codename: typeof a.codename === 'object' && a.codename !== null ? JSON.stringify(a.codename) : String(a.codename ?? 'Agent'),
    phase: a.paused ? 'Paused' : (inProgress ? String(a.current_phase ?? 'Executing') : 'Idle'),
    progress,
    task: typeof a.task_description === 'object' && a.task_description !== null ? JSON.stringify(a.task_description) : String(a.task_description ?? (inProgress ? 'Processing…' : 'Idle')),
    cost: typeof a.cost === 'number' ? a.cost : 0,
    budget,
    eta: typeof a.eta === 'object' && a.eta !== null ? JSON.stringify(a.eta) : String(a.eta ?? '—'),
    skill: a.active_skill ? String(a.active_skill) : undefined,
  };
}

function mapStream(e: RawStreamEvent): StreamItem {
  const tagStr = typeof e.tag === 'object' && e.tag !== null ? JSON.stringify(e.tag) : String(e.tag ?? 'SYSTEM');
  const titleStr = typeof e.title === 'object' && e.title !== null ? JSON.stringify(e.title) : String(e.title ?? 'Event');
  const bodyStr = typeof e.body === 'object' && e.body !== null ? JSON.stringify(e.body) : String(e.body ?? '');
  return {
    id: e.id != null ? String(e.id) : nextId('stream'),
    kind: e.kind ?? 'system',
    tag: tagStr,
    title: titleStr,
    body: bodyStr,
    ts: e.timestamp != null ? String(e.timestamp) : 'now',
  };
}

function mapAlert(a: RawLudusAlert): LudusAlert {
  const titleStr = typeof a.title === 'object' && a.title !== null ? JSON.stringify(a.title) : String(a.title ?? '');
  const bodyStr = typeof a.body === 'object' && a.body !== null ? JSON.stringify(a.body) : String(a.body ?? '');
  return {
    id: String(a.id),
    level: a.level,
    title: titleStr,
    body: bodyStr,
  };
}

function mapPeer(p: Peer & { status?: string; gpu_summary?: string | null }): Peer {
  return {
    id: String(p.id ?? ''),
    name: String(p.name ?? p.id ?? ''),
    backend: String(p.backend ?? p.gpu_summary ?? 'mesh'),
    online: typeof p.online === 'boolean' ? p.online : p.status === 'online',
    vram_gb: p.vram_gb,
    tok_per_sec: p.tok_per_sec,
  };
}

// ── Chat pending-bubble watchdog ─────────────────────────────────────────────
// `pendingTimeout` is a store-level sweep (every session) layered on top of
// sessionChatReducer; the per-bubble expiry logic lives in chatCorrelation's
// chatReducer so it stays pure and unit-testable.
type AppChatAction = SessionChatAction | { type: 'pendingTimeout'; nowMs: number };

/** How often the watchdog sweeps for stale pending bubbles (a fraction of
 *  PENDING_TIMEOUT_MS so expiry lands close to the 90s mark). */
const PENDING_WATCHDOG_SWEEP_MS = Math.max(1_000, Math.floor(PENDING_TIMEOUT_MS / 18));

function appChatReducer(store: SessionChatStore, action: AppChatAction): SessionChatStore {
  if (action.type === 'pendingTimeout') {
    let changed = false;
    const sessions: SessionChatStore['sessions'] = {};
    for (const [sid, state] of Object.entries(store.sessions)) {
      let next = chatReducer(state, action);
      if (next !== state) {
        changed = true;
        for (let i = 0; i < state.messages.length; i += 1) {
          const before = state.messages[i];
          const after = next.messages[i];
          if (before?.status === 'pending' && after?.status === 'failed' && after.taskId) {
            next = clearAgentMappingsForTask(next, after.taskId);
          }
        }
      }
      sessions[sid] = next;
    }
    return changed ? { ...store, sessions } : store;
  }
  return sessionChatReducer(store, action);
}

export default function App() {
  return (
    <ProjectTabProvider>
      <AppInner />
    </ProjectTabProvider>
  );
}

function AppInner() {
  const { activeProjectId, activeProject, activeRepoBinding, setActiveRepoId } = useProjectTabs();
  const [data, setData] = useState<DashboardData>(INITIAL_DATA);
  const [kpis, setKpis] = useState(INITIAL_KPIS);
  const { activeView, navigateTo: openTab } = useActiveView();
  const { activeDoc, openDoc: openDocTab, closeDoc: closeDocViewer } = useDocViewer();
  const [rawSidebarMode, setRawSidebarMode] = useLocalStorage<string>(
    SHELL_PREFERENCE_KEYS.sidebarMode,
    'full',
  );
  const sidebarMode = normalizeSidebarMode(rawSidebarMode);
  const setSidebarMode = useCallback(
    (next: SidebarMode | ((prev: SidebarMode) => SidebarMode)) => {
      setRawSidebarMode(prev => {
        const current = normalizeSidebarMode(prev);
        return typeof next === 'function' ? next(current) : next;
      });
    },
    [setRawSidebarMode],
  );
  useEffect(() => {
    if (rawSidebarMode !== sidebarMode) {
      setRawSidebarMode(sidebarMode);
    }
  }, [rawSidebarMode, sidebarMode, setRawSidebarMode]);
  const [isCommandOpen, setIsCommandOpen] = useState(false);
  const [isInspectorOpen, setIsInspectorOpen] = useState(false);
  const [isResearchDrawerOpen, setIsResearchDrawerOpen] = useState(false);
  const openResearchDrawer = useCallback(() => setIsResearchDrawerOpen(true), []);
  const closeResearchDrawer = useCallback(() => setIsResearchDrawerOpen(false), []);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [filterKind, setFilterKind] = useState('all');
  const [chipsByScope, setChipsByScope] = useState<Record<string, ContextChip[]>>({});
  const [draftsByScope, setDraftsByScope] = useState<Record<string, string>>({});
  const [promptHistoryByScope, setPromptHistoryByScope] = useState<Record<string, string[]>>({});
  const [activeSkillByScope, setActiveSkillByScope] = useState<Record<string, ActiveSkill | null>>({});
  const [skillExclusionsByScope, setSkillExclusionsByScope] = useState<Record<string, string[]>>({});
  // Last submitted chat payload, so `excludeSkillAndRetry` can re-dispatch the
  // same turn immediately after excluding a skill.
  const lastChatPayloadRef = useRef<
    (ChatPayload & { project_id?: string | null; repository_id?: string | null }) | null
  >(null);
  const [deployedSet, setDeployedSet] = useState(new Set<string>());
  const [selectedAgentId, setSelectedAgentId] = useState('ROOT');
  const [appVersion, setAppVersion] = useState<string>('loading…');
  // Master-sidebar Policies badge: worst-status count for the current branch.
  const [policyBadge, setPolicyBadge] = useState<{ count: number; status: RunStatus } | null>(null);
  const [lastOrchEventAt, setLastOrchEventAt] = useState<number | null>(null);
  const bindings = useKeybindings();
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const orchQuery = useOrchestratorStatus();
  const orchUsesPolling = orchQuery.usesPolling;
  const { totalUsd: openrouterSpendUsd } = useLlmSpend();
  const { config: hudTilesConfig, setConfig: setHudTilesConfig } = useHudTilesConfig();
  // Slower than MeshView's own 5s poll — BottomStatusBar is mounted for the
  // whole session on every view, so a one-line online/total summary doesn't
  // need MeshView's fast cadence, which would add permanent steady-state
  // load on the orchestrator daemon.
  const meshNodes = useMeshNodes(20_000);
  // Global routing pick for the status bar's Routing card (same 20 s cadence as the mesh card).
  const routingSummaryQuery = useQuery({
    queryKey: ['routing-summary-live'],
    queryFn: () => voxTransport.getRoutingSummaryLive(),
    refetchInterval: 20_000,
  });
  // The Routing card's health dot: only a reported problem shows, so a failed fetch shows nothing.
  const routingHealthQuery = useQuery({
    queryKey: ['routing-health'],
    queryFn: () => voxTransport.getRoutingHealth(),
    refetchInterval: 20_000,
  });
  // The rail's Routing section reads the same one query as the status bar's Routing card.
  const chatRouting = useMemo(
    () => railRoutingFromSummary(routingSummaryQuery.data ?? null),
    [routingSummaryQuery.data],
  );
  const installedSkills = useInstalledSkills(true);
  const installedSkillEntries = useMemo(
    () => installedSkills.map(installedSkillToCatalogEntry),
    [installedSkills],
  );
  const [activeSessionId, setActiveSessionId] = useState<string>('');
  const [openPlanSessionId, setOpenPlanSessionId] = useState<string | null>(null);
  const [openPlanVersion, setOpenPlanVersion] = useState<number | null>(null);
  const [sessionSpentUsd, setSessionSpentUsd] = useState<number | null>(null);
  const skipDrivePinRead =
    typeof window !== 'undefined' &&
    (window as Window & { __VOX_DRIVE_LIVE__?: boolean }).__VOX_DRIVE_LIVE__ === true;
  const [chatModelOverrideByScope, setChatModelOverrideByScope] = useLocalStorage<
    Record<string, string | null>
  >(
    `${SHELL_PREFERENCE_KEYS.chatModelOverride}.by_scope`,
    {},
    { skipRead: skipDrivePinRead },
  );
  const [discardedPlansByChat, setDiscardedPlansByChat] = useLocalStorage<
    Record<string, string[]>
  >(SHELL_PREFERENCE_KEYS.chatDiscardedPlans, {});
  const activeSessionIdRef = useRef(activeSessionId);
  const lastSessionByProjectRef = useRef<Record<string, string>>({});
  const prevProjectIdRef = useRef<string | null>(activeProjectId);
  const userClearedForProjectSwitchRef = useRef(false);
  const hydrateGenBySessionRef = useRef<Map<string, number>>(new Map());
  const planBindGenRef = useRef(0);
  useEffect(() => {
    activeSessionIdRef.current = activeSessionId;
    if (activeSessionId) {
      userClearedForProjectSwitchRef.current = false;
    }
  }, [activeSessionId]);
  const skillScopeKey = `${activeProjectId ?? 'default'}::${activeSessionId || 'default'}`;
  const chatModelOverride = chatModelOverrideByScope[skillScopeKey] ?? null;
  const setChatModelOverride = useCallback(
    (next: string | null | ((prev: string | null) => string | null)) => {
      setChatModelOverrideByScope((prev) => {
        const current = prev[skillScopeKey] ?? null;
        const resolved = typeof next === 'function' ? next(current) : next;
        return { ...prev, [skillScopeKey]: resolved };
      });
    },
    [setChatModelOverrideByScope, skillScopeKey],
  );
  const chips = useMemo(
    () => chipsByScope[skillScopeKey] ?? [],
    [chipsByScope, skillScopeKey],
  );
  const setChips: React.Dispatch<React.SetStateAction<ContextChip[]>> = useCallback(
    (updater) => {
      setChipsByScope((prev) => {
        const current = prev[skillScopeKey] ?? [];
        const next = typeof updater === 'function' ? updater(current) : updater;
        return { ...prev, [skillScopeKey]: next };
      });
    },
    [skillScopeKey],
  );
  const composerDraft = draftsByScope[skillScopeKey] ?? '';
  const setComposerDraft: React.Dispatch<React.SetStateAction<string>> = useCallback(
    (updater) => {
      setDraftsByScope((prev) => {
        const current = prev[skillScopeKey] ?? '';
        const next = typeof updater === 'function' ? updater(current) : updater;
        return { ...prev, [skillScopeKey]: next };
      });
    },
    [skillScopeKey],
  );
  const composerPromptHistory = useMemo(
    () => promptHistoryByScope[skillScopeKey] ?? [],
    [promptHistoryByScope, skillScopeKey],
  );
  const setComposerPromptHistory: React.Dispatch<React.SetStateAction<string[]>> = useCallback(
    (updater) => {
      setPromptHistoryByScope((prev) => {
        const current = prev[skillScopeKey] ?? [];
        const next = typeof updater === 'function' ? updater(current) : updater;
        return { ...prev, [skillScopeKey]: next };
      });
    },
    [skillScopeKey],
  );
  const activeSkill = activeSkillByScope[skillScopeKey] ?? null;
  const setActiveSkill = useCallback(
    (next: ActiveSkill | null) => {
      setActiveSkillByScope((prev) => ({ ...prev, [skillScopeKey]: next }));
    },
    [skillScopeKey],
  );
  const skillExclusions = useMemo(
    () => skillExclusionsByScope[skillScopeKey] ?? [],
    [skillExclusionsByScope, skillScopeKey],
  );
  const setSkillExclusions = useCallback(
    (next: string[]) => {
      setSkillExclusionsByScope((prev) => ({ ...prev, [skillScopeKey]: next }));
    },
    [skillScopeKey],
  );
  const skillExclusionsRef = useRef<string[]>(skillExclusions);
  useEffect(() => {
    skillExclusionsRef.current = skillExclusions;
  }, [skillExclusions]);
  useEffect(() => {
    setActiveTerminalBridgeProject(activeProjectId);
  }, [activeProjectId]);
  useEffect(() => {
    setActiveTaskLedgerScope(activeProjectId, activeSessionId);
  }, [activeProjectId, activeSessionId]);
  useEffect(() => {
    if (activeProjectId != null && activeSessionId) {
      lastSessionByProjectRef.current[activeProjectId] = activeSessionId;
    }
  }, [activeProjectId, activeSessionId]);
  const capsuleRepos = useMemo<CatalogItemDto[] | undefined>(() => {
    const bindings = activeProject?.repo_bindings;
    if (!bindings || bindings.length === 0) return undefined;
    return bindings.map((b) => ({
      repository_id: b.repository_id,
      display_name: b.repository_id,
      root_path: b.root_path,
      access_mode: b.access_mode,
      read_only: b.access_mode === 'read_only',
    }));
  }, [activeProject]);
  const activeRepoSummary = useMemo<ActiveRepoBadgeSummary | null>(() => {
    if (!activeRepoBinding) return null;
    return {
      displayName: activeRepoBinding.repository_id,
      repositoryId: activeRepoBinding.repository_id,
      readOnly: activeRepoBinding.access_mode === 'read_only',
    };
  }, [activeRepoBinding]);
  const handleRepoSwitched = useCallback(
    (summary: ActiveRepoBadgeSummary) => {
      if (activeProjectId && summary.repositoryId) {
        setActiveRepoId(activeProjectId, summary.repositoryId);
      }
    },
    [activeProjectId, setActiveRepoId],
  );
  const handleSelectRepo = useCallback(
    (repositoryId: string) => {
      if (activeProjectId && repositoryId) {
        setActiveRepoId(activeProjectId, repositoryId);
      }
    },
    [activeProjectId, setActiveRepoId],
  );
  // Phase B / Task B2: a pin persisted from a previous session may name a model
  // that has since left the registry — validate once on mount and clear it
  // rather than letting `SelectionSource::classify` silently read `Fallback`
  // forever with no way for the user to see why. Runs once; the composer's model-tier picker's
  // own listModels() calls stay independent (its own on-demand fetch).
  useEffect(() => {
    if (!chatModelOverride) return;
    let cancelled = false;
    Promise.all([
      voxTransport.listModels(MODEL_LIST_LIMIT),
      invokeCmd<ProviderStatus[]>('inference_provider_status').catch(() => [] as ProviderStatus[]),
    ])
      .then(([models, statuses]) => {
        if (cancelled || !Array.isArray(models)) return;
        const card = (models as unknown[])
          .map((m) => normalizeModelCard(m as { id?: string; model_id?: string; provider?: string; provider_type?: string; display_name?: string }))
          .find((m) => m?.id === chatModelOverride);
        if (!card) {
          setChatModelOverride(null);
          return;
        }
        if (Array.isArray(statuses) && statuses.length > 0 && !isModelSelectable(card, statuses)) {
          setChatModelOverride(null);
        }
      })
      .catch(() => {
        // Transport failure here is not this effect's problem to report — leave
        // the pin as-is and let the next real chat turn surface a resolver error.
      });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- validate once on mount only
  }, []);
  const [groundingCheckEnabled, setGroundingCheckEnabled] = useGroundingCheck(activeSessionId);
  const [researchMode, setResearchMode] = useState<ResearchMode>('auto');
  const { tasks: chatTasks } = useChatExecutionData(activeSessionId);
  const attention = useAttentionInbox();
  const [diffOpen, setDiffOpen] = useState(false);
  const [diffText, setDiffText] = useState('');
  const [diffLoading, setDiffLoading] = useState(false);
  const [achievementsOpen, setAchievementsOpen] = useState(false);
  const [ludusProfile, setLudusProfile] = useState<LudusProfile | null>(null);
  const gamifySettings = useGamifySettings();
  useOrchestratorFirstConnectGamify(orchQuery, gamifySettings.enabled);
  const achievementToasts = useAchievementToasts(
    gamifySettings.enabled,
    gamifySettings.mode,
  );

  useEffect(() => {
    setGamifyGuiEventResultListener(achievementToasts.handleGuiEventResult);
    return () => setGamifyGuiEventResultListener(null);
  }, [achievementToasts.handleGuiEventResult]);

  // ── B4-chat: pure-reducer transcript state for the Loquela composer ────────
  const [chatStore, dispatchSessionChat] = useReducer(appChatReducer, initialSessionChatStore);
  const chatStoreRef = useRef(chatStore);
  chatStoreRef.current = chatStore;
  const [sessionAgentStreams, setSessionAgentStreams] = useState<Record<string, StreamItem[]>>({});
  const [turnAuditsBySession, setTurnAuditsBySession] = useState<
    Record<
      string,
      { compactionAudit: TurnCompactionAudit | null; postureAudit: TurnPostureAudit | null }
    >
  >({});
  const persistedAssistantIdsRef = useRef<Map<string, Set<string>>>(new Map());
  // Fix Task 1 (gui-chat-harness-fixes): guards the synchronous chat_send_message
  // path against overlapping sends for the same session (e.g. a fast double-Enter
  // while a prior reply is still in flight), which used to spawn two independent
  // tempId lifecycles that could settle out of order with no user-visible sign.
  const chatSendInFlightRef = useRef<Set<string>>(new Set());
  // Guards "+ New session" against a rapid double-click firing two concurrent
  // chat_create_session calls before the first's setActiveSessionId lands.
  const creatingSessionRef = useRef(false);
  const activeChatMessages = getSessionMessages(chatStore, activeSessionId);
  const activeChatAgentItems = sessionAgentStreams[activeSessionId] ?? [];

  // ── 5-minute rolling sparkline windows ──────────────────────────────────
  // Each hook persists its window to localStorage under a namespaced key.
  const agentCountWindow = usePersistedSparkWindow('kpi.agentCount', kpis.activeAgents.value);
  const queueDepthWindow = usePersistedSparkWindow('kpi.queueDepth', kpis.queueDepth.value);
  const budgetBurnWindow = usePersistedSparkWindow('kpi.budgetBurn', kpis.budgetBurn.value);
  const meshWindow       = usePersistedSparkWindow('kpi.mesh', typeof kpis.mesh.value === 'number' ? kpis.mesh.value : kpis.mesh.peers);

  // ── Toast helper ─────────────────────────────────────────────────────────
  // Same-group toasts (see Toast.groupKey, defaults to title) coalesce into a
  // single entry with a count rather than pushing separate entries; once at
  // capacity, distinct-group arrivals fold into an "N more notifications"
  // overflow toast instead of silently dropping an unseen one. See
  // src/lib/toastQueue.ts.
  const noticeCenter = useNoticeCenter();
  const recordNotice = noticeCenter.record;
  const toastTimers = useRef<Map<string, ReturnType<typeof setTimeout>>>(new Map());
  const pushToast = useCallback((t: Toast) => {
    recordNotice(noticeFromToast(t));
    const id = nextId('toast');
    setToasts(curr => {
      const { items, touchedId } = coalesceToast(curr, t, id);
      const prevTimer = toastTimers.current.get(touchedId);
      if (prevTimer) clearTimeout(prevTimer);
      toastTimers.current.set(
        touchedId,
        setTimeout(() => {
          setToasts(c => c.filter(x => x.id !== touchedId));
          toastTimers.current.delete(touchedId);
        }, 5000),
      );
      return items;
    });
  }, [recordNotice]);

  // ── Harness issue polling: badge data + toast on newly-detected issues ──
  // Only issues detected in a poll *after* the first are toasted — the first
  // poll just establishes the current pending baseline, so restarting the
  // app doesn't re-toast the entire existing backlog.
  const [pendingHarnessIssueSessionIds, setPendingHarnessIssueSessionIds] = useState<Set<string>>(
    new Set(),
  );
  const seenHarnessIssueIdsRef = useRef<Set<number>>(new Set());
  const harnessIssueBaselineEstablishedRef = useRef(false);

  useEffect(() => {
    let cancelled = false;
    const poll = async () => {
      try {
        const pending = await listHarnessIssues('pending', 'chat_session');
        if (cancelled) return;
        const sessionIds = new Set(
          pending.map(i => i.session_key).filter((k): k is string => Boolean(k)),
        );
        setPendingHarnessIssueSessionIds(sessionIds);

        const isFirstPoll = !harnessIssueBaselineEstablishedRef.current;
        harnessIssueBaselineEstablishedRef.current = true;
        for (const issue of pending) {
          if (seenHarnessIssueIdsRef.current.has(issue.id)) continue;
          seenHarnessIssueIdsRef.current.add(issue.id);
          // Skip toasting the pre-existing backlog on first mount/restart —
          // only genuinely new detections (found on later polls) toast.
          if (isFirstPoll) continue;
          pushToast({
            tone: 'warn',
            title: 'Harness issue detected',
            body: issue.summary,
            cause: 'backend-ok',
          });
        }
      } catch {
        // polling failure is non-fatal — next tick retries
      }
    };
    poll();
    const id = window.setInterval(poll, 8_000);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [pushToast]);

  // ── Chat sessions (Task 9: App.tsx is the sole owner; Sidebar renders the
  // list via SessionSidebarSection). The hook's initial mount-time load has
  // no built-in error handling (Task 7 follow-up) — this is the one place
  // that owns it, so it's the right place to close that gap with a toast,
  // matching the existing pushToast pattern used for every other session
  // action below.
  const chatSessionsApi = useChatSessions(
    (err) => {
      pushToast({ tone: 'warn', title: 'Chat sessions', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    },
    { projectId: activeProjectId, repositoryId: activeRepoBinding?.repository_id ?? null },
  );
  useEffect(() => {
    const prevProjectId = prevProjectIdRef.current;
    if (prevProjectId === activeProjectId) return;
    if (prevProjectId != null && activeSessionIdRef.current) {
      lastSessionByProjectRef.current[prevProjectId] = activeSessionIdRef.current;
    }
    prevProjectIdRef.current = activeProjectId;
    if (prevProjectId === null) return;
    const saved =
      activeProjectId != null ? lastSessionByProjectRef.current[activeProjectId] : undefined;
    if (saved) {
      userClearedForProjectSwitchRef.current = false;
      setActiveSessionId(saved);
      return;
    }
    const matching = chatSessionsApi.sessions.find((s) =>
      activeProject?.repo_bindings?.some((b) => b.repository_id === s.repository_id),
    );
    userClearedForProjectSwitchRef.current = !matching?.session_id;
    setActiveSessionId(matching?.session_id ?? '');
  }, [activeProjectId, activeProject, chatSessionsApi.sessions]);
  const [showArchivedSessions, setShowArchivedSessions] = useState(false);
  const [archivedSessions, setArchivedSessions] = useState<ChatSession[]>([]);
  useEffect(() => {
    if (!showArchivedSessions) {
      setArchivedSessions([]);
      return;
    }
    let cancelled = false;
    const scopeArgs: Record<string, unknown> = { limit: 200 };
    if (activeProjectId?.trim()) scopeArgs.projectId = activeProjectId.trim();
    if (activeRepoBinding?.repository_id?.trim()) scopeArgs.repositoryId = activeRepoBinding.repository_id.trim();
    Promise.all([
      invokeCmd<ChatSession[]>('chat_list_sessions', { ...scopeArgs, includeArchived: false }),
      invokeCmd<ChatSession[]>('chat_list_sessions', { ...scopeArgs, includeArchived: true }),
    ])
      .then(([active, all]) => {
        if (!cancelled) {
          setArchivedSessions(all.filter(s => !active.some(a => a.session_id === s.session_id)));
        }
      })
      .catch(() => {
        if (!cancelled) setArchivedSessions([]);
      });
    return () => { cancelled = true; };
  }, [activeProjectId, activeRepoBinding?.repository_id, showArchivedSessions]);
  const [chatTaskCounts, setChatTaskCounts] = useState<Record<string, number>>({});
  // Batched open-task counts per chat session, feeding the sidebar's
  // per-session task badges (SessionSidebarSection). Re-fetches whenever the
  // visible session list changes; a failure just leaves badges at their
  // last-known counts rather than surfacing a toast for a purely cosmetic
  // feature.
  useEffect(() => {
    let cancelled = false;
    const ids = (chatSessionsApi.sessions ?? []).map((s) => s.session_id);
    if (ids.length === 0) {
      setChatTaskCounts({});
      return () => { cancelled = true; };
    }
    invokeCmd<Record<string, number>>('plan_open_task_counts', { sessionIds: ids })
      .then((counts) => { if (!cancelled) setChatTaskCounts(counts); })
      .catch(() => {});
    return () => { cancelled = true; };
  }, [chatSessionsApi.sessions]);

  // ── Budget warn toast (non-blocking, distinct from the hard-block "Budget
  // limit reached" toast in `dispatchErrorToast`) ─────────────────────────
  // `budget_warn_threshold_pct` is read once (VoxConfig, via the same
  // `get_user_config` command Settings/Onboarding already use) and cached —
  // it rarely changes mid-session and isn't worth a refetch per message.
  const budgetWarnThresholdPctRef = useRef<number | null>(null);
  useEffect(() => {
    invokeCmd<Array<{ key: string; currentValue: string }>>('get_user_config')
      .then((fields) => {
        const field = fields?.find((f) => f.key === 'budget_warn_threshold_pct');
        if (field) {
          const pct = Number(field.currentValue);
          if (Number.isFinite(pct)) budgetWarnThresholdPctRef.current = pct;
        }
      })
      .catch(() => { /* nice-to-have; leave threshold unset on failure */ });
  }, []);
  // Fires at most once per session — dedup flag reset when the active
  // session changes, since a fresh session starts with $0 spend anyway and
  // shouldn't inherit a previous session's "already warned" state.
  const budgetWarnedRef = useRef(false);
  useEffect(() => { budgetWarnedRef.current = false; }, [activeSessionId]);

  useEffect(() => {
    planBindGenRef.current += 1;
    const bindGen = planBindGenRef.current;
    if (!activeSessionId) {
      setOpenPlanSessionId(null);
      setOpenPlanVersion(null);
      return;
    }
    let cancelled = false;
    invokeCmd<{ plan_session_id: string; plan_version: number } | null>(
      'latest_plan_session_for_chat',
      { sessionId: activeSessionId },
    )
      .then((latest) => {
        if (cancelled || bindGen !== planBindGenRef.current) return;
        if (
          latest
          && !isPlanDiscarded(discardedPlansByChat, activeSessionId, latest.plan_session_id)
        ) {
          setOpenPlanSessionId(latest.plan_session_id);
          setOpenPlanVersion(latest.plan_version);
        } else {
          setOpenPlanSessionId(null);
          setOpenPlanVersion(null);
        }
      })
      .catch(() => {
        if (!cancelled && bindGen === planBindGenRef.current) {
          setOpenPlanSessionId(null);
          setOpenPlanVersion(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [activeSessionId, discardedPlansByChat]);

  useEffect(() => {
    if (!activeSessionId) {
      setSessionSpentUsd(null);
      return;
    }
    let cancelled = false;
    const refresh = () => {
      invokeCmd<{ sessionUsd: number }>('get_llm_spend', { sessionId: activeSessionId })
        .then((spend) => {
          if (cancelled) return;
          if (spend && Number.isFinite(spend.sessionUsd)) {
            setSessionSpentUsd(spend.sessionUsd);
          } else {
            setSessionSpentUsd(null);
          }
        })
        .catch(() => {
          if (!cancelled) setSessionSpentUsd(null);
        });
    };
    refresh();
    const id = window.setInterval(refresh, 60_000);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [activeSessionId]);

  const checkBudgetWarn = useCallback((sessionId: string) => {
    if (budgetWarnedRef.current) return;
    const threshold = budgetWarnThresholdPctRef.current;
    if (threshold == null) return;
    invokeCmd<{ sessionUsd: number; dayUsd: number; totalUsd: number; dailyBudgetUsd: number; perSessionBudgetUsd: number }>(
      'get_llm_spend',
      { sessionId },
    )
      .then((spend) => {
        if (!spend || budgetWarnedRef.current) return;
        const dayRatio = spend.dailyBudgetUsd > 0 ? spend.dayUsd / spend.dailyBudgetUsd : 0;
        const sessionRatio = spend.perSessionBudgetUsd > 0 ? spend.sessionUsd / spend.perSessionBudgetUsd : 0;
        const dayWarn = dayRatio >= threshold && dayRatio < 1.0;
        const sessionWarn = sessionRatio >= threshold && sessionRatio < 1.0;
        if (!dayWarn && !sessionWarn) return;
        budgetWarnedRef.current = true;
        // Prefer whichever cap is closer to its limit when both cross.
        const useDayCap = dayWarn && (!sessionWarn || dayRatio >= sessionRatio);
        const body = useDayCap
          ? `You've used ${Math.round(dayRatio * 100)}% of your daily budget ($${spend.dayUsd.toFixed(2)} of $${spend.dailyBudgetUsd.toFixed(2)}).`
          : `You've used ${Math.round(sessionRatio * 100)}% of your session budget ($${spend.sessionUsd.toFixed(2)} of $${spend.perSessionBudgetUsd.toFixed(2)}).`;
        pushToast({ tone: 'warn', title: 'Approaching budget limit', body, cause: 'backend-ok' });
      })
      .catch(() => { /* nice-to-have; never surface an error for this check */ });
  }, [pushToast]);

  const openAchievements = useCallback(() => {
    setAchievementsOpen(true);
  }, []);

  const closeAchievements = useCallback(() => {
    setAchievementsOpen(false);
  }, []);

  // ── KPI update — shared logic used by both EventBus listener and fallback ─
  const applyStatus = useCallback((status: OrchestratorStatus) => {
    const agents: Agent[] = (status.agents ?? []).map(mapAgent);
    const stream: StreamItem[] = (status.recent_events ?? []).map(mapStream);
    const alerts: LudusAlert[] = (status.alerts ?? []).map(mapAlert);

    const budget = budgetStateFromStatus(status.total_cost, status.budget_cap);

    setData(prev => ({
      ...prev,
      agents,
      stream: stream.length > 0 ? stream : prev.stream,
      alerts,
      peers: (status.peers ?? []).length > 0 ? (status.peers ?? []).map(mapPeer) : prev.peers,
      kpis: {
        ...prev.kpis,
        budgetBurn: {
          ...prev.kpis.budgetBurn,
          value: budget.spent,
          spark: budgetBurnWindow,
        },
        queueDepth: {
          value: status.total_queued ?? 0,
          spark: queueDepthWindow,
        },
      },
    }));
    setKpis(prev => ({
      activeAgents: {
        value: status.agent_count ?? 0,
        delta: (status.agent_count ?? 0) - prev.activeAgents.value,
        spark: agentCountWindow,
      },
      queueDepth: {
        value: status.total_queued ?? 0,
        delta: (status.total_queued ?? 0) - prev.queueDepth.value,
        spark: queueDepthWindow,
      },
      budgetBurn: {
        value: budget.spent,
        cap: budget.cap ?? DEFAULT_BUDGET_CAP_USD,
        source: budget.source,
        delta: budget.spent - prev.budgetBurn.value,
        spark: budgetBurnWindow,
      },
      mesh: (() => {
        const fields = meshKpiFromStatus(status, {
          value: prev.mesh.value,
          peers: prev.mesh.peers,
        });
        return {
          ...fields,
          spark: meshWindow,
        };
      })(),
    }));
  // eslint-disable-next-line react-hooks/exhaustive-deps -- spark windows drive projection updates
  }, [agentCountWindow, queueDepthWindow, budgetBurnWindow, meshWindow]);

  useEffect(() => {
    if (orchQuery.data) {
      setLastOrchEventAt(Date.now());
      applyStatus(orchQuery.data);
    }
  }, [orchQuery.data, applyStatus]);

  // ── Bootstrap: catalog, initial view ─────────────────────────────────────
  useEffect(() => {
    voxTransport.getCatalog().then((catalog: CommandCatalog) => {
      if (catalog?.entries) setData(prev => ({ ...prev, skills: catalog.entries }));
    }).catch((e: unknown) => { console.debug('[App] getCatalog failed (skills palette disabled):', e); });
    invokeCmd<{ display?: string; version?: string }>('get_build_info')
      .then((info) => setAppVersion(info.display ?? info.version ?? 'unknown'))
      .catch(() => setAppVersion('unknown'));

    invokeCmd<string>('get_initial_view').then((view) => {
      const fromHash = parseViewFromLocation(window.location);
      // VG-2: a fresh load on #view=search opens the Omnibar instead of the
      // retired Search surface.
      if (
        fromHash &&
        redirectSearchViewToOmnibar(fromHash, {
          openOmnibar: () => setIsCommandOpen(true),
          navigateTo: (vk) => {
            openTab(vk);
            syncViewToLocation(vk);
          },
          fallbackChild: 'memory',
        })
      ) {
        return;
      }
      if (fromHash && isKnownView(fromHash)) {
        seedDiscoveryPresetForLegacyKey(fromHash);
        const { child } = resolveNavigation(fromHash);
        openTab(child);
        syncViewToLocation(child);
        return;
      }
      if (view && isKnownView(view)) {
        seedDiscoveryPresetForLegacyKey(view);
        const { child } = resolveNavigation(view);
        openTab(child);
        syncViewToLocation(child);
      }
    }).catch(() => {});

    const bootstrapSessionArgs: Record<string, unknown> = { limit: 1 };
    const bootstrapProjectId = activeProjectId?.trim();
    const bootstrapRepoId = activeRepoBinding?.repository_id?.trim();
    if (bootstrapProjectId) bootstrapSessionArgs.projectId = bootstrapProjectId;
    if (bootstrapRepoId) bootstrapSessionArgs.repositoryId = bootstrapRepoId;
    invokeCmd<Session[]>('chat_list_sessions', bootstrapSessionArgs)
      .then((sessions) => {
        if (userClearedForProjectSwitchRef.current || activeSessionIdRef.current) return;
        if (sessions?.[0]?.session_id) {
          setActiveSessionId(sessions[0].session_id);
        } else {
          const createArgs: Record<string, unknown> = { title: 'Chat' };
          if (bootstrapProjectId) createArgs.projectId = bootstrapProjectId;
          if (bootstrapRepoId) createArgs.repositoryId = bootstrapRepoId;
          invokeCmd<Session>('chat_create_session', createArgs)
            .then((s) => {
              if (s?.session_id) {
                if (!userClearedForProjectSwitchRef.current && !activeSessionIdRef.current) {
                  setActiveSessionId(s.session_id);
                }
                chatSessionsApi.upsertSession({
                  session_id: s.session_id,
                  title: s.title || 'Chat',
                  updated_at: s.updated_at ?? '',
                  message_count: s.message_count ?? 0,
                  conversation_id: (s as Partial<ChatSession>).conversation_id ?? 0,
                  repository_id: (s as Partial<ChatSession>).repository_id ?? null,
                });
              }
            })
            .catch((err) => pushToast({ tone: 'warn', title: 'Chat session', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
        }
      })
      .catch((err) => pushToast({ tone: 'warn', title: 'Chat sessions', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
  // eslint-disable-next-line react-hooks/exhaustive-deps -- bootstrap runs once on mount
  }, []);

  // Ensure `activeSessionId` adopts the first loaded session whenever the
  // session list finishes loading (or recovers after daemon startup) while no
  // session is active yet.
  useEffect(() => {
    if (activeSessionId) return;
    const repoBindings = activeProject?.repo_bindings;
    const candidate =
      repoBindings && repoBindings.length > 0
        ? chatSessionsApi.sessions.find((s) =>
            repoBindings.some((b) => b.repository_id === s.repository_id),
          )
        : chatSessionsApi.sessions[0];
    if (candidate?.session_id && (!userClearedForProjectSwitchRef.current || (repoBindings && repoBindings.length > 0))) {
      userClearedForProjectSwitchRef.current = false;
      setActiveSessionId(candidate.session_id);
    }
  }, [activeSessionId, activeProject, chatSessionsApi.sessions]);

  // If the orchestrator daemon was still booting at initial mount (so the
  // mount-time `chat_list_sessions` failed and left `activeSessionId === ''`),
  // re-bootstrap sessions as soon as the daemon stream reports liveness.
  const orchRecoveredBootstrapRef = useRef(false);
  useEffect(() => {
    if (lastOrchEventAt == null) {
      orchRecoveredBootstrapRef.current = false;
      return;
    }
    if (activeSessionId || userClearedForProjectSwitchRef.current || orchRecoveredBootstrapRef.current) return;
    orchRecoveredBootstrapRef.current = true;
    chatSessionsApi
      .reload()
      .then((loaded) => {
        if (userClearedForProjectSwitchRef.current || activeSessionIdRef.current) return;
        if (loaded?.[0]?.session_id) {
          setActiveSessionId(loaded[0].session_id);
        } else {
          return chatSessionsApi.createSession('Chat').then((s) => {
            if (s?.session_id && !userClearedForProjectSwitchRef.current && !activeSessionIdRef.current) {
              setActiveSessionId(s.session_id);
            }
          });
        }
      })
      .catch(() => {});
  }, [lastOrchEventAt, activeSessionId, chatSessionsApi]);

  // ── Master-sidebar Policies badge: poll the catalog + current-branch status,
  // compute the worst status + count of rules at that tier, color the nav badge.
  // Lightweight (in-process IPC) and resilient: any failure clears the badge.
  useEffect(() => {
    let cancelled = false;
    const refresh = async () => {
      try {
        const [rows, branchInfos] = await Promise.all([
          invokeCmd<PolicyRow[]>('policy_list', { domain: null, group: null }),
          invokeCmd<BranchInfo[]>('list_branches').catch(() => [] as BranchInfo[]),
        ]);
        const branches = branchInfos.filter(b => b.isCurrent).map(b => b.branch);
        const sel = branches.length ? branches : ['HEAD'];
        const status = await invokeCmd<PolicyStatus[]>('policy_status', { branches: sel }).catch(() => [] as PolicyStatus[]);
        if (cancelled) return;
        setPolicyBadge({ status: overallWorst(rows, status, sel), count: worstCount(rows, status, sel) });
      } catch {
        if (!cancelled) setPolicyBadge(null);
      }
    };
    refresh();
    const id = setInterval(refresh, POLICY_BADGE_POLL_MS);
    return () => { cancelled = true; clearInterval(id); };
  }, []);

  // ── Pushed live agent-event stream (B4: "vox://agent-events" Tauri event) ──
  // Each AgentEvent is prepended to the dashboard activity feed as a StreamItem.
  // We keep this independent from the status subscription above; the list is
  // capped so it does not grow unbounded.
  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    let cancelled = false;

    listenAgentEvents((frame) => {
      const norm = normalizeAgentEventFrame(frame);
      const engineNotice = noticeFromAgentEvent(norm as SeverityFrame);
      if (engineNotice) recordNotice(engineNotice);
      const kindType = norm.kind?.type ?? '';
      let mappedItem: StreamItem | undefined;
      if (kindType !== 'token_streamed') {
        mappedItem = mapAgentEvent(norm);
        setData(prev => ({
          ...prev,
          stream: [mappedItem!, ...prev.stream].slice(0, STREAM_CAP),
        }));
      }
      dispatchSessionChat({ type: 'agentEvent', event: norm });

      const sessionId = resolveSessionForEvent(chatStoreRef.current, norm);
      if (sessionId) {
        const item = mappedItem ?? mapAgentEvent(norm);
        setSessionAgentStreams(prev => ({
          ...prev,
          [sessionId]: [...(prev[sessionId] ?? []), item].slice(-STREAM_CAP),
        }));
      }
    })
      .then((fn) => {
        if (cancelled) {
          // Effect already cleaned up before subscription resolved.
          try { void Promise.resolve(fn()).catch(() => {}); } catch { /* ignore */ }
          return;
        }
        unlisten = fn;
      })
      .catch(() => {
        // listen() unavailable (e.g. plain browser dev) — no live feed.
      });

    return () => {
      cancelled = true;
      if (unlisten) {
        try { void Promise.resolve(unlisten()).catch(() => {}); } catch { /* ignore */ }
      }
    };
  }, [recordNotice]);

  // ── Pending-bubble honesty watchdog: nothing server-side ever expires a
  // pending chat bubble, so sweep client-side and flip anything stuck in
  // `pending` for PENDING_TIMEOUT_MS to an honest failure.
  useEffect(() => {
    const id = setInterval(() => {
      dispatchSessionChat({ type: 'pendingTimeout', nowMs: Date.now() });
    }, PENDING_WATCHDOG_SWEEP_MS);
    return () => clearInterval(id);
  }, []);

  // T1.5: best-effort extraction of the orchestrator's numeric task_id from a
  // command's result (currently only `submit_orchestrator_task` -> SubmitTaskResult
  // carries one). Passed to `finish_gui_run` as the correlation key the Rust side
  // uses to join `agent_runs.approval_ref`/cost/tokens from durable oplog +
  // vox-telemetry data — see crates/vox-gui/src/commands/runs.rs. `run_id` (the
  // GUI-minted id) and `task_id` (the orchestrator's) are distinct id spaces;
  // this is the one place they meet.
  const extractTaskId = (result: unknown): string | null => {
    if (result && typeof result === 'object' && 'task_id' in result) {
      const tid = (result as { task_id?: string | number | null }).task_id;
      return tid == null ? null : String(tid);
    }
    return null;
  };

  const executeIpcWithRun = useCallback(async <T,>(command: string, payload: Record<string, unknown>, workflowName: string, onRun?: (runId: string) => void): Promise<T> => {
    const runId = nextGuiRunId();
    onRun?.(runId);
    await invokeCmd('start_gui_run', {
      input: {
        run_id: runId,
        workflow_name: workflowName,
        planned_steps: 1,
      }
    });
    let finished = false;
    try {
      const result = await invokeCmd<T>(command, payload);
      await invokeCmd('finish_gui_run', {
        runId: runId,
        success: true,
        completedSteps: 1,
        error: null,
        taskId: extractTaskId(result),
      });
      finished = true;
      return result;
    } catch (err) {
      if (!finished) {
        await invokeCmd('finish_gui_run', {
          runId: runId,
          success: false,
          completedSteps: 0,
          error: String(err), // gui-safe: sent to the backend as a run-completion record, never rendered to the user
        }).catch(() => {});
      }
      throw err;
    }
  }, []);

  // ── Global keybinds ───────────────────────────────────────────────────────
  // togglePauseSelectedRef is reassigned each render (after handlePause/handleResume
  // are defined) so the data-driven dispatcher sees live state via stable ref.
  const togglePauseSelectedRef = useRef<() => void>(() => {});

  // ── Navigation (hash-synced) ─────────────────────────────────────────────
  const navigateTo = useCallback((viewKey: string) => {
    seedDiscoveryPresetForLegacyKey(viewKey);
    const { child } = resolveNavigation(viewKey);
    openTab(child);
    syncViewToLocation(child);
  }, [openTab]);

  const openParentNav = useCallback((parentKey: string) => {
    const child = DEFAULT_CHILD_BY_PARENT[parentKey] ?? parentKey;
    navigateTo(child);
  }, [navigateTo]);

  const [focusedFeedbackId, setFocusedFeedbackId] = useState<string | null>(null);

  // Palette → Catalog: select a CLI command and show its form (D-01: never executes).
  const [catalogPrefill, setCatalogPrefill] = useState<{ path: string[]; nonce: number } | null>(null);
  const [explorerSeed, setExplorerSeed] = useState<{ query: string; nonce: number } | null>(null);

  // Palette → explain card (D-07) for rows with no direct GUI action (MCP tool, crate, skill).
  const [explainRowId, setExplainRowId] = useState<string | null>(null);
  const capIdx = useCapabilityIndex(explainRowId !== null);
  const explainRow = useMemo(
    () => (explainRowId ? (capIdx.rows.find((r) => r.id === explainRowId) ?? null) : null),
    [explainRowId, capIdx.rows],
  );
  // D-01/D-04: palette direct run -> toast + full-output dialog. D-03: a destructive refusal parks the run.
  const [runOutput, setRunOutput] = useState<{ title: string; out: ExecuteOutput } | null>(null);
  const [pendingConfirm, setPendingConfirm] = useState<{ path: string[]; id: string } | null>(null);
  // WR-09: one run per verb at a time, with a running toast; see runCliVerb.
  const cliInFlight = useRef(new Set<string>());
  const runCli = useCallback(
    (path: string[], confirmed?: boolean) =>
      runCliVerb(path, confirmed, {
        execute: (p, c) => voxTransport.executeCommand(p, { __argv: [] }, { confirmed: c }),
        push: pushToast,
        showOutput: (title, out) => setRunOutput({ title, out }),
        parkConfirm: (p, id) => setPendingConfirm({ path: p, id }),
        describeError: sanitizeErrorForToast,
        inFlight: cliInFlight.current,
      }),
    [pushToast],
  );

  const catalogPaths = useMemo(() => new Set(data.skills.map((e) => e.path.join(' '))), [data.skills]);
  const closeExplain = useCallback(() => setExplainRowId(null), []);

  const onOpenFeedbackContext = useCallback((feedbackId: string) => {
    navigateTo('chat');
    setFocusedFeedbackId(feedbackId);
  }, [navigateTo]);

  const manageGamifyInSettings = useCallback(() => {
    try {
      localStorage.setItem('vox_settings_seed', JSON.stringify({ section: 'gamify' }));
      window.dispatchEvent(new Event('vox-settings-seed'));
    } catch {
      /* ignore storage errors */
    }
    setAchievementsOpen(false);
    navigateTo('settings');
  }, [navigateTo]);

  useEffect(() => {
    if (!achievementsOpen || !gamifySettings.enabled) return;
    let cancelled = false;
    invokeCmd<LudusProfile>('get_ludus_profile')
      .then((p) => {
        if (!cancelled) setLudusProfile(p);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [achievementsOpen, gamifySettings.enabled]);

  useEffect(() => {
    const onHashChange = () => {
      const fromHash = parseViewFromLocation(window.location);
      // VG-2: #view=search no longer renders a surface — open the Omnibar and
      // park on a real child. Real setters only (no setActiveViewRaw, no
      // navigateTo recursion — finding #7).
      if (
        fromHash &&
        redirectSearchViewToOmnibar(fromHash, {
          openOmnibar: () => setIsCommandOpen(true),
          navigateTo: (vk) => {
            openTab(vk);
            syncViewToLocation(vk);
          },
          fallbackChild: 'memory',
        })
      ) {
        return;
      }
      if (fromHash) {
        seedDiscoveryPresetForLegacyKey(fromHash);
        const { child } = resolveNavigation(fromHash);
        openTab(child);
        syncViewToLocation(child);
      }
    };
    window.addEventListener('hashchange', onHashChange);
    return () => window.removeEventListener('hashchange', onHashChange);
  }, [openTab]);

  // ── Cross-surface deep-link: a surface may request navigation to another
  // surface (optionally seeding a value) by dispatching a `vox://navigate-surface`
  // CustomEvent. Used by the Discovery Inbox "Open review" action to jump to the
  // Discovery Review surface with the publication id pre-filled.
  useEffect(() => {
    const onNavigate = (e: Event) => {
      const detail = (e as CustomEvent<{ view?: string; publicationId?: string }>).detail;
      if (!detail?.view || !isKnownView(detail.view)) return;
      if (detail.publicationId != null) {
        try {
          window.localStorage.setItem('vox_discovery_review_seed', detail.publicationId);
          if (detail.view === 'publications') {
            window.localStorage.setItem('vox_selected_publication_id', detail.publicationId);
          }
        } catch { /* localStorage unavailable — surface still switches */ }
      }
      navigateTo(detail.view);
    };
    window.addEventListener('vox://navigate-surface', onNavigate as EventListener);
    return () => window.removeEventListener('vox://navigate-surface', onNavigate as EventListener);
  }, [navigateTo]);

  // ── Universal in-app non-modal Doc Dock bus (`vox://open-doc`): surfaces such
  // as Memory hits and Research synthesis reports can open existing workspace
  // files or seed unsaved Markdown drafts straight into Split mode without leaving
  // the active surface.
  useEffect(() => {
    const onOpenDocEvent = (e: Event) => {
      const detail = (
        e as CustomEvent<{
          path?: string;
          title?: string;
          initialContent?: string;
          initialMode?: 'read' | 'split' | 'edit';
        }>
      ).detail;
      if (!detail?.path) return;
      openDocTab(detail.path, detail.title, {
        initialContent: detail.initialContent,
        initialMode: detail.initialMode,
      });
    };
    window.addEventListener('vox://open-doc', onOpenDocEvent as EventListener);
    return () => window.removeEventListener('vox://open-doc', onOpenDocEvent as EventListener);
  }, [openDocTab]);

  const hydrateChatSession = useCallback(async (sessionId: string) => {
    if (!sessionId) return;
    const gen = (hydrateGenBySessionRef.current.get(sessionId) ?? 0) + 1;
    hydrateGenBySessionRef.current.set(sessionId, gen);
    try {
      const rows = await invokeCmd<
        Array<{
          id: number;
          role: string;
          content: string;
          task_id?: string;
          model_id?: string;
          latency_ms?: number;
          selection_reason?: string;
          events?: unknown;
          metadata_json?: string | null;
          metadata?: string | Record<string, unknown> | null;
          compaction_audit?: TurnCompactionAudit | null;
          posture_audit?: TurnPostureAudit | null;
        }>
      >('chat_get_messages', { sessionId, limit: 500 });
      if (hydrateGenBySessionRef.current.get(sessionId) !== gen) return;
      const isPlainObject = (v: unknown): v is Record<string, unknown> =>
        Boolean(v) && typeof v === 'object' && !Array.isArray(v);
      const parseMeta = (
        raw: string | Record<string, unknown> | null | undefined,
      ): Record<string, unknown> | null => {
        if (!raw) return null;
        if (isPlainObject(raw)) return raw;
        if (typeof raw === 'string') {
          try {
            const parsed = JSON.parse(raw);
            return isPlainObject(parsed) ? parsed : null;
          } catch {
            return null;
          }
        }
        return null;
      };
      // These rows came FROM the DB: mark them persisted so the "persist assistant
      // transcript rows" effect doesn't append them a second time.
      let persisted = persistedAssistantIdsRef.current.get(sessionId);
      if (!persisted) {
        persisted = new Set<string>();
        persistedAssistantIdsRef.current.set(sessionId, persisted);
      }
      let latestAudit: {
        compactionAudit: TurnCompactionAudit | null;
        postureAudit: TurnPostureAudit | null;
      } | null = null;
      const messages = rows.map((r) => {
        persisted!.add(String(r.id));
        const meta = parseMeta(r.metadata_json) ?? parseMeta(r.metadata);
        const compactionCandidate = isPlainObject(r.compaction_audit)
          ? r.compaction_audit
          : meta && isPlainObject(meta.compaction_audit)
            ? meta.compaction_audit
            : undefined;
        const postureCandidate = isPlainObject(r.posture_audit)
          ? r.posture_audit
          : meta && isPlainObject(meta.posture_audit)
            ? meta.posture_audit
            : undefined;
        const compactionAudit = compactionCandidate as TurnCompactionAudit | undefined;
        const postureAudit = postureCandidate as TurnPostureAudit | undefined;
        if (r.role === 'assistant' && (compactionAudit || postureAudit)) {
          latestAudit = {
            compactionAudit: compactionAudit ?? null,
            postureAudit: postureAudit ?? null,
          };
        }
        return {
          id: String(r.id),
          role: r.role as 'user' | 'assistant' | 'system',
          text: r.content,
          status: 'done' as const,
          runId: r.task_id ?? `persist-${r.id}`,
          taskId: r.task_id ?? undefined,
          modelId: r.model_id ?? undefined,
          latencyMs: r.latency_ms ?? undefined,
          selectionReason: r.selection_reason ?? undefined,
          events: Array.isArray(r.events) ? r.events : undefined,
          ...(compactionAudit ? { compactionAudit } : {}),
          ...(postureAudit ? { postureAudit } : {}),
        };
      });
      if (latestAudit) {
        const seeded = latestAudit;
        setTurnAuditsBySession((prev) => ({
          ...prev,
          [sessionId]: seeded,
        }));
      }
      dispatchSessionChat({
        type: 'hydrate',
        sessionId,
        messages,
      });
    } catch {
      // keep live state when DB read fails
    }
  }, []);

  useEffect(() => {
    if (activeSessionId) hydrateChatSession(activeSessionId);
  }, [activeSessionId, hydrateChatSession]);

  const loadTaskDiff = useCallback(async (path?: string) => {
    setDiffOpen(true);
    setDiffLoading(true);
    try {
      const text = await invokeCmd<string>('get_task_diff', { path: path ?? null });
      setDiffText(text);
    } catch (err) {
      setDiffText('');
      pushToast({ tone: 'warn', title: 'Diff failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setDiffLoading(false);
    }
  }, [pushToast]);

  const handleLoquelaSubmit = useCallback(async (
    payload: ChatPayload & { project_id?: string | null; repository_id?: string | null },
    skillExclusionsOverride?: string[],
  ): Promise<ChatSubmitResult> => {
    const originChatSessionId = activeSessionId || '';
    let resolvedOriginSessionId = originChatSessionId;
    let sessionId = payload.session_id ?? originChatSessionId;
    if (!sessionId) {
      try {
        const created = await chatSessionsApi.createSession('Chat');
        if (created?.session_id) {
          sessionId = created.session_id;
          resolvedOriginSessionId = created.session_id;
          setActiveSessionId(created.session_id);
        }
      } catch {
        // fall through to validation toast below
      }
    }
    if (!sessionId) {
      pushToast({ tone: 'warn', title: 'No chat session', body: 'Create or select a chat session first.', cause: 'validation' });
      return { ok: false, error: 'No chat session' };
    }
    const resolvedProjectId = payload.project_id ?? activeProjectId ?? null;
    const resolvedRepoId = payload.repository_id ?? activeRepoBinding?.repository_id ?? null;
    const scopeKey = makeTaskLedgerScopeKey(resolvedProjectId, resolvedOriginSessionId);
    lastChatPayloadRef.current = {
      ...payload,
      ...(resolvedProjectId ? { project_id: resolvedProjectId } : {}),
      ...(resolvedRepoId ? { repository_id: resolvedRepoId } : {}),
    };
    // ONE payload, ONE command (`chat_turn`) — the dispatch fork now lives in
    // Rust. The frontend still branches below, but only on STORE LIFECYCLE:
    // `submitResolved` is the sole writer of `taskToSession`, the map that
    // routes every task_*/token_streamed frame to a bubble and replays the
    // 30s pending buffer. See spec §6.
    // Prefer Drive-minted ids so ChatHop JSONL matches Drive `last_turn_id`.
    // Composer / non-Drive paths still mint here when payload omits them.
    const traceId =
      (payload.trace_id && payload.trace_id.trim())
      || (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function'
        ? crypto.randomUUID()
        : `trace-${Date.now()}`);
    const turnId =
      (payload.turn_id && payload.turn_id.trim())
      || (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function'
        ? crypto.randomUUID()
        : `turn-${Date.now()}`);
    const ledgerSnapshot = getTaskLedgerSnapshot(scopeKey);
    const sentRev = ledgerSnapshot.rev;
    const hasPendingLedgerDeltas = ledgerSnapshot.pendingDeltas.length > 0;
    const turn = buildChatTurn(payload, {
      sessionId,
      modelOverride: chatModelOverride,
      groundingCheckEnabled,
      activeSkillId: activeSkill?.id ?? null,
      // `skillExclusionsOverride` lets `excludeSkillAndRetry` re-dispatch with
      // the freshly-excluded id included immediately, instead of racing this
      // callback's own closed-over `skillExclusions` state (which would still
      // read the pre-exclusion value on the very next tick).
      skillExclusions: skillExclusionsOverride ?? skillExclusions,
      allowDuplicate: false,
      // The real originating chat session -- distinct from `sessionId` above
      // on the background path, where it's a synthetic throwaway id (see
      // `newBackgroundSessionId` call sites). Carries delegation lineage to
      // the backend even when the dispatch session itself is disposable.
      chatSessionId: resolvedOriginSessionId,
      traceId,
      turnId,
      taskLedgerDelta: null,
    });
    const uiSessionId =
      turn.execution === 'background'
        ? (resolvedOriginSessionId || sessionId)
        : sessionId;
    if (turn.execution === 'sync') {
      turn.task_ledger_delta = hasPendingLedgerDeltas
        ? formatTaskLedgerDeltaBlock(ledgerSnapshot)
        : null;
    } else {
      turn.task_ledger_delta = null;
    }
    const turnWithScope = {
      ...turn,
      ...(resolvedProjectId ? { project_id: resolvedProjectId } : {}),
      ...(resolvedRepoId ? { repository_id: resolvedRepoId } : {}),
    };

    // Checked BEFORE chat_append_message persists anything: a second send
    // while the first is still in flight must not write an orphaned user
    // message row that nothing will ever reply to (the persisted row would
    // otherwise survive the early-return below with no assistant turn).
    if (turn.execution === 'sync' && chatSendInFlightRef.current.has(sessionId)) {
      pushToast({
        tone: 'warn',
        title: 'Please wait',
        body: 'A reply is still in progress for this chat.',
        cause: 'validation',
      });
      return { ok: false, error: 'A reply is still in progress for this chat.' };
    }
    // Claim the in-flight slot immediately after the check (before any
    // await) so a duplicate Drive listener cannot start a second sync turn.
    if (turn.execution === 'sync') {
      chatSendInFlightRef.current.add(sessionId);
    }

    invokeCmd('chat_append_message', {
      input: userAppendInput(uiSessionId, payload.description),
    }).catch((err) => pushToast({ tone: 'warn', title: 'Message not saved', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
    recordGamifyGuiEvent('chat_message_sent', { session_id: uiSessionId }, { enabled: gamifySettings.enabled });

    if (turn.execution === 'background') {
      // Long-lived correlated stream. `submitResolved` is the ONLY writer of
      // taskToSession, which routes every task_*/token_streamed frame to this
      // bubble and replays the 30s pending buffer. Do not collapse this into
      // chatPending/chatReplySettled: a background dispatch returns a task_id
      // and no answer text, so settling it 'done' would strand an empty bubble
      // the pending watchdog cannot rescue.
      let runId = '';
      const dispatchAttempt = (allowDuplicate: boolean) =>
        // The one place GUI run-ids and orchestrator task-ids meet — the join
        // key `runs.rs` uses for cost/token telemetry.
        executeIpcWithRun<ChatTurnDto>(
          'chat_turn',
          { input: { ...turnWithScope, allow_duplicate: allowDuplicate } },
          'gui.loquela.submit',
          // Mint the runId and create the bubbles BEFORE the invoke resolves
          // so streamed tokens correlate to a live transcript entry.
          (id) => {
            runId = id;
            dispatchSessionChat({
              type: 'submit',
              sessionId: uiSessionId,
              runId: id,
              prompt: String(payload.description ?? ''),
            });
          },
        );

      try {
        let result = await dispatchAttempt(false);
        // Refused as a near-duplicate: retract the optimistic bubble and ask.
        if (result?.task_id == null && result?.duplicate_of) {
          if (runId) {
            dispatchSessionChat({
              type: 'failRun',
              sessionId: uiSessionId,
              runId,
              error: `Skipped — near-duplicate of task #${result.duplicate_of}`,
            });
          }
          const proceed = window.confirm(
            `This looks like a near-duplicate of task #${result.duplicate_of}.\n\nSubmit it anyway?`,
          );
          if (!proceed) {
            pushToast({ tone: 'info', title: 'Duplicate skipped', body: `Kept existing task #${result.duplicate_of}.`, cause: 'backend-ok' });
            return { ok: false, error: 'duplicate_skipped' };
          }
          result = await dispatchAttempt(true);
        }
        if (runId && result?.task_id != null) {
          dispatchSessionChat({
            type: 'submitResolved',
            sessionId: uiSessionId,
            runId,
            taskId: String(result.task_id),
          });
          recordGamifyGuiEvent(
            'task_submitted',
            { session_id: uiSessionId, task_id: String(result.task_id) },
            { enabled: gamifySettings.enabled },
          );
          checkBudgetWarn(uiSessionId);
        }
      } catch (err) {
        // Covers BOTH the first attempt and the post-confirm duplicate retry
        // (`dispatchAttempt(true)` above) -- either can throw here, and
        // either would otherwise leave the optimistic pending bubble minted
        // by `dispatchAttempt`'s onStart callback stuck with no terminal
        // state until the multi-minute pendingTimeout watchdog eventually
        // flips it to a generic timeout message.
        if (runId) {
          dispatchSessionChat({
            type: 'failRun',
            sessionId: uiSessionId,
            runId,
            error: chatTurnErrorMessage(err),
          });
        }
        pushToast(dispatchErrorToast(err, 'Dispatch Failed'));
        return { ok: false, error: chatTurnErrorMessage(err) };
      }
      return { ok: true };
    }

    // Sync: terminal request/response, no task to correlate against.
    const tempId = nextGuiRunId();
    dispatchSessionChat({
      type: 'chatPending',
      sessionId,
      tempId,
      userText: String(payload.description ?? ''),
    });
    try {
      const dto = await sendChatTurnRaw(turnWithScope);
      const reply = parseSendReply(dto);
      const hasCompaction = reply.compactionAudit !== undefined;
      const hasPosture = reply.postureAudit !== undefined;
      if (hasCompaction || hasPosture) {
        setTurnAuditsBySession((prev) => {
          const current = prev[sessionId] ?? { compactionAudit: null, postureAudit: null };
          return {
            ...prev,
            [sessionId]: {
              compactionAudit: hasCompaction
                ? (reply.compactionAudit && typeof reply.compactionAudit === 'object'
                    ? reply.compactionAudit
                    : null)
                : current.compactionAudit,
              postureAudit: hasPosture
                ? (reply.postureAudit && typeof reply.postureAudit === 'object'
                    ? reply.postureAudit
                    : null)
                : current.postureAudit,
            },
          };
        });
      }
      if (hasPendingLedgerDeltas && turn.execution === 'sync') {
        acknowledgeTaskLedgerDeltas(sentRev, scopeKey);
      }
      // `chat_turn` already persisted this exact reply server-side. Mark it as
      // already-persisted BEFORE dispatching, so the "persist assistant
      // transcript rows" effect below (which sweeps chatStore.sessions for
      // status 'done'/'failed' messages not yet in persistedAssistantIdsRef)
      // doesn't re-persist it via chat_append_message and double the row on
      // reload. `ChatMessage.id` is a string — never Number() it.
      let persisted = persistedAssistantIdsRef.current.get(sessionId);
      if (!persisted) {
        persisted = new Set<string>();
        persistedAssistantIdsRef.current.set(sessionId, persisted);
      }
      persisted.add(reply.id);
      dispatchSessionChat({
        type: 'chatReplySettled',
        sessionId,
        tempId,
        result: {
          ok: true,
          message: {
            id: reply.id,
            role: 'assistant',
            text: reply.text,
            status: 'done',
            runId: tempId,
            modelId: reply.modelId,
            latencyMs: reply.latencyMs,
            selectionReason: reply.selectionReason,
            groundingFlagged: reply.groundingFlagged,
            events: reply.events,
            ...(reply.compactionAudit !== undefined
              ? { compactionAudit: reply.compactionAudit }
              : {}),
            ...(reply.postureAudit !== undefined ? { postureAudit: reply.postureAudit } : {}),
          },
        },
      });
      checkBudgetWarn(sessionId);
      return { ok: true, text: reply.text, modelId: reply.modelId };
    } catch (err) {
      const errorText = chatTurnErrorMessage(err);
      dispatchSessionChat({
        type: 'chatReplySettled',
        sessionId,
        tempId,
        result: { ok: false, error: errorText },
      });
      pushToast(dispatchErrorToast(err, 'Chat reply failed'));
      return { ok: false, error: errorText };
    } finally {
      chatSendInFlightRef.current.delete(sessionId);
    }
  }, [executeIpcWithRun, pushToast, activeSessionId, activeProjectId, activeRepoBinding, chatSessionsApi, activeSkill, gamifySettings.enabled, checkBudgetWarn, chatModelOverride, groundingCheckEnabled, skillExclusions]);

  // "not this one" (ChatTurnEventRow, via ChatSurface -> ChatTranscript):
  // append the skill to session-scoped exclusions AND immediately re-dispatch
  // the last turn so the excluded skill is absent from the system prompt on
  // the retry. Both actions matter — a first draft of this feature added the
  // `skill_exclusions` field end-to-end but nothing ever appended to it or
  // re-ran the turn, so excluding a skill silently did nothing.
  const excludeSkillAndRetry = useCallback((skillId: string) => {
    const next = skillExclusionsRef.current.includes(skillId)
      ? skillExclusionsRef.current
      : [...skillExclusionsRef.current, skillId];
    skillExclusionsRef.current = next;
    setSkillExclusions(next);
    const last = lastChatPayloadRef.current;
    if (last) {
      // Fresh correlation ids for the retry — reusing Drive-minted turn/trace
      // would merge two logical turns in ChatHop JSONL.
      const { turn_id: _turn, trace_id: _trace, ...rest } = last;
      handleLoquelaSubmit(rest, next);
    }
  }, [handleLoquelaSubmit, setSkillExclusions]);

  const handleLoquelaSlash = useCallback(async (
    cmd: string,
    ctx: { setText: (text: string) => void },
  ): Promise<boolean> => {
    const base = slashCommandBase(cmd);

    if (base === '/diff') {
      loadTaskDiff();
      return true;
    }
    if (base === '/compact') {
      const targetSessionId = activeSessionId || 'default';
      void invokeCmd<McpInvokeResult>('invoke_mcp_tool', {
        tool: 'vox_chat_compact_up_to',
        args: { session_id: targetSessionId, direction: 'up_to' },
      })
        .then(() => {
          pushToast({
            tone: 'ok',
            title: 'Session compacted',
            body: `Compacted earlier turns for ${targetSessionId}.`,
            cause: 'backend-ok',
          });
        })
        .catch((err) => {
          pushToast({
            tone: 'warn',
            title: '/compact failed',
            body: sanitizeErrorForToast(err),
            cause: 'backend-error',
          });
        });
      return true;
    }
    if (base === '/memory') {
      navigateTo('memory');
      return true;
    }
    if (base === '/spawn') {
      // Phase D Task D3: carry the user's actual typed text (e.g. "/spawn fix
      // the login bug") through to the spawned agent's task description
      // instead of always sending the same generic placeholder — a model or
      // reviewer reading the delegated task later has no way to recover what
      // was actually asked for otherwise. Falls back to the original generic
      // description only when no text follows `/spawn`.
      const spawnGoal = cmd.slice(base.length).trim();
      void handleLoquelaSubmit({
        description: spawnGoal || 'Spawn a sub-agent on the current branch to pursue this task in parallel.',
        mode: 'act',
        // Explicit, not inferred: `execution_mode` defaults to 'chat' when
        // omitted, so /spawn must say 'task' or it would silently become a
        // synchronous reply.
        execution_mode: 'task',
        // Own session id (not activeSessionId): the background path never
        // writes to the orchestrator's chat_history context store, only
        // vox_chat_message does, so borrowing the chat session id here would
        // silently desync that store from the GUI transcript.
        session_id: newBackgroundSessionId(),
        project_id: activeProjectId,
        repository_id: activeRepoBinding?.repository_id ?? null,
      });
      return true;
    }
    if (isGsdSlashCommand(base)) {
      const rest = cmd.slice(base.length).trim();
      navigateTo('gsd');
      if (base === '/gsd' && !rest) {
        return true;
      }
      ctx.setText('');
      void (async () => {
        try {
          if (base === '/gsd-new-milestone') {
            const parts = rest.split(/\s+/).filter(Boolean);
            const version = parts[0] || 'v7.1';
            const title = parts.slice(1).join(' ') || `Milestone ${version}`;
            await invokeCmd('gsd_new_milestone', {
              input: { version, title, start_phase: 1, phases: 3 },
            });
            pushToast({ tone: 'ok', title: `Milestone ${version} initialized`, body: title, cause: 'backend-ok' });
          } else if (base === '/gsd-plan-phase') {
            const phase = Number(rest.split(/\s+/)[0]) || 1;
            await invokeCmd('gsd_plan_phase', { phase });
            pushToast({ tone: 'ok', title: `Planned GSD Phase ${phase}`, cause: 'backend-ok' });
          } else if (base === '/gsd-execute-phase') {
            const phase = Number(rest.split(/\s+/)[0]) || 1;
            await invokeCmd('gsd_execute_phase', { phase });
            pushToast({ tone: 'ok', title: `Executing GSD Phase ${phase}`, cause: 'backend-ok' });
          } else if (base === '/gsd-verify-work') {
            const phase = Number(rest.split(/\s+/)[0]) || 1;
            await invokeCmd('gsd_verify_work', { phase, passed: true, evidence: 'Verified via slash command' });
            pushToast({ tone: 'ok', title: `Verified GSD Phase ${phase}`, cause: 'backend-ok' });
          } else {
            await invokeCmd('gsd_status', {});
            const toolName = `vox_${base.slice(1).replace(/-/g, '_')}`;
            pushToast({ tone: 'ok', title: `Dispatched ${base}`, body: rest || `Opened GSD Studio (${toolName})`, cause: 'backend-ok' });
          }
        } catch (err) {
          pushToast({ tone: 'warn', title: `${base} failed`, body: sanitizeErrorForToast(err), cause: 'backend-error' });
        }
      })();
      return true;
    }
    if (base === '/plan') {
      const goal = cmd.slice(base.length).trim();
      if (!goal) {
        pushToast({ tone: 'warn', title: '/plan needs a goal', body: 'Try: /plan add a health endpoint', cause: 'validation' });
        return true;
      }
      const originSessionId = activeSessionId;
      const isSyntheticBg = !originSessionId;
      const sessionId = originSessionId || newBackgroundSessionId();
      const planProjectId = activeProjectId ?? null;
      const planRepoId = activeRepoBinding?.repository_id ?? null;
      const bindGen = ++planBindGenRef.current;
      ctx.setText('');
      void (async () => {
        try {
          // Bypasses handleLoquelaSubmit deliberately: that path persists a
          // chat_append_message row and tracks sync/background dedup state,
          // neither of which applies here — `execution: 'plan'` returns no
          // assistant row (see chat_turn.rs's run_plan), just the plan DAG's
          // session id/version to point PlanPanel at.
          const traceId =
            typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function'
              ? crypto.randomUUID()
              : `trace-${Date.now()}`;
          const turnId =
            typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function'
              ? crypto.randomUUID()
              : `turn-${Date.now()}`;
          const dto = await sendChatTurnRaw({
            session_id: sessionId,
            content: goal,
            execution: 'plan',
            context_files: [],
            skill_exclusions: [],
            trace_id: traceId,
            turn_id: turnId,
            ...(planProjectId ? { project_id: planProjectId } : {}),
            ...(planRepoId ? { repository_id: planRepoId } : {}),
          } as Parameters<typeof sendChatTurnRaw>[0]);
          if (bindGen !== planBindGenRef.current || !dto.plan_session_id) return;
          const current = activeSessionIdRef.current;
          if (isSyntheticBg) {
            if (current) return;
          } else if (current && current !== originSessionId) {
            return;
          }
          if (!isSyntheticBg) {
            setDiscardedPlansByChat((prev) =>
              forgetDiscardedPlan(prev, originSessionId, dto.plan_session_id),
            );
          }
          setOpenPlanSessionId(dto.plan_session_id);
          setOpenPlanVersion(dto.plan_version ?? null);
        } catch (err) {
          pushToast({ tone: 'warn', title: '/plan failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
        }
      })();
      return true;
    }
    if (base === '/rollback') {
      void (async () => {
        try {
          const res = await invokeCmd<McpInvokeResult>('invoke_mcp_tool', { tool: 'vox_undo', args: {} });
          const failed = !res || res.is_error;
          pushToast({
            tone: failed ? 'warn' : 'ok',
            title: failed ? 'Rollback failed' : 'Rollback complete',
            body: !res
              ? 'No response from the backend.'
              : failed
                ? sanitizeErrorForToast(typeof res.result === 'string' ? res.result : JSON.stringify(res.result))
                : 'Reverted to last durable checkpoint.',
            cause: failed ? 'backend-error' : 'backend-ok',
          });
        } catch (err) {
          pushToast({ tone: 'warn', title: 'Rollback failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
        }
      })();
      return true;
    }
    if (base === '/doubt') {
      ctx.setText('/doubt ');
      return true;
    }
    if (base === '/audit') {
      void (async () => {
        try {
          const out = await invokeCmd<{ exit_code: number; stdout: string; stderr: string }>('execute_command', {
            path: ['audit', 'core'],
            args: { __argv: [] },
          });
          if (!out) {
            pushToast({ tone: 'warn', title: 'Audit unavailable', body: 'No response from the backend.', cause: 'backend-error' });
            return;
          }
          const text = [out.stdout, out.stderr].filter(Boolean).join('\n').trim();
          pushToast({
            tone: out.exit_code === 0 ? 'ok' : 'warn',
            title: out.exit_code === 0 ? 'Audit passed' : 'Audit findings',
            body: text.slice(0, 400) || 'vox check completed',
            cause: out.exit_code === 0 ? 'backend-ok' : 'backend-error',
          });
        } catch {
          try {
            const res = await invokeCmd<McpInvokeResult>('invoke_mcp_tool', { tool: 'vox_check', args: {} });
            const failed = !res || res.is_error;
            const rawResult = res && typeof res.result === 'string' ? res.result : JSON.stringify(res?.result);
            const body = !res
              ? 'No response from the backend.'
              : failed
                ? sanitizeErrorForToast(rawResult).slice(0, 400)
                : rawResult.slice(0, 400);
            pushToast({
              tone: failed ? 'warn' : 'ok',
              title: failed ? 'Audit failed' : 'Audit complete',
              body: body || 'vox_check finished',
              cause: failed ? 'backend-error' : 'backend-ok',
            });
          } catch (err) {
            pushToast({ tone: 'warn', title: 'Audit unavailable', body: sanitizeErrorForToast(err), cause: 'backend-error' });
          }
        }
      })();
      return true;
    }
    if (base === '/docs') {
      const query = cmd.slice(base.length).trim();
      if (!query) {
        setIsCommandOpen(true);
        return true;
      }
      if (query.endsWith('.md') || query.includes('/')) {
        const docPath = query.startsWith('docs/') ? query : `docs/src/${query}`;
        openDocTab(docPath, query.split('/').pop() || query);
        return true;
      }
      openDocTab(`docs/src/${query}.md`, query);
      return true;
    }
    return false;
  }, [loadTaskDiff, navigateTo, handleLoquelaSubmit, activeProjectId, activeRepoBinding, pushToast, openDocTab]);

  // Persist assistant transcript rows when a run completes (user rows persist on submit).
  useEffect(() => {
    for (const [sessionId, state] of Object.entries(chatStore.sessions)) {
      let persisted = persistedAssistantIdsRef.current.get(sessionId);
      if (!persisted) {
        persisted = new Set();
        persistedAssistantIdsRef.current.set(sessionId, persisted);
      }
      const ready = assistantMessagesReadyToPersist(state.messages, persisted);
      for (const m of ready) {
        persisted.add(m.id);
        const content = assistantPersistContent(m);
        if (!content.trim()) continue;
        invokeCmd('chat_append_message', {
          input: {
            session_id: sessionId,
            role: 'assistant',
            content,
            task_id: m.taskId ?? null,
            model_id: m.modelId ?? null,
          },
        }).catch((err) => pushToast({ tone: 'warn', title: 'Message not saved', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
      }
    }
  }, [chatStore, pushToast]);

  // Attach one or more locators to the shared Loquela context set. These chips
  // become the next task's file manifest (see handleLoquelaSubmit), so this is
  // a real "pin to context" — not a toast-only gesture. Deduped by chip id.
  const attachContext = useCallback((items: Array<{ kind: 'file' | 'url' | 'image'; label: string }>) => {
    if (items.length === 0) return;
    setChips(prev => {
      const seen = new Set(prev.map(c => c.id));
      const next = [...prev];
      for (const it of items) {
        const id = `ctx-${it.kind}-${it.label}`;
        if (seen.has(id)) continue;
        seen.add(id);
        next.push({ id, kind: it.kind, label: it.label });
      }
      return next;
    });
    pushToast({
      tone: 'ok',
      title: items.length === 1 ? 'Pinned to context' : `${items.length} pinned to context`,
      body: items.length === 1 ? items[0].label : `${items.length} citations pinned to chat composer`,
      cmd: 'context.attach',
      cause: 'backend-ok',
    });
  }, [pushToast, setChips]);

  const handlePause = useCallback(async (a: Agent) => {
    setData(prev => ({ ...prev, agents: prev.agents.map(x => x.id === a.id ? { ...x, phase: 'Paused' } : x) }));
    const id = Number(a.id.replace('A-', ''));
    if (!Number.isFinite(id)) {
      pushToast({ tone: 'warn', title: 'Pause unavailable', body: 'Selected agent has non-numeric id; cannot route pause command.', cause: 'validation' });
      return;
    }
    await executeIpcWithRun('pause_orchestrator_agent', { agentId: id }, 'gui.agent.pause')
      .catch((err) => pushToast({ tone: 'warn', title: 'Pause failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
  }, [executeIpcWithRun, pushToast]);

  const handleResume = useCallback(async (a: Agent) => {
    setData(prev => ({ ...prev, agents: prev.agents.map(x => x.id === a.id ? { ...x, phase: 'Executing' } : x) }));
    const id = Number(a.id.replace('A-', ''));
    if (!Number.isFinite(id)) {
      pushToast({ tone: 'warn', title: 'Resume unavailable', body: 'Selected agent has non-numeric id; cannot route resume command.', cause: 'validation' });
      return;
    }
    await executeIpcWithRun('resume_orchestrator_agent', { agentId: id }, 'gui.agent.resume')
      .catch((err) => pushToast({ tone: 'warn', title: 'Resume failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
  }, [executeIpcWithRun, pushToast]);

  const orchExt = orchQuery.data as (OrchestratorStatus & {
    file_locks?: Array<Record<string, unknown>>;
    resource_locks?: Array<Record<string, unknown>>;
    transport_mode?: string;
  }) | undefined;

  const liveAgents = useMemo<ChatLiveAgentRow[]>(() => {
    const raw = orchQuery.data?.agents ?? [];
    return raw.flatMap((a): ChatLiveAgentRow[] => {
      const rec = a as RawAgentSummary & {
        project_id?: string | null;
        repository_id?: string | null;
        session_id?: string | null;
        task_id?: string | null;
      };
      const numId = typeof rec.id === 'number' ? rec.id : Number(String(rec.id).replace(/^A-/, ''));
      if (!Number.isFinite(numId)) return [];
      return [{
        id: numId,
        codename: String(rec.codename ?? rec.name ?? `Agent ${numId}`),
        paused: Boolean(rec.paused),
        in_progress: Boolean(rec.in_progress),
        current_phase: typeof rec.current_phase === 'string' ? rec.current_phase : null,
        project_id: typeof rec.project_id === 'string' ? rec.project_id : null,
        repository_id: typeof rec.repository_id === 'string' ? rec.repository_id : null,
        session_id: typeof rec.session_id === 'string' ? rec.session_id : null,
        task_id: rec.task_id != null ? String(rec.task_id) : null,
      }];
    });
  }, [orchQuery.data?.agents]);

  const fileLocks = useMemo<ChatFileLockRow[]>(() => {
    const raw = orchExt?.file_locks ?? [];
    return raw.flatMap((row) => {
      if (!row || typeof row !== 'object') return [];
      const path = typeof row.path === 'string' && row.path.trim() ? row.path.trim() : '';
      if (!path) return [];
      const rawAgent = row.agent_id ?? row.holder;
      const agentId =
        typeof rawAgent === 'number' && Number.isFinite(rawAgent)
          ? rawAgent
          : typeof rawAgent === 'string' && rawAgent.trim()
            ? rawAgent.trim()
            : undefined;
      return [{
        ...(typeof row.repository_id === 'string' && row.repository_id.trim()
          ? { repository_id: row.repository_id.trim() }
          : {}),
        path,
        ...(agentId !== undefined ? { agent_id: agentId } : {}),
      }];
    });
  }, [orchExt?.file_locks]);

  const resourceLocks = useMemo<ChatResourceLockRow[]>(() => {
    const raw = orchExt?.resource_locks ?? [];
    return raw.flatMap((row) => {
      if (!row || typeof row !== 'object') return [];
      const resId =
        typeof row.resource_id === 'string' && row.resource_id.trim()
          ? row.resource_id.trim()
          : typeof row.resource === 'string' && row.resource.trim()
            ? row.resource.trim()
            : '';
      if (!resId) return [];
      const holder =
        row.holder != null && String(row.holder).trim()
          ? String(row.holder).trim()
          : undefined;
      return [{
        resource_id: resId,
        ...(holder ? { holder } : {}),
      }];
    });
  }, [orchExt?.resource_locks]);

  const transportMode = useMemo<ChatTransportMode>(() => {
    const mode = orchExt?.transport_mode;
    if (mode === 'local_daemon' || mode === 'remote_gateway' || mode === 'replaying') {
      return mode;
    }
    return 'local_daemon';
  }, [orchExt?.transport_mode]);

  const handlePauseAgentById = useCallback(async (agentId: number) => {
    const match = data.agents.find((a) => Number(a.id.replace('A-', '')) === agentId);
    if (match) {
      await handlePause(match);
    } else {
      await executeIpcWithRun('pause_orchestrator_agent', { agentId }, 'gui.agent.pause')
        .catch((err) => pushToast({ tone: 'warn', title: 'Pause failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
    }
    void orchQuery.refetch();
  }, [data.agents, handlePause, executeIpcWithRun, pushToast, orchQuery]);

  const handleResumeAgentById = useCallback(async (agentId: number) => {
    const match = data.agents.find((a) => Number(a.id.replace('A-', '')) === agentId);
    if (match) {
      await handleResume(match);
    } else {
      await executeIpcWithRun('resume_orchestrator_agent', { agentId }, 'gui.agent.resume')
        .catch((err) => pushToast({ tone: 'warn', title: 'Resume failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
    }
    void orchQuery.refetch();
  }, [data.agents, handleResume, executeIpcWithRun, pushToast, orchQuery]);

  const handleDoubt = useCallback((item: StreamItem) => {
    if (item.taskId == null) return;
    voxTransport.doubtTask(item.taskId)
      .then(() => pushToast({ tone: 'ok', title: 'Doubt cast', body: item.title, cause: 'backend-ok' }))
      .catch((e) => pushToast({ tone: 'warn', title: 'Doubt failed', body: sanitizeErrorForToast(e), cause: 'backend-error' }));
  }, [pushToast]);

  const handleOverrule = useCallback((item: StreamItem) => {
    if (item.taskId == null) return;
    voxTransport.overruleTask(item.taskId, 'overruled from dashboard')
      .then(() => pushToast({ tone: 'ok', title: 'Overruled', body: item.title, cause: 'backend-ok' }))
      .catch((e) => pushToast({ tone: 'warn', title: 'Overrule failed', body: sanitizeErrorForToast(e), cause: 'backend-error' }));
  }, [pushToast]);

  // Wire pause/resume to the stable ref so the data-driven dispatcher sees live state.
  togglePauseSelectedRef.current = () => {
    const agent = data.agents.find(a => a.id === selectedAgentId);
    if (!agent) return;
    if (agent.phase === 'Paused') handleResume(agent);
    else handlePause(agent);
  };

  const actionHandlers = useMemo(() => ({
    'open-palette': () => setIsCommandOpen(true),
    'toggle-sidebar': () => setSidebarMode(m => (normalizeSidebarMode(m) === 'rail' ? 'full' : 'rail')),
    'pause-resume-agent': () => togglePauseSelectedRef.current(),
    'toggle-inspector': () => setIsInspectorOpen(p => !p),
    'show-shortcuts': () => setShortcutsOpen(true),
    // 'dispatch-intent' has no App handler by design (composer-only, D-17); the
    // palette action rows (06.3-11) list only ids present in this map.
  }), []);
  useKeybinds(actionHandlers, bindings);
  // D-13/D-17: palette rows come from the live store (`bindings`), so a rebind shows without restart.
  // dispatch-intent is excluded: it submits the composer and has no App handler (still in the sheet).
  const paletteActions = useMemo(
    () => paletteActionRows(bindings, new Set(Object.keys(actionHandlers)), isMacPlatform()),
    [bindings, actionHandlers],
  );
  useShortcutHelpKey(useCallback(() => setShortcutsOpen(true), []));



  const handleAckAlert = useCallback(async (note: LudusAlert) => {
    setData(prev => ({ ...prev, alerts: prev.alerts.filter(x => x.id !== note.id) }));
    await invokeCmd('ack_ludus_notification', { notificationId: note.id })
      .catch((err) => pushToast({ tone: 'warn', title: 'Alert ack failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
  }, [pushToast]);

  const focusComposer = useCallback(() => {
    const el = document.getElementById('loquela-composer') as HTMLTextAreaElement | null;
    if (el) {
      el.focus();
      el.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }
  }, []);

  const handleCommandAction = useCallback((cmd: CommandPaletteAction) => {
    if ('type' in cmd && cmd.type === 'navigate' && cmd.viewKey) navigateTo(cmd.viewKey);
    else if ('type' in cmd && cmd.type === 'agent' && 'id' in cmd) { navigateTo('flow'); setSelectedAgentId(`${cmd.id}`); }
    else if ('type' in cmd && cmd.type === 'command') navigateTo('catalog');
    else if ('type' in cmd && cmd.type === 'hit' && cmd.locator) {
      const viewKey = cmd.viewKey ?? viewKeyForLocator(cmd.locator);
      if (cmd.locator.kind === 'file' || cmd.locator.kind === 'web') {
        voxTransport.openLocator(cmd.locator).catch(() => {});
      }
      navigateTo(viewKey);
    }
    else if ('id' in cmd && cmd.id === 'submit') handleSubmitTaskAction(navigateTo, focusComposer);
    else if ('id' in cmd && cmd.id === 'pause-all') data.agents.forEach(handlePause);
    else if ('id' in cmd && cmd.id === 'resume-all') data.agents.filter(a => a.phase === 'Paused').forEach(handleResume);
    else if ('id' in cmd && cmd.id === 'ack-all') data.alerts.forEach(handleAckAlert);
    else if ('id' in cmd && typeof cmd.id === 'string' && cmd.id.startsWith('agent:')) { navigateTo('flow'); setSelectedAgentId(cmd.id.slice(6)); }
    else if ('id' in cmd && typeof cmd.id === 'string' && cmd.id.startsWith('skill:')) {
      const skillId = cmd.id.slice(6);
      const s = installedSkillEntries.find(
        (x) => x.command === skillId || x.capability_id === skillId,
      );
      if (s) {
        const deployId = s.capability_id ?? s.command;
        setDeployedSet(prev => new Set([...prev, deployId]));
        // See /spawn handler above: own session id so this background
        // dispatch doesn't silently borrow the active chat session's
        // identity in the orchestrator's chat_history store.
        handleLoquelaSubmit({
          description: `Deploy skill: ${s.command}`,
          active_skill: deployId,
          execution_mode: 'task',
          session_id: newBackgroundSessionId(),
          project_id: activeProjectId,
          repository_id: activeRepoBinding?.repository_id ?? null,
        });
      }
    } else if ('codename' in cmd) {
      navigateTo('flow');
      setSelectedAgentId(cmd.id);
    } else if ('command' in cmd) {
      navigateTo('catalog');
    }
  }, [data, installedSkillEntries, handlePause, handleResume, handleAckAlert, handleLoquelaSubmit, activeProjectId, activeRepoBinding, pushToast, navigateTo, focusComposer]);



  // Derive the in-flight task from the shared chat transcript: the latest
  // assistant bubble still streaming/pending whose task_id has resolved is the
  // task the Stop button (and Enter, when running) should interrupt. No parallel
  // source of truth — this rides the same EventBus correlation as the bubbles.
  const inFlightAssistant = useMemo(() => {
    for (let i = activeChatMessages.length - 1; i >= 0; i -= 1) {
      const m = activeChatMessages[i];
      if (
        m.role === 'assistant' &&
        (m.status === 'pending' || m.status === 'streaming') &&
        m.taskId != null
      ) {
        return m;
      }
    }
    return undefined;
  }, [activeChatMessages]);
  const inFlightTaskId = inFlightAssistant ? Number(inFlightAssistant.taskId) : undefined;
  const taskInProgress = inFlightTaskId != null && Number.isFinite(inFlightTaskId);

  // "Current agent" for the composer's inline Resume button: chat messages
  // carry a task id but no agent id, so there is no direct per-session agent
  // link (unlike the Agents view, which acts on an explicitly selected
  // Agent). As a minimal, documented derivation: when exactly one agent is
  // paused fleet-wide, treat it as this session's paused agent — mirrors how
  // taskInProgress/inFlightTaskId are derived from a single unambiguous
  // signal rather than inventing new per-session agent tracking.
  // Known limitations (both from the lack of a real per-session agent id):
  //   - 2+ agents paused fleet-wide: ambiguous, Resume is hidden everywhere.
  //   - exactly 1 agent paused fleet-wide but unrelated to the session
  //     currently open: Resume still shows here and would resume the wrong
  //     agent. Low-risk today (chat is effectively single-session-at-a-time
  //     in practice), but real — fix properly once messages/tasks carry a
  //     real agent id.
  const pausedAgents = useMemo(
    () => data.agents.filter((a) => a.phase === 'Paused'),
    [data.agents],
  );
  const currentPausedAgent = useMemo(() => {
    const selectedPaused = selectedAgentId
      ? pausedAgents.find((a) => a.id === selectedAgentId)
      : undefined;
    if (selectedPaused) return selectedPaused;
    if (inFlightTaskId != null && pausedAgents.length === 1) return pausedAgents[0];
    return undefined;
  }, [pausedAgents, selectedAgentId, inFlightTaskId]);

  const handleInterruptTask = useCallback(
    (taskId?: number) => {
      if (taskId == null || !Number.isFinite(taskId)) return;
      invokeCmd('interrupt_orchestrator_task', { taskId })
        .then(() => pushToast({ tone: 'info', title: 'Interrupting task', body: `Task #${taskId}`, cause: 'backend-ok' }))
        .catch((err) => pushToast({ tone: 'warn', title: 'Interrupt failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
    },
    [pushToast],
  );

  const submitFromComposer = useCallback((p: Parameters<typeof handleLoquelaSubmit>[0]) => handleLoquelaSubmit({
    ...p,
    session_id: p.execution_mode === 'task' ? newBackgroundSessionId() : activeSessionId,
    project_id: p.project_id ?? activeProjectId,
    repository_id: p.repository_id ?? activeRepoBinding?.repository_id ?? null,
    model_override: p.model_override ?? chatModelOverride,
    grounding_check_enabled: groundingCheckEnabled,
    force_research: p.force_research ?? (researchMode === 'off' ? false : researchMode === 'auto' ? null : true),
    research_mode: p.research_mode ?? researchMode,
    research_scope: p.research_scope ?? null,
  }), [handleLoquelaSubmit, activeSessionId, activeProjectId, activeRepoBinding, chatModelOverride, groundingCheckEnabled, researchMode]);

  // Stable setters object so AxisDriveHost's drive://request effect does not
  // re-subscribe on every App render (double-listen → "reply still in progress").
  const driveSetters = useMemo(
    () => ({
      setChatModelOverride,
      setGroundingCheckEnabled,
      setActiveSkill: (id: string | null) => setActiveSkill(id ? { id, name: id } : null),
      setSkillExclusions,
    }),
    [setChatModelOverride, setGroundingCheckEnabled, setActiveSkill, setSkillExclusions],
  );

  const loquelaComposer = (
    <Loquela
      projectId={activeProjectId}
      sessionId={activeSessionId}
      draft={composerDraft}
      onDraftChange={setComposerDraft}
      promptHistory={composerPromptHistory}
      onPromptHistoryChange={setComposerPromptHistory}
      chipsManagedByParent
      messages={activeChatMessages}
      chips={chips}
      setChips={setChips}
      onSubmit={submitFromComposer}
      onModelPick={setChatModelOverride}
      selectedModelId={chatModelOverride}
      onSlashCommand={handleLoquelaSlash}
      taskInProgress={taskInProgress}
      currentTaskId={taskInProgress ? inFlightTaskId : undefined}
      onInterrupt={handleInterruptTask}
      agentPaused={!!currentPausedAgent}
      currentAgent={currentPausedAgent ?? null}
      onResume={handleResume}
      sessionBudget={{
        spent: kpis.budgetBurn.value,
        cap: kpis.budgetBurn.cap,
        source: kpis.budgetBurn.source,
      }}
      activeSkill={activeSkill}
      setActiveSkill={setActiveSkill}
      skills={installedSkillEntries}
      toast={pushToast}
      agents={data.agents}
      riskSlot={
        <GroundingCheckToggle
          enabled={groundingCheckEnabled}
          onToggle={setGroundingCheckEnabled}
        />
      }
      trailingSlot={
        <ResearchModeDropdown
          mode={researchMode}
          onChange={setResearchMode}
        />
      }
    />
  );

  // Appendix D: composer only on Chat surface; no global Loquela dock.
  const chatDocked = false;

  const handleRenameSession = useCallback(
    async (sessionId: string, title: string): Promise<boolean> => {
      try {
        await chatSessionsApi.renameSession(sessionId, title);
        return true;
      } catch (err) {
        pushToast({
          tone: 'warn',
          title: 'Rename failed',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
        return false;
      }
    },
    [chatSessionsApi, pushToast],
  );
  const activeTurnAudits = turnAuditsBySession[activeSessionId];

  const surfaceProps = {
    pushToast,
    data,
    dashboardLoading: orchQuery.isLoading,
    onPause: handlePause,
    onResume: handleResume,
    onDoubt: handleDoubt,
    onOverrule: handleOverrule,
    onOpenFeedbackContext: onOpenFeedbackContext,
    focusedFeedbackId: focusedFeedbackId,
    onAckLudus: handleAckAlert,
    filterKind,
    setFilterKind,
    selectedAgentId,
    setSelectedAgentId,
    skills: data.skills,
    catalogPrefill,
    explorerSeed,
    onOpenCatalogForm: (path: string[]) => {
      setCatalogPrefill((p) => ({ path, nonce: (p?.nonce ?? 0) + 1 }));
      navigateTo('catalog');
    },
    onExplain: setExplainRowId,
    onOpenDoc: (path: string) => openDocTab(path),
    commandCatalog: data.skills,
    onAttachContext: attachContext,
    onNavigate: navigateTo,
    onOpenChat: () => navigateTo('chat'),
    onOpenInConsole: (a: Agent) => {
      setSelectedAgentId(a.id);
      navigateTo('console');
    },
    attention_budget: orchQuery.data?.attention_budget,
    activeSessionId,
    activeSessionTitle:
      chatSessionsApi.sessions.find((s) => s.session_id === activeSessionId)?.title ?? null,
    onSessionChange: setActiveSessionId,
    chatMessages: activeChatMessages,
    onFocusComposer: focusComposer,
    chatTasks,
    chatRouting,
    groundingCheckEnabled,
    // Re-resolved on every `activeSessionId` change via `latest_plan_session_for_chat`.
    // Null is the honest empty state for a chat with no live plan — never a leftover
    // from the previous session.
    chatPlanSessionId: openPlanSessionId,
    chatPlanVersion: openPlanVersion,
    onDiscardPlan: () => {
      if (activeSessionId && openPlanSessionId) {
        setDiscardedPlansByChat((prev) =>
          rememberDiscardedPlan(prev, activeSessionId, openPlanSessionId),
        );
      }
      setOpenPlanSessionId(null);
      setOpenPlanVersion(null);
    },
    chatActiveSkillId: activeSkill?.id ?? null,
    onExcludeSkill: excludeSkillAndRetry,
    chatSessionSpentUsd: sessionSpentUsd,
    chatAgentStreamItems: activeChatAgentItems,
    chatComposer: loquelaComposer,
    compactionAudit: activeTurnAudits?.compactionAudit ?? null,
    postureAudit: activeTurnAudits?.postureAudit ?? null,
    activeRepoId: activeRepoBinding?.repository_id ?? null,
    capsuleRepos: activeProject?.repo_bindings,
    onSelectRepo: handleSelectRepo,
    liveAgents,
    fileLocks,
    resourceLocks,
    transportMode,
    onPauseAgent: handlePauseAgentById,
    onResumeAgent: handleResumeAgentById,
    onRenameSession: handleRenameSession,
    gamifyEnabled: gamifySettings.enabled,
    hudTilesConfig,
    onHudTilesChange: setHudTilesConfig,
    attention,
  };

  const mainSurface = renderSurfaceContent(activeView, surfaceProps);

  return (
    <>
      <div className="flex h-screen flex-col">
        <BackendBanner />
        <VersionMismatchBanner mismatch={orchQuery.versionMismatch} />
        <OnboardingWizard pushToast={pushToast} gamifyEnabled={gamifySettings.enabled} />
        <AppShell
        activeView={activeView}
        onNavigate={(v) => navigateTo(v)}
        onOpenParent={openParentNav}
        onOpenTab={(v) => navigateTo(v)}
        sidebarMode={sidebarMode}
        setSidebarMode={setSidebarMode}
        agentsCount={data.agents.filter((a) => a.phase !== 'Idle').length}
        data={data}
        pushToast={pushToast}
        appVersion={appVersion}
        policyBadge={policyBadge}
        needsYouCount={attention.totalCount}
        needsYouDegraded={attention.degraded.filter((s) => s !== 'tasks')}
        kpis={kpis}
        onOpenCommandPalette={() => setIsCommandOpen(true)}
        lastOrchEventAt={lastOrchEventAt}
        orchUsesPolling={orchUsesPolling}
        liveFreshMs={LIVE_EVENT_FRESH_MS}
        surfaceKey={activeView}
        surfaceLabel={labelForNavKey(activeView)}
        chatDocked={chatDocked}
        routingSummary={routingSummaryQuery.data ?? null}
        routingHealth={routingHealthQuery.data ?? null}
        openrouterSpendUsd={openrouterSpendUsd}
        sessionSpentUsd={sessionSpentUsd}
        gamifyEnabled={gamifySettings.enabled}
        onOpenAchievements={openAchievements}
        onOpenResearchDrawer={openResearchDrawer}
        notices={noticeCenter.notices}
        onMarkAllNoticesRead={noticeCenter.markAllRead}
        hudTilesConfig={hudTilesConfig}
        onHudTilesChange={setHudTilesConfig}
        meshNodes={meshNodes}
        chatSessions={chatSessionsApi.sessions}
        activeSessionId={activeSessionId}
        chatTaskCounts={chatTaskCounts}
        archivedChatSessions={archivedSessions}
        showArchivedChatSessions={showArchivedSessions}
        pendingHarnessIssueSessionIds={pendingHarnessIssueSessionIds}
        activeRepoSummary={activeRepoSummary}
        capsuleRepos={capsuleRepos}
        onRepoSwitched={handleRepoSwitched}
        onSessionChange={setActiveSessionId}
        onCreateSession={() => {
          if (creatingSessionRef.current) return;
          creatingSessionRef.current = true;
          chatSessionsApi.createSession()
            .then(s => { if (s?.session_id) setActiveSessionId(s.session_id); })
            .catch(err => pushToast({ tone: 'warn', title: 'New session failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }))
            .finally(() => { creatingSessionRef.current = false; });
        }}
        onRenameSession={handleRenameSession}
        onArchiveSession={(sessionId) => {
          chatSessionsApi.archiveSession(sessionId, {
            wasActive: sessionId === activeSessionId,
            onReassign: setActiveSessionId,
          }).catch(err => pushToast({ tone: 'warn', title: 'Archive failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
        }}
        onUnarchiveSession={(sessionId) => {
          // Fetch the active list fresh alongside the full list rather than filtering against
          // chatSessionsApi.sessions -- that closure is a snapshot from render time and can be
          // stale by the time this .then runs, which would leave the just-unarchived session
          // still shown as archived until an unrelated re-render caught it up.
          chatSessionsApi.unarchiveSession(sessionId)
            .then(() => {
              const scopeArgs: Record<string, unknown> = { limit: 200 };
              if (activeProjectId?.trim()) scopeArgs.projectId = activeProjectId.trim();
              if (activeRepoBinding?.repository_id?.trim()) scopeArgs.repositoryId = activeRepoBinding.repository_id.trim();
              return Promise.all([
                invokeCmd<ChatSession[]>('chat_list_sessions', { ...scopeArgs, includeArchived: false }),
                invokeCmd<ChatSession[]>('chat_list_sessions', { ...scopeArgs, includeArchived: true }),
              ]);
            })
            .then(([active, all]) => setArchivedSessions(all.filter(s => !active.some(a => a.session_id === s.session_id))))
            .catch(err => pushToast({ tone: 'warn', title: 'Unarchive failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
        }}
        onToggleArchivedSessions={() => {
          const next = !showArchivedSessions;
          setShowArchivedSessions(next);
          if (next) {
            const scopeArgs: Record<string, unknown> = { limit: 200 };
            if (activeProjectId?.trim()) scopeArgs.projectId = activeProjectId.trim();
            if (activeRepoBinding?.repository_id?.trim()) scopeArgs.repositoryId = activeRepoBinding.repository_id.trim();
            Promise.all([
              invokeCmd<ChatSession[]>('chat_list_sessions', { ...scopeArgs, includeArchived: false }),
              invokeCmd<ChatSession[]>('chat_list_sessions', { ...scopeArgs, includeArchived: true }),
            ])
              .then(([active, all]) => setArchivedSessions(all.filter(s => !active.some(a => a.session_id === s.session_id))))
              .catch(err => pushToast({ tone: 'warn', title: 'Load archived sessions failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
          }
        }}
        onTaskBadgeClick={(sessionId: string) => {
          const bindGen = ++planBindGenRef.current;
          invokeCmd<{ plan_session_id: string; plan_version: number } | null>('latest_plan_session_for_chat', { sessionId })
            .then(latest => {
              // A null result (badge showed a stale nonzero count, or the session's plan
              // was archived/retracted between render and click) is a silent no-op by
              // design -- there is nothing to open, and it isn't an error worth a toast.
              if (bindGen !== planBindGenRef.current) return;
              if (
                latest
                && !isPlanDiscarded(discardedPlansByChat, sessionId, latest.plan_session_id)
              ) {
                setOpenPlanSessionId(latest.plan_session_id);
                setOpenPlanVersion(latest.plan_version);
                setActiveSessionId(sessionId);
              }
            })
            .catch(err => pushToast({ tone: 'warn', title: 'Open tasks failed', body: sanitizeErrorForToast(err), cause: 'backend-error' }));
        }}
      >
        {mainSurface}
        </AppShell>
      </div>

      <AchievementsDrawer
        open={achievementsOpen}
        onClose={closeAchievements}
        profile={ludusProfile}
        onManageInSettings={manageGamifyInSettings}
      />

      <Omnibar
        open={isCommandOpen}
        actions={paletteActions}
        onRunAction={(id) => actionHandlers[id as keyof typeof actionHandlers]?.()}
        onClose={() => setIsCommandOpen(false)}
        onNavigate={(vk, anchorId) => {
          navigateTo(vk);
          if (anchorId) {
            requestAnimationFrame(() => {
              scrollAndFocusAnchor(anchorId);
            });
          }
        }}
        onRunCommand={(command) => {
          // 'skill:<id>' commands (Omnibar's skill rows, see Omnibar.tsx's
          // `onRunCommand(`skill:${row.activate.skillId}`)`) must reach
          // handleCommandAction's `cmd.id.startsWith('skill:')` branch below —
          // wrapping them in the generic 'hit' shape like every other command
          // string would hardcode id/type to 'hit' and short-circuit past that
          // branch in the if/else-if chain, silently no-op'ing skill deploys.
          if (command.startsWith('skill:')) {
            handleCommandAction({ id: command });
            return;
          }
          handleCommandAction({
            id: 'hit',
            type: 'hit',
            locator: { kind: 'command', value: command },
            viewKey: 'console',
          });
        }}
        onSubmitTask={() => handleSubmitTaskAction(navigateTo, focusComposer)}
        onOpenCatalogForm={(path) => {
          setCatalogPrefill((p) => ({ path, nonce: (p?.nonce ?? 0) + 1 }));
          navigateTo('catalog');
        }}
        onOpenExplorer={(q) => {
          setExplorerSeed((p) => ({ query: q, nonce: (p?.nonce ?? 0) + 1 }));
          navigateTo('explorer');
        }}
        onSendToChat={(query) => {
          navigateTo('chat');
          handleLoquelaSubmit({
            description: query,
            session_id: activeSessionId,
            execution_mode: 'chat',
            project_id: activeProjectId,
            repository_id: activeRepoBinding?.repository_id ?? null,
          });
        }}
        onOpenDoc={(path) => openDocTab(path)}
        onExplain={setExplainRowId}
        onRunCli={(path) => { void runCli(path); }}
        agents={data.agents}
        skills={installedSkillEntries}
        catalog={data.skills}
        gamifyEnabled={gamifySettings.enabled}
      />

      <AxisDriveHost
        sessionReady={Boolean(activeSessionId)}
        sessionId={activeSessionId}
        setters={driveSetters}
        onSubmit={submitFromComposer}
      />

      <DocViewerDrawer doc={activeDoc} onClose={closeDocViewer} />
      <ExplainDrawer
        row={explainRow}
        rows={capIdx.rows}
        domains={capIdx.domains}
        catalogPaths={catalogPaths}
        coverageAsOf={getLoadedCapabilityIndex()?.CAPABILITY_COVERAGE_AS_OF ?? null}
        onClose={closeExplain}
        onOpenForm={(path) => {
          setCatalogPrefill((p) => ({ path, nonce: (p?.nonce ?? 0) + 1 }));
          navigateTo('catalog');
          closeExplain();
        }}
        onOpenDoc={(path) => {
          openDocTab(path);
          closeExplain();
        }}
        pushToast={pushToast}
      />
      <RunOutputDialog run={runOutput} onClose={() => setRunOutput(null)} />
      <ConfirmRunDialog
        open={pendingConfirm !== null}
        commandText={`vox ${pendingConfirm?.path.join(' ') ?? ''}`}
        rowId={pendingConfirm?.id ?? ''}
        onCancel={() => setPendingConfirm(null)}
        onConfirm={() => {
          const p = pendingConfirm;
          setPendingConfirm(null);
          if (p) void runCli(p.path, true);
        }}
      />
      <ShortcutSheet open={shortcutsOpen} onClose={() => setShortcutsOpen(false)} />
      <TaskDiffDialog open={diffOpen} loading={diffLoading} text={diffText} onClose={() => setDiffOpen(false)} />
      <InspectorDrawer open={isInspectorOpen} onClose={() => setIsInspectorOpen(false)} />
      <ResearchEngineDrawer
        isOpen={isResearchDrawerOpen}
        onClose={closeResearchDrawer}
        pushToast={pushToast}
      />

      <Toasts
        items={toasts}
        onClose={id => setToasts(curr => curr.filter(x => x.id !== id))}
      />

      {achievementToasts.toasts.length > 0 && (
        <div
          // z-80: must render above every modal/overlay in the app, including
          // OnboardingWizard's z-70 backdrop — otherwise an error toast fired
          // while the wizard is open (e.g. BudgetSetupScreen.save() failing)
          // renders invisibly underneath it. Toasts are terminal user feedback
          // and should never be hidden behind any overlay.
          className="pointer-events-none fixed bottom-4 right-4 z-80 flex max-w-sm flex-col gap-2"
          aria-live="polite"
          aria-label="Achievement notifications"
        >
          {achievementToasts.toasts.map((toast) => (
            <AchievementToast
              key={toast.id}
              title={toast.title}
              body={toast.body}
              autoDismissMs={4000}
              onDismiss={() => achievementToasts.dismissToast(toast.id)}
            />
          ))}
        </div>
      )}
    </>
  );
}
