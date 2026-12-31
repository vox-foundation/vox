import { describe, it, expect, vi } from 'vitest';
import { render, screen, fireEvent, within } from '@testing-library/react';
import { TaskDiffDialog } from './TaskDiffDialog';

const DIFF = 'diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1 @@\n-old\n+new\n';

const MULTI_DIFF = [
  'diff --git a/src/alpha.ts b/src/alpha.ts',
  'index 1111111..2222222 100644',
  '--- a/src/alpha.ts',
  '+++ b/src/alpha.ts',
  '@@ -1,2 +1,3 @@',
  ' const keep = true;',
  '-const oldValue = 1;',
  '+const newValue = 2;',
  '+const extra = 3;',
  'diff --git a/src/beta.ts b/src/beta.ts',
  'new file mode 100644',
  'index 0000000..3333333',
  '--- /dev/null',
  '+++ b/src/beta.ts',
  '@@ -0,0 +1,2 @@',
  '+export const b = 1;',
  '+export const c = 2;',
  'diff --git a/docs/old.md b/docs/old.md',
  'deleted file mode 100644',
  'index 4444444..0000000',
  '--- a/docs/old.md',
  '+++ /dev/null',
  '@@ -1,1 +0,0 @@',
  '-removed line',
  '',
].join('\n');

const RAW_FALLBACK_DIFF = '-before\n+after\n+second line\n unchanged\n';

describe('TaskDiffDialog', () => {
  it('shows the pending diff verbatim in a named dialog', () => {
    render(<TaskDiffDialog open loading={false} text={DIFF} onClose={vi.fn()} />);
    expect(screen.getByRole('dialog', { name: 'Pending diff' })).toBeInTheDocument();
    expect(screen.getByTestId('task-diff-text').textContent).toBe(DIFF);
  });

  it('says it is loading while the diff is fetched, without an empty-diff claim', () => {
    render(<TaskDiffDialog open loading text="" onClose={vi.fn()} />);
    expect(screen.getByText('Loading the pending diff…')).toBeInTheDocument();
    expect(screen.queryByText('No pending changes.')).toBeNull();
  });

  it('says so when there is nothing pending', () => {
    render(<TaskDiffDialog open loading={false} text="   " onClose={vi.fn()} />);
    expect(screen.getByText('No pending changes.')).toBeInTheDocument();
    expect(screen.queryByTestId('task-diff-text')).toBeNull();
  });

  it('closes on Escape', () => {
    const onClose = vi.fn();
    render(<TaskDiffDialog open loading={false} text={DIFF} onClose={onClose} />);
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
    expect(onClose).toHaveBeenCalled();
  });

  it('renders nothing when closed', () => {
    render(<TaskDiffDialog open={false} loading={false} text={DIFF} onClose={vi.fn()} />);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('parses multi-file diffs with per-file and total +added/-deleted counts', () => {
    render(<TaskDiffDialog open loading={false} text={MULTI_DIFF} onClose={vi.fn()} />);
    const dialog = screen.getByRole('dialog', { name: 'Pending diff' });

    expect(within(dialog).getByText('3 files')).toBeInTheDocument();
    expect(within(dialog).getByText('+4')).toBeInTheDocument();
    expect(within(dialog).getByText('-2')).toBeInTheDocument();

    const sections = within(dialog).getAllByTestId('task-diff-file');
    expect(sections).toHaveLength(3);

    expect(sections[0]).toHaveAttribute('data-file-path', 'src/alpha.ts');
    expect(within(sections[0]).getByLabelText('2 added, 1 deleted')).toBeInTheDocument();

    expect(sections[1]).toHaveAttribute('data-file-path', 'src/beta.ts');
    expect(within(sections[1]).getByText('new')).toBeInTheDocument();
    expect(within(sections[1]).getByLabelText('2 added, 0 deleted')).toBeInTheDocument();

    expect(sections[2]).toHaveAttribute('data-file-path', 'docs/old.md');
    expect(within(sections[2]).getByText('deleted')).toBeInTheDocument();
    expect(within(sections[2]).getByLabelText('0 added, 1 deleted')).toBeInTheDocument();

    expect(screen.getByTestId('task-diff-text').textContent).toContain('+const newValue = 2;');
  });

  it('filters visible sections with file filter pills and restores all', () => {
    render(<TaskDiffDialog open loading={false} text={MULTI_DIFF} onClose={vi.fn()} />);
    const filterGroup = screen.getByRole('group', { name: 'Filter diff by file' });

    const allPill = within(filterGroup).getByRole('button', { name: /All \(3\)/ });
    const betaPill = within(filterGroup).getByRole('button', { name: /beta\.ts/ });

    expect(allPill).toHaveAttribute('aria-pressed', 'true');
    expect(betaPill).toHaveAttribute('aria-pressed', 'false');

    fireEvent.click(betaPill);

    expect(allPill).toHaveAttribute('aria-pressed', 'false');
    expect(betaPill).toHaveAttribute('aria-pressed', 'true');
    const filtered = screen.getAllByTestId('task-diff-file');
    expect(filtered).toHaveLength(1);
    expect(filtered[0]).toHaveAttribute('data-file-path', 'src/beta.ts');
    expect(screen.getByTestId('task-diff-text').textContent).toContain('+export const b = 1;');
    expect(screen.getByTestId('task-diff-text').textContent).not.toContain('const newValue = 2;');

    fireEvent.click(allPill);
    expect(screen.getAllByTestId('task-diff-file')).toHaveLength(3);
  });

  it('toggles collapse per file and via collapse/expand all', () => {
    render(<TaskDiffDialog open loading={false} text={MULTI_DIFF} onClose={vi.fn()} />);
    const sections = screen.getAllByTestId('task-diff-file');
    const alphaToggle = within(sections[0]).getByRole('button', { name: /src\/alpha\.ts/ });

    expect(alphaToggle).toHaveAttribute('aria-expanded', 'true');
    expect(within(sections[0]).getByTestId('task-diff-file-content')).toBeInTheDocument();

    fireEvent.click(alphaToggle);
    expect(alphaToggle).toHaveAttribute('aria-expanded', 'false');
    expect(within(sections[0]).queryByTestId('task-diff-file-content')).toBeNull();
    expect(within(sections[1]).getByTestId('task-diff-file-content')).toBeInTheDocument();

    fireEvent.click(alphaToggle);
    expect(alphaToggle).toHaveAttribute('aria-expanded', 'true');
    expect(within(sections[0]).getByTestId('task-diff-file-content')).toBeInTheDocument();

    const collapseAll = screen.getByRole('button', { name: 'Collapse all' });
    fireEvent.click(collapseAll);
    expect(screen.queryAllByTestId('task-diff-file-content')).toHaveLength(0);

    const expandAll = screen.getByRole('button', { name: 'Expand all' });
    fireEvent.click(expandAll);
    expect(screen.getAllByTestId('task-diff-file-content')).toHaveLength(3);
  });

  it('falls back cleanly to a single block when raw text lacks diff --git headers', () => {
    render(<TaskDiffDialog open loading={false} text={RAW_FALLBACK_DIFF} onClose={vi.fn()} />);
    expect(screen.queryByRole('group', { name: 'Filter diff by file' })).toBeNull();
    const sections = screen.getAllByTestId('task-diff-file');
    expect(sections).toHaveLength(1);
    expect(within(sections[0]).getByLabelText('2 added, 1 deleted')).toBeInTheDocument();
    expect(screen.getByTestId('task-diff-text').textContent).toBe(RAW_FALLBACK_DIFF);
  });

  it('counts hunk lines starting with +++ or --- as additions and deletions inside hunks', () => {
    const trickyDiff = [
      'diff --git a/note.md b/note.md',
      '--- a/note.md',
      '+++ b/note.md',
      '@@ -1 +1 @@',
      '---old-rule',
      '+++new-rule',
      '',
    ].join('\n');

    render(<TaskDiffDialog open loading={false} text={trickyDiff} onClose={vi.fn()} />);
    const section = screen.getByTestId('task-diff-file');
    expect(within(section).getByLabelText('1 added, 1 deleted')).toBeInTheDocument();
    expect(screen.getByTestId('task-diff-text').textContent).toBe(trickyDiff);
  });

  it('uses distinct full paths on filter pills when two files share a basename', () => {
    const duplicateBasenameDiff = [
      'diff --git a/packages/a/index.ts b/packages/a/index.ts',
      '--- a/packages/a/index.ts',
      '+++ b/packages/a/index.ts',
      '@@ -1 +1 @@',
      '-a',
      '+b',
      'diff --git a/packages/b/index.ts b/packages/b/index.ts',
      '--- a/packages/b/index.ts',
      '+++ b/packages/b/index.ts',
      '@@ -1 +1 @@',
      '-c',
      '+d',
      '',
    ].join('\n');

    render(<TaskDiffDialog open loading={false} text={duplicateBasenameDiff} onClose={vi.fn()} />);
    const filterGroup = screen.getByRole('group', { name: 'Filter diff by file' });
    expect(within(filterGroup).getByRole('button', { name: /packages\/a\/index\.ts/ })).toBeInTheDocument();
    expect(within(filterGroup).getByRole('button', { name: /packages\/b\/index\.ts/ })).toBeInTheDocument();
  });

  it('parses quoted, single-side quoted, backslash-escaped, and renamed headers cleanly', () => {
    const complexDiff = [
      'diff --git a/plain.txt "b/with space.txt"',
      'similarity index 90%',
      'rename from plain.txt',
      'rename to with space.txt',
      '--- a/plain.txt',
      '+++ "b/with space.txt"',
      '@@ -1 +1 @@',
      '-old',
      '+new',
      'diff --git "a/dir\\\\\\"quote.ts" "b/dir\\\\\\"quote.ts"',
      '@@ -1 +1 @@',
      '-x',
      '+y',
      'diff --git a/src/ b/file.ts b/src/ b/file.ts',
      '@@ -1 +1 @@',
      '-1',
      '+2',
      '',
    ].join('\n');

    render(<TaskDiffDialog open loading={false} text={complexDiff} onClose={vi.fn()} />);
    const files = screen.getAllByTestId('task-diff-file');
    expect(files).toHaveLength(3);
    expect(files[0]).toHaveAttribute('data-file-path', 'with space.txt');
    expect(within(files[0]).getByText('renamed')).toBeInTheDocument();
    expect(files[1]).toHaveAttribute('data-file-path', 'dir\\"quote.ts');
    expect(files[2]).toHaveAttribute('data-file-path', 'src/ b/file.ts');
  });
});
