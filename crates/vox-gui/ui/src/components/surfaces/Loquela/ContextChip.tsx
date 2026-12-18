import React, { useState } from 'react';
import { Icon } from '../../ui/Icons';

export interface ChipData {
  id: string;
  kind: 'file' | 'skill' | 'agent' | 'branch' | 'url' | 'image' | 'term';
  label: string;
  meta?: string;
}

const CHIP_ICON_MAP: Record<ChipData['kind'], React.ComponentType<{ className?: string }>> = {
  file: Icon.file,
  skill: Icon.bolt,
  agent: Icon.users,
  branch: Icon.branch,
  url: Icon.link,
  image: Icon.eye,
  term: Icon.terminal,
};

export function ContextChip({
  chip,
  onRemove,
  onEdit,
}: {
  chip: ChipData;
  onRemove: (c: ChipData) => void;
  onEdit?: (c: ChipData, nextLabel: string) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(chip.label);
  const IconCmp = CHIP_ICON_MAP[chip.kind] ?? Icon.file;
  const tone = chip.kind === "file"   ? "border-(--color-status-warn)/25 text-(--color-status-warn) bg-(--color-status-warn)/5"
            : chip.kind === "skill"  ? "border-brass/30 text-brass bg-brass/5"
            : chip.kind === "agent"  ? "border-violet-400/25 text-violet-300 bg-violet-400/5"
            : chip.kind === "branch" ? "border-(--color-status-pass)/25 text-(--color-status-pass) bg-(--color-status-pass)/5"
            : chip.kind === "term"   ? "border-(--color-status-pass)/30 text-(--color-status-pass) bg-(--color-status-pass)/10"
            :                          "border-border-subtle text-text-secondary bg-overlay-subtle";
  const commit = () => {
    const trimmed = draft.trim();
    if (trimmed && trimmed !== chip.label) {
      onEdit?.(chip, trimmed);
    }
    setEditing(false);
  };
  return (
    <span data-testid={`loquela-chip-${chip.kind}`} className={`group inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 font-mono text-[11px] ${tone}`}>
      <IconCmp className="size-3" />
      {editing ? (
        <input
          autoFocus
          data-testid={`loquela-chip-edit-input-${chip.id}`}
          aria-label={`Edit context chip ${chip.label}`}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === 'Enter') commit();
            if (e.key === 'Escape') {
              setDraft(chip.label);
              setEditing(false);
            }
          }}
          className="w-32 rounded border border-brass/40 bg-surface-base/80 px-1 py-0.5 font-mono text-[11px] text-text-primary outline-hidden"
        />
      ) : (
        <button
          type="button"
          data-testid={`loquela-chip-edit-${chip.id}`}
          data-allow-ellipsis="true"
          aria-label={`Edit ${chip.label}`}
          onClick={() => {
            setDraft(chip.label);
            setEditing(true);
          }}
          className="truncate max-w-[180px] text-left hover:underline"
        >
          {chip.label}
        </button>
      )}
      {chip.meta && <span className="text-text-muted">· {chip.meta}</span>}
      <button type="button" aria-label={`Remove ${chip.label}`} onClick={() => onRemove(chip)} className="ml-0.5 opacity-40 hover:opacity-100"><Icon.x className="size-2.5" aria-hidden="true" /></button>
    </span>
  );
}
