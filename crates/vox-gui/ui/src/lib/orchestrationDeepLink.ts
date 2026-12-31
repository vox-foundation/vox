/**
 * Cross-surface deep-link bus for orchestration entities (`ORCH-SURF-05`).
 * Stores pending targets in memory per entity kind so newly mounted surfaces
 * can consume them once after `vox://navigate-surface` activates their view.
 */

export const ORCHESTRATION_DEEP_LINK_EVENT = 'vox://navigate-orchestration-entity' as const;

export type OrchestrationEntityKind =
  | 'task'
  | 'agent'
  | 'approval'
  | 'activity'
  | 'run'
  | 'workflow'
  | 'chat';

export interface OrchestrationDeepLinkTarget {
  kind: OrchestrationEntityKind;
  entityId: string;
  projectId?: string | null;
  repositoryId?: string | null;
  sessionId?: string | null;
  label?: string;
}

const ENTITY_VIEW_MAP: Record<OrchestrationEntityKind, string> = {
  task: 'tasks',
  agent: 'sub-agents',
  approval: 'approvals',
  activity: 'activity',
  run: 'runs',
  workflow: 'flow',
  chat: 'chat',
};

const pendingDeepLinks = new Map<OrchestrationEntityKind, OrchestrationDeepLinkTarget>();

function normalizeOptional(value: string | null | undefined): string | null | undefined {
  if (value === undefined) return undefined;
  if (value === null) return null;
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : null;
}

function normalizeTarget(target: OrchestrationDeepLinkTarget): OrchestrationDeepLinkTarget {
  const normalized: OrchestrationDeepLinkTarget = {
    kind: target.kind,
    entityId: target.entityId.trim(),
  };
  const projectId = normalizeOptional(target.projectId);
  const repositoryId = normalizeOptional(target.repositoryId);
  const sessionId = normalizeOptional(target.sessionId);
  if (projectId !== undefined) normalized.projectId = projectId;
  if (repositoryId !== undefined) normalized.repositoryId = repositoryId;
  if (sessionId !== undefined) normalized.sessionId = sessionId;
  if (target.label !== undefined) normalized.label = target.label;
  return normalized;
}

export function orchestrationViewForKind(kind: OrchestrationEntityKind): string {
  return ENTITY_VIEW_MAP[kind];
}

export function navigateToOrchestrationEntity(target: OrchestrationDeepLinkTarget): void {
  const normalized = normalizeTarget(target);
  if (!normalized.entityId) {
    throw new Error('Orchestration deep-link entityId is required');
  }
  pendingDeepLinks.set(normalized.kind, normalized);

  if (typeof window === 'undefined') return;

  window.dispatchEvent(
    new CustomEvent<OrchestrationDeepLinkTarget>(ORCHESTRATION_DEEP_LINK_EVENT, {
      detail: { ...normalized },
    }),
  );

  const surfaceDetail: Record<string, unknown> = {
    view: ENTITY_VIEW_MAP[normalized.kind],
    entityKind: normalized.kind,
    entityId: normalized.entityId,
  };
  if (normalized.projectId) surfaceDetail.projectId = normalized.projectId;
  if (normalized.repositoryId) surfaceDetail.repositoryId = normalized.repositoryId;
  if (normalized.sessionId) surfaceDetail.sessionId = normalized.sessionId;
  if (normalized.label) surfaceDetail.label = normalized.label;

  window.dispatchEvent(
    new CustomEvent('vox://navigate-surface', {
      detail: surfaceDetail,
    }),
  );
}

export function peekOrchestrationDeepLink(
  kind: OrchestrationEntityKind,
): OrchestrationDeepLinkTarget | null {
  const entry = pendingDeepLinks.get(kind);
  return entry ? { ...entry } : null;
}

export function consumeOrchestrationDeepLink(
  kind: OrchestrationEntityKind,
): OrchestrationDeepLinkTarget | null {
  const entry = pendingDeepLinks.get(kind);
  if (!entry) return null;
  pendingDeepLinks.delete(kind);
  return { ...entry };
}
