import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { ChatTranscript, ChatExampleQuestionCards } from './ChatTranscript';
import type { StreamItem } from '../../../types/dashboard';
import { EmptyState } from '../../ui/EmptyState';
import { Icon } from '../../ui/Icons';
import { VoxSelect } from '../../ui/Select';
import {
  ChatExecutionRail,
  countCompletedTurns,
  type ChatExecutionTask,
  type ChatFileLockRow,
  type ChatLiveAgentRow,
  type ChatResourceLockRow,
  type ChatTransportMode,
  type SessionContextPin,
} from './ChatExecutionRail';
import type { RailRouting } from '../../../lib/routingSummary';
import { PlanPanel, type PlanNodeView } from './PlanPanel';
import { TaskCockpit } from './TaskCockpit';
import {
  mergeAgentPlanNodes,
  type StickyRegistry,
} from '../../../lib/taskStickyMerge';
import {
  getSessionContextPins,
  invokeCmd,
  listPlanNodes,
  setSessionContextPins,
  termSessionList,
  termSessionOpen,
} from '../../../transport';
import { useProjectTabs } from '../../project-tabs/ProjectTabContext';
import { labelForNavKey } from '../../../lib/navigation';
import { WORKBENCH_TABBAR_TRAILING_SLOT_ID } from '../../../lib/domIds';
import type {
  ChatMessage,
  TurnCompactionAudit,
  TurnPostureAudit,
} from '../../../lib/chatCorrelation';
import type { AttentionBudgetSnapshot, Toast } from '../../../types/tauri';
import { AttentionBudgetMeter } from '../AttentionBudgetMeter';
import { SecretaryToast } from './SecretaryToast';
import { listenSecretaryProposed, type SecretaryProposedPayload, feedbackList } from '../../../transport';
import { Matrix } from '../Matrix/Matrix';
import { ModelsView } from '../Models/ModelsView';
import { DockWorkspaceShell, layoutStorageKeyFor } from '../../dock/DockWorkspaceShell';
import type { DockviewApi, IDockviewPanelProps, IDockviewPanelHeaderProps } from 'dockview';
import { NeedsYouSurface } from '../NeedsYou/NeedsYouSurface';
import type { AttentionInbox } from '../../../hooks/useAttentionInbox';
import { VoxGraphStatusPanel } from '../VoxGraph/VoxGraphStatusPanel';
import { DiscoverySurface } from '../Discovery/DiscoverySurface';
import { RepositoryView } from '../Repository/RepositoryView';
import { HarnessRedirect } from '../Harness/HarnessRedirect';
import { getPermissionMode } from '../../../transport';
import { ResearchView } from '../Research/ResearchView';
import { BrowserView } from '../Browser/BrowserView';
import { LudusSandbox } from '../../gamify/LudusSandbox';
import { EmbeddedSurfaceProvider } from '../../dashboard/EmbeddedSurfaceContext';
import { useStore } from 'zustand';
import { useLudusStore } from '../../gamify/store';
import { Tooltip } from '../../ui/Tooltip';
import {
  getTerminalBridgeState,
  publishTerminalBridgeState,
  subscribeTerminalBridge,
  type TerminalBridgeState,
} from '../../../lib/terminalBridge';
import { TerminalSessionPane } from '../Console/TerminalSessionPane';
import {
  ALWAYS_CORE_DOCK_PANEL_IDS as ALWAYS_CORE,
  CORE_DOCK_PANEL_IDS as CORE_PANEL_IDS,
  OPT_IN_DOCK_PANEL_IDS as OPT_IN_PANEL_IDS,
  type CoreDockPanelId as CorePanelId,
  type OptInDockPanelId as OptInPanelId,
} from '../../../lib/cvSurfaceDiscovery';

// Chat transcript is the primary work surface (and, since Task 9 removed the
// Sessions dockview panel, the dock's leftmost/anchor panel too). It gets a
// hard floor (`minimumWidth`) so opening more panels to its right can never
// squeeze it below a usable width, and no `maximumWidth` so it keeps
// dockview's default fill/grow behavior for whatever room the row leaves it.
//
// dockview-core@6.6.1's real constraint mechanism, read from the shipped
// type defs (not guessed):
//   - `AddPanelOptions` = `... & Partial<Contraints>` — dockview-core
//     dist/esm/dockview/options.d.ts:303, where `Contraints` (dockview's own
//     spelling) is imported from gridview/gridviewPanel.d.ts:9-14:
//     `{ minimumWidth?: number; maximumWidth?: number; minimumHeight?: number;
//     maximumHeight?: number }` — plain pixel numbers, not percentages.
//   - The same fields are settable post-creation via
//     `panel.api.setConstraints({ minimumWidth, maximumWidth })` —
//     dockview-core dist/esm/api/gridviewPanelApi.d.ts:22-23
//     (`setConstraints(value: GridConstraintChangeEvent2): void`, where
//     GridConstraintChangeEvent2 at gridviewPanelApi.d.ts:11-14 allows
//     `FunctionOrValue<number>`, still resolving to a concrete pixel number
//     at layout time — not a live "% of container" binding). DockviewPanelApi
//     inherits this from GridviewPanelApi (dockview/dockviewPanelApi.d.ts:20).
const TRANSCRIPT_MIN_WIDTH_PX = 460;

// Passed straight into `addPanel`'s `Partial<Contraints>` fields (see above)
// for every call site that creates this panel — onReady's initial create and
// addDefaultPanel's Panels-menu/Reset-layout create both funnel through this
// single map so the constraint values live in exactly one place.
const PANEL_SIZE_CONSTRAINTS: Partial<
  Record<string, { initialWidth?: number; maximumWidth?: number; minimumWidth?: number }>
> = {
  transcript: { minimumWidth: TRANSCRIPT_MIN_WIDTH_PX },
};

// Opt-in panels get NO auto-create branch in the refresh effect — only a
// guarded `.update()` if already present — so they can only ever be (re)created
// via the Panels menu's Add section, never resurrected on an unrelated re-render.

interface CondensableSurfaceProps {
  condensed?: boolean;
}

function cloneWithCondensed(node: React.ReactNode, condensed: boolean): React.ReactNode {
  return React.isValidElement<CondensableSurfaceProps>(node)
    ? React.cloneElement(node, { condensed })
    : node;
}

function ResearchDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  return <div data-testid="chat-dock-research" className="h-full overflow-y-auto p-2">{props.params.node}</div>;
}

export function UrbsDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  return <div data-testid="chat-dock-urbs" className="h-full overflow-hidden p-1.5">{props.params.node}</div>;
}

export function BrowserDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  return <div data-testid="chat-dock-browser" className="h-full overflow-y-auto p-2">{props.params.node}</div>;
}

function TranscriptPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  return <div data-testid="chat-dock-transcript" className="flex h-full min-w-0 flex-col overflow-hidden p-2">{props.params.node}</div>;
}

function ExecutionRailPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  return <div data-testid="chat-dock-execution-rail" className="h-full overflow-y-auto">{props.params.node}</div>;
}

function TodosDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  return <div data-testid="chat-dock-todos" className="h-full overflow-y-auto p-2">{props.params.node}</div>;
}

// Needs You's approval/question/withheld lists need real room per the
// original audit (~260-280px); condensed content reuses the same
// needsYou+withheld+approvals total NeedsYouSurface already tallies.
const NEEDS_YOU_FULL_WIDTH_PX = 270;

export function NeedsYouDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  const [width, setWidth] = React.useState(props.api.width);
  React.useEffect(() => {
    const disposable = props.api.onDidDimensionsChange(() => setWidth(props.api.width));
    return () => disposable.dispose();
  }, [props.api]);
  const condensed = width < NEEDS_YOU_FULL_WIDTH_PX;
  return (
    <div data-testid="chat-dock-needs-you" className="h-full overflow-y-auto p-2">
      {cloneWithCondensed(props.params.node, condensed)}
    </div>
  );
}

// Search Index's per-corpus cards need real room per the original audit
// (~220-260px); condensed content reuses the same is_fresh flag each card
// already renders as its Fresh/Stale pill, rolled up into "N/M fresh".
const VOXGRAPH_FULL_WIDTH_PX = 240;

export function VoxGraphDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  const [width, setWidth] = React.useState(props.api.width);
  React.useEffect(() => {
    const disposable = props.api.onDidDimensionsChange(() => setWidth(props.api.width));
    return () => disposable.dispose();
  }, [props.api]);
  const condensed = width < VOXGRAPH_FULL_WIDTH_PX;
  return (
    <div data-testid="chat-dock-voxgraph" className="h-full overflow-y-auto p-2">
      {cloneWithCondensed(props.params.node, condensed)}
    </div>
  );
}

// Discovery's four nested surfaces (Timeline/Inbox/Review/Archive) each need
// real room per the original audit (~360px); condensed content reuses the
// same active-preset state the tab strip already tracks, naming which
// preset is selected instead of mounting its (wide) nested surface.
const ACTIVITY_FULL_WIDTH_PX = 360;

export function ActivityDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  const [width, setWidth] = React.useState(props.api.width);
  React.useEffect(() => {
    const disposable = props.api.onDidDimensionsChange(() => setWidth(props.api.width));
    return () => disposable.dispose();
  }, [props.api]);
  const condensed = width < ACTIVITY_FULL_WIDTH_PX;
  return (
    <div data-testid="chat-dock-activity" className="h-full overflow-y-auto p-2">
      {cloneWithCondensed(props.params.node, condensed)}
    </div>
  );
}

// Repository's action-button grid + command output pane need real room per
// the original audit (~260-300px); condensed content reuses the same
// active-conflict count IsolationPanel's own "Active conflicts" section
// already computes via conflictRows(status).
const REPOSITORY_FULL_WIDTH_PX = 280;

export function RepositoryDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  const [width, setWidth] = React.useState(props.api.width);
  React.useEffect(() => {
    const disposable = props.api.onDidDimensionsChange(() => setWidth(props.api.width));
    return () => disposable.dispose();
  }, [props.api]);
  const condensed = width < REPOSITORY_FULL_WIDTH_PX;
  return (
    <div data-testid="chat-dock-repository" className="h-full overflow-y-auto p-2">
      {cloneWithCondensed(props.params.node, condensed)}
    </div>
  );
}

// Mercatus's coverage matrix + source registry tables need real horizontal
// room per the original audit (~320-360px); condensed content reuses the
// "{parts.length} parts · {N} enabled sources" line Mercatus itself already
// computes and shows in its full view.
const MERCATUS_FULL_WIDTH_PX = 340;

export function MercatusDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  const [width, setWidth] = React.useState(props.api.width);
  React.useEffect(() => {
    const disposable = props.api.onDidDimensionsChange(() => setWidth(props.api.width));
    return () => disposable.dispose();
  }, [props.api]);
  const condensed = width < MERCATUS_FULL_WIDTH_PX;
  return (
    <div data-testid="chat-dock-mercatus" className="h-full overflow-y-auto p-2">
      {cloneWithCondensed(props.params.node, condensed)}
    </div>
  );
}

const HARNESS_FULL_WIDTH_PX = 420;

export function HarnessDockPanel(props: IDockviewPanelProps<{ node: React.ReactNode }>) {
  const [width, setWidth] = React.useState(props.api.width);
  React.useEffect(() => {
    const disposable = props.api.onDidDimensionsChange(() => setWidth(props.api.width));
    return () => disposable.dispose();
  }, [props.api]);
  const condensed = width < HARNESS_FULL_WIDTH_PX;
  return (
    <div data-testid="chat-dock-harness" className="h-full overflow-y-auto p-2">
      {cloneWithCondensed(props.params.node, condensed)}
    </div>
  );
}

// Approvals' working table needs ~850-1000px (4 fixed columns sum to 710px
// before the description column gets room). Condensed content:
// pending-approval count + current permission mode.
const APPROVALS_FULL_WIDTH_PX = 850; // from the audit: 4 fixed columns sum to 710px before the description column gets room

export function ApprovalsDockPanel(props: IDockviewPanelProps<{ pendingApprovals: number; permissionMode: string; onNavigate?: (viewKey: string) => void }>) {
  const [width, setWidth] = React.useState(props.api.width);
  React.useEffect(() => {
    const disposable = props.api.onDidDimensionsChange(() => setWidth(props.api.width));
    return () => disposable.dispose();
  }, [props.api]);

  return (
    <div data-testid="chat-dock-approvals" className="h-full overflow-y-auto p-2 text-xs">
      <div className="mb-2">{props.params.pendingApprovals} pending · {props.params.permissionMode}</div>
      {width >= APPROVALS_FULL_WIDTH_PX ? (
        <a
          role="link"
          href="#"
          onClick={e => { e.preventDefault(); props.params.onNavigate?.('approvals'); }}
          className="text-brass hover:underline"
        >
          Open full view
        </a>
      ) : null}
    </div>
  );
}

export function TerminalDockPanel(props: IDockviewPanelProps<{ onNavigate?: (viewKey: string) => void }>) {
  const [termState, setTermState] = useState<TerminalBridgeState>(() => getTerminalBridgeState());
  useEffect(() => subscribeTerminalBridge(setTermState), []);

  useEffect(() => {
    if (termState.activeSessionId) return;
    let cancelled = false;
    void (async () => {
      try {
        const list = typeof termSessionList === 'function' ? await termSessionList().catch(() => []) : [];
        const sid =
          Array.isArray(list) && list.length > 0 && list[0]?.id
            ? list[0].id
            : await termSessionOpen(80, 24);
        if (!cancelled && sid) publishTerminalBridgeState({ activeSessionId: sid });
      } catch {
        // ignore offline/mock
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [termState.activeSessionId]);

  return (
    <div data-testid="chat-dock-terminal" className="flex h-full min-h-0 flex-col overflow-hidden bg-bg-surface text-xs">
      <TerminalSessionPane
        compact
        autoOpenSession={false}
        sessionId={termState.activeSessionId}
        controlMode={termState.controlMode}
        pinnedBlockIds={termState.pinnedBlockIds}
        onSessionResolved={(sid) => publishTerminalBridgeState({ activeSessionId: sid })}
        onBlocksChange={(blocks) => publishTerminalBridgeState({ blocks })}
        onPinnedBlocksChange={(pinnedBlockIds) => publishTerminalBridgeState({ pinnedBlockIds })}
        onControlSyncFromBackend={(controlMode) => publishTerminalBridgeState({ controlMode })}
        onOpenConsole={() => props.params.onNavigate?.('console')}
      />
    </div>
  );
}

const LEGACY_OPT_IN_PANEL_ID_SET = new Set<string>([
  'needs-you',
  'voxgraph',
  'activity',
  'repository',
  'mercatus',
  'harness',
  'approvals',
  'research',
  'terminal',
  'urbs',
  'browser',
]);

const EXTRA_DOCK_SURFACE_IDS = (OPT_IN_PANEL_IDS as readonly string[]).filter(
  (id) => !LEGACY_OPT_IN_PANEL_ID_SET.has(id),
);

function GenericSurfaceDockPanel(
  props: IDockviewPanelProps<{ node?: React.ReactNode; viewKey: string; title?: string }>,
) {
  const viewKey = props.params.viewKey ?? 'surface';
  return (
    <div
      data-testid={`chat-dock-${viewKey}`}
      className="@container/dock-pane h-full w-full overflow-y-auto p-2"
    >
      {props.params.node ?? (
        <div className="rounded-lg border border-border-subtle bg-bg-surface/85 p-3 text-xs text-text-secondary">
          Docked surface: {props.params.title ?? labelForNavKey(viewKey)}
        </div>
      )}
    </div>
  );
}

const CHAT_DOCK_COMPONENTS: Record<string, React.FunctionComponent<IDockviewPanelProps<any>>> = {
  transcript: TranscriptPanel,
  executionRail: ExecutionRailPanel,
  todos: TodosDockPanel,
  'needs-you': NeedsYouDockPanel,
  voxgraph: VoxGraphDockPanel,
  activity: ActivityDockPanel,
  repository: RepositoryDockPanel,
  mercatus: MercatusDockPanel,
  harness: HarnessDockPanel,
  approvals: ApprovalsDockPanel,
  research: ResearchDockPanel,
  terminal: TerminalDockPanel,
  urbs: UrbsDockPanel,
  browser: BrowserDockPanel,
  ...Object.fromEntries(EXTRA_DOCK_SURFACE_IDS.map((id) => [id, GenericSurfaceDockPanel])),
};

// Marker rendered inside the transcript panel's dockview tab element. Task
// 1.8 pinned the transcript panel by giving it this empty tab component,
// which removes the visible tab/close chrome — but dockview-core 6.6.1 sets
// `draggable = true` unconditionally on every tab's DOM element
// (dockview-core/dist/esm/dockview/components/tab/tab.js), with no per-panel
// API to disable it. The marker below gives the capture-phase `dragstart`
// listener (see the `dockRootRef` effect in ChatSurface) a way to identify
// "this drag started from the transcript panel's tab" purely from the DOM,
// without a blanket `disableDnd` that would break dragging every other panel.
// Renders a real, visible, non-interactive title (matching the default tab's
// text styling) in place of dockview's own close/drag chrome — Task 1.8
// suppressed that chrome entirely (see the comment block above) but left
// nothing standing in for it, so the transcript's tab looked blank/broken.
// The marker span (data-testid) is unchanged and still the thing the
// dragstart-suppression listener below keys off of via `.dv-tab`
// `querySelector`.
function EmptyTab(props: IDockviewPanelHeaderProps) {
  return (
    <span
      data-testid="chat-dock-transcript-tab-marker"
      className="flex h-full items-center px-3 text-xs font-medium text-text-secondary"
    >
      {props.api.title ?? 'Chat'}
    </span>
  );
}
const CHAT_DOCK_TAB_COMPONENTS = { transcript: EmptyTab };

interface ChatSurfaceProps {
  pushToast: (t: Toast) => void;
  onNavigate?: (viewKey: string) => void;
  messages?: ChatMessage[];
  projectId?: string | null;
  activeSessionId?: string;
  onSessionChange?: (sessionId: string) => void;
  tasks?: ChatExecutionTask[];
  routing?: RailRouting | null;
  sessionSpentUsd?: number | null;
  agentStreamItems?: StreamItem[];
  /** Primary Loquela composer — embedded when global shell dock is hidden on Chat. */
  composer?: React.ReactNode;
  focusedFeedbackId?: string | null;
  gamifyEnabled?: boolean;
  attention_budget?: AttentionBudgetSnapshot | null;
  waitingQuestions?: number;
  blockedTasks?: number;
  /** Live plan-DAG identity for this session, if the current task has synthesized a plan. */
  planSessionId?: string | null;
  planVersion?: number | null;
  onDiscardPlan?: () => void;
  /** Shared attention inbox (App owns polling) — sources the opt-in Needs You dock panel. */
  attention?: AttentionInbox;
  onOpenFeedbackContext?: (id: string) => void;
  /** Pending-approval count — sources the opt-in Approvals dock panel's condensed badge (App.tsx: `attention.approvals.length`). */
  pendingApprovals?: number;
  /** Currently pinned skill id (App.tsx `activeSkill`), threaded into secretary task submission. */
  activeSkillId?: string | null;
  /** "not this one" on a skill-activation chip — see `ChatTranscript`/`ChatTurnEventRow`. */
  onExcludeSkill?: (skillId: string) => void;
  /** Optional lazy factory rendering any registered surface inside a Chat dock pane. */
  renderDockableSurface?: (viewKey: string) => React.ReactNode;
  /** Optional turn-level compaction audit receipt forwarded to Execution Rail. */
  compactionAudit?: TurnCompactionAudit | null;
  /** Optional turn-level posture audit receipt forwarded to Execution Rail. */
  postureAudit?: TurnPostureAudit | null;
  /** Active target repository id for this session's project capsule. */
  activeRepoId?: string | null;
  /** Available repositories attached to the active project capsule. */
  capsuleRepos?: readonly { repository_id: string; access_mode: string }[];
  /** Switches the active target repository inside the project capsule. */
  onSelectRepo?: (repositoryId: string) => void;
  /** Inline rename handler for the active chat session title. */
  onRenameSession?: (sessionId: string, title: string) => void | Promise<boolean>;
  /** Real title for the active chat session (from `chatSessionsApi.sessions`). */
  activeSessionTitle?: string | null;
  /** Optional initial visibility for the compact KB Context Inspector drawer. */
  defaultKbInspectorOpen?: boolean;
  /** Active orchestrator agents surfaced in Execution Rail Live Activity & Locks. */
  liveAgents?: readonly ChatLiveAgentRow[];
  /** Active file locks surfaced in Execution Rail Live Activity & Locks. */
  fileLocks?: readonly ChatFileLockRow[];
  /** Active resource locks surfaced in Execution Rail Live Activity & Locks. */
  resourceLocks?: readonly ChatResourceLockRow[];
  /** Live transport mode pill surfaced in Execution Rail Live Activity & Locks. */
  transportMode?: ChatTransportMode;
  /** Pause handler keyed by numeric agent id. */
  onPauseAgent?: (agentId: number) => void;
  /** Resume handler keyed by numeric agent id. */
  onResumeAgent?: (agentId: number) => void;
}

export function ChatSurface({
  pushToast,
  onNavigate,
  messages = [],
  projectId,
  activeSessionId,
  onSessionChange,
  tasks = [],
  routing,
  sessionSpentUsd,
  agentStreamItems,
  composer,
  focusedFeedbackId,
  gamifyEnabled,
  attention_budget,
  waitingQuestions = 0,
  blockedTasks = 0,
  planSessionId,
  planVersion,
  onDiscardPlan,
  attention,
  onOpenFeedbackContext,
  pendingApprovals = 0,
  activeSkillId,
  onExcludeSkill,
  renderDockableSurface,
  compactionAudit,
  postureAudit,
  activeRepoId,
  capsuleRepos,
  onSelectRepo,
  onRenameSession,
  activeSessionTitle,
  defaultKbInspectorOpen = false,
  liveAgents,
  fileLocks,
  resourceLocks,
  transportMode,
  onPauseAgent,
  onResumeAgent,
}: ChatSurfaceProps) {
  const { activeProjectId, activeProject, activeRepoBinding } = useProjectTabs();
  const effectiveProjectId = projectId ?? activeProjectId ?? null;
  // Task 9: session switching lives in the global Sidebar
  // (SessionSidebarSection) now, backed by App.tsx's single owning call to
  // useChatSessions. ChatSurface no longer needs session CRUD locally.
  const [secretaryToast, setSecretaryToast] = useState<SecretaryProposedPayload | null>(null);
  const activeId = activeSessionId ?? '';
  const activeIdRef = useRef(activeId);
  activeIdRef.current = activeId;
  const [editingTitle, setEditingTitle] = useState(false);
  const [titleDraft, setTitleDraft] = useState('');
  const [titleOverrideBySession, setTitleOverrideBySession] = useState<Record<string, string>>({});
  const skipBlurCommitRef = useRef(false);
  const displaySessionTitle =
    (activeId && titleOverrideBySession[activeId]) ||
    activeSessionTitle?.trim() ||
    activeId ||
    'Active Session';

  useEffect(() => {
    setEditingTitle(false);
    setTitleDraft('');
    skipBlurCommitRef.current = false;
  }, [activeId]);

  useEffect(() => {
    if (!activeId || !activeSessionTitle) return;
    setTitleOverrideBySession((prev) => {
      if (!(activeId in prev)) return prev;
      const next = { ...prev };
      // toestub-ignore(vox/ui/layout-and-perf-hazards) -- shallow-clone key removal (not V8 dictionary-mode hot path)
      delete next[activeId];
      return next;
    });
  }, [activeId, activeSessionTitle]);

  const startTitleEdit = useCallback(() => {
    if (!activeId || !onRenameSession) return;
    skipBlurCommitRef.current = false;
    setTitleDraft(displaySessionTitle);
    setEditingTitle(true);
  }, [activeId, displaySessionTitle, onRenameSession]);

  const commitTitleEdit = useCallback(() => {
    if (skipBlurCommitRef.current) {
      skipBlurCommitRef.current = false;
      return;
    }
    const trimmed = titleDraft.trim();
    setEditingTitle(false);
    if (!activeId || !onRenameSession || !trimmed || trimmed === displaySessionTitle) return;
    const targetSessionId = activeId;
    const hasPrevOverride = Object.prototype.hasOwnProperty.call(
      titleOverrideBySession,
      targetSessionId,
    );
    const prevOverride = titleOverrideBySession[targetSessionId];
    setTitleOverrideBySession((prev) => ({ ...prev, [targetSessionId]: trimmed }));
    const revertOverride = () => {
      setTitleOverrideBySession((prev) => {
        if (prev[targetSessionId] !== trimmed) return prev;
        const next = { ...prev };
        if (hasPrevOverride && prevOverride !== undefined) {
          next[targetSessionId] = prevOverride;
        } else {
          // toestub-ignore(vox/ui/layout-and-perf-hazards) -- shallow-clone key removal (not V8 dictionary-mode hot path)
          delete next[targetSessionId];
        }
        return next;
      });
    };
    const result = onRenameSession(targetSessionId, trimmed);
    if (result && typeof (result as Promise<boolean>).then === 'function') {
      void (result as Promise<boolean>).then(
        (ok) => {
          if (ok === false) revertOverride();
        },
        () => revertOverride(),
      );
    }
  }, [activeId, displaySessionTitle, onRenameSession, titleDraft, titleOverrideBySession]);

  const cancelTitleEdit = useCallback(() => {
    skipBlurCommitRef.current = true;
    setEditingTitle(false);
    setTitleDraft('');
  }, []);

  const repoSelectOptions = useMemo(
    () =>
      (capsuleRepos ?? []).map((repo) => ({
        value: repo.repository_id,
        label:
          repo.access_mode === 'read_only'
            ? `${repo.repository_id} (ro)`
            : repo.repository_id,
      })),
    [capsuleRepos],
  );
  const resolvedRepoValue = activeRepoId ?? capsuleRepos?.[0]?.repository_id ?? '';
  const [planNodes, setPlanNodes] = useState<PlanNodeView[]>([]);
  const stickyScopeKey = `${effectiveProjectId ?? 'default'}::${activeId || 'default'}::${planSessionId ?? ''}`;
  const [stickyRegistryByScope, setStickyRegistryByScope] = useState<Record<string, StickyRegistry>>({});
  const taskStickyRegistry = useMemo(
    () => stickyRegistryByScope[stickyScopeKey] ?? {},
    [stickyRegistryByScope, stickyScopeKey],
  );
  const setTaskStickyRegistry = useCallback(
    (next: StickyRegistry) => {
      setStickyRegistryByScope((prev) => ({ ...prev, [stickyScopeKey]: next }));
    },
    [stickyScopeKey],
  );
  // dockview's `addPanel` captures `params` at call time — it does not track
  // React re-renders. Keep a handle to the ready API so each panel's `node`
  // param can be refreshed whenever the underlying content changes (new
  // sessions loaded, transcript updated, execution rail data changed, etc).
  const dockApiRef = useRef<DockviewApi | null>(null);
  // Tracks panels removed (by the user's tab-close, or by the reset action
  // below) so the refresh effect below can tell "not yet ready to create"
  // apart from "the user closed this — leave it closed until something
  // explicitly asks for it back." Cleared per-id by the reopen/reset actions
  // (Tasks 4/5), not by this effect.
  const closedPanelIds = useRef<Set<string>>(new Set());
  // Mirrors which dock panels are currently open, purely to drive the Panels
  // menu's checkbox `checked` state. dockApiRef is a live ref, not React
  // state — reading `!!dockApiRef.current?.getPanel(id)` directly at render
  // time only stays correct if a render happens to observe it. Two calls to
  // dockApiRef mutators (addPanel/removePanel) back-to-back with no React
  // render in between never get reconciled onto the controlled checkbox's
  // DOM node, and panels closed via a route other than the checkbox (tab-close
  // action, Reset layout) never trigger a render at all, leaving a stale
  // checked=true. This state is the single source of truth the checkboxes
  // read from; it is kept in sync both by the onChange handler (synchronously,
  // for the common case) and by dockview's own onDidAddPanel/onDidRemovePanel
  // events (for external changes).
  const [openPanelIds, setOpenPanelIds] = useState<Set<string>>(() => new Set());
  // Tracks the order opt-in panels were (most-recently) activated in, so a
  // newly-opened opt-in panel positions itself next to the last one the user
  // opened rather than always inserting at the same fixed referenceChain
  // slot. Core panels keep their existing fixed-position behavior — this
  // only affects OPT_IN_PANEL_IDS.
  const activationOrderRef = useRef<string[]>([]);
  const autoOpenedTodosRef = useRef(false);
  const prevPlanKeyRef = useRef<string | null>(null);
  const pendingClearTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const scheduleClearPendingDock = useCallback(() => {
    if (pendingClearTimerRef.current) clearTimeout(pendingClearTimerRef.current);
    pendingClearTimerRef.current = setTimeout(() => {
      window.sessionStorage.removeItem('vox.pending_chat_dock');
      pendingClearTimerRef.current = null;
    }, 250);
  }, []);

  useEffect(() => {
    return () => {
      if (pendingClearTimerRef.current) {
        clearTimeout(pendingClearTimerRef.current);
        pendingClearTimerRef.current = null;
      }
    };
  }, []);

  const [routingOpen, setRoutingOpen] = useState(false);
  const [routingDrawerTab, setRoutingDrawerTab] = useState<'matrix' | 'models'>('matrix');
  const [panelsMenuOpen, setPanelsMenuOpen] = useState(false);
  const [panelFilter, setPanelFilter] = useState('');
  const panelsTriggerRef = useRef<HTMLButtonElement | null>(null);
  // The popover content itself (checkboxes, Reset layout) — separate from
  // panelsTriggerRef, which only covers the trigger button. The outside-close
  // listener below must treat clicks inside *either* as "inside": it
  // previously checked only the trigger, so a mousedown on any checkbox (not
  // contained by the trigger) closed the menu before the click's onChange
  // could fire, making every checkbox in the popover unclickable.
  const panelsMenuRef = useRef<HTMLDivElement | null>(null);
  const dockRootRef = useRef<HTMLDivElement | null>(null);

  // The Panels ▾ trigger used to render in its own shrink-0 row above the
  // dock workspace, costing a full row of vertical height for one small
  // control. It was then portaled into WorkbenchTabBar's own trailing slot,
  // but that coupled the trigger's visibility to the tab bar's wrap state:
  // with many top-level tabs open the tablist wraps to multiple lines and
  // the trigger could end up on whichever line wrapped last, effectively
  // "scrolled off"/unreachable. BottomStatusBar (rendered by the app shell
  // above ChatSurface, one level up the tree — not a descendant, and *not* inside
  // the tab bar's own wrapping flex row) now exposes a fixed DOM node
  // (`#workbench-tabbar-trailing-slot`) as a portal target so the button
  // sits inline with persistent app chrome instead — a single-line, never-
  // wrapping row that exists independently of the tab bar (which is slated
  // for eventual removal). Looked up on mount rather than assumed present so
  // ChatSurface still renders correctly standalone (e.g. in tests that don't
  // mount the app shell) — falling back to its own row in that case.
  const [tabBarTrailingSlot, setTabBarTrailingSlot] = useState<HTMLElement | null>(null);
  useEffect(() => {
    setTabBarTrailingSlot(document.getElementById(WORKBENCH_TABBAR_TRAILING_SLOT_ID));
  }, []);

  // Task 1.8 follow-up: dockview-core sets `draggable = true` on every tab
  // element unconditionally, regardless of the (empty) tab component the
  // transcript panel uses to hide its chrome. There is no dockview API to
  // disable dragging for a single panel. A capture-phase `dragstart`
  // listener on the dock's own root container preventDefault()s only when
  // the drag originated from within a `.dv-tab` that contains the
  // transcript panel's marker element (rendered by `EmptyTab` above) — every
  // other panel's tab is untouched.
  //
  // Task 1 (drag-and-drop-to-reorder fix) follow-up: DockWorkspaceShell now
  // sets `dndStrategy="pointer"` on `<DockviewReact>` to work around a
  // WebView2 HTML5-drag-and-drop reliability issue. Under that strategy
  // dockview never sets `draggable = true` and never dispatches a native
  // `dragstart` — every drag (mouse included) is driven by dockview-core's
  // `PointerDragSource` (see `dnd/pointer/pointerDragSource.js`), which:
  //   1. on `pointerdown` (bubble listener on the tab element itself) just
  //      *arms* — this same `pointerdown` is also how dockview activates a
  //      clicked tab (`tabs.js`'s `tab.onPointerDown` calls
  //      `group.model.openPanel(panel)`), so it must NOT be suppressed or
  //      clicking the transcript tab to activate it would break too;
  //   2. only becomes a real drag once a subsequent `pointermove` (a
  //      *bubble* listener PointerDragSource adds dynamically to `window`)
  //      exceeds a small distance threshold.
  // So instead of blocking step 1, this tracks the `pointerId` of a
  // pointerdown that started on the transcript tab, then swallows just that
  // pointer's `pointermove` events via a *capture-phase* listener on
  // `window`. Capture-phase listeners on `window` always run before
  // same-type bubble-phase listeners also registered on `window` (capture
  // is window's first pass over the event; bubble is its last), so
  // `stopImmediatePropagation()` here reliably runs before — and prevents —
  // PointerDragSource's own move handler, starving the drag of the motion
  // it needs to cross its arm threshold. Tab click-to-activate is
  // unaffected since pointerdown itself is never touched.
  useEffect(() => {
    const root = dockRootRef.current;
    if (!root) return;
    const isTranscriptTabEvent = (event: Event) => {
      const target = event.target;
      if (!(target instanceof Element)) return false;
      const tabEl = target.closest('.dv-tab');
      if (!tabEl) return false;
      return Boolean(tabEl.querySelector('[data-testid="chat-dock-transcript-tab-marker"]'));
    };
    const handleDragStart = (event: DragEvent) => {
      if (isTranscriptTabEvent(event)) {
        event.preventDefault();
      }
    };
    let suppressedPointerId: number | null = null;
    const handlePointerDown = (event: PointerEvent) => {
      suppressedPointerId = isTranscriptTabEvent(event) ? event.pointerId : null;
    };
    const clearSuppressed = (event: PointerEvent) => {
      if (event.pointerId === suppressedPointerId) {
        suppressedPointerId = null;
      }
    };
    const handlePointerMove = (event: PointerEvent) => {
      if (suppressedPointerId !== null && event.pointerId === suppressedPointerId) {
        event.stopImmediatePropagation();
        event.preventDefault();
      }
    };
    root.addEventListener('dragstart', handleDragStart, true);
    root.addEventListener('pointerdown', handlePointerDown, true);
    window.addEventListener('pointermove', handlePointerMove, true);
    window.addEventListener('pointerup', clearSuppressed, true);
    window.addEventListener('pointercancel', clearSuppressed, true);
    return () => {
      root.removeEventListener('dragstart', handleDragStart, true);
      root.removeEventListener('pointerdown', handlePointerDown, true);
      window.removeEventListener('pointermove', handlePointerMove, true);
      window.removeEventListener('pointerup', clearSuppressed, true);
      window.removeEventListener('pointercancel', clearSuppressed, true);
    };
  }, []);

  useEffect(() => {
    if (!routingOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setRoutingOpen(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [routingOpen]);

  useEffect(() => {
    if (!panelsMenuOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setPanelsMenuOpen(false);
        panelsTriggerRef.current?.focus();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [panelsMenuOpen]);

  useEffect(() => {
    if (!panelsMenuOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (panelsTriggerRef.current?.contains(target)) return;
      if (panelsMenuRef.current?.contains(target)) return;
      setPanelsMenuOpen(false);
    };
    document.addEventListener('mousedown', onPointerDown);
    return () => document.removeEventListener('mousedown', onPointerDown);
  }, [panelsMenuOpen]);

  // Task 9: "auto-select the first session" now lives in App.tsx, the sole
  // owner of useChatSessions (see its initial-load effect around
  // chat_list_sessions/{limit:1}) — this component no longer has its own
  // sessions list to auto-select from.

  useEffect(() => {
    if (!planSessionId || planVersion == null) {
      setPlanNodes([]);
      return;
    }
    let cancelled = false;
    listPlanNodes(planSessionId, planVersion)
      .then((rows: PlanNodeView[]) => {
        if (!cancelled) {
          // TASK-03: agent replan merges under human sticky overlays (never clobber).
          setPlanNodes(mergeAgentPlanNodes(rows, taskStickyRegistry));
        }
      })
      .catch(() => {
        if (!cancelled) setPlanNodes([]);
      });
    return () => {
      cancelled = true;
    };
  }, [planSessionId, planVersion, taskStickyRegistry]);

  useEffect(() => {
    setSecretaryToast((prev) =>
      prev && (!activeId || prev.session_id !== activeId) ? null : prev,
    );
  }, [activeId]);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    listenSecretaryProposed((payload) => {
      if (!activeIdRef.current || payload.session_id !== activeIdRef.current) return;
      setSecretaryToast(payload);
    })
      .then((fn) => {
        if (cancelled) {
          try {
            void Promise.resolve(fn()).catch((err: unknown) => {
              console.warn('ChatSurface: secretary unlisten failed', err);
            });
          } catch (err) {
            console.warn('ChatSurface: secretary unlisten threw', err);
          }
          return;
        }
        unlisten = fn;
      })
      .catch(() => { /* ignore */ });
    return () => {
      cancelled = true;
      if (unlisten) {
        try {
          void Promise.resolve(unlisten()).catch((err: unknown) => {
            console.warn('ChatSurface: secretary cleanup unlisten failed', err);
          });
        } catch (err) {
          console.warn('ChatSurface: secretary cleanup unlisten threw', err);
        }
      }
    };
  }, []);

  useEffect(() => {
    if (!focusedFeedbackId) return;
    
    feedbackList().then((data) => {
      const allFeedback = [...data.needsYou, ...data.withheld];
      const item = allFeedback.find((f) => f.feedbackId === focusedFeedbackId);
      if (!item) return;

      const match = messages.find((msg) => {
        if (msg.taskId) {
          const mTaskId = Number(msg.taskId);
          if (item.gates.includes(mTaskId) || mTaskId === item.doubtedTaskId) {
            return true;
          }
        }
        return msg.text.includes(item.prompt);
      });

      if (match) {
        const el = document.getElementById(`msg-${match.id}`);
        if (el) {
          el.scrollIntoView({ behavior: 'smooth', block: 'center' });
          el.classList.add('ring-2', 'ring-(--color-status-warn)', 'ring-offset-2', 'ring-offset-zinc-950');
          setTimeout(() => {
            el.classList.remove('ring-2', 'ring-(--color-status-warn)', 'ring-offset-2', 'ring-offset-zinc-950');
          }, 3000);
        }
      }
    }).catch((err: unknown) => {
      console.warn('ChatSurface: feedbackList failed for focused feedback scroll', err);
    });
  }, [focusedFeedbackId, messages]);



  /**
   * Submit a secretary-proposed task (Task 0.2: propose-only). This is the
   * ONLY path by which a secretary classification becomes a live orchestrator
   * task — invoked exclusively from the "Add task" button on `SecretaryToast`.
   */
  const confirmSecretaryTask = async (payload: SecretaryProposedPayload) => {
    setSecretaryToast(null);
    try {
      await invokeCmd('secretary_confirm_task', {
        sessionId: payload.session_id,
        intent: payload.intent,
        activeSkill: activeSkillId ?? null,
      });
      onNavigate?.('tasks');
    } catch (err) {
      pushToast({ tone: 'warn', title: 'Add task failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    }
  };

  const executionRailNode = onNavigate ? (
    <ChatExecutionRail
      tasks={tasks}
      routing={routing}
      sessionSpentUsd={sessionSpentUsd}
      projectId={effectiveProjectId}
      sessionId={activeSessionId}
      onOpenRouting={() => setRoutingOpen(true)}
      onNavigate={onNavigate}
      turnsCompleted={countCompletedTurns(messages)}
      compactionAudit={compactionAudit}
      postureAudit={postureAudit}
      activeRepoId={activeRepoId}
      capsuleRepos={capsuleRepos}
      onSelectRepo={onSelectRepo}
      liveAgents={liveAgents}
      fileLocks={fileLocks}
      resourceLocks={resourceLocks}
      transportMode={transportMode}
      onPauseAgent={onPauseAgent}
      onResumeAgent={onResumeAgent}
    />
  ) : null;

  const todosNode = (
    <TaskCockpit
      planSessionId={planSessionId}
      planVersion={planVersion}
      projectId={effectiveProjectId}
      sessionId={activeSessionId}
      nodes={planNodes}
      onDiscard={onDiscardPlan}
      alwaysOn
      stickyRegistry={taskStickyRegistry}
      onStickyRegistryChange={setTaskStickyRegistry}
    />
  );

  const needsYouNode = (
    <NeedsYouSurface
      onOpenContext={
        onOpenFeedbackContext ??
        ((feedbackId: string) => {
          // RIV-04: deep-link blocked Needs You items into harness river context.
          if (typeof window !== 'undefined') {
            window.dispatchEvent(
              new CustomEvent('vox:harness-river-focus', {
                detail: { kind: 'needs-you', feedbackId },
              }),
            );
          }
        })
      }
      pushToast={pushToast}
      attention={attention}
    />
  );

  const voxGraphNode = useMemo(() => <VoxGraphStatusPanel />, []);

  const activityNode = useMemo(
    () => <DiscoverySurface pushToast={pushToast} gamifyEnabled={gamifyEnabled} />,
    [pushToast, gamifyEnabled],
  );

  const repositoryNode = useMemo(
    () => <RepositoryView pushToast={pushToast} gamifyEnabled={gamifyEnabled} />,
    [pushToast, gamifyEnabled],
  );

  const mercatusNode = useMemo(
    () => <ModelsView pushToast={pushToast} gamifyEnabled={gamifyEnabled} />,
    [pushToast, gamifyEnabled],
  );

  const harnessNode = useMemo(
    () => (
      <HarnessRedirect
        tasks={tasks}
        messages={messages}
        routing={routing}
        sessionSpentUsd={sessionSpentUsd}
        gamifyEnabled={gamifyEnabled}
        onOpenRouting={() => setRoutingOpen(true)}
      />
    ),
    [tasks, messages, routing, sessionSpentUsd, gamifyEnabled],
  );

  const researchNode = useMemo(
    () => <ResearchView pushToast={pushToast} gamifyEnabled={gamifyEnabled} />,
    [pushToast, gamifyEnabled],
  );

  const browserNode = useMemo(
    () => <BrowserView pushToast={pushToast} gamifyEnabled={gamifyEnabled} />,
    [pushToast, gamifyEnabled],
  );

  const [ludusEnergy, setLudusEnergy] = useState<{ energy: number; maxEnergy: number }>({
    energy: 80,
    maxEnergy: 100,
  });
  const [liveKbScope, setLiveKbScope] = useState<'auto' | 'verified' | 'off'>('auto');
  const [liveOversight, setLiveOversight] = useState<string>('balanced');
  const [kbBudgetCap, setKbBudgetCap] = useState<number>(1200);
  const [kbPins, setKbPins] = useState<SessionContextPin[]>([]);
  const [editingKbPinId, setEditingKbPinId] = useState<string | null>(null);
  const [editingKbPinDraft, setEditingKbPinDraft] = useState<string>('');
  const [newKbPinInput, setNewKbPinInput] = useState<string>('');

  useEffect(() => {
    const trimmedSid = activeId.trim();
    if (!trimmedSid) {
      setKbPins([]);
      return;
    }
    let cancelled = false;
    void getSessionContextPins(trimmedSid)
      .then((pins) => {
        if (!cancelled && Array.isArray(pins)) {
          setKbPins(pins);
        }
      })
      .catch(() => {
        if (!cancelled) setKbPins([]);
      });
    return () => {
      cancelled = true;
    };
  }, [activeId, effectiveProjectId]);

  useEffect(() => {
    const onPinsSync = (ev: Event) => {
      const custom = ev as CustomEvent<{
        pins?: SessionContextPin[];
        source?: string;
        sessionId?: string | null;
        projectId?: string | null;
      }>;
      const activeTrimmed = activeId.trim();
      const evSid = typeof custom.detail?.sessionId === 'string' ? custom.detail.sessionId.trim() : '';
      if (!activeTrimmed || !evSid || evSid !== activeTrimmed) {
        return;
      }
      if (
        custom.detail?.projectId !== undefined &&
        (custom.detail.projectId ?? null) !== (effectiveProjectId ?? null)
      ) {
        return;
      }
      if (custom.detail?.source !== 'inspector' && Array.isArray(custom.detail?.pins)) {
        setKbPins(custom.detail.pins);
      }
    };
    window.addEventListener('vox:context-pins-change', onPinsSync);
    return () => window.removeEventListener('vox:context-pins-change', onPinsSync);
  }, [activeId, effectiveProjectId]);

  const syncKbPins = async (next: SessionContextPin[]) => {
    const prevPins = kbPins;
    setKbPins(next);
    const trimmedSid = activeId.trim();
    if (!trimmedSid) return;
    try {
      await setSessionContextPins(trimmedSid, next);
      if (typeof window !== 'undefined') {
        window.dispatchEvent(
          new CustomEvent('vox:context-pins-change', {
            detail: {
              pins: next,
              source: 'inspector',
              sessionId: trimmedSid,
              projectId: effectiveProjectId,
            },
          }),
        );
      }
    } catch (err) {
      if (activeIdRef.current.trim() === trimmedSid) {
        setKbPins(prevPins);
      }
      pushToast({
        tone: 'warn',
        title: 'Pin save failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    }
  };

  const handleKbScopePick = (scope: 'auto' | 'verified' | 'off') => {
    setLiveKbScope(scope);
    if (typeof window !== 'undefined') {
      window.dispatchEvent(
        new CustomEvent('vox:kb-scope-change', {
          detail: {
            kbScope: scope,
            oversightLevel: liveOversight,
            sessionId: activeId.trim() || null,
            projectId: effectiveProjectId,
          },
        }),
      );
    }
  };

  const handleAddKbPin = () => {
    const trimmed = newKbPinInput.trim();
    if (!trimmed) return;
    const formatted =
      trimmed.startsWith('@') || trimmed.includes('/') || trimmed.includes('.')
        ? trimmed
        : `@kb:${trimmed}`;
    syncKbPins([...kbPins, { id: `ctx-${Date.now()}`, label: formatted, scope: 'pinned' }]);
    setNewKbPinInput('');
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('vox:atlas-mention', { detail: { token: formatted } }));
    }
  };

  const handleCommitKbPinEdit = (id: string) => {
    const trimmed = editingKbPinDraft.trim();
    if (trimmed) {
      syncKbPins(kbPins.map((p) => (p.id === id ? { ...p, label: trimmed } : p)));
    }
    setEditingKbPinId(null);
  };

  useEffect(() => {
    let cancelled = false;
    invokeCmd<{ energy?: number; max_energy?: number }>('get_ludus_profile')
      .catch(() => invokeCmd<{ energy?: number; max_energy?: number }>('gamify_profile'))
      .then((prof) => {
        if (!cancelled && prof && typeof prof.energy === 'number') {
          setLudusEnergy({
            energy: prof.energy,
            maxEnergy: typeof prof.max_energy === 'number' && prof.max_energy > 0 ? prof.max_energy : 100,
          });
        }
      })
      .catch((err: unknown) => {
        console.warn('ChatSurface: ludus profile unavailable', err);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    const onKbScopeChange = (ev: Event) => {
      const custom = ev as CustomEvent<{
        kbScope?: 'auto' | 'verified' | 'off';
        oversightLevel?: string;
        sessionId?: string | null;
        projectId?: string | null;
      }>;
      const activeTrimmed = activeId.trim();
      const evSid = typeof custom.detail?.sessionId === 'string' ? custom.detail.sessionId.trim() : '';
      if (!activeTrimmed || !evSid || evSid !== activeTrimmed) return;
      if (
        custom.detail?.projectId !== undefined &&
        (custom.detail.projectId ?? null) !== (effectiveProjectId ?? null)
      ) {
        return;
      }
      if (custom.detail?.kbScope) setLiveKbScope(custom.detail.kbScope);
      if (custom.detail?.oversightLevel) setLiveOversight(custom.detail.oversightLevel);
    };
    window.addEventListener('vox:kb-scope-change', onKbScopeChange);
    return () => window.removeEventListener('vox:kb-scope-change', onKbScopeChange);
  }, [activeId, effectiveProjectId]);

  const urbsNode = useMemo(
    () => (
      <EmbeddedSurfaceProvider value={true}>
        <LudusSandbox energy={ludusEnergy.energy} maxEnergy={ludusEnergy.maxEnergy} onNavigate={onNavigate} />
      </EmbeddedSurfaceProvider>
    ),
    [ludusEnergy.energy, ludusEnergy.maxEnergy, onNavigate],
  );

  const estimatedKbTokens = useMemo(() => {
    if (liveKbScope === 'off') return 0;
    const msgChars = messages.reduce((sum, m) => sum + (m.text?.length ?? 0), 0);
    const pinBonus = kbPins.length * 60;
    return Math.min(kbBudgetCap, Math.max(120, 120 + pinBonus + Math.ceil(msgChars / 4)));
  }, [messages, liveKbScope, kbPins.length, kbBudgetCap]);

  const approvalsParams = {
    pendingApprovals,
    permissionMode: getPermissionMode() ?? 'ask',
    onNavigate,
  };

  const [wrapUpDismissed, setWrapUpDismissed] = useState(false);
  const [kbInspectorOpen, setKbInspectorOpen] = useState(defaultKbInspectorOpen);
  const [digestOpen, setDigestOpen] = useState(false);
  const showHumaneWrapUp =
    !wrapUpDismissed &&
    Boolean(
      attention_budget &&
        (attention_budget.exhausted || attention_budget.alert_level === 'Critical'),
    );

  const centerContent = (
    <div className="vox-chat-sanctuary-stage flex h-full min-h-0 flex-col rounded-xl p-1.5">
      {messages.length === 0 && !(agentStreamItems?.length ?? 0) ? (
        <div className="min-h-0 flex-1 overflow-y-auto custom-scrollbar">
          <div className="mx-auto flex w-full max-w-[820px] flex-col items-center px-3 pt-4 pb-6">
            <EmptyState
              icon={<Icon.spark className="size-6 text-brass" aria-hidden="true" />}
              title="No messages yet"
              description="Ask the Sanctuary Orchestrator directly or launch an example inquiry below."
              headingLevel={2}
            />
            {composer != null && (
              <div className="mt-1 w-full">
                <ChatExampleQuestionCards />
              </div>
            )}
          </div>
        </div>
      ) : (
        <ChatTranscript
          messages={messages}
          agentStreamItems={agentStreamItems}
          sessionId={activeId}
          projectId={effectiveProjectId}
          repositoryId={resolvedRepoValue || null}
          repoRoot={
            activeProject?.repo_bindings?.find((r) => r.repository_id === resolvedRepoValue)?.root_path ??
            activeRepoBinding?.root_path ??
            null
          }
          onExcludeSkill={onExcludeSkill}
          onNavigate={onNavigate}
        />
      )}
      {composer != null ? (
        <div
          className="mt-auto shrink-0 border-t border-border-subtle/70 pt-2.5"
          data-testid="chat-composer-dock"
        >
          {showHumaneWrapUp ? (
            <div
              data-testid="humane-session-wrapup-card"
              role="region"
              aria-label="Session wrap-up suggestion"
              className="mb-2 flex items-center justify-between gap-3 rounded-lg border border-brass/30 bg-brass/8 px-3 py-2 text-xs text-text-secondary"
            >
              <div>
                <div className="font-display text-[11px] uppercase tracking-[0.13em] text-brass">
                  Session Wrap-Up — Natural Stopping Point
                </div>
                <p className="mt-0.5 text-[11px] text-text-muted">
                  {countCompletedTurns(messages)} turns completed. Take a break or start a fresh context window when ready — rest days never break your streak.
                </p>
              </div>
              <button
                type="button"
                aria-label="Dismiss session wrap-up"
                onClick={() => setWrapUpDismissed(true)}
                className="shrink-0 whitespace-nowrap rounded-md border border-border-subtle bg-overlay-subtle px-2 py-1 font-mono text-[11px] text-text-muted hover:text-text-primary"
              >
                Dismiss
              </button>
            </div>
          ) : null}
          {attention_budget ? (
            <div className="mb-2 px-1" data-testid="chat-attention-meter">
              <AttentionBudgetMeter
                budget={attention_budget}
                waitingQuestions={waitingQuestions}
                blockedTasks={blockedTasks}
                defaultCollapsed={
                  !waitingQuestions &&
                  !blockedTasks &&
                  (attention_budget.max_attention_ms > 0
                    ? attention_budget.spent_ms / attention_budget.max_attention_ms
                    : 1) < 0.8
                }
              />
            </div>
          ) : null}
          {composer}
          {/* Compact KB Context Inspector & Attention Digest Strip (collapsed to sr-only by default since Pinned Context is unified in Execution Rail) */}
          <div className={`${kbInspectorOpen || digestOpen ? 'mt-2 flex items-center justify-between gap-1.5 px-0.5 text-[11px]' : 'sr-only'}`}>
            <div className="flex items-center gap-1.5 overflow-x-auto no-scrollbar">
              {kbInspectorOpen ? (
                <button
                  type="button"
                  data-testid="kb-context-inspector-toggle"
                  onClick={() => setKbInspectorOpen((o) => !o)}
                  className="inline-flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap rounded border border-border-subtle bg-overlay-subtle px-2 font-mono text-[11px] tracking-tight text-text-secondary transition hover:border-white/20 hover:text-text-primary"
                >
                  <span className="size-1.5 rounded-full bg-brass" aria-hidden="true" />
                  <span>Pinned Context (hide)</span>
                </button>
              ) : null}
              <button
                type="button"
                data-testid="inbox-digest-toggle"
                onClick={() => setDigestOpen((o) => !o)}
                className={
                  digestOpen
                    ? 'inline-flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap rounded border border-border-subtle bg-overlay-subtle px-2 font-mono text-[11px] tracking-tight text-text-secondary transition hover:border-white/20 hover:text-text-primary'
                    : 'sr-only'
                }
              >
                <span className="size-1.5 rounded-full bg-(--color-status-info)" aria-hidden="true" />
                <span>Attention Digest ({digestOpen ? 'hide' : `${waitingQuestions + blockedTasks} urgent`})</span>
              </button>
            </div>
          </div>
          {kbInspectorOpen ? (
            <div
              data-testid="kb-context-inspector-drawer"
              className="mt-1.5 flex flex-col gap-1.5 rounded-lg border border-border-subtle bg-surface-elevated/40 px-3 py-2 font-mono text-[11px] text-text-secondary"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="font-semibold text-status-warning">
                  Session-Pinned @kb Context Injection
                </div>
                <div className="flex items-center gap-1.5 whitespace-nowrap">
                  <span className="text-text-muted">Scope:</span>
                  {(['auto', 'verified', 'off'] as const).map((scopeOpt) => (
                    <button
                      key={scopeOpt}
                      type="button"
                      data-testid={`kb-inspector-scope-${scopeOpt}`}
                      onClick={() => handleKbScopePick(scopeOpt)}
                      className={`whitespace-nowrap rounded border px-1.5 py-0.5 text-[11px] transition ${
                        liveKbScope === scopeOpt
                          ? 'border-brass/50 bg-brass/15 font-semibold text-text-primary'
                          : 'border-border-subtle bg-overlay-subtle text-text-secondary hover:text-text-primary'
                      }`}
                    >
                      @kb:{scopeOpt}
                    </button>
                  ))}
                  <span className="ml-1 text-text-muted">Cap:</span>
                  <input
                    type="number"
                    min={200}
                    max={8000}
                    step={100}
                    data-testid="kb-inspector-budget-input"
                    aria-label="KB token budget cap"
                    value={kbBudgetCap}
                    onChange={(e) => {
                      const val = Number(e.target.value);
                      if (!Number.isNaN(val) && val >= 200) setKbBudgetCap(val);
                    }}
                    className="w-16 rounded border border-border-subtle bg-overlay-subtle px-1.5 py-0.5 font-mono text-[11px] text-text-primary outline-hidden focus:border-brass/40"
                  />
                  <span className="text-text-muted">tok</span>
                </div>
              </div>
              <div className="text-[11px] text-text-muted">
                Budget: {estimatedKbTokens} / {kbBudgetCap.toLocaleString()} tok · Scope: @kb:{liveKbScope} · Oversight: {liveOversight} · Session turns: {messages.length}
              </div>
              <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
                {kbPins.map((pin) => {
                  const isEditing = editingKbPinId === pin.id;
                  return (
                    <span
                      key={pin.id}
                      data-testid={`kb-inspector-pin-${pin.id}`}
                      className="inline-flex items-center gap-1 whitespace-nowrap rounded-full border border-brass/30 bg-brass/10 px-2 py-0.5 font-mono text-[11px] text-text-primary"
                    >
                      {isEditing ? (
                        <input
                          autoFocus
                          data-testid="kb-inspector-pin-edit-input"
                          aria-label={`Edit citation ${pin.label}`}
                          value={editingKbPinDraft}
                          onChange={(e) => setEditingKbPinDraft(e.target.value)}
                          onBlur={() => handleCommitKbPinEdit(pin.id)}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') handleCommitKbPinEdit(pin.id);
                            if (e.key === 'Escape') setEditingKbPinId(null);
                          }}
                          className="w-40 rounded border border-brass/50 bg-surface-base/80 px-1 py-0.5 font-mono text-[11px] text-text-primary outline-hidden"
                        />
                      ) : (
                        <button
                          type="button"
                          data-testid={`kb-inspector-pin-edit-${pin.id}`}
                          aria-label={`Edit pinned context ${pin.label}`}
                          onClick={() => {
                            setEditingKbPinId(pin.id);
                            setEditingKbPinDraft(pin.label);
                          }}
                          className="truncate max-w-[220px] whitespace-nowrap text-left hover:underline"
                        >
                          {pin.label}
                          {pin.scope ? <span className="ml-1 text-text-muted">({pin.scope})</span> : null}
                        </button>
                      )}
                      <button
                        type="button"
                        data-testid={`kb-inspector-pin-remove-${pin.id}`}
                        aria-label={`Remove pinned context ${pin.label}`}
                        onClick={() => syncKbPins(kbPins.filter((p) => p.id !== pin.id))}
                        className="ml-0.5 whitespace-nowrap text-text-muted hover:text-(--color-status-fail)"
                      >
                        ×
                      </button>
                    </span>
                  );
                })}
                <div className="inline-flex items-center gap-1">
                  <input
                    type="text"
                    data-testid="kb-inspector-add-pin-input"
                    aria-label="Add pinned context citation"
                    placeholder="+ Pin @kb or file…"
                    value={newKbPinInput}
                    onChange={(e) => setNewKbPinInput(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') handleAddKbPin();
                    }}
                    className="w-36 rounded-lg border border-border-subtle bg-overlay-subtle px-2 py-0.5 font-mono text-[11px] text-text-primary placeholder:text-text-muted outline-hidden focus:border-brass/40"
                  />
                  <button
                    type="button"
                    data-testid="kb-inspector-add-pin-btn"
                    aria-label="Submit pinned context citation"
                    onClick={handleAddKbPin}
                    className="whitespace-nowrap rounded-lg border border-brass/30 bg-brass/10 px-2 py-0.5 font-mono text-[11px] font-medium text-text-primary hover:bg-brass/20"
                  >
                    Pin
                  </button>
                </div>
              </div>
            </div>
          ) : null}
          {digestOpen ? (
            <div
              data-testid="inbox-digest-panel"
              className="mt-1.5 rounded-lg border border-border-subtle bg-surface-elevated/40 px-3 py-2 font-mono text-[11px] text-text-secondary"
            >
              <div className="font-semibold text-status-info">
                Batched Attention Inbox Digest (Phase 18 · QueueForDigest)
              </div>
              <div className="mt-1 text-[11px] text-text-muted">
                Low-priority background agent updates are batched here to protect deep-work focus. Hard safety-floor actions always prompt immediately.
              </div>
            </div>
          ) : null}
        </div>
      ) : null}
    </div>
  );

  // Supersedes the Task 1.4 CorePanelId-only alias now that opt-in panels exist.
  type ChatDockPanelId = CorePanelId | OptInPanelId;

  // `params` is each panel's dock-component params bag, uniformly. Most
  // panels just wrap a single React node (`{ node: someNode }`), matched by
  // their DockPanel component reading `props.params.node` — but a panel is
  // free to define whatever shape its own DockPanel component expects
  // (Approvals passes structured `{ pendingApprovals, permissionMode,
  // onNavigate }` instead). This is the single source of truth for "what
  // params does panel X get" — addDefaultPanel and the refresh effect below
  // both read it, so there is exactly one definition per panel, not two.
  const panelDefs: Record<ChatDockPanelId, { title: string; params: Record<string, unknown>; referenceChain: ChatDockPanelId[] }> = {
    transcript: { title: 'Chat', params: { node: centerContent }, referenceChain: [] },
    executionRail: { title: 'Execution', params: { node: executionRailNode }, referenceChain: ['transcript'] },
    todos: { title: 'To-dos', params: { node: todosNode }, referenceChain: ['executionRail', 'transcript'] },
    'needs-you': { title: labelForNavKey('needs-you'), params: { node: needsYouNode }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    // Titles for surfaces that also exist as top-level app tabs come from
    // labelForNavKey (src/lib/navigation.ts), the app-wide breadcrumb/label
    // SSOT — not hand-typed guesses. voxgraph's real label is "Search
    // Index" (not "VoxGraph") and activity's is "Discovery" (not
    // "Activity"); using the SSOT directly prevents this drifting again.
    voxgraph: { title: labelForNavKey('vox-search'), params: { node: voxGraphNode }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    activity: { title: labelForNavKey('activity'), params: { node: activityNode }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    repository: { title: labelForNavKey('repository'), params: { node: repositoryNode }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    mercatus: { title: 'Market', params: { node: mercatusNode }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    harness: { title: labelForNavKey('harness'), params: { node: harnessNode }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    // ApprovalsDockPanel takes structured params (pendingApprovals/
    // permissionMode/onNavigate), never a rendered node, so it never mounts
    // a second live <ApprovalsView> poll loop.
    approvals: { title: labelForNavKey('approvals'), params: approvalsParams, referenceChain: ['todos', 'executionRail', 'transcript'] },
    research: { title: labelForNavKey('research'), params: { node: researchNode }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    terminal: { title: 'Terminal', params: { onNavigate }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    urbs: { title: 'Urbs Civilization', params: { node: urbsNode }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    browser: { title: labelForNavKey('browser'), params: { node: browserNode }, referenceChain: ['todos', 'executionRail', 'transcript'] },
    ...(Object.fromEntries(
      EXTRA_DOCK_SURFACE_IDS.map((id) => [
        id,
        {
          title: labelForNavKey(id),
          params: {
            viewKey: id,
            title: labelForNavKey(id),
            node: renderDockableSurface ? renderDockableSurface(id) : null,
          },
          referenceChain: ['todos', 'executionRail', 'transcript'] as ChatDockPanelId[],
        },
      ]),
    ) as unknown as Record<
      Exclude<OptInPanelId, 'needs-you' | 'voxgraph' | 'activity' | 'repository' | 'mercatus' | 'harness' | 'approvals' | 'research' | 'terminal' | 'urbs' | 'browser'>,
      { title: string; params: Record<string, unknown>; referenceChain: ChatDockPanelId[] }
    >),
  };

  // Positions a newly-activated opt-in panel next to whichever opt-in panel
  // was activated immediately before it, instead of always inserting at a
  // fixed referenceChain slot. Falls back to the anchor chain (the same
  // chain core panels use) only when no opt-in panel has been activated yet
  // this session — or when the last-activated one is no longer open.
  // Once this many opt-in panels are already sharing the row, a further one
  // stacks BELOW the most-recently-activated panel instead of splitting the
  // row right again — otherwise every additional opt-in panel keeps halving
  // an already-thin row indefinitely. 2 keeps the existing "positions after
  // the most-recently-activated opt-in panel" behavior intact for the first
  // couple of opt-ins (see the addPanel-position regression test) and only
  // changes behavior once a 3rd (and beyond) opt-in panel opens.
  const OPT_IN_ROW_STACK_THRESHOLD = 2;

  const positionForActivation = (
    api: DockviewApi,
    def: (typeof panelDefs)[ChatDockPanelId],
  ): { direction: 'right' | 'below' | 'within'; referencePanel: string } | undefined => {
    const liveContainerWidth = dockRootRef.current?.clientWidth ?? 0;
    const liveContainerHeight = dockRootRef.current?.clientHeight ?? 0;
    const isCompactDesktop = liveContainerWidth > 0 && liveContainerWidth < 1560;
    const isShortViewport = liveContainerHeight > 0 && liveContainerHeight < 680;
    const last = activationOrderRef.current[activationOrderRef.current.length - 1];
    if (last && api.getPanel(last)) {
      if (liveContainerWidth > 0 && (isShortViewport || activationOrderRef.current.length >= 3)) {
        return { direction: 'within', referencePanel: last };
      }
      const direction =
        isCompactDesktop || activationOrderRef.current.length >= OPT_IN_ROW_STACK_THRESHOLD
          ? 'below'
          : 'right';
      return { direction, referencePanel: last };
    }
    if (isCompactDesktop && api.getPanel('executionRail')) {
      return {
        direction: isShortViewport ? 'within' : 'below',
        referencePanel: 'executionRail',
      };
    }
    const anchor = def.referenceChain.find(candidateId => api.getPanel(candidateId));
    return anchor ? { direction: 'right', referencePanel: anchor } : undefined;
  };

  // Plain function, not useCallback: panelDefs is a fresh object every render.
  const addDefaultPanel = (api: DockviewApi, id: ChatDockPanelId) => {
    const def = panelDefs[id];
    const isOptIn = (OPT_IN_PANEL_IDS as readonly string[]).includes(id);
    const liveDockH = dockRootRef.current?.clientHeight ?? 0;
    const position =
      liveDockH > 0 &&
      liveDockH < 680 &&
      id !== 'transcript' &&
      id !== 'executionRail' &&
      api.getPanel('executionRail')
        ? ({ direction: 'within', referencePanel: 'executionRail' } as const)
        : isOptIn
          ? positionForActivation(api, def)
          : (() => {
              const referencePanel = def.referenceChain.find(candidateId => api.getPanel(candidateId));
              return referencePanel ? ({ direction: 'right', referencePanel } as const) : undefined;
            })();
    api.addPanel({
      id,
      component: id,
      ...(id === 'transcript' ? { tabComponent: 'transcript' } : {}),
      title: def.title,
      params: def.params,
      position,
      ...(PANEL_SIZE_CONSTRAINTS[id] ?? {}),
    });
    closedPanelIds.current.delete(id);
    if (id === 'todos') {
      autoOpenedTodosRef.current = false;
    }
    if (isOptIn) {
      activationOrderRef.current = [...activationOrderRef.current.filter(existing => existing !== id), id];
    }
  };

  // Refresh each panel's `node` param on every render so dockview reflects
  // the latest sessions/transcript/execution-rail content (addPanel only
  // captures params once, at panel-creation time).
  useEffect(() => {
    const api = dockApiRef.current;
    if (!api) return;
    api.getPanel('transcript')?.update({ params: panelDefs.transcript.params });
    const executionPanel = api.getPanel('executionRail');
    if (executionRailNode) {
      if (executionPanel) {
        executionPanel.update({ params: panelDefs.executionRail.params });
      } else if (!closedPanelIds.current.has('executionRail')) {
        api.addPanel({
          id: 'executionRail',
          component: 'executionRail',
          title: 'Execution',
          params: panelDefs.executionRail.params,
          position: { direction: 'right', referencePanel: 'transcript' },
        });
      }
    } else if (executionPanel) {
      api.removePanel(executionPanel);
    }
    const todosPanel = api.getPanel('todos');
    const hasLivePlan = planSessionId != null && planVersion != null;
    const planKey = hasLivePlan ? `${planSessionId}:${planVersion}` : null;
    if (prevPlanKeyRef.current !== planKey) {
      if (hasLivePlan) {
        closedPanelIds.current.delete('todos');
      }
      prevPlanKeyRef.current = planKey;
    }
    if (todosPanel) {
      todosPanel.update({ params: panelDefs.todos.params });
      if (!hasLivePlan && autoOpenedTodosRef.current) {
        todosPanel.api.close();
        closedPanelIds.current.delete('todos');
        autoOpenedTodosRef.current = false;
      }
    } else if (hasLivePlan && !closedPanelIds.current.has('todos')) {
      api.addPanel({
        id: 'todos',
        component: 'todos',
        title: 'To-dos',
        params: panelDefs.todos.params,
        position: {
          direction: 'right',
          referencePanel: api.getPanel('executionRail') ? 'executionRail' : 'transcript',
        },
      });
      autoOpenedTodosRef.current = true;
    }
    // Opt-in panels: update-only, no create branch. They can only be
    // (re)created via the Panels menu's Add section (Step 4 below) — this is
    // what makes the "resurrects after close" bug structurally impossible.
    for (const id of OPT_IN_PANEL_IDS) {
      api.getPanel(id)?.update({ params: panelDefs[id].params });
    }
  });

  const openOrFocusSurfacePanel = (rawKey: string) => {
    const api = dockApiRef.current;
    if (!api) return false;
    const key = (rawKey === 'vox-search' && !panelDefs['vox-search'] ? 'voxgraph' : rawKey) as ChatDockPanelId;
    if (!(key in panelDefs) || key === 'transcript') return false;
    closedPanelIds.current.delete(key);
    const existing = api.getPanel(key);
    if (existing) {
      existing.api.setActive();
      return true;
    }
    addDefaultPanel(api, key);
    const added = api.getPanel(key);
    added?.api?.setActive?.();
    setOpenPanelIds(new Set(api.panels.map((p) => p.id)));
    return true;
  };

  useEffect(() => {
    const handleDockRequest = (ev: Event) => {
      const detail = (ev as CustomEvent<{ viewKey?: string }>).detail;
      const targetKey = detail?.viewKey ?? window.sessionStorage.getItem('vox.pending_chat_dock');
      if (!targetKey) return;
      if (openOrFocusSurfacePanel(targetKey)) {
        scheduleClearPendingDock();
      }
    };
    window.addEventListener('vox:dock-surface-in-chat', handleDockRequest);
    const pending = window.sessionStorage.getItem('vox.pending_chat_dock');
    if (pending && openOrFocusSurfacePanel(pending)) {
      scheduleClearPendingDock();
    }
    return () => window.removeEventListener('vox:dock-surface-in-chat', handleDockRequest);
  });

  useEffect(() => {
    const el = dockRootRef.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const syncTranscriptFloor = () => {
      const cw = el.clientWidth;
      if (cw <= 0) return;
      const minW = cw < 1050 ? Math.max(360, Math.floor(cw * 0.48)) : TRANSCRIPT_MIN_WIDTH_PX;
      dockApiRef.current?.getPanel('transcript')?.api.setConstraints?.({ minimumWidth: minW });
    };
    syncTranscriptFloor();
    const ro = new ResizeObserver(syncTranscriptFloor);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const applyWorkspacePreset = (presetPanels: ChatDockPanelId[]) => {
    const api = dockApiRef.current;
    if (!api) return;
    const liveW = dockRootRef.current?.clientWidth ?? 0;
    const liveH = dockRootRef.current?.clientHeight ?? 0;
    if (liveW > 0 && liveW < 1050) {
      api.getPanel('transcript')?.api.setConstraints?.({
        minimumWidth: Math.max(360, Math.floor(liveW * 0.48)),
      });
    }
    const isCompactMulti = liveH > 0 && liveH < 680;
    const targetSet = new Set<string>(['transcript', ...presetPanels]);
    api.panels.forEach((p) => {
      if (!targetSet.has(p.id)) {
        api.removePanel(p);
        closedPanelIds.current.add(p.id);
      }
    });
    const addedRightIds: ChatDockPanelId[] = [];
    for (const id of presetPanels) {
      if (id === 'executionRail' && !executionRailNode) continue;
      const existing = api.getPanel(id);
      if (existing) {
        api.removePanel(existing);
      }
      const def = panelDefs[id];
      const position =
        addedRightIds.length === 0
          ? ({ direction: 'right', referencePanel: 'transcript' } as const)
          : addedRightIds.length === 1 && !isCompactMulti
            ? ({ direction: 'below', referencePanel: addedRightIds[0]! } as const)
            : ({ direction: 'within', referencePanel: addedRightIds[addedRightIds.length - 1]! } as const);
      api.addPanel({
        id,
        component: id,
        title: def.title,
        params: def.params,
        position,
        ...(PANEL_SIZE_CONSTRAINTS[id] ?? {}),
      });
      closedPanelIds.current.delete(id);
      addedRightIds.push(id);
    }
    setOpenPanelIds(new Set(api.panels.map((p) => p.id)));
  };

  const selectedDistrictFilter = useStore(useLudusStore, (s) => s.selectedDistrictFilter);

  const toggleTacticalMapDock = () => {
    const api = dockApiRef.current;
    if (!api) return;
    const existing = api.getPanel('urbs');
    if (existing) {
      api.removePanel(existing);
      closedPanelIds.current.add('urbs');
    } else {
      const def = panelDefs.urbs;
      const execPanel = api.getPanel('executionRail');
      api.addPanel({
        id: 'urbs',
        component: 'urbs',
        title: def.title,
        params: def.params,
        position: execPanel
          ? { direction: 'above', referencePanel: 'executionRail' }
          : { direction: 'right', referencePanel: 'transcript' },
      });
      closedPanelIds.current.delete('urbs');
    }
    setOpenPanelIds(new Set(api.panels.map((p) => p.id)));
  };

  const toggleTacticalMapDockRef = useRef(toggleTacticalMapDock);
  toggleTacticalMapDockRef.current = toggleTacticalMapDock;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.altKey) && e.key.toLowerCase() === 'm') {
        e.preventDefault();
        toggleTacticalMapDockRef.current();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const isFocusPreset = !openPanelIds.has('executionRail') && !openPanelIds.has('terminal') && !openPanelIds.has('harness') && !openPanelIds.has('urbs');
  const isSplitPreset = openPanelIds.has('executionRail') && openPanelIds.has('terminal');
  const isMultiPreset = openPanelIds.has('harness') || openPanelIds.has('urbs');
  const isTacticalMapOpen = openPanelIds.has('urbs');
  const hasAnyRightDockOpen =
    openPanelIds.has('executionRail') ||
    openPanelIds.has('terminal') ||
    openPanelIds.has('harness') ||
    openPanelIds.has('urbs') ||
    openPanelIds.has('todos');

  const toggleRightDock = () => {
    if (hasAnyRightDockOpen) {
      applyWorkspacePreset([]);
    } else {
      applyWorkspacePreset(['executionRail']);
    }
  };

  const layoutPresetsBar = (
    <div
      role="group"
      aria-label="Quick workspace layout presets"
      data-testid="chat-header-layout-presets"
      className="inline-flex items-center gap-0.5 rounded-lg border border-brass/35 bg-overlay-solid/85 p-0.5 font-mono text-[11px] shadow-xs"
    >
      <Tooltip content="Focus Sanctuary (collapse side docks)" side="bottom">
        <button
          type="button"
          data-testid="chat-header-preset-focus"
          data-cv-subsurface="preset-focus"
          aria-pressed={isFocusPreset}
          onClick={() => applyWorkspacePreset([])}
          className={`relative inline-flex size-5 items-center justify-center rounded border transition ${
            isFocusPreset
              ? 'border-brass/55 bg-brass/20 text-text-primary shadow-xs'
              : 'border-transparent text-text-secondary hover:border-brass/35 hover:bg-overlay-hover hover:text-text-primary'
          }`}
        >
          <Icon.square className="size-3.5 shrink-0" aria-hidden="true" />
          <span className="sr-only">Focus</span>
        </button>
      </Tooltip>
      <Tooltip content="Split Code Workspace (Execution Rail + Terminal)" side="bottom">
        <button
          type="button"
          data-testid="chat-header-preset-split"
          data-cv-subsurface="preset-split"
          aria-pressed={isSplitPreset}
          onClick={() => applyWorkspacePreset(['executionRail', 'terminal'])}
          className={`relative inline-flex size-5 items-center justify-center rounded border transition ${
            isSplitPreset
              ? 'border-brass/55 bg-brass/20 text-text-primary shadow-xs'
              : 'border-transparent text-text-secondary hover:border-brass/35 hover:bg-overlay-hover hover:text-text-primary'
          }`}
        >
          <Icon.splitRight className="size-3.5 shrink-0" aria-hidden="true" />
          <span className="sr-only">Split Code</span>
        </button>
      </Tooltip>
      <Tooltip content="Multi-Agent Imperium (Urbs Map + Execution + Harness)" side="bottom">
        <button
          type="button"
          data-testid="chat-header-preset-multi"
          data-cv-subsurface="preset-multi"
          aria-pressed={isMultiPreset}
          onClick={() => applyWorkspacePreset(['urbs', 'executionRail', 'harness'])}
          className={`relative inline-flex size-5 items-center justify-center rounded border transition ${
            isMultiPreset
              ? 'border-brass/55 bg-brass/20 text-text-primary shadow-xs'
              : 'border-transparent text-text-secondary hover:border-brass/35 hover:bg-overlay-hover hover:text-text-primary'
          }`}
        >
          <Icon.users className="size-3.5 shrink-0" aria-hidden="true" />
          <span className="sr-only">Multi-Agent</span>
        </button>
      </Tooltip>
      <Tooltip content="Toggle Tactical Map Dock (Mod+M / Alt+M)" side="bottom">
        <button
          type="button"
          data-testid="urbs-tactical-map-toggle"
          aria-pressed={isTacticalMapOpen}
          onClick={toggleTacticalMapDock}
          className={`relative inline-flex size-5 items-center justify-center rounded border transition ${
            isTacticalMapOpen
              ? 'border-brass/60 bg-brass/20 text-text-primary shadow-xs'
              : 'border-transparent text-text-secondary hover:border-brass/35 hover:bg-overlay-hover hover:text-text-primary'
          }`}
        >
          <Icon.romanColumn className="size-3.5 shrink-0" aria-hidden="true" />
          <span className="sr-only">Tactical Map</span>
        </button>
      </Tooltip>
      <Tooltip content={hasAnyRightDockOpen ? 'Collapse right dock drawer' : 'Expand Execution Rail dock'} side="bottom">
        <button
          type="button"
          data-testid="chat-toggle-right-dock"
          aria-pressed={hasAnyRightDockOpen}
          onClick={toggleRightDock}
          className={`relative inline-flex size-5 items-center justify-center rounded border transition ${
            hasAnyRightDockOpen
              ? 'border-brass/45 bg-brass/14 text-text-primary'
              : 'border-transparent text-text-secondary hover:border-brass/35 hover:bg-overlay-hover hover:text-text-primary'
          }`}
        >
          <Icon.splitDown className="size-3.5 shrink-0 -rotate-90" aria-hidden="true" />
          <span className="sr-only">{hasAnyRightDockOpen ? 'Collapse side dock' : 'Open side dock'}</span>
        </button>
      </Tooltip>
    </div>
  );

  const panelsMenu = (
    <div className="flex items-center gap-1.5">
      <div className="relative">
      <Tooltip content="Toggle docked panels and workspace layout" side="top">
        <button
          ref={panelsTriggerRef}
          type="button"
          data-cv-popover-trigger="workspace-panels"
          aria-label="Panels"
          aria-expanded={panelsMenuOpen}
          onClick={() => setPanelsMenuOpen(o => !o)}
          className="inline-flex h-5 items-center rounded border border-border-subtle bg-overlay-subtle px-2 py-0 text-text-muted transition hover:border-brass/40 hover:text-brass"
        >
          <span className="inline-flex items-center gap-1 font-mono text-[11px]">
            <span>Panels</span>
            <Icon.chevronDown className="size-3 shrink-0" aria-hidden="true" />
          </span>
        </button>
      </Tooltip>
      {panelsMenuOpen ? (
        <div
          ref={panelsMenuRef}
          role="group"
          aria-label="Workspace panels"
          className={`absolute right-0 ${tabBarTrailingSlot ? 'bottom-full mb-2' : 'top-full mt-1'} z-[99999] w-64 rounded-lg border border-border-subtle bg-bg-base p-1.5 shadow-2xl`}
        >
                <div className="px-2 py-1 font-display text-[11px] uppercase tracking-[0.13em] text-text-muted">
                  Docked Panels
                </div>
                <input
                  type="search"
                  aria-label="Filter dock panels"
                  placeholder="Filter 33+ panels..."
                  value={panelFilter}
                  onChange={(e) => setPanelFilter(e.target.value)}
                  className="mb-1.5 w-full rounded-md border border-border-subtle bg-bg-surface px-2 py-1 font-display text-[11px] text-text-primary placeholder:text-text-muted focus:border-accent-default focus:outline-none"
                />
                <div className="max-h-64 space-y-0.5 overflow-y-auto pr-0.5 custom-scrollbar">
                {[
                  ...CORE_PANEL_IDS.filter(id => id !== 'executionRail' || executionRailNode != null),
                  ...OPT_IN_PANEL_IDS,
                ]
                  .filter((id) => {
                    const q = panelFilter.trim().toLowerCase();
                    if (!q) return true;
                    return id.toLowerCase().includes(q) || panelDefs[id].title.toLowerCase().includes(q);
                  })
                  .map(id => {
                  const isOpen = openPanelIds.has(id);
                  return (
                    <label
                      key={id}
                      className="flex cursor-pointer items-center gap-2 rounded-md px-2 py-1 text-xs text-text-muted hover:bg-overlay-hover hover:text-text-primary"
                    >
                      <input
                        type="checkbox"
                        className="rounded-sm border-border-subtle bg-bg-base text-brass focus:ring-brass/40 focus:ring-offset-bg-base size-3.5"
                        checked={isOpen}
                        onChange={() => {
                          const api = dockApiRef.current;
                          if (!api) return;
                          const panel = api.getPanel(id);
                          if (panel) {
                            api.removePanel(panel);
                            closedPanelIds.current.add(id); // core panels still need this guard
                          } else {
                            addDefaultPanel(api, id);
                          }
                          // Synchronous, not reliant on dockview's own event
                          // round-trip — so a second checkbox toggled
                          // immediately after (no await in between) still
                          // reads a correct, freshly-committed openPanelIds.
                          setOpenPanelIds(prev => {
                            const next = new Set(prev);
                            if (panel) {
                              next.delete(id);
                            } else {
                              next.add(id);
                            }
                            return next;
                          });
                        }}
                      />
                      {panelDefs[id].title}
                    </label>
                  );
                })}
                </div>
                <div className="my-1 border-t border-border-subtle" />
                <div className="px-2 py-1 font-mono text-[11px] uppercase tracking-[0.08em] text-text-muted">
                  Layout Presets
                </div>
                <div className="grid grid-cols-3 gap-1 px-1 pb-1">
                  <button
                    type="button"
                    data-testid="dock-preset-focus"
                    onClick={() => applyWorkspacePreset([])}
                    className="whitespace-nowrap rounded border border-border-subtle bg-overlay-subtle px-1.5 py-1 font-mono text-[11px] text-text-secondary hover:border-brass/40 hover:text-brass"
                  >
                    Focus
                  </button>
                  <button
                    type="button"
                    data-testid="dock-preset-engineering"
                    onClick={() => applyWorkspacePreset(['executionRail', 'terminal'])}
                    className="whitespace-nowrap rounded border border-border-subtle bg-overlay-subtle px-1.5 py-1 font-mono text-[11px] text-text-secondary hover:border-brass/40 hover:text-brass"
                  >
                    Split
                  </button>
                  <button
                    type="button"
                    data-testid="dock-preset-civilization"
                    onClick={() => applyWorkspacePreset(['harness', 'urbs'])}
                    className="whitespace-nowrap rounded border border-border-subtle bg-overlay-subtle px-1.5 py-1 font-mono text-[11px] text-text-secondary hover:border-brass/40 hover:text-brass"
                  >
                    Overview
                  </button>
                </div>
                <div className="my-1 border-t border-border-subtle" />
                <button
                  type="button"
                  onClick={() => {
                    window.localStorage.removeItem(layoutStorageKeyFor('gui.chat'));
                    const api = dockApiRef.current;
                    if (api) {
                      api.panels.forEach(p => api.removePanel(p)); // .panels is a fresh snapshot per access — safe to iterate while removePanel mutates the underlying model
                      closedPanelIds.current.clear();
                      // ALWAYS_CORE only — To-dos is plan-gated (recreated below
                      // when a live plan is attached). Opt-in panels are
                      // intentionally NOT recreated by Reset.
                      ALWAYS_CORE.filter(id => id !== 'executionRail' || executionRailNode != null).forEach(id =>
                        addDefaultPanel(api, id),
                      );
                      if (planSessionId != null && planVersion != null) {
                        addDefaultPanel(api, 'todos');
                        autoOpenedTodosRef.current = true;
                      }
                      // addDefaultPanel doesn't update openPanelIds itself (it's
                      // also called from onReady, before openPanelIds even
                      // exists as a concept) — resync explicitly from the
                      // dockview API's actual panel set post-reset.
                      setOpenPanelIds(new Set(api.panels.map(p => p.id)));
                    }
                    setPanelsMenuOpen(false);
                    panelsTriggerRef.current?.focus();
                  }}
                  className="block w-full rounded-sm px-2 py-1.5 text-left text-xs text-text-muted hover:bg-overlay-hover hover:text-text-primary"
                >
                  Reset layout
                </button>
              </div>
            ) : null}
      </div>
    </div>
  );

  return (
    <div
      className="relative flex h-full gap-4"
      data-testid="chat-surface-layout"
    >
      <div className="flex min-h-0 min-w-0 flex-1 flex-col">
        <div
          data-testid="chat-top-header-bar"
          className="mb-1 flex h-6 min-h-6 shrink-0 items-center justify-between gap-2 overflow-hidden rounded-lg border border-border-subtle bg-bg-surface/90 px-2.5 shadow-2xs"
        >
          <div className="flex min-w-0 flex-1 items-center gap-2 font-mono text-[11px]">
            <Icon.message className="size-3.5 shrink-0 text-text-primary" aria-hidden="true" />
            <span className="shrink-0 font-display font-semibold uppercase tracking-[0.13em] text-text-primary">Chat</span>
            <span className="shrink-0 text-text-secondary">/</span>
            {onRenameSession && activeId ? (
              editingTitle ? (
                <input
                  type="text"
                  autoFocus
                  data-testid="chat-session-title-input"
                  aria-label="Session title"
                  value={titleDraft}
                  onChange={(e) => setTitleDraft(e.target.value)}
                  onBlur={(e) => {
                    if (
                      e.relatedTarget instanceof Element &&
                      e.relatedTarget.closest('[data-session-id], [data-testid^="session-row-"]')
                    ) {
                      cancelTitleEdit();
                      return;
                    }
                    commitTitleEdit();
                  }}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      commitTitleEdit();
                    } else if (e.key === 'Escape') {
                      e.preventDefault();
                      cancelTitleEdit();
                    }
                  }}
                  className="h-5 min-w-0 max-w-[180px] rounded border border-brass/50 bg-bg-elevated px-1.5 font-mono text-[11px] text-text-primary outline-none xl:max-w-[260px]"
                />
              ) : (
                <button
                  type="button"
                  data-testid="chat-session-title-trigger"
                  aria-label="Rename session"
                  title="Rename session"
                  onClick={startTitleEdit}
                  className="inline-flex h-5 min-w-0 max-w-[160px] items-center gap-1 rounded px-1 py-0 font-medium text-text-primary transition hover:bg-bg-elevated xl:max-w-[260px]"
                >
                  <span className="truncate">{displaySessionTitle}</span>
                  <Icon.edit className="size-3 shrink-0 text-text-muted" aria-hidden="true" />
                </button>
              )
            ) : (
              <span className="min-w-0 max-w-[140px] truncate font-medium text-text-primary xl:max-w-[260px]">
                {displaySessionTitle}
              </span>
            )}
            {capsuleRepos && capsuleRepos.length > 0 ? (
              <VoxSelect
                size="xs"
                data-testid="chat-active-repo-select"
                aria-label="Target repository"
                value={resolvedRepoValue}
                onValueChange={(nextRepoId) => onSelectRepo?.(nextRepoId)}
                options={repoSelectOptions}
                disabled={!onSelectRepo}
                className="h-5 w-auto max-w-[160px] shrink-0 rounded-full border-border-subtle bg-bg-elevated px-2 py-0 font-mono text-[11px] text-text-primary"
              />
            ) : null}
            <span className="max-lg:hidden inline-flex h-5 shrink-0 items-center gap-1 rounded-full border border-status-pass/45 bg-status-pass/12 px-2 font-mono text-[11px] font-semibold uppercase tracking-[0.08em] text-text-primary">
              <span className="size-1.5 rounded-full bg-status-pass" aria-hidden="true" />
              <span>LIVE</span>
            </span>
            {selectedDistrictFilter && (
              <button
                type="button"
                data-testid="urbs-district-filter-pill"
                onClick={() => useLudusStore.getState().setSelectedDistrictFilter(null)}
                className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full border border-brass/50 bg-brass/15 px-2.5 py-0.5 font-mono text-[11px] font-medium text-text-primary hover:bg-brass/25"
                title="Clear Urbs District Filter"
              >
                <span>District Filter: {selectedDistrictFilter}</span>
                <span aria-hidden="true">×</span>
              </button>
            )}
          </div>
          <div className="flex shrink-0 items-center gap-2">
            {layoutPresetsBar}
            {!tabBarTrailingSlot ? panelsMenu : null}
          </div>
        </div>
        {tabBarTrailingSlot ? createPortal(panelsMenu, tabBarTrailingSlot) : null}
        <div ref={dockRootRef} className="min-h-0 flex-1">
        <DockWorkspaceShell
          storageKeyPrefix="gui.chat"
          components={CHAT_DOCK_COMPONENTS}
          tabComponents={CHAT_DOCK_TAB_COMPONENTS}
          onReady={(event) => {
            dockApiRef.current = event.api;
            // Persisted-layout fallback (Task 9). Any user who used the Chat
            // surface before the Sessions dockview panel was removed has a
            // persisted `gui.chat` layout that still references a `sessions`
            // panel whose `contentComponent` no longer exists in
            // CHAT_DOCK_COMPONENTS. Verified empirically (not assumed) against
            // dockview-core@6.6.1: DockWorkspaceShell's `event.api.fromJSON`
            // call, which runs BEFORE this onReady handler, throws
            // ("Dockview: Only React.memo(...), React.ForwardRef(...) and
            // functional components are accepted as components") the instant
            // it tries to construct a panel for an unregistered component id
            // — it does NOT silently skip just that one panel. That throw is
            // already caught by DockWorkspaceShell's own try/catch, which logs
            // a warning and leaves the API on its fresh default (empty) grid,
            // so `event.api.getPanel('sessions')` is always undefined by the
            // time this handler runs — dockview's own error-handling already
            // guarantees the stale panel can never surface. The explicit check
            // below is kept as defense-in-depth (a future dockview version
            // could change fromJSON to skip only the bad node instead of
            // reverting the whole restore) and is exercised by the regression
            // test "closes a stale 'sessions' panel restored from a persisted
            // layout" in ChatSurface.test.tsx, which asserts on the
            // user-visible outcome (no chat-dock-sessions node, transcript
            // still mounts) rather than on this line executing.
            const staleSessionsPanel = event.api.getPanel('sessions');
            if (staleSessionsPanel) {
              staleSessionsPanel.api.close();
            }
            // To-dos is plan-gated. A persisted layout can restore it (saved while
            // a plan was live, e.g. before a Discard the debounced save never
            // caught); mark it auto-opened so the refresh effect closes it when
            // no live plan is attached, instead of showing an empty panel.
            if (event.api.getPanel('todos')) {
              autoOpenedTodosRef.current = true;
            }
            event.api.onDidRemovePanel(panel => {
              closedPanelIds.current.add(panel.id);
              // Keeps the Panels menu checkbox in sync when a panel closes
              // through a route other than its own checkbox — dragging a tab
              // closed, the tab's native close action, or Reset layout's bulk
              // removePanel loop above. None of those call setOpenPanelIds
              // directly, so without this listener the checkbox would stay
              // visibly checked after the panel is actually gone.
              setOpenPanelIds(prev => {
                if (!prev.has(panel.id)) return prev;
                const next = new Set(prev);
                next.delete(panel.id);
                return next;
              });
            });
            event.api.onDidAddPanel(panel => {
              // Symmetric case: a panel added by something other than the
              // checkbox's own onChange (e.g. a restored layout from
              // localStorage on mount, or the sessions/transcript/etc.
              // auto-create branches below).
              setOpenPanelIds(prev => {
                if (prev.has(panel.id)) return prev;
                const next = new Set(prev);
                next.add(panel.id);
                return next;
              });
            });
            setOpenPanelIds(new Set(event.api.panels.map(p => p.id)));
            // Guarded against duplicate-add: a restored dockview layout
            // (ChatDockShell's localStorage persistence) already recreates
            // these panels, so onReady must not re-add them.
            if (!event.api.getPanel('transcript')) {
              event.api.addPanel({
                id: 'transcript',
                component: 'transcript',
                tabComponent: 'transcript',
                title: 'Chat',
                params: panelDefs.transcript.params,
                // No `position` — Task 9 removed the Sessions panel that
                // transcript used to anchor off of, so transcript is now
                // added with no positional anchor, matching how Sessions
                // itself used to be added (dockview places a panel with no
                // `position` as the layout's default/leftmost panel).
                ...PANEL_SIZE_CONSTRAINTS.transcript,
              });
            }
            if (executionRailNode && !event.api.getPanel('executionRail')) {
              const execPanel = event.api.addPanel({
                id: 'executionRail',
                component: 'executionRail',
                title: 'Execution',
                params: panelDefs.executionRail.params,
                position: { direction: 'right', referencePanel: 'transcript' },
              });
              execPanel?.api?.setSize?.({ width: 340 });
            }
            const liveDockW = dockRootRef.current?.clientWidth ?? 0;
            if (liveDockW > 0) {
              if (liveDockW < 1120) {
                event.api.getPanel('executionRail')?.api?.setSize?.({ width: 290 });
              }
              const migratedV66 = window.localStorage.getItem('gui.chat.dockview_v66_2col') === '1';
              const hasTooManyCols =
                (liveDockW < 1560 && event.api.groups.length > 3) ||
                (liveDockW < 1120 && event.api.groups.length > 2);
              if (!migratedV66 || hasTooManyCols) {
                window.localStorage.setItem('gui.chat.dockview_v66_2col', '1');
                const openOptIns = event.api.panels
                  .map((p) => p.id as ChatDockPanelId)
                  .filter((id) => id !== 'transcript' && id !== 'executionRail' && id !== 'todos');
                if (openOptIns.length > 1 || hasTooManyCols) {
                  const keepPreset: ChatDockPanelId[] =
                    liveDockW < 1120
                      ? ['executionRail']
                      : openOptIns.includes('urbs')
                        ? ['urbs', 'executionRail']
                        : ['executionRail'];
                  applyWorkspacePreset(keepPreset);
                }
              }
            }
            const pendingDockKey = window.sessionStorage.getItem('vox.pending_chat_dock');
            if (pendingDockKey && pendingDockKey in panelDefs && pendingDockKey !== 'transcript') {
              closedPanelIds.current.delete(pendingDockKey);
              if (!event.api.getPanel(pendingDockKey)) {
                addDefaultPanel(event.api, pendingDockKey as ChatDockPanelId);
              }
              event.api.getPanel(pendingDockKey)?.api?.setActive?.();
              setOpenPanelIds(new Set(event.api.panels.map((p) => p.id)));
              scheduleClearPendingDock();
            }
          }}
        />
        </div>
      </div>

      {secretaryToast &&
        Boolean(activeId) &&
        secretaryToast.session_id === activeId && (
        <div className="absolute bottom-4 left-1/2 z-60 w-[min(480px,90%)] -translate-x-1/2">
          <SecretaryToast
            intent={secretaryToast.intent}
            itemId={secretaryToast.item_id}
            onDismiss={() => setSecretaryToast(null)}
            onConfirm={() => confirmSecretaryTask(secretaryToast)}
          />
        </div>
      )}

      {routingOpen && (
        <div className="fixed inset-0 z-60" role="dialog" aria-modal="true" aria-label="Routing">
          <div className="absolute inset-0 bg-black/60" onClick={() => setRoutingOpen(false)} />
          <div className="absolute right-0 top-0 h-full w-[760px] max-w-full overflow-y-auto border-l border-border-subtle bg-bg-base shadow-2xl">
            <div className="flex items-center justify-between gap-2 px-5 pt-4">
              <div className="flex items-center gap-3">
                <h2 className="font-display text-[13px] uppercase tracking-[0.13em] text-text-secondary">Routing</h2>
                <div className="inline-flex rounded-md border border-border-subtle bg-overlay-subtle p-0.5" role="tablist" aria-label="Routing view mode">
                  <button
                    type="button"
                    role="tab"
                    data-testid="chat-routing-tab-matrix"
                    aria-selected={routingDrawerTab === 'matrix'}
                    onClick={() => setRoutingDrawerTab('matrix')}
                    className={`whitespace-nowrap rounded px-2.5 py-0.5 font-mono text-[11px] transition ${
                      routingDrawerTab === 'matrix'
                        ? 'bg-brass/20 font-semibold text-text-primary'
                        : 'text-text-secondary hover:text-text-primary'
                    }`}
                  >
                    Priorities
                  </button>
                  <button
                    type="button"
                    role="tab"
                    data-testid="chat-routing-tab-explainer"
                    aria-selected={routingDrawerTab === 'models'}
                    onClick={() => setRoutingDrawerTab('models')}
                    className={`whitespace-nowrap rounded px-2.5 py-0.5 font-mono text-[11px] transition ${
                      routingDrawerTab === 'models'
                        ? 'bg-brass/20 font-semibold text-text-primary'
                        : 'text-text-secondary hover:text-text-primary'
                    }`}
                  >
                    Model Comparison
                  </button>
                </div>
              </div>
              <button
                type="button"
                aria-label="Close routing panel"
                onClick={() => setRoutingOpen(false)}
                className="inline-flex items-center justify-center rounded-md border border-border-subtle px-2 py-1 font-mono text-xs text-text-muted hover:bg-overlay-hover hover:text-text-primary"
              >
                <Icon.close className="size-3.5 shrink-0" aria-hidden="true" />
              </button>
            </div>
            {routingDrawerTab === 'matrix' ? (
              <Matrix pushToast={pushToast} gamifyEnabled={gamifyEnabled} />
            ) : (
              <ModelsView pushToast={pushToast} gamifyEnabled={gamifyEnabled} />
            )}
          </div>
        </div>
      )}
    </div>
  );
}
