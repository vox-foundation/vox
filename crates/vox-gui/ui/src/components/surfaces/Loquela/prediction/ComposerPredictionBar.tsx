import React from 'react';
import { Icon } from '../../../ui/Icons';
import type { PredictionChip } from './ruleChips';

export interface ComposerPredictionBarProps {
  chips: PredictionChip[];
  nextPrompt: string | null;
  onAcceptChip: (chip: PredictionChip) => void;
  onAcceptNextPrompt: () => void;
  onDismissChips: () => void;
  onDismissNextPrompt: () => void;
}

export function ComposerPredictionBar({
  chips,
  nextPrompt,
  onAcceptChip,
  onAcceptNextPrompt,
  onDismissChips,
  onDismissNextPrompt,
}: ComposerPredictionBarProps) {
  if (chips.length === 0 && !nextPrompt) {
    return null;
  }

  return (
    <div
      data-testid="loquela-prediction-bar"
      className="flex flex-wrap items-center gap-1.5 pb-1.5"
    >
      {chips.map((chip) => {
        const tone =
          chip.kind === 'error'
            ? 'border-(--color-status-warn)/40 bg-(--color-status-warn)/10 text-(--color-status-warn) hover:bg-(--color-status-warn)/18'
            : chip.origin === 'model'
              ? 'border-brass/35 bg-brass/10 text-brass hover:bg-brass/18'
              : 'border-border-subtle bg-overlay-subtle text-text-secondary hover:border-brass/40 hover:text-text-primary';
        return (
          <button
            key={chip.id}
            type="button"
            data-testid={`prediction-chip-${chip.origin}`}
            onClick={() => onAcceptChip(chip)}
            className={`inline-flex h-6 items-center gap-1 rounded-full border px-2.5 text-[11px] font-medium transition ${tone}`}
          >
            {chip.origin === 'model' && <Icon.spark className="size-3 shrink-0" aria-hidden="true" />}
            <span>{chip.label}</span>
          </button>
        );
      })}

      {nextPrompt && (
        <div className="inline-flex max-w-full items-center gap-1 rounded-full border border-(--color-status-info)/35 bg-(--color-status-info)/10 pl-2.5 pr-1">
          <button
            type="button"
            data-testid="prediction-next-prompt-chip"
            onClick={onAcceptNextPrompt}
            className="inline-flex h-6 items-center gap-1.5 text-left text-[11px] font-medium text-(--color-status-info) hover:brightness-110"
          >
            <Icon.spark className="size-3 shrink-0" aria-hidden="true" />
            <span className="truncate max-w-[320px]">{nextPrompt}</span>
          </button>
          <button
            type="button"
            data-testid="prediction-next-prompt-dismiss"
            aria-label="Dismiss suggested next prompt"
            onClick={onDismissNextPrompt}
            className="inline-flex size-4 items-center justify-center rounded-full text-text-muted hover:text-text-primary"
          >
            <Icon.x className="size-2.5" aria-hidden="true" />
          </button>
        </div>
      )}

      {chips.length > 0 && (
        <button
          type="button"
          data-testid="prediction-chips-dismiss"
          aria-label="Dismiss suggested replies"
          onClick={onDismissChips}
          className="inline-flex size-5 items-center justify-center rounded-full text-text-muted hover:bg-overlay-subtle hover:text-text-primary"
        >
          <Icon.x className="size-2.5" aria-hidden="true" />
        </button>
      )}
    </div>
  );
}
