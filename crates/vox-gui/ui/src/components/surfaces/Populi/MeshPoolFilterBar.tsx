import React from 'react';
import { Cpu, LayoutGrid, Rows3, Search } from 'lucide-react';
import { cn } from '../../../lib/cn';
import { VoxSelect, type VoxSelectOption } from '../../ui/Select';

export type MeshPoolFilter = 'all' | 'local' | 'lan' | 'tailscale' | 'cloud';
export type MeshStatusFilter =
  | 'all'
  | 'active'
  | 'paused'
  | 'draining'
  | 'degraded'
  | 'quarantined'
  | 'offline';
export type MeshDensityMode = 'detailed' | 'compact';

export interface MeshPoolFilterBarProps {
  search: string;
  onSearchChange: (v: string) => void;
  pool: MeshPoolFilter;
  onPoolChange: (v: MeshPoolFilter) => void;
  status: MeshStatusFilter;
  onStatusChange: (v: MeshStatusFilter) => void;
  gpuOnly: boolean;
  onGpuOnlyChange: (v: boolean) => void;
  density: MeshDensityMode;
  onDensityChange: (v: MeshDensityMode) => void;
  totalCount: number;
  filteredCount: number;
  remoteEligibleCount?: number;
  onBatchLifecycle?: (action: 'pause' | 'resume') => void;
  onResetFilters?: () => void;
  className?: string;
}

const POOL_OPTIONS: readonly VoxSelectOption[] = [
  { value: 'all', label: 'All pools' },
  { value: 'local', label: 'Local' },
  { value: 'lan', label: 'LAN' },
  { value: 'tailscale', label: 'Tailscale' },
  { value: 'cloud', label: 'Cloud' },
];

const STATUS_OPTIONS: readonly VoxSelectOption[] = [
  { value: 'all', label: 'All statuses' },
  { value: 'active', label: 'Active' },
  { value: 'paused', label: 'Paused' },
  { value: 'draining', label: 'Draining' },
  { value: 'degraded', label: 'Degraded' },
  { value: 'quarantined', label: 'Quarantined' },
  { value: 'offline', label: 'Offline' },
];

/**
 * Compact responsive filter toolbar for Mesh / Populi nodes: search, pool & status
 * VoxSelect dropdowns, GPU-only toggle, Detailed/Compact density toggle, batch actions,
 * and count pill.
 */
export function MeshPoolFilterBar({
  search,
  onSearchChange,
  pool,
  onPoolChange,
  status,
  onStatusChange,
  gpuOnly,
  onGpuOnlyChange,
  density,
  onDensityChange,
  totalCount,
  filteredCount,
  remoteEligibleCount = 0,
  onBatchLifecycle,
  onResetFilters,
  className,
}: MeshPoolFilterBarProps) {
  const hasActiveFilters =
    search.trim().length > 0 || pool !== 'all' || status !== 'all' || gpuOnly;
  return (
    <div
      role="toolbar"
      aria-label="Mesh pool filters"
      className={cn(
        'vox-marble-tablet flex flex-wrap items-center gap-1.5 rounded-lg border border-border-subtle bg-bg-surface p-2',
        className,
      )}
    >
      <div className="relative min-w-[160px] flex-1">
        <Search
          className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-text-muted"
          strokeWidth={1.75}
          aria-hidden="true"
        />
        <input
          type="search"
          value={search}
          onChange={(e) => onSearchChange(e.target.value)}
          placeholder="Search nodes, labels, models..."
          aria-label="Search mesh nodes"
          data-testid="mesh-filter-search"
          className="h-7 w-full rounded-md border border-input bg-bg-elevated pr-2 pl-7 text-[11px] text-text-primary placeholder:text-text-muted transition-colors focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
        />
      </div>

      <VoxSelect
        value={pool}
        onValueChange={(v) => onPoolChange(v as MeshPoolFilter)}
        options={POOL_OPTIONS}
        aria-label="Filter by pool"
        data-testid="mesh-filter-pool"
        className="w-32"
      />

      <VoxSelect
        value={status}
        onValueChange={(v) => onStatusChange(v as MeshStatusFilter)}
        options={STATUS_OPTIONS}
        aria-label="Filter by status"
        data-testid="mesh-filter-status"
        className="w-32"
      />

      <button
        type="button"
        aria-pressed={gpuOnly}
        data-testid="mesh-filter-gpu"
        onClick={() => onGpuOnlyChange(!gpuOnly)}
        className={cn(
          'inline-flex h-7 items-center gap-1 rounded-md border px-2 text-[11px] font-medium transition-colors focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
          gpuOnly
            ? 'border-brass/60 bg-brass/15 text-text-primary'
            : 'border-border-subtle bg-bg-elevated text-text-secondary hover:border-border-strong hover:text-text-primary',
        )}
      >
        <Cpu className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
        <span>GPU only</span>
      </button>

      <div
        role="group"
        aria-label="Node density"
        className="inline-flex h-7 items-center rounded-md border border-border-subtle bg-bg-elevated p-0.5"
      >
        <button
          type="button"
          aria-pressed={density === 'detailed'}
          data-testid="mesh-density-detailed"
          onClick={() => onDensityChange('detailed')}
          className={cn(
            'inline-flex h-full items-center gap-1 rounded px-2 text-[11px] font-medium transition-colors focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
            density === 'detailed'
              ? 'bg-bg-surface text-text-primary shadow-xs'
              : 'text-text-muted hover:text-text-primary',
          )}
        >
          <LayoutGrid className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
          <span>Detailed</span>
        </button>
        <button
          type="button"
          aria-pressed={density === 'compact'}
          data-testid="mesh-density-compact"
          onClick={() => onDensityChange('compact')}
          className={cn(
            'inline-flex h-full items-center gap-1 rounded px-2 text-[11px] font-medium transition-colors focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
            density === 'compact'
              ? 'bg-bg-surface text-text-primary shadow-xs'
              : 'text-text-muted hover:text-text-primary',
          )}
        >
          <Rows3 className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
          <span>Compact</span>
        </button>
      </div>

      <span
        data-testid="mesh-filter-count"
        aria-live="polite"
        className="ml-auto inline-flex h-7 items-center rounded-md border border-border-subtle bg-bg-elevated px-2 font-mono text-[11px] text-text-secondary"
      >
        {filteredCount} / {totalCount}
      </span>

      {(hasActiveFilters || onBatchLifecycle) && (
        <div className="flex w-full flex-wrap items-center gap-1.5 border-t border-border-subtle pt-1.5">
          {onBatchLifecycle && (
            <>
              <button
                type="button"
                data-testid="mesh-batch-pause-btn"
                disabled={remoteEligibleCount === 0}
                onClick={() => onBatchLifecycle('pause')}
                className="inline-flex h-6 items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-2 text-[11px] font-medium text-text-secondary transition-colors hover:border-border-strong hover:text-text-primary disabled:cursor-not-allowed disabled:opacity-50"
              >
                Pause Remote
              </button>
              <button
                type="button"
                data-testid="mesh-batch-resume-btn"
                disabled={remoteEligibleCount === 0}
                onClick={() => onBatchLifecycle('resume')}
                className="inline-flex h-6 items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-2 text-[11px] font-medium text-text-secondary transition-colors hover:border-border-strong hover:text-text-primary disabled:cursor-not-allowed disabled:opacity-50"
              >
                Resume Remote
              </button>
            </>
          )}
          {hasActiveFilters && onResetFilters && (
            <button
              type="button"
              data-testid="mesh-filter-reset"
              onClick={onResetFilters}
              className="ml-auto inline-flex h-6 items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-2 text-[11px] font-medium text-text-secondary transition-colors hover:border-brass/50 hover:text-text-primary"
            >
              Reset
            </button>
          )}
        </div>
      )}
    </div>
  );
}
