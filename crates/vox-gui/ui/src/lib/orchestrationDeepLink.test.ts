import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  ORCHESTRATION_DEEP_LINK_EVENT,
  consumeOrchestrationDeepLink,
  navigateToOrchestrationEntity,
  peekOrchestrationDeepLink,
  type OrchestrationEntityKind,
} from './orchestrationDeepLink';

const KINDS: OrchestrationEntityKind[] = [
  'task',
  'agent',
  'approval',
  'activity',
  'run',
  'workflow',
  'chat',
];

describe('orchestrationDeepLink (ORCH-SURF-05)', () => {
  afterEach(() => {
    for (const kind of KINDS) {
      consumeOrchestrationDeepLink(kind);
    }
    vi.restoreAllMocks();
  });

  it('dispatches both orchestration and navigate-surface events with canonical view mapping', () => {
    const expectedViews: Record<OrchestrationEntityKind, string> = {
      task: 'tasks',
      agent: 'sub-agents',
      approval: 'approvals',
      activity: 'activity',
      run: 'runs',
      workflow: 'flow',
      chat: 'chat',
    };

    const orchListener = vi.fn();
    const surfaceListener = vi.fn();
    window.addEventListener(ORCHESTRATION_DEEP_LINK_EVENT, orchListener);
    window.addEventListener('vox://navigate-surface', surfaceListener);

    try {
      for (const kind of KINDS) {
        navigateToOrchestrationEntity({
          kind,
          entityId: `id-${kind}`,
          projectId: 'proj-alpha',
          repositoryId: 'repo-1',
          sessionId: 'sess-9',
        });
      }

      expect(orchListener).toHaveBeenCalledTimes(KINDS.length);
      expect(surfaceListener).toHaveBeenCalledTimes(KINDS.length);

      KINDS.forEach((kind, idx) => {
        const orchEvent = orchListener.mock.calls[idx][0] as CustomEvent;
        expect(orchEvent.detail).toMatchObject({
          kind,
          entityId: `id-${kind}`,
          projectId: 'proj-alpha',
          repositoryId: 'repo-1',
          sessionId: 'sess-9',
        });

        const surfaceEvent = surfaceListener.mock.calls[idx][0] as CustomEvent;
        expect(surfaceEvent.detail).toMatchObject({
          view: expectedViews[kind],
          entityKind: kind,
          entityId: `id-${kind}`,
          projectId: 'proj-alpha',
          repositoryId: 'repo-1',
          sessionId: 'sess-9',
        });
      });
    } finally {
      window.removeEventListener(ORCHESTRATION_DEEP_LINK_EVENT, orchListener);
      window.removeEventListener('vox://navigate-surface', surfaceListener);
    }
  });

  it('supports peek without clearing and consume-once semantics', () => {
    navigateToOrchestrationEntity({
      kind: 'approval',
      entityId: 'AP-42',
      projectId: 'proj-beta',
      repositoryId: 'repo-beta',
    });

    expect(peekOrchestrationDeepLink('approval')).toEqual({
      kind: 'approval',
      entityId: 'AP-42',
      projectId: 'proj-beta',
      repositoryId: 'repo-beta',
    });
    // Still present after peek
    expect(peekOrchestrationDeepLink('approval')?.entityId).toBe('AP-42');

    // First consume returns and removes
    expect(consumeOrchestrationDeepLink('approval')).toEqual({
      kind: 'approval',
      entityId: 'AP-42',
      projectId: 'proj-beta',
      repositoryId: 'repo-beta',
    });
    expect(peekOrchestrationDeepLink('approval')).toBeNull();
    expect(consumeOrchestrationDeepLink('approval')).toBeNull();
  });

  it('preserves scope fields independently per entity kind and rejects blank entityId', () => {
    navigateToOrchestrationEntity({
      kind: 'task',
      entityId: 'T-10',
      projectId: ' proj-a ',
      repositoryId: ' repo-a ',
      sessionId: ' sess-a ',
    });
    navigateToOrchestrationEntity({
      kind: 'run',
      entityId: 'R-20',
      projectId: 'proj-b',
      repositoryId: '   ',
    });

    expect(consumeOrchestrationDeepLink('task')).toEqual({
      kind: 'task',
      entityId: 'T-10',
      projectId: 'proj-a',
      repositoryId: 'repo-a',
      sessionId: 'sess-a',
    });
    expect(consumeOrchestrationDeepLink('run')).toEqual({
      kind: 'run',
      entityId: 'R-20',
      projectId: 'proj-b',
      repositoryId: null,
    });
    expect(() => navigateToOrchestrationEntity({ kind: 'task', entityId: '   ' })).toThrow(
      /entityId is required/i,
    );
  });
});
