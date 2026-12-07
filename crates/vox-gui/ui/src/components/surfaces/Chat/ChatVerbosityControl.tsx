import React from 'react';
import type { ChatVerbosity } from '../../../hooks/useChatVerbosity';
import { Icon } from '../../ui/Icons';
import { Tooltip } from '../../ui/Tooltip';

const OPTIONS: ReadonlyArray<{
  value: ChatVerbosity;
  label: string;
  hint: string;
  renderGlyph: (cls: string) => React.ReactNode;
}> = [
  {
    value: 'quiet',
    label: 'Quiet',
    hint: 'Traces stay collapsed; only items needing input open',
    renderGlyph: (cls) => <Icon.minus className={cls} aria-hidden="true" />,
  },
  {
    value: 'normal',
    label: 'Normal',
    hint: 'Traces open when a receipt fails or attention is needed',
    renderGlyph: (cls) => <Icon.circleDot className={cls} aria-hidden="true" />,
  },
  {
    value: 'verbose',
    label: 'Verbose',
    hint: 'All turn traces and tool receipts open',
    renderGlyph: (cls) => <Icon.list className={cls} aria-hidden="true" />,
  },
];

/** How much of each turn's trace opens by default (`buildTurnTrace`). */
export function ChatVerbosityControl({
  value,
  onChange,
}: {
  value: ChatVerbosity;
  onChange: (next: ChatVerbosity) => void;
}) {
  return (
    <div
      role="radiogroup"
      aria-label="Trace detail"
      data-testid="chat-verbosity-control"
      className="inline-flex items-center gap-1 rounded-xl border border-border-subtle bg-overlay-subtle/80 p-0.5"
    >
      {OPTIONS.map((o) => {
        const active = value === o.value;
        return (
          <Tooltip key={o.value} content={`${o.label} — ${o.hint}`} side="bottom">
            <button
              type="button"
              role="radio"
              aria-checked={active}
              title={`${o.label} — ${o.hint}`}
              onClick={() => onChange(o.value)}
              className={`relative inline-flex size-7 items-center justify-center rounded-lg border transition ${
                active
                  ? 'border-brass/50 bg-brass/18 text-brass shadow-xs'
                  : 'border-transparent text-text-muted hover:border-border-subtle hover:text-text-primary'
              }`}
            >
              {o.renderGlyph('size-3.5 shrink-0')}
              <span className="sr-only">{o.label}</span>
            </button>
          </Tooltip>
        );
      })}
    </div>
  );
}
