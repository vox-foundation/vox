import React, { useEffect, useRef, useState } from 'react';
import {
  invokeCmd,
  localModelPull,
  localModelStatus,
  localModelSwap,
  type LocalMensRunEntry,
} from '../../../transport';
import { Glass } from '../../ui/Glass';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import type { Toast } from '../../../types/tauri';

interface MensServeStatus {
  running: boolean;
  port: number | null;
  default_port: number;
}

interface MensServePanelProps {
  pushToast: (item: Toast) => void;
}

/**
 * Start/stop panel for `vox mens serve` — the supervised long-lived child
 * process `CommandCardsView` cannot host (its `execute_command` seam awaits
 * process exit; `serve` never exits — see `crates/vox-gui/src/commands/mens_serve.rs`
 * and `CommandCardsView.tsx`'s doc comment).
 *
 * On mount this only reads status (`mens_serve_status`) — it never starts a
 * server itself. Starting/stopping is exclusively user-driven, via the
 * Start/Stop buttons below. Live reachability (the "online · N models" line)
 * is the same VoxLocal row `BackendAvailability` renders elsewhere, read here
 * from `inference_provider_status` — reusing the one live probe rather than
 * polling `mens_serve_status` for reachability too.
 */
export function MensServePanel({ pushToast }: MensServePanelProps) {
  const [model, setModel] = useState('');
  const [port, setPort] = useState<number | null>(null);
  const [running, setRunning] = useState(false);
  const [busy, setBusy] = useState(false);
  const [reachable, setReachable] = useState<boolean | null>(null);
  const [modelCount, setModelCount] = useState(0);
  const [mensRuns, setMensRuns] = useState<LocalMensRunEntry[]>([]);
  const mountedRef = useRef(true);

  const refreshLocalCatalog = () => {
    void localModelStatus()
      .then((res) => {
        if (!mountedRef.current) return;
        if (Array.isArray(res?.mens_runs)) {
          setMensRuns(res.mens_runs);
        }
        const active = res?.active_model;
        if (active) {
          setModel((prev) => (prev ? prev : active));
        }
      })
      .catch(() => {
        // Optional enrichment when MCP host is available.
      });
  };

  useEffect(() => {
    mountedRef.current = true;
    let cancelled = false;
    invokeCmd<MensServeStatus>('mens_serve_status')
      .then((s) => {
        if (cancelled || !s) return;
        setRunning(s.running);
        setPort(s.port ?? s.default_port);
      })
      .catch((err) => {
        if (!cancelled) {
          pushToast({ tone: 'warn', title: 'mens serve status failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
        }
      });
    refreshLocalCatalog();
    return () => {
      cancelled = true;
      mountedRef.current = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- fetch initial serve status on mount
  }, []);

  useEffect(() => {
    let cancelled = false;
    const poll = () => {
      invokeCmd<{ provider: string; local_reachable: boolean | null; local_models: string[] }[]>(
        'inference_provider_status'
      )
        .then((statuses) => {
          if (cancelled) return;
          const row = Array.isArray(statuses) ? statuses.find((s) => s.provider === 'VoxLocal') : undefined;
          setReachable(row?.local_reachable ?? null);
          setModelCount(row?.local_models.length ?? 0);
        })
        .catch(() => {
          // Best-effort; BackendAvailability elsewhere already surfaces failures.
        });
    };
    poll();
    const id = setInterval(poll, 5000);
    return () => {
      cancelled = true;
      clearInterval(id);
    };
  }, []);

  const start = async () => {
    setBusy(true);
    try {
      const status = await invokeCmd<MensServeStatus>('mens_serve_start', {
        model,
        port: port ?? null,
      });
      setRunning(status.running);
      setPort(status.port ?? status.default_port);
      pushToast({ tone: 'ok', title: 'mens serve started', body: model, cause: 'backend-ok' });
    } catch (err) {
      pushToast({ tone: 'warn', title: 'mens serve start failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setBusy(false);
    }
  };

  const stop = async () => {
    setBusy(true);
    try {
      const status = await invokeCmd<MensServeStatus>('mens_serve_stop');
      setRunning(status.running);
    } catch (err) {
      pushToast({ tone: 'warn', title: 'mens serve stop failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setBusy(false);
    }
  };

  const swap = async () => {
    const target = model.trim();
    if (!target) return;
    setBusy(true);
    try {
      const next = await localModelSwap(target, 'auto');
      setRunning(Boolean(next?.running));
      if (next?.port != null) setPort(next.port);
      pushToast({ tone: 'ok', title: 'Local model swapped', body: target, cause: 'backend-ok' });
    } catch (err) {
      pushToast({ tone: 'warn', title: 'Local swap failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setBusy(false);
    }
  };

  const pull = async (targetOverride?: string) => {
    const target = (targetOverride ?? model).trim();
    if (!target) return;
    setBusy(true);
    try {
      const res = await localModelPull(target);
      pushToast({ tone: 'ok', title: 'Hub pull complete', body: res.local_path || target, cause: 'backend-ok' });
      refreshLocalCatalog();
    } catch (err) {
      pushToast({ tone: 'warn', title: 'Hub pull failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Glass className="p-4 space-y-3">
      <div className="flex items-center justify-between">
        <div className="font-display text-[11px] tracking-[0.2em] uppercase text-text-muted">
          Vox Mens Serve
        </div>
        <div className="flex items-center gap-2">
          <span
            aria-hidden
            className={`size-2 rounded-full ${reachable ? 'bg-(--color-status-pass)' : 'bg-zinc-600'}`}
          />
          <span className="font-mono text-[10px] text-text-muted">
            {reachable ? `online · ${modelCount} models` : running ? 'starting…' : 'offline'}
          </span>
        </div>
      </div>
      <div className="flex flex-wrap items-end gap-2">
        <label className="flex flex-col gap-1 text-[10px] uppercase tracking-widest text-text-muted flex-1 min-w-[12rem]">
          Model
          <input
            aria-label="Model"
            type="text"
            value={model}
            onChange={(e) => setModel(e.target.value)}
            placeholder="/path/to/mens/run/dir"
            className="rounded-lg border border-border-subtle bg-transparent px-2 py-1.5 font-mono text-xs text-text-primary"
          />
        </label>
        <label className="flex flex-col gap-1 text-[10px] uppercase tracking-widest text-text-muted w-24">
          Port
          <input
            aria-label="Port"
            type="number"
            value={port ?? ''}
            onChange={(e) => setPort(e.target.value ? Number(e.target.value) : null)}
            disabled={running}
            className="rounded-lg border border-border-subtle bg-transparent px-2 py-1.5 font-mono text-xs text-text-primary"
          />
        </label>
        {running ? (
          <>
            <button
              type="button"
              onClick={swap}
              disabled={busy || !model.trim()}
              className="rounded-lg border border-border-subtle px-3 py-1.5 text-[10px] uppercase tracking-widest hover:bg-overlay-subtle disabled:opacity-50"
            >
              Swap
            </button>
            <button
              type="button"
              onClick={stop}
              disabled={busy}
              className="rounded-lg border border-border-subtle px-3 py-1.5 text-[10px] uppercase tracking-widest hover:bg-overlay-subtle disabled:opacity-50"
            >
              Stop
            </button>
          </>
        ) : (
          <>
            <button
              type="button"
              onClick={() => void pull()}
              disabled={busy || !model.trim()}
              className="rounded-lg border border-border-subtle px-3 py-1.5 text-[10px] uppercase tracking-widest hover:bg-overlay-subtle disabled:opacity-50"
            >
              Pull
            </button>
            <button
              type="button"
              onClick={start}
              disabled={busy || !model}
              className="rounded-lg border border-border-subtle px-3 py-1.5 text-[10px] uppercase tracking-widest hover:bg-overlay-subtle disabled:opacity-50"
            >
              Start
            </button>
          </>
        )}
      </div>
      {mensRuns.length > 0 && (
        <div className="flex flex-wrap gap-1.5 border-t border-border-subtle pt-2" data-testid="mens-run-readiness-list">
          {mensRuns.slice(0, 6).map((run) => {
            const passed = run.readiness === 'ServeablePassed';
            const hub = run.readiness === 'HubPullablePassed';
            return (
              <button
                key={`${run.run_name}-${run.model_id}`}
                type="button"
                onClick={() => {
                  if (hub) {
                    void pull(run.hub_repo_id ?? run.model_id);
                  } else {
                    setModel(run.run_dir ?? run.run_name);
                  }
                }}
                className="inline-flex items-center gap-1.5 rounded-md border border-border-subtle bg-bg-elevated px-2 py-1 font-mono text-[10px] text-text-secondary hover:text-text-primary"
                title={hub ? 'Pull from Hugging Face Hub' : 'Select run'}
              >
                <span>{run.run_name}</span>
                <span className={passed ? 'text-(--color-status-pass)' : 'text-text-muted'}>
                  {passed ? 'PASSED' : hub ? 'HUB' : run.readiness}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </Glass>
  );
}
