import React, { useRef, useState } from 'react';
import { Glass } from '../../ui/Glass';
import { VoxSelect } from '../../ui/Select';
import { cn } from '../../../lib/cn';
import type { DomainCountEntry, StatusMixCounts } from './explorerModel';

export interface ExplorerRailProps {
  domains: readonly DomainCountEntry[];
  allMix: StatusMixCounts;
  selected: string | null;
  onSelect: (domainId: string | null) => void;
  narrow?: boolean;
}

interface RailItem {
  id: string | null;
  label: string;
  mix: StatusMixCounts;
}

function StatusMixBar({ mix }: { mix: StatusMixCounts }) {
  const total = mix.total;
  if (total <= 0) {
    return <div aria-hidden="true" className="h-1 w-full rounded-full bg-overlay-subtle" />;
  }
  const pct = (n: number) => `${(n / total) * 100}%`;
  return (
    <div aria-hidden="true" className="flex h-1 w-full overflow-hidden rounded-full bg-overlay-subtle">
      {mix.dedicated > 0 && (
        <span className="h-full bg-(--color-status-pass)" style={{ width: pct(mix.dedicated) }} />
      )}
      {mix.generic_form > 0 && (
        <span className="h-full bg-(--color-status-info)" style={{ width: pct(mix.generic_form) }} />
      )}
      {mix.cli_only > 0 && (
        <span className="h-full bg-(--color-text-secondary)" style={{ width: pct(mix.cli_only) }} />
      )}
      {mix.mcp_only > 0 && (
        <span className="h-full bg-(--color-status-warn)" style={{ width: pct(mix.mcp_only) }} />
      )}
    </div>
  );
}

export function ExplorerRail({
  domains,
  allMix,
  selected,
  onSelect,
  narrow = false,
}: ExplorerRailProps) {
  const items: RailItem[] = [
    { id: null, label: 'All domains', mix: allMix },
    ...domains.map((d) => ({ id: d.id, label: d.label, mix: d.mix })),
  ];

  const selectedIdx = Math.max(
    0,
    items.findIndex((item) => item.id === selected),
  );
  const [focusedIdx, setFocusedIdx] = useState<number>(selectedIdx);
  const btnRefs = useRef<(HTMLButtonElement | null)[]>([]);

  if (narrow) {
    return (
      <VoxSelect
        aria-label="Domain"
        value={selected ?? ''}
        onValueChange={(v) => onSelect(v === '' ? null : v)}
        options={items.map((item) => ({
          value: item.id ?? '',
          label: `${item.label} (${item.mix.total})`,
        }))}
        className="h-9 w-full rounded-lg border-border-subtle bg-bg-surface px-3 text-[13px] text-text-primary"
      />
    );
  }

  const moveFocus = (nextIdx: number) => {
    const clamped = Math.max(0, Math.min(items.length - 1, nextIdx));
    setFocusedIdx(clamped);
    btnRefs.current[clamped]?.focus();
  };

  return (
    <Glass
      inset={false}
      className="vox-recessed-console-frame w-[228px] shrink-0 rounded-[14px] p-2 max-h-[calc(100vh-250px)] overflow-y-auto custom-scrollbar"
    >
      <nav aria-label="Domains" className="space-y-1">
        {items.map((item, idx) => {
          const isSelected = item.id === selected;
          const isZero = item.mix.total === 0;
          const activeTabStop = Math.min(focusedIdx, items.length - 1) === idx;
          const srText = `${item.label}, ${item.mix.total} ${
            item.mix.total === 1 ? 'capability' : 'capabilities'
          }: ${item.mix.generic_form} Generic form, ${item.mix.dedicated} Dedicated surface, ${
            item.mix.cli_only
          } CLI-only, ${item.mix.mcp_only} MCP-only / orphan`;

          return (
            <button
              key={item.id ?? '__all__'}
              ref={(el) => {
                btnRefs.current[idx] = el;
              }}
              type="button"
              tabIndex={activeTabStop ? 0 : -1}
              aria-current={isSelected ? 'true' : undefined}
              title={item.label}
              onClick={() => {
                setFocusedIdx(idx);
                onSelect(item.id);
              }}
              onKeyDown={(e) => {
                if (e.key === 'ArrowDown') {
                  e.preventDefault();
                  moveFocus(idx + 1);
                } else if (e.key === 'ArrowUp') {
                  e.preventDefault();
                  moveFocus(idx - 1);
                } else if (e.key === 'Home') {
                  e.preventDefault();
                  moveFocus(0);
                } else if (e.key === 'End') {
                  e.preventDefault();
                  moveFocus(items.length - 1);
                }
              }}
              className={cn(
                'flex h-9 w-full flex-col justify-center gap-0.5 rounded-lg px-2.5 text-left transition-colors',
                isSelected
                  ? 'border border-border-strong bg-bg-elevated text-text-primary'
                  : isZero
                    ? 'text-text-muted hover:bg-overlay-subtle'
                    : 'text-text-primary hover:bg-overlay-subtle',
              )}
            >
              <span className="sr-only">{srText}</span>
              <span aria-hidden="true" className="flex w-full items-center justify-between gap-1.5">
                <span className="truncate font-display text-[11px] font-bold tracking-[0.04em]">{item.label}</span>
                <span className={cn('shrink-0 font-sans text-[11px] font-bold tabular-nums', isSelected ? 'vox-roman-accent' : 'text-text-muted')}>
                  {item.mix.total}
                </span>
              </span>
              <StatusMixBar mix={item.mix} />
            </button>
          );
        })}
      </nav>
    </Glass>
  );
}
