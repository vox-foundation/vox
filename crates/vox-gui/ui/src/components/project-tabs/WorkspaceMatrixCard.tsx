import React, { useState } from 'react';
import { ExternalLink, Layers, RotateCcw } from 'lucide-react';
import { cn } from '../../lib/cn';
import type {
  JjWorkspaceSlotDto,
  WorkspaceFreshnessKind,
} from '../../transport/projectTabsRpc';
import { BentoCard } from '../ui/BentoGrid';
import { WhatWhyTooltip } from './WhatWhyTooltip';

const FRESHNESS_BADGES: Record<WorkspaceFreshnessKind, { label: string; className: string }> = {
  fresh: { label: 'Fresh', className: 'border-success/40 bg-success/10 text-success' },
  updated: { label: 'Updated', className: 'border-brass/40 bg-brass/10 text-brass' },
  stale: { label: 'Stale', className: 'border-warning/40 bg-warning/10 text-warning' },
  conflict: { label: 'Conflict', className: 'border-danger/40 bg-danger/10 text-danger' },
};

export interface WorkspaceMatrixCardProps {
  workspaces: readonly JjWorkspaceSlotDto[];
  onRestoreCheckpoint: (repositoryId: string, opId: string) => Promise<void>;
  className?: string;
}

/**
 * Per-repo managed `jj` workspace matrix with freshness badge, ephemeral preview
 * port binding, build target slot, and confirm-gated 1-click `op restore`.
 */
export function WorkspaceMatrixCard({
  workspaces,
  onRestoreCheckpoint,
  className,
}: WorkspaceMatrixCardProps) {
  const [confirmTarget, setConfirmTarget] = useState<JjWorkspaceSlotDto | null>(null);
  const [restoring, setRestoring] = useState(false);
  const [restoreError, setRestoreError] = useState<string | null>(null);

  const handleConfirmRestore = async () => {
    if (!confirmTarget) return;
    setRestoring(true);
    setRestoreError(null);
    try {
      await onRestoreCheckpoint(confirmTarget.repository_id, confirmTarget.op_id);
      setConfirmTarget(null);
    } catch (err) {
      setRestoreError(err instanceof Error ? err.message : 'Checkpoint restore failed.');
    } finally {
      setRestoring(false);
    }
  };

  return (
    <BentoCard as="section" className={cn('gap-3', className)} aria-label="Workspace matrix">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5">
          <Layers className="size-4 shrink-0 text-brass" strokeWidth={1.5} aria-hidden="true" />
          <h3 className="text-sm font-medium text-text-primary">Workspace Matrix</h3>
          <WhatWhyTooltip
            term="op restore"
            what="Rolls a repository's jj operation log and working copy back to the selected pre-flight checkpoint."
            why="Gives one-click transactional undo when an agent turn or cross-repo change fails."
          />
        </div>
        <span className="font-mono text-[11px] text-text-muted">
          {workspaces.length} slot{workspaces.length === 1 ? '' : 's'}
        </span>
      </div>

      {workspaces.length === 0 ? (
        <p className="text-xs text-text-muted">No active workspace slots for this project.</p>
      ) : (
        <div className="space-y-2">
          {workspaces.map((ws) => {
            const badge = FRESHNESS_BADGES[ws.freshness];
            return (
              <div
                key={`${ws.repository_id}:${ws.agent_slot}`}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border-subtle bg-bg-elevated/40 p-2.5 text-xs sm:flex-nowrap"
              >
                <div className="min-w-0 space-y-0.5">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="font-mono font-medium text-text-primary">
                      {ws.workspace_name}
                    </span>
                    <span
                      className={cn(
                        'rounded border px-1.5 py-0.5 font-mono text-[10px]',
                        badge.className,
                      )}
                    >
                      {badge.label}
                    </span>
                  </div>
                  <div className="flex flex-wrap items-center gap-2 font-mono text-[10px] text-text-muted">
                    <span>change {ws.change_id}</span>
                    <span>op {ws.op_id}</span>
                    {ws.target_slot && <span>slot {ws.target_slot}</span>}
                    {ws.preview_port != null && (
                      <span className="inline-flex items-center gap-0.5 text-text-secondary">
                        <ExternalLink className="size-2.5" strokeWidth={1.5} aria-hidden="true" />
                        <span>:{ws.preview_port}</span>
                      </span>
                    )}
                  </div>
                </div>

                <button
                  type="button"
                  onClick={() => setConfirmTarget(ws)}
                  className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-md border border-border-subtle bg-bg-surface px-2 py-1 text-[11px] text-text-secondary transition-colors hover:border-brass/50 hover:text-text-primary"
                >
                  <RotateCcw className="size-3 shrink-0" strokeWidth={1.5} aria-hidden="true" />
                  <span>Restore Checkpoint</span>
                </button>
              </div>
            );
          })}
        </div>
      )}

      {confirmTarget && (
        <div
          role="alertdialog"
          aria-label="Confirm restore checkpoint"
          className="space-y-2 rounded-lg border border-warning/40 bg-warning/10 p-2.5 text-xs"
        >
          <p className="text-text-primary">
            Restore <span className="font-mono font-medium">{confirmTarget.repository_id}</span> to
            checkpoint <span className="font-mono font-medium">{confirmTarget.op_id}</span>?
          </p>
          {restoreError && (
            <p role="alert" className="text-[11px] text-danger">
              {restoreError}
            </p>
          )}
          <div className="flex items-center justify-end gap-2">
            <button
              type="button"
              onClick={() => setConfirmTarget(null)}
              disabled={restoring}
              className="rounded-md border border-border-subtle bg-bg-surface px-2 py-1 text-[11px] text-text-secondary hover:text-text-primary"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={() => void handleConfirmRestore()}
              disabled={restoring}
              className="rounded-md border border-brass/60 bg-brass/20 px-2 py-1 text-[11px] font-medium text-text-primary hover:bg-brass/30 disabled:opacity-50"
            >
              {restoring ? 'Restoring...' : 'Confirm Restore'}
            </button>
          </div>
        </div>
      )}
    </BentoCard>
  );
}
