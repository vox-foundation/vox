import React, { useState } from 'react';
import { AlertTriangle, Bookmark, GitCommitHorizontal } from 'lucide-react';
import { cn } from '../../lib/cn';
import type { JjDagNodeDto, JjWorkspaceSlotDto } from '../../transport/projectTabsRpc';
import { BentoCard } from '../ui/BentoGrid';
import { WhatWhyTooltip } from './WhatWhyTooltip';

export interface JjChangeGraphPanelProps {
  workspaces: readonly JjWorkspaceSlotDto[];
  className?: string;
}

/**
 * Per-repo Jujutsu (`jj`) Change-ID revision graph with protected Bookmark
 * Firewall pins and clickable first-class conflict badges.
 */
export function JjChangeGraphPanel({ workspaces, className }: JjChangeGraphPanelProps) {
  const [selectedConflict, setSelectedConflict] = useState<{
    repoId: string;
    node: JjDagNodeDto;
  } | null>(null);

  return (
    <BentoCard as="section" className={cn('gap-3', className)} aria-label="jj Change-ID graph">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5">
          <GitCommitHorizontal className="size-4 shrink-0 text-brass" strokeWidth={1.5} aria-hidden="true" />
          <h3 className="text-sm font-medium text-text-primary">Change-ID Graph</h3>
          <WhatWhyTooltip
            term="Bookmark Firewall"
            what="Agents edit anonymous jj Change IDs; named bookmarks (main, proj/*/integration) only move after passing gates."
            why="Eliminates Git branch-lock deadlocks and prevents unverified code from advancing shared refs."
          />
        </div>
        <span className="font-mono text-[11px] text-text-muted">
          {workspaces.length} repo{workspaces.length === 1 ? '' : 's'}
        </span>
      </div>

      {workspaces.length === 0 ? (
        <p className="text-xs text-text-muted">No jj workspaces attached to this project.</p>
      ) : (
        <div className="space-y-3">
          {workspaces.map((ws) => (
            <div
              key={`${ws.repository_id}:${ws.workspace_name}`}
              className="space-y-1.5 rounded-lg border border-border-subtle bg-bg-elevated/40 p-2.5"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-mono text-xs font-medium text-text-primary">
                  {ws.repository_id}
                </span>
                <span className="font-mono text-[10px] text-text-muted">{ws.workspace_name}</span>
              </div>
              <ol className="space-y-1.5 border-l border-border-subtle pl-3">
                {ws.dag_nodes.map((node) => (
                  <li key={node.change_id} className="flex flex-wrap items-center gap-1.5 text-xs">
                    <span
                      className={cn(
                        'rounded border px-1.5 py-0.5 font-mono text-[10px]',
                        node.is_working_copy
                          ? 'border-brass/50 bg-brass/10 text-brass'
                          : 'border-border-subtle bg-bg-surface text-text-secondary',
                      )}
                    >
                      {node.change_id}
                    </span>
                    <span className="min-w-0 flex-1 truncate text-text-secondary">
                      {node.description}
                    </span>
                    {node.bookmarks.map((bm) => (
                      <span
                        key={bm}
                        className={cn(
                          'inline-flex items-center gap-1 rounded border px-1.5 py-0.5 font-mono text-[10px]',
                          node.protected_bookmark
                            ? 'border-success/40 bg-success/10 text-success'
                            : 'border-border-subtle bg-bg-surface text-text-secondary',
                        )}
                      >
                        <Bookmark className="size-2.5" strokeWidth={1.5} aria-hidden="true" />
                        <span>{bm}</span>
                      </span>
                    ))}
                    {node.conflict_count > 0 && (
                      <button
                        type="button"
                        onClick={() => setSelectedConflict({ repoId: ws.repository_id, node })}
                        className="inline-flex items-center gap-1 rounded border border-danger/40 bg-danger/10 px-1.5 py-0.5 font-mono text-[10px] text-danger hover:bg-danger/20"
                      >
                        <AlertTriangle className="size-2.5" strokeWidth={1.5} aria-hidden="true" />
                        <span>
                          {node.conflict_count} conflict{node.conflict_count === 1 ? '' : 's'}
                        </span>
                      </button>
                    )}
                  </li>
                ))}
              </ol>
            </div>
          ))}
        </div>
      )}

      {selectedConflict && (
        <div
          role="region"
          aria-label="Conflict details"
          className="space-y-1.5 rounded-lg border border-danger/40 bg-danger/5 p-2.5 text-xs"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="font-medium text-danger">
              Conflict sides: {selectedConflict.repoId} ({selectedConflict.node.change_id})
            </span>
            <button
              type="button"
              onClick={() => setSelectedConflict(null)}
              className="text-[11px] text-text-secondary underline hover:text-text-primary"
            >
              Close
            </button>
          </div>
          <ul className="space-y-1 font-mono text-[11px] text-text-secondary">
            {selectedConflict.node.conflict_sides.map((side, idx) => (
              <li key={idx} className="rounded bg-bg-surface px-2 py-1">
                {side}
              </li>
            ))}
          </ul>
        </div>
      )}
    </BentoCard>
  );
}
