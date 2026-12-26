import React, { useCallback, useEffect, useRef, useState } from 'react';
import { BookOpen, FolderGit2 } from 'lucide-react';
import { sanitizeErrorForToast } from '../../lib/backendGuard';
import {
  fetchJjWorkspaceStatus,
  fetchPitySchedulerStatus,
  listProjectCapsules,
  restoreJjCheckpoint,
  type JjWorkspaceSlotDto,
  type PitySchedulerStatusDto,
  type ProjectCapsuleDto,
} from '../../transport/projectTabsRpc';
import type { Toast } from '../../types/tauri';
import { BentoCard, BentoGrid } from '../ui/BentoGrid';
import { JjChangeGraphPanel } from './JjChangeGraphPanel';
import { PitySchedulerTelemetryStrip } from './PitySchedulerTelemetryStrip';
import { WhatWhyTooltip } from './WhatWhyTooltip';
import { WorkspaceMatrixCard } from './WorkspaceMatrixCard';

export interface ProjectCommandCenterPanelProps {
  activeProjectId?: string | null;
  pushToast?: (item: Toast) => void;
  className?: string;
}

/**
 * Calm 4-zone bento Command Center for a single multi-repo Project Tab:
 * 1. Scoped Instructions, Pinned KB Shards & Attached Repositories
 * 2. `JjChangeGraphPanel` (anonymous Change IDs, Bookmark Firewall, conflicts)
 * 3. `WorkspaceMatrixCard` (slots, preview ports, confirm-gated `op restore`)
 * 4. `PitySchedulerTelemetryStrip` (wait/pity aging, ceiling, target badge)
 */
export function ProjectCommandCenterPanel({
  activeProjectId,
  pushToast,
  className,
}: ProjectCommandCenterPanelProps) {
  const [capsules, setCapsules] = useState<readonly ProjectCapsuleDto[]>([]);
  const [workspaces, setWorkspaces] = useState<readonly JjWorkspaceSlotDto[]>([]);
  const [scheduler, setScheduler] = useState<PitySchedulerStatusDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  const reqSeqRef = useRef(0);

  const activeCapsule =
    capsules.find((c) => c.project_id === activeProjectId) ?? capsules[0] ?? null;
  const resolvedProjectId = activeProjectId ?? activeCapsule?.project_id ?? null;

  const loadData = useCallback(async () => {
    const seq = ++reqSeqRef.current;
    setError(null);
    try {
      const [loadedCapsules, loadedScheduler] = await Promise.all([
        listProjectCapsules(),
        fetchPitySchedulerStatus(),
      ]);
      const targetId = activeProjectId ?? loadedCapsules[0]?.project_id;
      const loadedWorkspaces = await fetchJjWorkspaceStatus(targetId);
      if (seq !== reqSeqRef.current) return;
      setCapsules(loadedCapsules);
      setScheduler(loadedScheduler);
      setWorkspaces(loadedWorkspaces);
    } catch (err) {
      if (seq !== reqSeqRef.current) return;
      setError(sanitizeErrorForToast(err));
    }
  }, [activeProjectId]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleRestoreCheckpoint = useCallback(
    async (repositoryId: string, opId: string) => {
      try {
        await restoreJjCheckpoint(repositoryId, opId);
        pushToast?.({
          tone: 'ok',
          cause: 'backend-ok',
          title: 'Checkpoint restored',
          body: `${repositoryId} rolled back to ${opId}.`,
        });
        await loadData();
      } catch (err) {
        const msg = sanitizeErrorForToast(err);
        setError(msg);
        pushToast?.({
          tone: 'error',
          cause: 'backend-error',
          title: 'Restore failed',
          body: msg,
        });
        throw err;
      }
    },
    [loadData, pushToast],
  );

  const previewBanner =
    activeCapsule?.preview_reason || workspaces[0]?.preview_reason || scheduler?.preview_reason;

  return (
    <div
      data-slot="project-command-center"
      className={className}
    >
      {previewBanner && (
        <div className="mb-2.5 rounded-lg border border-border-subtle bg-bg-elevated/60 px-3 py-1.5 font-mono text-[11px] text-text-muted">
          Read-only preview mode ({previewBanner}) — live mutations require the desktop backend.
        </div>
      )}
      {error && (
        <div
          role="alert"
          className="mb-2.5 rounded-lg border border-danger/40 bg-danger/10 px-3 py-1.5 text-xs text-danger"
        >
          {error}
        </div>
      )}

      <BentoGrid preset="balanced">
        <BentoCard as="section" className="gap-3" aria-label="Scoped project knowledge">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-1.5">
              <BookOpen className="size-4 shrink-0 text-brass" strokeWidth={1.5} aria-hidden="true" />
              <h3 className="text-sm font-medium text-text-primary">
                {activeCapsule ? activeCapsule.display_name : 'Project Capsule'}
              </h3>
              <WhatWhyTooltip
                term="Scoped Knowledge"
                what="Pins instructions, KB shards, and repo bindings strictly to the active Project Tab."
                why="Prevents cross-project context bleed while sharing conventions across sibling threads."
              />
            </div>
            {activeCapsule && (
              <span className="font-mono text-[10px] text-text-muted">{activeCapsule.slug}</span>
            )}
          </div>

          {activeCapsule ? (
            <div className="space-y-2.5 text-xs">
              <p className="leading-relaxed text-text-secondary">
                {activeCapsule.scoped_instructions}
              </p>
              <div className="flex flex-wrap gap-1.5">
                {activeCapsule.pinned_kb_shards.map((shard) => (
                  <span
                    key={shard}
                    className="rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 font-mono text-[10px] text-text-secondary"
                  >
                    {shard}
                  </span>
                ))}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {activeCapsule.repo_bindings.map((repo) => (
                  <span
                    key={repo.repository_id}
                    className="inline-flex items-center gap-1 rounded border border-brass/30 bg-brass/5 px-1.5 py-0.5 font-mono text-[10px] text-text-primary"
                  >
                    <FolderGit2 className="size-3 text-brass" strokeWidth={1.5} aria-hidden="true" />
                    <span>{repo.repository_id}</span>
                  </span>
                ))}
              </div>
            </div>
          ) : (
            <p className="text-xs text-text-muted">No project capsules configured.</p>
          )}
        </BentoCard>

        <JjChangeGraphPanel workspaces={workspaces} />

        <WorkspaceMatrixCard
          workspaces={workspaces}
          onRestoreCheckpoint={handleRestoreCheckpoint}
          className="col-span-full"
        />

        <BentoCard span="full" className="border-none bg-transparent p-0 shadow-none">
          <PitySchedulerTelemetryStrip
            status={scheduler}
            activeProjectId={resolvedProjectId}
          />
        </BentoCard>
      </BentoGrid>
    </div>
  );
}
