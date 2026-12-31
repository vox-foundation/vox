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
import { vuvText } from '../../../lib/i18n/vuvLabels';
import { APPROVALS_POLL_MS } from '../../../config/constants';
import { useIsEmbeddedSurface } from '../../dashboard/EmbeddedSurfaceContext';
import { useLabel } from '../../../hooks/useLanguage';
import {
  parsePendingApprovals,
  unwrapMcpEnvelope,
} from '../../../lib/mcpToolResult';
import { recordGamifyGuiEvent } from '../../../lib/gamifyGuiEvents';
import {
  consumeOrchestrationDeepLink,
  ORCHESTRATION_DEEP_LINK_EVENT,
  type OrchestrationDeepLinkTarget,
} from '../../../lib/orchestrationDeepLink';
import { voxTransport, getPermissionMode, setPermissionMode as setTransportPermissionMode } from '../../../transport';
import { useProjectTabs } from '../../project-tabs/ProjectTabContext';
import type { Toast } from '../../../types/tauri';
import {
  ApprovalsInspectorPane,
  PERMISSION_MODE_OPTIONS,
  type PendingApproval,
  type PermissionMode,
  formatRequestedAt,
} from './ApprovalsInspectorPane';

interface AllowlistEntry {
  tool: string;
  project_id?: string | null;
  repo_id?: string | null;
}

function asOptionalString(value: unknown): string | undefined {
  if (typeof value === 'string' && value.trim().length > 0) return value;
  if (typeof value === 'number' && Number.isFinite(value)) return String(value);
  return undefined;
}

function parseExtendedPendingApprovals(res: { is_error?: boolean; result?: unknown } | null | undefined): PendingApproval[] {
  const baseRows = parsePendingApprovals({
    tool: 'vox_pending_approvals',
    is_error: !res || !!res.is_error,
    result: res ? res.result : undefined,
  });
  const data = res ? (unwrapMcpEnvelope(res.result) as { approvals?: unknown[] } | null) : null;
  const rawList = Array.isArray(data?.approvals) ? data.approvals : [];
  return baseRows.map((row, idx) => {
    const raw = (rawList[idx] && typeof rawList[idx] === 'object'
      ? rawList[idx]
      : null) as Record<string, unknown> | null;
    if (!raw) return row;
    const extended: PendingApproval = { ...row };
    const projectId = asOptionalString(raw.project_id);
    const repoId = asOptionalString(raw.repository_id);
    const sessionId = asOptionalString(raw.session_id) ?? row.session_id;
    const taskId = asOptionalString(raw.task_id);
    const agentId = asOptionalString(raw.agent_id);
    const argsJson = typeof raw.args_json === 'string' && raw.args_json.trim().length > 0 ? raw.args_json : undefined;
    const diffPreview = typeof raw.diff_preview === 'string' && raw.diff_preview.trim().length > 0 ? raw.diff_preview : undefined;
    if (projectId !== undefined) extended.project_id = projectId;
    if (repoId !== undefined) extended.repository_id = repoId;
    if (sessionId !== undefined) extended.session_id = sessionId;
    if (taskId !== undefined) extended.task_id = taskId;
    if (agentId !== undefined) extended.agent_id = agentId;
    if (argsJson !== undefined) extended.args_json = argsJson;
    if (diffPreview !== undefined) extended.diff_preview = diffPreview;
    return extended;
  });
}

function parseAllowlistEntries(result: unknown): AllowlistEntry[] {
  const data = unwrapMcpEnvelope(result) as {
    repo_id?: unknown;
    project_id?: unknown;
    entries?: unknown[];
    tools?: unknown[];
  } | null;
  if (!data || typeof data !== 'object') return [];
  const defaultRepoId = asOptionalString(data.repo_id) ?? null;
  const defaultProjectId = asOptionalString(data.project_id) ?? null;
  if (Array.isArray(data.entries)) {
    return data.entries
      .filter((item): item is Record<string, unknown> => Boolean(item) && typeof item === 'object')
      .map((item) => {
        const tool = typeof item.tool === 'string' ? item.tool.trim() : '';
        return {
          tool,
          project_id: asOptionalString(item.project_id) ?? defaultProjectId,
          repo_id: asOptionalString(item.repo_id) ?? asOptionalString(item.repository_id) ?? defaultRepoId,
        };
      })
      .filter((entry) => entry.tool.length > 0);
  }
  if (Array.isArray(data.tools)) {
    return data.tools
      .map((item) => {
        if (typeof item === 'string') {
          return { tool: item.trim(), project_id: defaultProjectId, repo_id: defaultRepoId };
        }
        if (item && typeof item === 'object') {
          const rec = item as Record<string, unknown>;
          return {
            tool: typeof rec.tool === 'string' ? rec.tool.trim() : '',
            project_id: asOptionalString(rec.project_id) ?? defaultProjectId,
            repo_id: asOptionalString(rec.repo_id) ?? asOptionalString(rec.repository_id) ?? defaultRepoId,
          };
        }
        return { tool: '', project_id: defaultProjectId, repo_id: defaultRepoId };
      })
      .filter((entry) => entry.tool.length > 0);
  }
  return [];
}

interface ApprovalsViewProps {
  pushToast: (t: Toast) => void;
  gamifyEnabled?: boolean;
}

const PERMISSION_MODE_STORAGE_PREFIX = 'vox.approvals.permission_mode';
const PERMISSION_MODE_PREF_PREFIX = 'gui.approvals.permission_mode';

function permissionStorageKey(projectId?: string | null): string {
  const scope = projectId?.trim();
  return scope ? `${PERMISSION_MODE_STORAGE_PREFIX}.${scope}` : PERMISSION_MODE_STORAGE_PREFIX;
}

function permissionPrefKey(projectId?: string | null): string {
  const scope = projectId?.trim() || 'default';
  return `${PERMISSION_MODE_PREF_PREFIX}.${scope}`;
}

function isKnownMode(value: unknown): value is PermissionMode {
  return value === 'ask' || value === 'accept_edits' || value === 'accept_all' || value === 'plan';
}

function resolveAndApplyInitialPermissionMode(projectId?: string | null): PermissionMode {
  let stored: unknown = null;
  try {
    stored = window.localStorage?.getItem(permissionStorageKey(projectId));
  } catch {
    // localStorage unavailable (e.g. embedded surface) — fall back to the default mode.
  }
  const hasProjectScope = Boolean(projectId?.trim());
  const live = hasProjectScope ? null : getPermissionMode();
  const resolved = isKnownMode(stored) ? stored : isKnownMode(live) ? live : 'ask';
  setTransportPermissionMode(resolved);
  return resolved;
}

export function ApprovalsView({ pushToast, gamifyEnabled = false }: ApprovalsViewProps) {
  const embedded = useIsEmbeddedSurface();
  const { activeProjectId, activeRepoBinding } = useProjectTabs();
  const activeRepoId = activeRepoBinding?.repository_id;
  const [approvals, setApprovals] = useState<PendingApproval[]>([]);
  const [allowlistEntries, setAllowlistEntries] = useState<AllowlistEntry[]>([]);
  const [allowlistLoading, setAllowlistLoading] = useState(false);
  const [allowlistError, setAllowlistError] = useState<string | null>(null);
  const [revokingTool, setRevokingTool] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [resolving, setResolving] = useState<string | null>(null);
  const [permissionMode, setPermissionModeState] = useState<PermissionMode>(() =>
    resolveAndApplyInitialPermissionMode(activeProjectId),
  );
  const [alwaysAllow, setAlwaysAllow] = useState<Record<string, boolean>>({});
  const [queueFilter, setQueueFilter] = useState<'all' | 'shell'>('all');
  const [selectedApprovalId, setSelectedApprovalId] = useState<string | null>(null);
  const queueRegionRef = React.useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const applyDeepLink = (target: OrchestrationDeepLinkTarget | null) => {
      if (!target || target.kind !== 'approval') return;
      setQueueFilter('all');
      setSelectedApprovalId(target.entityId);
    };
    applyDeepLink(consumeOrchestrationDeepLink('approval'));
    const onDeepLink = (ev: Event) => {
      const detail = (ev as CustomEvent<OrchestrationDeepLinkTarget>).detail;
      if (detail?.kind === 'approval') {
        applyDeepLink(consumeOrchestrationDeepLink('approval') ?? detail);
      }
    };
    window.addEventListener(ORCHESTRATION_DEEP_LINK_EVENT, onDeepLink);
    return () => window.removeEventListener(ORCHESTRATION_DEEP_LINK_EVENT, onDeepLink);
  }, []);

  useEffect(() => {
    const localResolved = resolveAndApplyInitialPermissionMode(activeProjectId);
    setPermissionModeState(localResolved);
    let cancelled = false;
    void voxTransport
      .invokeMcpTool('vox_gui_preference_get', { key: permissionPrefKey(activeProjectId) })
      .then((res) => {
        if (cancelled || !res || res.is_error) return;
        const val = unwrapMcpEnvelope(res.result);
        if (isKnownMode(val)) {
          setPermissionModeState(val);
          setTransportPermissionMode(val);
        }
      })
      .catch((err) => {
        // Offline / mock fallback retains project-keyed localStorage value.
        console.warn('ApprovalsView preference get failed:', err);
      });
    return () => {
      cancelled = true;
    };
  }, [activeProjectId]);

  const setMode = useCallback(
    (mode: PermissionMode) => {
      setPermissionModeState(mode);
      setTransportPermissionMode(mode);
      try {
        window.localStorage?.setItem(permissionStorageKey(activeProjectId), mode);
      } catch {
        // best-effort only — backend preference + in-memory mode still apply.
      }
      void voxTransport
        .invokeMcpTool('vox_gui_preference_set', {
          key: permissionPrefKey(activeProjectId),
          value: mode,
        })
        .catch((err) => {
          console.warn('ApprovalsView preference set failed:', err);
        });
    },
    [activeProjectId],
  );

  const refreshAllowlist = useCallback(async () => {
    setAllowlistLoading(true);
    try {
      const res = await voxTransport.invokeMcpTool('vox_list_approval_allowlist', {
        project_id: activeProjectId,
        repo_id: activeRepoId,
      });
      if (!res || res.is_error) {
        setAllowlistError(res?.is_error ? 'Allowlist lookup returned an error.' : null);
        setAllowlistEntries([]);
      } else {
        setAllowlistError(null);
        setAllowlistEntries(parseAllowlistEntries(res.result));
      }
    } catch (err) {
      setAllowlistError(sanitizeErrorForToast(err));
      setAllowlistEntries([]);
    } finally {
      setAllowlistLoading(false);
    }
  }, [activeProjectId, activeRepoId]);

  const refresh = useCallback(async () => {
    try {
      const res = await voxTransport.invokeMcpTool('vox_pending_approvals', {});
      setApprovals(parseExtendedPendingApprovals(res));
    } catch (err) {
      pushToast({ tone: 'warn', title: 'Approvals load failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setLoading(false);
    }
  }, [pushToast]);

  useEffect(() => {
    void refresh();
    void refreshAllowlist();
    if (embedded) return;
    const id = setInterval(() => {
      void refresh();
    }, APPROVALS_POLL_MS);
    return () => clearInterval(id);
  }, [refresh, refreshAllowlist, embedded]);

  const revokeAllowlist = useCallback(
    async (entry: AllowlistEntry) => {
      setRevokingTool(entry.tool);
      try {
        const res = await voxTransport.invokeMcpTool('vox_remove_approval_allowlist_entry', {
          project_id: entry.project_id ?? activeProjectId,
          repo_id: entry.repo_id ?? activeRepoId,
          tool: entry.tool,
        });
        if (!res || res.is_error) {
          pushToast({
            tone: 'warn',
            title: 'Allowlist revoke failed',
            body: `Could not revoke ${entry.tool}`,
            cause: 'backend-error',
          });
        } else {
          pushToast({
            tone: 'ok',
            title: 'Allowlist revoked',
            body: entry.tool,
            cause: 'backend-ok',
          });
          setAllowlistEntries((prev) => prev.filter((item) => item.tool !== entry.tool));
          await refreshAllowlist();
        }
      } catch (err) {
        pushToast({
          tone: 'warn',
          title: 'Allowlist revoke failed',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
      } finally {
        setRevokingTool(null);
      }
    },
    [activeProjectId, activeRepoId, pushToast, refreshAllowlist],
  );

  const resolve = useCallback(
    async (approvalId: string, outcome: 'approved' | 'rejected', tool: string) => {
      setResolving(approvalId);
      try {
        if (outcome === 'approved' && alwaysAllow[approvalId]) {
          const targetApproval = approvals.find((a) => a.approval_id === approvalId);
          try {
            const allowRes = await voxTransport.invokeMcpTool('vox_add_approval_allowlist_entry', {
              project_id: targetApproval?.project_id ?? activeProjectId,
              repo_id: targetApproval?.repository_id ?? activeRepoId,
              tool,
            });
            if (!allowRes || allowRes.is_error) {
              pushToast({ tone: 'warn', title: 'Allowlist not saved', body: tool, cause: 'backend-error' });
            } else {
              await refreshAllowlist();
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
    [pushToast, refresh, refreshAllowlist, gamifyEnabled, alwaysAllow, approvals, activeProjectId, activeRepoId]
  );

  const shellApprovalsCount = approvals.filter((a) => /shell|exec|bash|cmd/i.test(a.tool)).length;
  const displayedApprovals =
    queueFilter === 'shell'
      ? approvals.filter((a) => /shell|exec|bash|cmd/i.test(a.tool))
      : approvals;
  const selectedApproval =
    displayedApprovals.find((a) => a.approval_id === selectedApprovalId) ??
    displayedApprovals[0] ??
    null;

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
        const targetScope = [
          r.project_id ?? activeProjectId,
          r.repository_id ?? activeRepoId,
        ]
          .filter(Boolean)
          .join(' · ');
        const scopeDiffers =
          Boolean(r.project_id && activeProjectId && r.project_id !== activeProjectId) ||
          Boolean(r.repository_id && activeRepoId && r.repository_id !== activeRepoId);
        return (
          <div
            role="group"
            aria-label={`Resolve approval for ${r.tool}`}
            className="flex items-center gap-2"
          >
            <label className="flex items-center gap-1 text-[11px] text-text-muted cursor-pointer select-none">
              <input
                type="checkbox"
                checked={!!alwaysAllow[r.approval_id]}
                onChange={(e) =>
                  setAlwaysAllow((prev) => ({ ...prev, [r.approval_id]: e.target.checked }))
                }
                aria-label={
                  scopeDiffers && targetScope
                    ? `Always allow ${r.tool} in ${targetScope}`
                    : `Always allow ${r.tool} in this repository`
                }
              />
              {scopeDiffers && targetScope ? `Always allow (${targetScope})` : 'Always allow'}
            </label>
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

      <section
        data-testid="approvals-allowlist-panel"
        aria-label="Scoped Allowlist Rules"
        className="rounded-xl border border-brass/35 bg-bg-surface p-3"
      >
        <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
          <span className="font-display text-[11px] tracking-widest text-brass uppercase">
            Scoped Allowlist Rules
          </span>
          <span className="font-mono text-[11px] text-text-muted">
            {[activeProjectId, activeRepoId].filter(Boolean).join(' · ') || 'workspace scope'}
          </span>
        </div>
        {allowlistError && (
          <div
            role="alert"
            className="mb-2 rounded-lg border border-(--color-status-fail)/35 bg-(--color-status-fail)/10 px-2.5 py-1.5 text-[11px] text-(--color-status-fail)"
          >
            {allowlistError}
          </div>
        )}
        {allowlistLoading && allowlistEntries.length === 0 ? (
          <p className="text-[11px] text-text-muted">Loading allowlist rules...</p>
        ) : allowlistEntries.length === 0 ? (
          <p className="text-[11px] text-text-muted">
            No persisted auto-approval rules for this scope.
          </p>
        ) : (
          <ul className="flex flex-col gap-1.5">
            {allowlistEntries.map((entry) => (
              <li
                key={`${entry.project_id ?? ''}:${entry.repo_id ?? ''}:${entry.tool}`}
                className="flex items-center justify-between gap-2 rounded-lg border border-border-subtle bg-bg-elevated px-2.5 py-1.5"
              >
                <div className="min-w-0 flex-1">
                  <div className="truncate font-mono text-[11px] text-text-primary">
                    {entry.tool}
                  </div>
                  {(entry.project_id || entry.repo_id) && (
                    <div className="truncate font-mono text-[11px] text-text-muted">
                      {[entry.project_id, entry.repo_id].filter(Boolean).join(' · ')}
                    </div>
                  )}
                </div>
                <Button
                  type="button"
                  variant="outline"
                  size="xs"
                  disabled={revokingTool === entry.tool}
                  aria-label={`Revoke allowlist rule for ${entry.tool}`}
                  onClick={() => void revokeAllowlist(entry)}
                  className="shrink-0 border-(--color-status-fail)/30 text-(--color-status-fail) hover:bg-(--color-status-fail)/10"
                >
                  Revoke
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );

  return (
    <div className="flex h-full min-h-0 w-full min-w-0 flex-1 flex-col gap-4 p-4">
      <ApprovalsVuvDeck
        domain_tag={vuvText('vuv_approvals_domain_tag', 'REVIEW · APPROVALS')}
        title={vuvText('vuv_approvals_title', 'Pre-Execution Approval Ledger & Security Gate')}
        subtitle={vuvText('vuv_approvals_subtitle', 'Inspect parked tool executions, permission policies, and capability gates.')}
        wax_seal={approvals.length > 0 ? 'GATE PENDING' : 'GATE SECURED'}
        parked_label={vuvText('vuv_approvals_parked_label', 'Parked')}
        parked_purpose={vuvText('vuv_approvals_parked_purpose', 'Pending HITL tool calls awaiting approval decision')}
        parked_hint={vuvText('vuv_approvals_parked_hint', 'Click to show all parked approvals')}
        parked_value={`${approvals.length}`}
        parked_ratio={
          approvals.length === 0
            ? 0
            : queueFilter === 'shell'
              ? shellApprovalsCount / approvals.length
              : displayedApprovals.length / approvals.length
        }
        parked_tone={approvals.length > 0 ? 'crimson' : 'emerald'}
        shell_label={vuvText('vuv_approvals_shell_label', 'Shell')}
        shell_purpose={vuvText('vuv_approvals_shell_purpose', 'Pending terminal/shell invocations')}
        shell_value={`${shellApprovalsCount} Shell`}
        shell_ratio={approvals.length > 0 ? shellApprovalsCount / approvals.length : 0}
        shell_tone={shellApprovalsCount > 0 ? 'gold' : 'emerald'}
        shell_hint={
          queueFilter === 'shell'
            ? 'Click to show all parked approvals'
            : 'Click to filter queue to shell/exec approvals'
        }
        shell_active={queueFilter === 'shell'}
        mode_label={vuvText('vuv_common_mode', 'MODE')}
        mode_purpose={vuvText('vuv_approvals_mode_purpose', 'Active permission gate security posture')}
        mode_hint={vuvText('vuv_approvals_mode_hint', 'Click to cycle active permission gate mode')}
        mode_value={permissionMode.toUpperCase().slice(0, 6)}
        mode_ratio={loading ? 0 : (modeIndex + 1) / PERMISSION_MODE_OPTIONS.length}
        mode_active={permissionMode !== 'ask'}
        cli_aria_label={vuvText('vuv_approvals_cli_aria_label', 'Approvals gate CLI command')}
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
      <div className="flex max-w-full flex-wrap items-center justify-end gap-2">
        <span className="sr-only">{useLabel('appr-pending')}</span>
        <div role="group" aria-label="Permission mode" className="flex flex-wrap items-center gap-2">
          <span className="text-[11px] uppercase tracking-[0.15em] text-brass">Mode</span>
          <Segment
            value={permissionMode}
            onChange={(id) => setMode(id as PermissionMode)}
            options={PERMISSION_MODE_OPTIONS}
            size="xs"
          />
        </div>
        <Button
          variant="ghost"
          size="xs"
          onClick={() => {
            void refresh();
            void refreshAllowlist();
          }}
          aria-label="Refresh approvals"
        >
          <Icon.refresh className="size-4 text-text-secondary" />
        </Button>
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
