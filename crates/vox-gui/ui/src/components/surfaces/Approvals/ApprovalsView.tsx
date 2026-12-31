import React, { useCallback, useEffect, useState } from 'react';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { BentoCard, BentoGrid, BentoScrollRegion, MasterDetailWorkbench } from '../../ui/BentoGrid';
import { EmptyState } from '../../ui/EmptyState';
import { DataTable } from '../../ui/DataTable';
import { Button } from '../../ui/Button';
import { Segment } from '../../ui/Segment';
import { Icon } from '../../ui/Icons';
import { RomanWaxSealBadge } from '../../ui/RomanSurfaceHeader';
import { ApprovalsVuvDeck } from '../../../generated/vuv/ApprovalsVuvDeck';
import { APPROVALS_POLL_MS } from '../../../config/constants';
import { useIsEmbeddedSurface } from '../../dashboard/EmbeddedSurfaceContext';
import { useLabel } from '../../../hooks/useLanguage';
import {
  parsePendingApprovals,
  unwrapMcpEnvelope,
} from '../../../lib/mcpToolResult';
import { recordGamifyGuiEvent } from '../../../lib/gamifyGuiEvents';
import { voxTransport, getPermissionMode, getTaskDiff, setPermissionMode as setTransportPermissionMode } from '../../../transport';
import type { Toast } from '../../../types/tauri';
import {
  ApprovalsInspectorPane,
  PERMISSION_MODE_OPTIONS,
  isTaskReviewApproval,
  type PendingApproval,
  type PermissionMode,
  formatRequestedAt,
} from './ApprovalsInspectorPane';

interface ApprovalsViewProps {
  pushToast: (t: Toast) => void;
  gamifyEnabled?: boolean;
}

const PERMISSION_MODE_STORAGE_KEY = 'vox.approvals.permission_mode';

function isKnownMode(value: unknown): value is PermissionMode {
  return value === 'ask' || value === 'accept_edits' || value === 'accept_all' || value === 'plan';
}

function resolveAndApplyInitialPermissionMode(): PermissionMode {
  const live = getPermissionMode();
  if (isKnownMode(live)) return live;

  let stored: unknown = null;
  try {
    stored = window.localStorage?.getItem(PERMISSION_MODE_STORAGE_KEY);
  } catch {
    // localStorage unavailable (e.g. embedded surface) — fall back to the safe default.
  }
  const resolved = isKnownMode(stored) ? stored : 'ask';
  setTransportPermissionMode(resolved);
  return resolved;
}

export function ApprovalsView({ pushToast, gamifyEnabled = false }: ApprovalsViewProps) {
  const embedded = useIsEmbeddedSurface();
  const [approvals, setApprovals] = useState<PendingApproval[]>([]);
  const [loading, setLoading] = useState(true);
  const [resolving, setResolving] = useState<string | null>(null);
  const [permissionMode, setPermissionModeState] = useState<PermissionMode>(
    resolveAndApplyInitialPermissionMode
  );
  const [alwaysAllow, setAlwaysAllow] = useState<Record<string, boolean>>({});
  const [queueFilter, setQueueFilter] = useState<'all' | 'shell' | 'reviews'>('all');
  const [selectedApprovalId, setSelectedApprovalId] = useState<string | null>(null);
  const [diffByApproval, setDiffByApproval] = useState<Record<string, string | null>>({});
  const queueRegionRef = React.useRef<HTMLDivElement | null>(null);

  const setMode = useCallback((mode: PermissionMode) => {
    setPermissionModeState(mode);
    setTransportPermissionMode(mode);
    try {
      window.localStorage?.setItem(PERMISSION_MODE_STORAGE_KEY, mode);
    } catch {
      // best-effort only — an in-memory mode for this session is still correct.
    }
  }, []);

  const refresh = useCallback(async () => {
    try {
      const res = await voxTransport.invokeMcpTool('vox_pending_approvals', {});
      setApprovals(
        parsePendingApprovals({
          tool: 'vox_pending_approvals',
          is_error: !res || !!res.is_error,
          result: res ? res.result : undefined,
        })
      );
    } catch (err) {
      pushToast({ tone: 'warn', title: 'Approvals load failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setLoading(false);
    }
  }, [pushToast]);

  useEffect(() => {
    refresh();
    if (embedded) return;
    const id = setInterval(refresh, APPROVALS_POLL_MS);
    return () => clearInterval(id);
  }, [refresh, embedded]);

  const resolve = useCallback(
    async (approvalId: string, outcome: 'approved' | 'rejected', tool: string) => {
      setResolving(approvalId);
      try {
        if (outcome === 'approved' && alwaysAllow[approvalId] && !isTaskReviewApproval(approvalId, tool)) {
          try {
            const allowRes = await voxTransport.invokeMcpTool('vox_add_approval_allowlist_entry', { tool });
            if (!allowRes || allowRes.is_error) {
              pushToast({ tone: 'warn', title: 'Allowlist not saved', body: tool, cause: 'backend-error' });
            }
          } catch (err) {
            pushToast({ tone: 'warn', title: 'Allowlist not saved', body: sanitizeErrorForToast(err), cause: 'backend-error' });
          }
        }

        const res = await voxTransport.invokeMcpTool('vox_resolve_approval', { approval_id: approvalId, outcome });
        const data = res ? (unwrapMcpEnvelope(res.result) as { resolved?: boolean } | null) : null;
        if (!res || res.is_error || data?.resolved === false) {
          pushToast({ tone: 'warn', title: 'Resolve failed', body: `Could not ${outcome.replace('ed', '')} ${approvalId}`, cause: 'backend-error' });
        } else {
          pushToast({
            tone: outcome === 'approved' ? 'ok' : 'warn',
            title: outcome === 'approved' ? 'Approved' : 'Rejected',
            body: approvalId,
            cause: 'backend-ok',
          });
          void recordGamifyGuiEvent(
            'approval_decision',
            { approval_id: approvalId, outcome },
            { enabled: gamifyEnabled }
          );
        }
        setApprovals((prev) => prev.filter((a) => a.approval_id !== approvalId));
        setAlwaysAllow((prev) => {
          const next = { ...prev };
          // toestub-ignore(vox/ui/layout-and-perf-hazards) -- shallow-clone key removal (not V8 dictionary-mode hot path)
          delete next[approvalId];
          return next;
        });
        await refresh();
      } catch (err) {
        pushToast({ tone: 'warn', title: 'Resolve failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
      } finally {
        setResolving(null);
      }
    },
    [pushToast, refresh, gamifyEnabled, alwaysAllow]
  );

  const shellApprovalsCount = approvals.filter((a) => /shell|exec|bash|cmd/i.test(a.tool)).length;
  const reviewApprovalsCount = approvals.filter((a) => isTaskReviewApproval(a.approval_id, a.tool)).length;
  const displayedApprovals =
    queueFilter === 'shell'
      ? approvals.filter((a) => /shell|exec|bash|cmd/i.test(a.tool))
      : queueFilter === 'reviews'
        ? approvals.filter((a) => isTaskReviewApproval(a.approval_id, a.tool))
        : approvals;
  const selectedApproval =
    displayedApprovals.find((a) => a.approval_id === selectedApprovalId) ??
    displayedApprovals[0] ??
    null;

  const inspectSelectedDiff = useCallback(async (approvalId: string) => {
    if (diffByApproval[approvalId] != null) {
      setDiffByApproval((prev) => ({ ...prev, [approvalId]: null }));
      return;
    }
    try {
      const raw = await getTaskDiff();
      const text =
        typeof raw === 'string' && raw.trim().length > 0
          ? `# Shared working-tree diff (not task-scoped)\n${raw}`
          : '(No working-tree diff)';
      setDiffByApproval((prev) => ({ ...prev, [approvalId]: text }));
    } catch (err) {
      setDiffByApproval((prev) => ({
        ...prev,
        [approvalId]: `(No working-tree diff): ${sanitizeErrorForToast(err)}`,
      }));
    }
  }, [diffByApproval]);

  const columns = [
    {
      key: 'approval_id',
      header: 'Request ID',
      width: 150,
      render: (r: PendingApproval) => {
        const isCurrent = selectedApproval?.approval_id === r.approval_id;
        return (
          <button
            type="button"
            data-testid={`select-approval-${r.approval_id}`}
            onClick={() => setSelectedApprovalId(r.approval_id)}
            className={`rounded-lg px-2 py-0.5 font-mono text-left transition-colors ${
              isCurrent
                ? 'bg-brass/15 text-brass'
                : 'text-text-muted hover:bg-overlay-subtle hover:text-text-primary'
            }`}
          >
            #{r.approval_id}
          </button>
        );
      },
    },
    {
      key: 'tool',
      header: 'Tool',
      width: 120,
      render: (r: PendingApproval) => <span className="font-mono text-xs text-brass">{r.tool}</span>
    },
    { key: 'summary', header: 'Action Description' },
    {
      key: 'requested_at',
      header: 'Requested At',
      width: 180,
      render: (r: PendingApproval) => (
        <span className="flex items-center gap-1 font-mono text-[11px] text-text-muted">
          <Icon.clock className="size-3" aria-hidden="true" />
          {formatRequestedAt(r.requested_at_ms)}
        </span>
      )
    },
    {
      key: 'actions',
      header: 'Actions',
      width: 260,
      render: (r: PendingApproval) => {
        const busy = resolving === r.approval_id;
        const isReview = isTaskReviewApproval(r.approval_id, r.tool);
        return (
          <div
            role="group"
            aria-label={`Resolve approval for ${r.tool}`}
            className="flex items-center gap-2"
          >
            {!isReview && (
              <label className="flex items-center gap-1 text-[11px] text-text-muted cursor-pointer select-none">
                <input
                  type="checkbox"
                  checked={!!alwaysAllow[r.approval_id]}
                  onChange={(e) =>
                    setAlwaysAllow((prev) => ({ ...prev, [r.approval_id]: e.target.checked }))
                  }
                  aria-label={`Always allow ${r.tool} in this repository`}
                />
                Always allow
              </label>
            )}
            <Button
              onClick={() => resolve(r.approval_id, 'approved', r.tool)}
              disabled={busy}
              aria-label={`Approve ${r.summary}`}
              variant="outline"
              size="xs"
              className="border-(--color-status-pass)/30 text-(--color-status-pass) hover:bg-(--color-status-pass)/10"
            >
              <Icon.check className="size-3 mr-1" aria-hidden="true" /> Approve
            </Button>
            <Button
              onClick={() => resolve(r.approval_id, 'rejected', r.tool)}
              disabled={busy}
              aria-label={`Reject ${r.summary}`}
              variant="outline"
              size="xs"
              className="border-(--color-status-fail)/30 text-(--color-status-fail) hover:bg-(--color-status-fail)/10"
            >
              <Icon.x className="size-3 mr-1" aria-hidden="true" /> Reject
            </Button>
          </div>
        );
      },
    },
  ];

  const modeIndex = Math.max(
    0,
    PERMISSION_MODE_OPTIONS.findIndex((m) => m.id === permissionMode),
  );

  const masterPane = (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-3">
      <BentoGrid preset="triad" data-testid="approvals-security-deck">
        <BentoCard className="border-brass/35">
          <div className="flex min-w-0 flex-wrap items-center justify-between gap-2">
            <span className="min-w-0 font-display text-[11px] tracking-widest text-brass uppercase">Active Gate Mode</span>
            <RomanWaxSealBadge label={permissionMode.replace(/_/g, ' ')} tone="gold" className="max-w-full shrink-0" />
          </div>
          <p className="mt-1.5 text-[11px] leading-relaxed text-text-secondary">
            {PERMISSION_MODE_OPTIONS.find((m) => m.id === permissionMode)?.hint}
          </p>
        </BentoCard>

        <BentoCard className="border-brass/35">
          <div className="flex min-w-0 flex-wrap items-center justify-between gap-2">
            <span className="min-w-0 font-display text-[11px] tracking-widest text-brass uppercase">Authenticated Wire</span>
            <RomanWaxSealBadge label="DispatchRequest" tone="emerald" className="max-w-full shrink-0" />
          </div>
          <p className="mt-1.5 text-[11px] leading-relaxed text-text-secondary">
            Permission mode rides on the top-level authenticated IPC envelope rather than untrusted tool JSON arguments.
          </p>
        </BentoCard>

        <BentoCard className="border-brass/35">
          <div className="flex min-w-0 flex-wrap items-center justify-between gap-2">
            <span className="min-w-0 font-display text-[11px] tracking-widest text-brass uppercase">Allowlist Guard</span>
            <RomanWaxSealBadge label={`${approvals.length} queued`} tone={approvals.length > 0 ? 'crimson' : 'emerald'} className="max-w-full shrink-0" />
          </div>
          <p className="mt-1.5 text-[11px] leading-relaxed text-text-secondary">
            Adding a tool to the repository allowlist (Always allow) requires explicit HITL confirmation.
          </p>
        </BentoCard>
      </BentoGrid>

      <BentoScrollRegion ariaLabel="Pending approval queue" className="flex-1 pr-1">
        <div ref={queueRegionRef} aria-live="polite">
          <DataTable
            rows={displayedApprovals}
            columns={columns}
            getRowId={(r) => r.approval_id}
            loading={loading}
            density="compact"
            emptyState={
              <EmptyState
                icon={<Icon.check className="size-8 text-status-ok" />}
                title="No pending approvals"
                description="Dangerous tool invocations will park here for a human to review."
              />
            }
          />
        </div>
      </BentoScrollRegion>
    </div>
  );

  return (
    <div className="flex h-full min-h-0 w-full min-w-0 flex-1 flex-col gap-4 p-4">
      <ApprovalsVuvDeck
        domain_tag="REVIEW · APPROVALS"
        title="Pre-Execution Approval Ledger & Security Gate"
        subtitle="Inspect parked tool executions, permission policies, and capability gates."
        wax_seal={approvals.length > 0 ? 'GATE PENDING' : 'GATE SECURED'}
        parked_value={`${approvals.length}`}
        parked_ratio={
          approvals.length === 0
            ? 0
            : queueFilter === 'shell'
              ? shellApprovalsCount / approvals.length
              : displayedApprovals.length / approvals.length
        }
        parked_tone={approvals.length > 0 ? 'crimson' : 'emerald'}
        shell_value={`${shellApprovalsCount} Shell`}
        shell_ratio={approvals.length > 0 ? shellApprovalsCount / approvals.length : 0}
        shell_tone={shellApprovalsCount > 0 ? 'gold' : 'emerald'}
        shell_hint={
          queueFilter === 'shell'
            ? 'Click to show all parked approvals'
            : 'Click to filter queue to shell/exec approvals'
        }
        shell_active={queueFilter === 'shell'}
        mode_value={permissionMode.toUpperCase().slice(0, 6)}
        mode_ratio={loading ? 0 : (modeIndex + 1) / PERMISSION_MODE_OPTIONS.length}
        mode_active={permissionMode !== 'ask'}
        cli_command={`$ vox approvals list --mode ${permissionMode}`}
        on_show_all={() => {
          setQueueFilter('all');
          queueRegionRef.current?.scrollIntoView?.({ block: 'nearest' });
        }}
        on_toggle_shell={() => {
          setQueueFilter((prev) => (prev === 'shell' ? 'all' : 'shell'));
          queueRegionRef.current?.scrollIntoView?.({ block: 'nearest' });
        }}
        on_cycle_mode={() => {
          const next =
            PERMISSION_MODE_OPTIONS[(modeIndex + 1) % PERMISSION_MODE_OPTIONS.length]!;
          setMode(next.id);
        }}
      />
      <div className="flex max-w-full flex-wrap items-center justify-between gap-2">
        <span className="sr-only">{useLabel('appr-pending')}</span>
        <div role="group" aria-label="Approval queue filter" className="flex flex-wrap items-center gap-1.5">
          {([
            { id: 'all', label: `All (${approvals.length})` },
            { id: 'shell', label: `Shell (${shellApprovalsCount})` },
            { id: 'reviews', label: `Reviews (${reviewApprovalsCount})` },
          ] as const).map((opt) => (
            <Button
              key={opt.id}
              type="button"
              variant={queueFilter === opt.id ? 'outline' : 'ghost'}
              size="xs"
              data-testid={`approvals-filter-${opt.id}`}
              aria-pressed={queueFilter === opt.id}
              onClick={() => setQueueFilter(opt.id)}
              className={queueFilter === opt.id ? 'border-brass/50 text-brass bg-brass/10' : 'text-text-secondary'}
            >
              {opt.label}
            </Button>
          ))}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <div role="group" aria-label="Permission mode" className="flex flex-wrap items-center gap-2">
            <span className="text-[11px] uppercase tracking-[0.15em] text-brass">Mode</span>
            <Segment
              value={permissionMode}
              onChange={(id) => setMode(id as PermissionMode)}
              options={PERMISSION_MODE_OPTIONS}
              size="xs"
            />
          </div>
          <Button variant="ghost" size="xs" onClick={refresh} aria-label="Refresh approvals">
            <Icon.refresh className="size-4 text-text-secondary" />
          </Button>
        </div>
      </div>

      <MasterDetailWorkbench
        storageKey="vox.layout.approvals.v4"
        detailTitle="Approval Policy & Payload"
        detailDescription="Selected approval command payload, capability risk posture, and quick-resolve controls."
        hasActiveDetail={selectedApprovalId !== null}
        defaultMasterPct={60}
        master={masterPane}
        detail={
          <ApprovalsInspectorPane
            selected={selectedApproval}
            permissionMode={permissionMode}
            resolvingId={resolving}
            alwaysAllowChecked={selectedApproval ? !!alwaysAllow[selectedApproval.approval_id] : false}
            diffPreview={selectedApproval ? (diffByApproval[selectedApproval.approval_id] ?? null) : null}
            onInspectDiff={
              selectedApproval ? () => void inspectSelectedDiff(selectedApproval.approval_id) : undefined
            }
            onToggleAlwaysAllow={(checked) => {
              if (!selectedApproval) return;
              setAlwaysAllow((prev) => ({ ...prev, [selectedApproval.approval_id]: checked }));
            }}
            onResolve={(id, outcome, tool) => void resolve(id, outcome, tool)}
          />
        }
      />
    </div>
  );
}
