import React, { useState } from 'react';
import { Button } from '../../ui/Button';
import { VoxSelect } from '../../ui/Select';

export interface TaskComposerRepoOption {
  value: string;
  label: string;
}

interface TaskComposerProps {
  onSubmit: (text: string) => void;
  busy?: boolean;
  repoOptions?: TaskComposerRepoOption[];
  selectedRepoId?: string;
  onSelectedRepoIdChange?: (value: string) => void;
  dispatchMode?: 'backlog' | 'run_now';
  onToggleDispatchMode?: () => void;
}

export function TaskComposer({
  onSubmit,
  busy = false,
  repoOptions = [],
  selectedRepoId = '',
  onSelectedRepoIdChange,
  dispatchMode,
  onToggleDispatchMode,
}: TaskComposerProps) {
  const [text, setText] = useState('');

  const handleSubmit = (e?: React.FormEvent) => {
    e?.preventDefault();
    const trimmed = text.trim();
    if (!trimmed) return;
    onSubmit(trimmed);
    setText('');
  };

  const showControls =
    (repoOptions.length > 0 && onSelectedRepoIdChange) ||
    (dispatchMode !== undefined && onToggleDispatchMode);

  return (
    <div className="flex flex-col gap-2">
      <form
        onSubmit={handleSubmit}
        className="flex items-center gap-3 rounded-xl border border-border-subtle bg-bg-elevated px-3 py-2"
      >
        <textarea
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Add a task…"
          aria-label="Add a task"
          rows={1}
          className="min-h-[28px] flex-1 resize-none bg-transparent py-1 text-[13px] text-text-primary outline-hidden placeholder:text-text-muted"
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey) {
              e.preventDefault();
              handleSubmit();
            }
          }}
        />
        <Button
          type="button"
          variant="primary"
          size="sm"
          onClick={() => handleSubmit()}
          disabled={busy || !text.trim()}
        >
          Add
        </Button>
      </form>
      {showControls && (
        <div className="flex flex-wrap items-center gap-2">
          {repoOptions.length > 0 && onSelectedRepoIdChange && (
            <div className="flex items-center gap-1.5">
              <span className="font-mono text-[11px] text-text-muted">Target repo:</span>
              <VoxSelect
                size="xs"
                aria-label="Composer target repository"
                data-testid="tasks-composer-repo-select"
                value={selectedRepoId}
                onValueChange={onSelectedRepoIdChange}
                options={[{ value: '', label: 'Unscoped' }, ...repoOptions]}
                className="w-40 border-border-subtle bg-bg-elevated text-[11px] text-text-primary"
              />
            </div>
          )}
          {dispatchMode !== undefined && onToggleDispatchMode && (
            <button
              type="button"
              data-testid="tasks-dispatch-mode-toggle"
              aria-pressed={dispatchMode === 'run_now'}
              onClick={onToggleDispatchMode}
              className={`rounded-full border px-2.5 py-0.5 font-mono text-[11px] transition-colors ${
                dispatchMode === 'run_now'
                  ? 'border-brass/40 bg-brass/10 text-brass'
                  : 'border-border-subtle bg-overlay-subtle text-text-muted hover:text-text-secondary'
              }`}
            >
              New: {dispatchMode === 'run_now' ? 'Run Now' : 'Backlog'}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
