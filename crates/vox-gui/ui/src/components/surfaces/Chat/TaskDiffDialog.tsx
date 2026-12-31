import React, { useEffect, useId, useMemo, useState } from 'react';
import { ChevronDown, ChevronRight } from 'lucide-react';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '../../ui/Dialog';

interface TaskDiffDialogProps {
  open: boolean;
  /** True while `get_task_diff` is in flight; never claims "no changes" until it has answered. */
  loading: boolean;
  text: string;
  onClose: () => void;
}

type DiffLineKind = 'meta' | 'hunk' | 'add' | 'del' | 'context';
type DiffFileStatus = 'modified' | 'added' | 'deleted' | 'renamed';

interface DiffLine {
  raw: string;
  kind: DiffLineKind;
}

interface DiffSection {
  id: string;
  path: string;
  status: DiffFileStatus;
  added: number;
  deleted: number;
  lines: DiffLine[];
}

const META_PREFIXES = [
  'diff --git ',
  'index ',
  'old mode ',
  'new mode ',
  'new file mode ',
  'deleted file mode ',
  'similarity index ',
  'dissimilarity index ',
  'rename from ',
  'rename to ',
  'copy from ',
  'copy to ',
  'Binary files ',
  '--- ',
  '+++ ',
];

const LINE_CLASSES: Record<DiffLineKind, string> = {
  meta: 'text-text-muted',
  hunk: 'bg-brass/10 text-brass',
  add: 'bg-(--color-status-pass)/12 text-(--color-status-pass)',
  del: 'bg-(--color-status-fail)/12 text-(--color-status-fail)',
  context: 'text-text-secondary',
};

const STATUS_BADGE: Partial<Record<DiffFileStatus, { label: string; className: string }>> = {
  added: {
    label: 'new',
    className: 'border-(--color-status-pass)/40 bg-(--color-status-pass)/10 text-(--color-status-pass)',
  },
  deleted: {
    label: 'deleted',
    className: 'border-(--color-status-fail)/40 bg-(--color-status-fail)/10 text-(--color-status-fail)',
  },
  renamed: {
    label: 'renamed',
    className: 'border-brass/40 bg-brass/10 text-brass',
  },
};

function stripNewline(line: string): string {
  return line.replace(/\r?\n$/, '');
}

function unescapeCQuoted(value: string): string {
  return value.replace(/\\(.)/g, '$1');
}

function parseGitHeaderToken(input: string, prefix: 'a/' | 'b/'): { path: string; rest: string } | null {
  if (input.startsWith('"')) {
    let i = 1;
    let body = '';
    while (i < input.length) {
      const ch = input[i];
      if (ch === '\\' && i + 1 < input.length) {
        body += input.slice(i, i + 2);
        i += 2;
        continue;
      }
      if (ch === '"') {
        const unescaped = unescapeCQuoted(body);
        if (!unescaped.startsWith(prefix)) return null;
        return { path: unescaped.slice(prefix.length), rest: input.slice(i + 1) };
      }
      body += ch;
      i += 1;
    }
    return null;
  }
  if (!input.startsWith(prefix)) return null;
  return { path: input.slice(prefix.length), rest: '' };
}

function parseGitHeaderPaths(line: string): { oldPath: string; newPath: string } | null {
  const rest = stripNewline(line).slice('diff --git '.length);
  if (rest.startsWith('"')) {
    const first = parseGitHeaderToken(rest, 'a/');
    if (!first || !first.rest.startsWith(' ')) return null;
    const secondRaw = first.rest.slice(1);
    const second = parseGitHeaderToken(secondRaw, 'b/');
    if (!second || second.rest !== '') return null;
    return { oldPath: first.path, newPath: second.path };
  }
  const trailingQuotedIdx = rest.indexOf(' "b/');
  if (trailingQuotedIdx > 0 && rest.startsWith('a/')) {
    const oldPath = rest.slice(2, trailingQuotedIdx);
    const second = parseGitHeaderToken(rest.slice(trailingQuotedIdx + 1), 'b/');
    if (second && second.rest === '') {
      return { oldPath, newPath: second.path };
    }
  }
  if (rest.startsWith('a/')) {
    const body = rest.slice(2);
    // Prefer exact midpoint match for identical paths (handles paths containing " b/").
    const sep = ' b/';
    if (body.length > sep.length && (body.length - sep.length) % 2 === 0) {
      const half = (body.length - sep.length) / 2;
      if (body.slice(half, half + sep.length) === sep) {
        const left = body.slice(0, half);
        const right = body.slice(half + sep.length);
        if (left === right) return { oldPath: left, newPath: right };
      }
    }
    const splitIdx = body.lastIndexOf(sep);
    if (splitIdx > 0) {
      return { oldPath: body.slice(0, splitIdx), newPath: body.slice(splitIdx + sep.length) };
    }
  }
  return null;
}

function isMetaLine(stripped: string): boolean {
  return META_PREFIXES.some((prefix) => stripped.startsWith(prefix));
}

function buildSection(rawLines: string[], index: number, hasHeader: boolean): DiffSection {
  let path = 'Diff output';
  let oldPath: string | null = null;
  let newPath: string | null = null;
  let status: DiffFileStatus = 'modified';

  const hasAnyHunkHeader = rawLines.some((raw) => {
    const s = stripNewline(raw);
    return s.startsWith('@@ ') || s === '@@';
  });

  if (hasHeader && rawLines.length > 0) {
    const parsed = parseGitHeaderPaths(rawLines[0]);
    if (parsed) {
      oldPath = parsed.oldPath;
      newPath = parsed.newPath;
      path = parsed.newPath;
    }
  }

  let inHunk = false;
  let added = 0;
  let deleted = 0;
  const lines: DiffLine[] = [];

  for (const raw of rawLines) {
    const stripped = stripNewline(raw);
    if (!inHunk) {
      if (stripped.startsWith('new file mode ')) {
        status = 'added';
      } else if (stripped.startsWith('deleted file mode ')) {
        status = 'deleted';
        if (oldPath) path = oldPath;
      } else if (stripped.startsWith('rename from ') || stripped.startsWith('rename to ')) {
        status = 'renamed';
      } else if (!hasHeader && stripped.startsWith('+++ ') && path === 'Diff output') {
        const candidate = stripped.slice(4).trim();
        if (candidate && candidate !== '/dev/null') {
          path = candidate.startsWith('b/') ? candidate.slice(2) : candidate;
        }
      } else if (!hasHeader && stripped.startsWith('--- ') && path === 'Diff output') {
        const candidate = stripped.slice(4).trim();
        if (candidate && candidate !== '/dev/null') {
          path = candidate.startsWith('a/') ? candidate.slice(2) : candidate;
        }
      }

      if (stripped.startsWith('@@ ') || stripped === '@@') {
        inHunk = true;
        lines.push({ raw, kind: 'hunk' });
      } else if (isMetaLine(stripped)) {
        lines.push({ raw, kind: 'meta' });
      } else if (!hasAnyHunkHeader && stripped.startsWith('+')) {
        added += 1;
        lines.push({ raw, kind: 'add' });
      } else if (!hasAnyHunkHeader && stripped.startsWith('-')) {
        deleted += 1;
        lines.push({ raw, kind: 'del' });
      } else if (hasAnyHunkHeader) {
        lines.push({ raw, kind: 'meta' });
      } else {
        lines.push({ raw, kind: 'context' });
      }
      continue;
    }

    if (stripped.startsWith('@@ ') || stripped === '@@') {
      lines.push({ raw, kind: 'hunk' });
    } else if (stripped.startsWith('+')) {
      added += 1;
      lines.push({ raw, kind: 'add' });
    } else if (stripped.startsWith('-')) {
      deleted += 1;
      lines.push({ raw, kind: 'del' });
    } else if (stripped.startsWith('\\')) {
      lines.push({ raw, kind: 'meta' });
    } else {
      lines.push({ raw, kind: 'context' });
    }
  }

  if (status === 'deleted' && oldPath && (!newPath || newPath === '/dev/null')) {
    path = oldPath;
  }

  return {
    id: `${index}:${path}`,
    path,
    status,
    added,
    deleted,
    lines,
  };
}

function parseUnifiedDiff(text: string): DiffSection[] {
  const rawLines = text.match(/[^\n]*\n|[^\n]+/g) ?? [];
  if (rawLines.length === 0) return [];

  const chunks: { lines: string[]; hasHeader: boolean }[] = [];
  let current: { lines: string[]; hasHeader: boolean } | null = null;

  for (const raw of rawLines) {
    if (raw.startsWith('diff --git ')) {
      if (current && (current.hasHeader || current.lines.join('').trim() !== '')) {
        chunks.push(current);
      }
      current = { lines: [raw], hasHeader: true };
    } else {
      if (!current) {
        current = { lines: [], hasHeader: false };
      }
      current.lines.push(raw);
    }
  }

  if (current && (current.hasHeader || current.lines.join('').trim() !== '')) {
    chunks.push(current);
  }

  return chunks.map((chunk, idx) => buildSection(chunk.lines, idx, chunk.hasHeader));
}

function baseName(filePath: string): string {
  const parts = filePath.split('/');
  return parts[parts.length - 1] || filePath;
}

function getFilterLabels(sections: DiffSection[]): Map<string, string> {
  const counts = new Map<string, number>();
  for (const section of sections) {
    const name = baseName(section.path);
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  const labels = new Map<string, string>();
  for (const section of sections) {
    const name = baseName(section.path);
    labels.set(section.id, (counts.get(name) ?? 0) > 1 ? section.path : name);
  }
  return labels;
}

/** The `/diff` slash command's result: multi-file unified diff viewer for staged changes. */
export function TaskDiffDialog({ open, loading, text, onClose }: TaskDiffDialogProps) {
  const baseId = useId();
  const hasDiff = text.trim() !== '';
  const sections = useMemo(() => (hasDiff ? parseUnifiedDiff(text) : []), [hasDiff, text]);
  const isMultiFile = sections.length > 1;
  const filterLabels = useMemo(() => getFilterLabels(sections), [sections]);

  const [selectedFileId, setSelectedFileId] = useState<string | null>(null);
  const [collapsedIds, setCollapsedIds] = useState<Set<string>>(() => new Set());

  useEffect(() => {
    setSelectedFileId(null);
    setCollapsedIds(new Set());
  }, [text]);

  const visibleSections = useMemo(() => {
    if (!selectedFileId) return sections;
    return sections.filter((section) => section.id === selectedFileId);
  }, [sections, selectedFileId]);

  const totalAdded = useMemo(() => sections.reduce((sum, s) => sum + s.added, 0), [sections]);
  const totalDeleted = useMemo(() => sections.reduce((sum, s) => sum + s.deleted, 0), [sections]);

  const allVisibleCollapsed =
    visibleSections.length > 0 && visibleSections.every((section) => collapsedIds.has(section.id));

  const toggleSection = (id: string) => {
    setCollapsedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  const toggleAllVisible = () => {
    setCollapsedIds((prev) => {
      const next = new Set(prev);
      if (allVisibleCollapsed) {
        for (const section of visibleSections) next.delete(section.id);
      } else {
        for (const section of visibleSections) next.add(section.id);
      }
      return next;
    });
  };

  const renderSection = (section: DiffSection, attachRootTestId: boolean) => {
    const isCollapsed = collapsedIds.has(section.id);
    const contentId = `${baseId}-section-${section.id}`;
    const badge = STATUS_BADGE[section.status];

    return (
      <section
        key={section.id}
        data-testid="task-diff-file"
        data-file-path={section.path}
        className="overflow-hidden rounded-lg border border-border-subtle bg-bg-base"
      >
        <div className="flex items-center justify-between gap-2 border-b border-border-subtle bg-bg-surface px-2.5 py-1.5">
          <button
            type="button"
            aria-expanded={!isCollapsed}
            aria-controls={isCollapsed ? undefined : contentId}
            onClick={() => toggleSection(section.id)}
            className="flex min-w-0 flex-1 items-center gap-1.5 text-left text-[11px] font-medium text-text-primary transition hover:text-brass focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-brass"
          >
            {isCollapsed ? (
              <ChevronRight className="size-3.5 shrink-0 text-text-muted" aria-hidden="true" />
            ) : (
              <ChevronDown className="size-3.5 shrink-0 text-text-muted" aria-hidden="true" />
            )}
            <span className="truncate font-terminal-mono text-[11px]" title={section.path}>
              {section.path}
            </span>
            {badge ? (
              <span
                className={`shrink-0 rounded border px-1.5 py-0.5 font-terminal-mono text-[11px] leading-none ${badge.className}`}
              >
                {badge.label}
              </span>
            ) : null}
          </button>
          <span
            className="flex shrink-0 items-center gap-1.5 font-terminal-mono text-[11px] tabular-nums"
            aria-label={`${section.added} added, ${section.deleted} deleted`}
          >
            <span className="text-(--color-status-pass)">+{section.added}</span>
            <span className="text-(--color-status-fail)">-{section.deleted}</span>
          </span>
        </div>
        {!isCollapsed ? (
          <div id={contentId} className="overflow-x-auto bg-bg-base">
            <pre
              data-testid={attachRootTestId ? 'task-diff-text' : 'task-diff-file-content'}
              data-terminal-mono="true"
              className="w-max min-w-full py-1.5 font-terminal-mono text-[11px] leading-relaxed"
            >
              {section.lines.map((line, lineIdx) => (
                <span key={lineIdx} className={`block px-3 ${LINE_CLASSES[line.kind]}`}>
                  {line.raw}
                </span>
              ))}
            </pre>
          </div>
        ) : null}
      </section>
    );
  };

  return (
    <Dialog open={open} onOpenChange={(next) => { if (!next) onClose(); }}>
      <DialogContent className="w-[min(92vw,56rem)] max-w-4xl">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <DialogTitle>Pending diff</DialogTitle>
            <DialogDescription>What the agent has staged and not yet committed.</DialogDescription>
          </div>
          {!loading && hasDiff ? (
            <div className="flex items-center gap-2 font-terminal-mono text-[11px] tabular-nums">
              <span className="text-text-muted">
                {sections.length} {sections.length === 1 ? 'file' : 'files'}
              </span>
              <span className="text-(--color-status-pass)">+{totalAdded}</span>
              <span className="text-(--color-status-fail)">-{totalDeleted}</span>
            </div>
          ) : null}
        </div>

        {!loading && isMultiFile ? (
          <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
            <div
              role="group"
              aria-label="Filter diff by file"
              className="flex min-w-0 flex-wrap items-center gap-1.5"
            >
              <button
                type="button"
                aria-pressed={selectedFileId === null}
                onClick={() => setSelectedFileId(null)}
                className={`rounded-full border px-2.5 py-0.5 font-terminal-mono text-[11px] transition ${
                  selectedFileId === null
                    ? 'border-brass/60 bg-brass/15 text-text-primary'
                    : 'border-border-subtle bg-bg-surface text-text-secondary hover:border-brass/40 hover:text-text-primary'
                }`}
              >
                All ({sections.length})
              </button>
              {sections.map((section) => {
                const isSelected = selectedFileId === section.id;
                return (
                  <button
                    key={section.id}
                    type="button"
                    aria-pressed={isSelected}
                    title={section.path}
                    onClick={() => setSelectedFileId(isSelected ? null : section.id)}
                    className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 font-terminal-mono text-[11px] transition ${
                      isSelected
                        ? 'border-brass/60 bg-brass/15 text-text-primary'
                        : 'border-border-subtle bg-bg-surface text-text-secondary hover:border-brass/40 hover:text-text-primary'
                    }`}
                  >
                    <span className="max-w-[14rem] truncate">{filterLabels.get(section.id)}</span>
                    <span className="tabular-nums text-(--color-status-pass)">+{section.added}</span>
                    <span className="tabular-nums text-(--color-status-fail)">-{section.deleted}</span>
                  </button>
                );
              })}
            </div>
            <button
              type="button"
              onClick={toggleAllVisible}
              className="shrink-0 rounded-md border border-border-subtle bg-bg-surface px-2 py-0.5 text-[11px] text-text-secondary transition hover:border-brass/40 hover:text-text-primary"
            >
              {allVisibleCollapsed ? 'Expand all' : 'Collapse all'}
            </button>
          </div>
        ) : null}

        <div className="mt-3 max-h-[60vh] overflow-auto">
          {loading ? (
            <div className="rounded-lg border border-border-subtle bg-bg-base p-3">
              <p className="text-xs text-text-muted">Loading the pending diff…</p>
            </div>
          ) : hasDiff ? (
            visibleSections.length === 1 ? (
              renderSection(visibleSections[0], true)
            ) : (
              <div data-testid="task-diff-text" className="flex flex-col gap-2">
                {visibleSections.map((section) => renderSection(section, false))}
              </div>
            )
          ) : (
            <div className="rounded-lg border border-border-subtle bg-bg-base p-3">
              <p className="text-xs text-text-muted">No pending changes.</p>
            </div>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
