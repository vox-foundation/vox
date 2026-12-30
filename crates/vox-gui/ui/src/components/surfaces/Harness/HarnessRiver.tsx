import React, { useEffect, useMemo, useState } from 'react';
import { FREE_POOL_RECEIPT_EVENT, type PostureReceipt } from '../../../lib/freePoolRisk';
import { TASK_LEDGER_DELTA_EVENT, type TaskLedgerDeltaEventDetail } from '../../../lib/taskLedgerSync';
import { VoxSelect, type VoxSelectOption } from '../../ui/Select';

const RIVER_FILTER_OPTIONS: readonly VoxSelectOption[] = [
  { value: 'all', label: 'All' },
  { value: 'tool', label: 'Tools' },
  { value: 'token', label: 'Tokens' },
  { value: 'free-pool', label: 'Free pool' },
  { value: 'risk', label: 'Risk' },
  { value: 'child', label: 'Children' },
  { value: 'task', label: 'Tasks' },
  { value: 'receipt', label: 'Receipts' },
];

export type RiverEvent = {
  id: string;
  tsMs: number;
  kind: 'tool' | 'token' | 'free-pool' | 'risk' | 'child' | 'receipt' | 'task';
  label: string;
  payload?: unknown;
  childId?: string;
};

export interface HarnessRiverProps {
  seedEvents?: RiverEvent[];
}

/**
 * Live observability river (v12.0 RIV-*). Replaces static HarnessRedirect empty state.
 */
export function HarnessRiver({ seedEvents = [] }: HarnessRiverProps) {
  const [events, setEvents] = useState<RiverEvent[]>(seedEvents);
  const [filter, setFilter] = useState<string>('all');
  const [selected, setSelected] = useState<RiverEvent | null>(null);
  const [loadState, setLoadState] = useState<'loading' | 'ready' | 'error'>('loading');

  useEffect(() => {
    setLoadState('ready');
    const onNeedsYouFocus = (ev: Event) => {
      const detail = (ev as CustomEvent<{ kind?: string; feedbackId?: string }>).detail;
      if (!detail?.feedbackId) return;
      setEvents((prev) =>
        [
          {
            id: `needs-you-${detail.feedbackId}-${Date.now()}`,
            tsMs: Date.now(),
            kind: 'child' as const,
            label: `Needs You → ${detail.feedbackId}`,
            payload: detail,
            childId: detail.feedbackId,
          },
          ...prev,
        ].slice(0, 200),
      );
      setFilter('child');
    };
    const onReceipt = (ev: Event) => {
      const detail = (ev as CustomEvent<PostureReceipt>).detail;
      if (!detail) return;
      setEvents((prev) => [
        {
          id: `receipt-${detail.tsMs}`,
          tsMs: detail.tsMs,
          kind: (detail.kind === 'risk' ? 'risk' : 'free-pool') as RiverEvent['kind'],
          label: `${detail.kind}: ${detail.from} → ${detail.to}`,
          payload: detail,
        },
        ...prev,
      ].slice(0, 200));
    };
    const onLedger = (ev: Event) => {
      const detail = (ev as CustomEvent<TaskLedgerDeltaEventDetail>).detail;
      if (!detail?.entry) return;
      setEvents((prev) => [
        {
          id: `task-${detail.entry!.rev}`,
          tsMs: detail.entry!.tsMs,
          kind: 'task' as const,
          label: detail.entry!.summary,
          payload: detail.entry,
        },
        ...prev,
      ].slice(0, 200));
    };
    window.addEventListener(FREE_POOL_RECEIPT_EVENT, onReceipt as EventListener);
    window.addEventListener(TASK_LEDGER_DELTA_EVENT, onLedger as EventListener);
    window.addEventListener('vox:harness-river-focus', onNeedsYouFocus as EventListener);
    return () => {
      window.removeEventListener(FREE_POOL_RECEIPT_EVENT, onReceipt as EventListener);
      window.removeEventListener(TASK_LEDGER_DELTA_EVENT, onLedger as EventListener);
      window.removeEventListener('vox:harness-river-focus', onNeedsYouFocus as EventListener);
    };
  }, []);

  const filtered = useMemo(() => {
    if (filter === 'all') return events;
    return events.filter((e) => e.kind === filter || e.childId === filter);
  }, [events, filter]);

  if (loadState === 'loading') {
    return (
      <div data-testid="harness-river" aria-busy="true" className="p-3 text-[12px] text-text-muted">
        Loading river…
      </div>
    );
  }

  if (loadState === 'error') {
    return (
      <div data-testid="harness-river" className="p-3 text-[12px] text-(--color-status-fail)">
        River unavailable. Retry from Harness Health.
      </div>
    );
  }

  return (
    <section data-testid="harness-river" aria-label="Harness river" className="flex h-full min-h-0 flex-col gap-2 p-2">
      <header className="flex flex-wrap items-center gap-2">
        <h2 className="text-[12px] font-semibold text-text-primary">Observability river</h2>
        <VoxSelect
          data-testid="harness-river-filter"
          size="xs"
          className="h-6 w-auto min-w-[6.5rem] border-border-subtle bg-transparent px-1.5 text-[11px]"
          value={filter}
          onValueChange={setFilter}
          aria-label="Filter river"
          options={RIVER_FILTER_OPTIONS}
        />
      </header>

      {filtered.length === 0 ? (
        <p data-testid="harness-river-empty" className="text-[12px] text-text-muted">
          No events yet. Tool calls, free-pool choices, risk dial changes, and child lifecycle will appear here.
        </p>
      ) : (
        <ul data-testid="harness-river-list" className="min-h-0 flex-1 overflow-auto">
          {filtered.map((e) => (
            <li key={e.id}>
              <button
                type="button"
                data-testid={`harness-river-row-${e.id}`}
                className="flex w-full items-center justify-between gap-2 border-b border-border-subtle px-1 py-1 text-left text-[11px] hover:bg-overlay-subtle"
                onClick={() => setSelected(e)}
              >
                <span className="font-mono text-text-muted">{e.kind}</span>
                <span className="flex-1 truncate text-text-secondary">{e.label}</span>
              </button>
            </li>
          ))}
        </ul>
      )}

      {selected ? (
        <pre
          data-testid="harness-river-payload"
          className="max-h-40 overflow-auto rounded border border-border-subtle p-2 font-mono text-[10px] text-text-muted"
        >
          {JSON.stringify(selected.payload ?? selected, null, 2)}
        </pre>
      ) : null}
    </section>
  );
}
