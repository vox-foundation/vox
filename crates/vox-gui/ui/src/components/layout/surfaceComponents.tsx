import React from 'react';
import { Dashboard } from '../surfaces/Dashboard/Dashboard';
import { GsdStudioView } from '../surfaces/Gsd/GsdStudioView';
import { AgentFlow } from '../surfaces/Flow/AgentFlow';
import { Catalog } from '../surfaces/Catalog/Catalog';
import { MemoryView } from '../surfaces/Memory/MemoryView';
import { ModelsView } from '../surfaces/Models/ModelsView';
import { RunsView } from '../surfaces/Runs/RunsView';
import { TasksView } from '../surfaces/Tasks/TasksView';
import { SettingsView } from '../surfaces/Settings/SettingsView';
import { RepositoryView } from '../surfaces/Repository/RepositoryView';
import { SurfaceGate } from './SurfaceUnavailable';
import { MeshView } from '../surfaces/Mesh/MeshView';
import { GamifyView } from '../surfaces/Gamify/GamifyView';
import { HarnessRedirect } from '../surfaces/Harness/HarnessRedirect';
import { HarnessHealthView } from '../surfaces/HarnessHealth/HarnessHealthView';
import { BrowserView } from '../surfaces/Browser/BrowserView';
import { ApprovalsView } from '../surfaces/Approvals/ApprovalsView';
import { DiscoverySurface } from '../surfaces/Discovery/DiscoverySurface';
import { SkillsPluginsView } from '../surfaces/SkillsPlugins/SkillsPluginsView';
import { PoliciesView } from '../surfaces/Policies/PoliciesView';
import { NeedsYouSurface } from '../surfaces/NeedsYou/NeedsYouSurface';
import { ExplorerView } from '../surfaces/Explorer/ExplorerView';
import { surfaceDecorators } from '../surfaces/decoratorRegistry';
import { VoxGraphStatusPanel } from '../surfaces/VoxGraph/VoxGraphStatusPanel';
import { ChatSurface } from '../surfaces/Chat/ChatSurface';
import { EmbeddedSurfaceProvider } from '../dashboard/EmbeddedSurfaceContext';
import type {
  ChatExecutionTask,
  ChatFileLockRow,
  ChatLiveAgentRow,
  ChatResourceLockRow,
  ChatTransportMode,
} from '../surfaces/Chat/ChatExecutionRail';
import type { RailRouting } from '../../lib/routingSummary';
import { Console } from '../surfaces/Console/Console';
import type { DashboardData, Agent, LudusAlert, StreamItem } from '../../types/dashboard';
import type { CatalogEntry, Toast, AttentionBudgetSnapshot } from '../../types/tauri';
import type {
  ChatMessage,
  TurnCompactionAudit,
  TurnPostureAudit,
} from '../../lib/chatCorrelation';
import type { HudTilesConfig } from '../../hooks/useHudTiles';
import type { AttentionInbox } from '../../hooks/useAttentionInbox';

export interface SurfaceProps {
  pushToast: (t: Toast) => void;
  data: DashboardData;
  dashboardLoading?: boolean;
  onPause?: (a: Agent) => void;
  onResume?: (a: Agent) => void;
  onDoubt?: (item: StreamItem) => void;
  onOverrule?: (item: StreamItem) => void;
  onAckLudus?: (note: LudusAlert) => void;
  filterKind?: string;
  setFilterKind?: (k: string) => void;
  selectedAgentId?: string;
  setSelectedAgentId?: (id: string) => void;
  skills?: CatalogEntry[];
  catalogPrefill?: { path: string[]; nonce: number } | null;
  explorerSeed?: { query: string; nonce: number } | null;
  onOpenCatalogForm?: (path: string[]) => void;
  onExplain?: (rowId: string) => void;
  onOpenDoc?: (path: string) => void;
  commandCatalog?: CatalogEntry[];
  onAttachContext?: (items: Array<{ kind: 'file' | 'url' | 'image'; label: string }>) => void;
  onNavigate?: (viewKey: string) => void;
  onOpenChat?: () => void;
  onOpenInConsole?: (a: Agent) => void;
  activeChild?: string;
  onChildChange?: (viewKey: string) => void;
  activeSessionId?: string;
  onSessionChange?: (sessionId: string) => void;
  chatMessages?: ChatMessage[];
  onFocusComposer?: () => void;
  chatTasks?: ChatExecutionTask[];
  chatRouting?: RailRouting | null;
  chatSessionSpentUsd?: number | null;
  chatAgentStreamItems?: StreamItem[];
  chatComposer?: React.ReactNode;
  gamifyEnabled?: boolean;
  hudTilesConfig?: HudTilesConfig;
  onHudTilesChange?: (config: HudTilesConfig) => void;
  attention_budget?: AttentionBudgetSnapshot | null;
  onOpenFeedbackContext?: (id: string) => void;
  focusedFeedbackId?: string | null;
  attention?: AttentionInbox;
  chatPlanSessionId?: string | null;
  chatPlanVersion?: number | null;
  onDiscardPlan?: () => void;
  chatActiveSkillId?: string | null;
  onExcludeSkill?: (skillId: string) => void;
  compactionAudit?: TurnCompactionAudit | null;
  postureAudit?: TurnPostureAudit | null;
  activeRepoId?: string | null;
  capsuleRepos?: readonly { repository_id: string; access_mode: string }[];
  onSelectRepo?: (repositoryId: string) => void;
  activeSessionTitle?: string | null;
  onRenameSession?: (sessionId: string, title: string) => void | Promise<boolean>;
  liveAgents?: readonly ChatLiveAgentRow[];
  fileLocks?: readonly ChatFileLockRow[];
  resourceLocks?: readonly ChatResourceLockRow[];
  transportMode?: ChatTransportMode;
  onPauseAgent?: (agentId: number) => void;
  onResumeAgent?: (agentId: number) => void;
}

export function childRenderer(props: SurfaceProps, viewKey: string): React.ReactNode {
  const Decorator = surfaceDecorators[viewKey];
  if (Decorator) {
    return <Decorator pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} />;
  }
  switch (viewKey) {
    case 'dashboard':
      return (
        <Dashboard
          data={props.data}
          loading={props.dashboardLoading}
          onPause={props.onPause!}
          onResume={props.onResume!}
          onDoubt={props.onDoubt}
          onOverrule={props.onOverrule}
          onAckLudus={props.onAckLudus!}
          filterKind={props.filterKind!}
          setFilterKind={props.setFilterKind!}
          onOpenInConsole={props.onOpenInConsole}
          onOpenChat={props.onOpenChat}
          onNavigate={props.onNavigate}
          attention_budget={props.attention_budget}
          pushToast={props.pushToast}
        />
      );
    case 'flow':
      return (
        <AgentFlow
          agents={props.data.agents}
          selectedId={props.selectedAgentId!}
          onSelect={props.setSelectedAgentId!}
        />
      );
    case 'catalog':
      return <Catalog catalog={props.data.skills} prefill={props.catalogPrefill} />;
    case 'memory':
      return <MemoryView pushToast={props.pushToast} onAttachContext={props.onAttachContext} />;
    case 'vox-search':
    // `graphify` retained as a one-release alias falling through to the same panel.
    case 'graphify':
      return <VoxGraphStatusPanel />;
    case 'models':
      return <ModelsView pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} />;
    case 'runs':
      return <RunsView pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} />;
    case 'tasks':
      return <TasksView pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} attention={props.attention} />;
    case 'settings':
      return (
        <SettingsView
          pushToast={props.pushToast}
          gamifyEnabled={props.gamifyEnabled}
          hudTilesConfig={props.hudTilesConfig}
          onHudTilesChange={props.onHudTilesChange}
        />
      );
    case 'explorer':
      return (
        <ExplorerView
          pushToast={props.pushToast}
          onNavigate={props.onNavigate}
          onOpenForm={props.onOpenCatalogForm}
          onExplain={props.onExplain}
          onOpenDoc={props.onOpenDoc}
          commandCatalog={props.commandCatalog ?? props.data.skills}
          seed={props.explorerSeed}
        />
      );
    case 'repository':
      return <RepositoryView pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} />;
    case 'mesh':
      return <MeshView pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} />;
    case 'gsd':
      return <GsdStudioView pushToast={props.pushToast} onNavigate={props.onNavigate} />;
    case 'gamify':
      return <GamifyView pushToast={props.pushToast} onNavigate={props.onNavigate} />;
    case 'harness':
      return (
        <HarnessRedirect
          tasks={props.chatTasks}
          messages={props.chatMessages}
          routing={props.chatRouting}
          sessionSpentUsd={props.chatSessionSpentUsd}
          onFocusComposer={props.onFocusComposer}
          gamifyEnabled={props.gamifyEnabled}
        />
      );
    case 'harness-health':
      return <HarnessHealthView />;
    case 'browser':
      return <BrowserView pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} />;
    case 'console':
      return (
        <Console
          pushToast={props.pushToast}
          gamifyEnabled={props.gamifyEnabled}
          initialAgentId={
            props.selectedAgentId && props.selectedAgentId !== 'ROOT'
              ? props.selectedAgentId
              : null
          }
        />
      );
    case 'approvals':
      return <ApprovalsView pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} />;
    case 'activity':
      return <DiscoverySurface pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} />;
    case 'needs-you':
      return (
        <NeedsYouSurface
          onOpenContext={props.onOpenFeedbackContext!}
          pushToast={props.pushToast}
          attention={props.attention}
        />
      );
    case 'policies':
      return <PoliciesView pushToast={props.pushToast} gamifyEnabled={props.gamifyEnabled} />;
    case 'skills':
      return <SkillsPluginsView pushToast={props.pushToast} />;
    case 'chat':
      return (
        <ChatSurface
          pushToast={props.pushToast}
          onNavigate={props.onNavigate}
          messages={props.chatMessages}
          activeSessionId={props.activeSessionId}
          onSessionChange={props.onSessionChange}
          tasks={props.chatTasks}
          routing={props.chatRouting}
          sessionSpentUsd={props.chatSessionSpentUsd}
          agentStreamItems={props.chatAgentStreamItems}
          composer={props.chatComposer}
          focusedFeedbackId={props.focusedFeedbackId}
          gamifyEnabled={props.gamifyEnabled}
          attention_budget={props.attention_budget}
          waitingQuestions={props.attention?.needsYou.length}
          blockedTasks={props.attention?.blockedTasksCount}
          attention={props.attention}
          onOpenFeedbackContext={props.onOpenFeedbackContext}
          pendingApprovals={props.attention?.approvals.length ?? 0}
          planSessionId={props.chatPlanSessionId}
          planVersion={props.chatPlanVersion}
          onDiscardPlan={props.onDiscardPlan}
          activeSkillId={props.chatActiveSkillId}
          onExcludeSkill={props.onExcludeSkill}
          compactionAudit={props.compactionAudit}
          postureAudit={props.postureAudit}
          activeRepoId={props.activeRepoId}
          capsuleRepos={props.capsuleRepos}
          onSelectRepo={props.onSelectRepo}
          activeSessionTitle={props.activeSessionTitle}
          onRenameSession={props.onRenameSession}
          liveAgents={props.liveAgents}
          fileLocks={props.fileLocks}
          resourceLocks={props.resourceLocks}
          transportMode={props.transportMode}
          onPauseAgent={props.onPauseAgent}
          onResumeAgent={props.onResumeAgent}
          renderDockableSurface={(dockViewKey) => (
            <EmbeddedSurfaceProvider value={true}>
              {childRenderer(props, dockViewKey)}
            </EmbeddedSurfaceProvider>
          )}
        />
      );
    default:
      return null;
  }
}

export function renderSurfaceContent(viewKey: string, props: SurfaceProps): React.ReactNode {
  return <SurfaceGate viewKey={viewKey}>{childRenderer(props, viewKey)}</SurfaceGate>;
}

/** @deprecated Prefer {@link renderSurfaceContent} with a leaf view key. */
export function renderSurfaceView(_parentKey: string, props: SurfaceProps): React.ReactNode {
  const viewKey = props.activeChild ?? _parentKey;
  return renderSurfaceContent(viewKey, props);
}
