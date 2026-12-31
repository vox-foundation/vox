import React from 'react';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PromptEnvelopeInspectorModal } from './PromptEnvelopeInspectorModal';

const mockGetSessionContextPins = vi.fn();
const mockSetSessionContextPins = vi.fn();
const mockInvokeMcpTool = vi.fn();

const mockPreview = vi.fn();
const mockCompactionGet = vi.fn();
const mockCompactionSet = vi.fn();
const mockCompactNow = vi.fn();
const mockOverlayGet = vi.fn();
const mockOverlaySet = vi.fn();
const mockExcludedGet = vi.fn();
const mockExcludedSet = vi.fn();
const mockUpdateFact = vi.fn();

vi.mock('../../../transport', () => ({
  getSessionContextPins: (...args: unknown[]) => mockGetSessionContextPins(...args),
  setSessionContextPins: (...args: unknown[]) => mockSetSessionContextPins(...args),
  voxTransport: {
    invokeMcpTool: (...args: unknown[]) => mockInvokeMcpTool(...args),
  },
}));

vi.mock('../../../transport/promptEnvelopeRpc', () => ({
  previewChatContextEnvelope: (...args: unknown[]) => mockPreview(...args),
  getChatCompactionSummary: (...args: unknown[]) => mockCompactionGet(...args),
  setChatCompactionSummary: (...args: unknown[]) => mockCompactionSet(...args),
  compactChatNow: (...args: unknown[]) => mockCompactNow(...args),
  getSessionPromptOverlay: (...args: unknown[]) => mockOverlayGet(...args),
  setSessionPromptOverlay: (...args: unknown[]) => mockOverlaySet(...args),
  getExcludedFacts: (...args: unknown[]) => mockExcludedGet(...args),
  setExcludedFacts: (...args: unknown[]) => mockExcludedSet(...args),
  updateContextMemoryFact: (...args: unknown[]) => mockUpdateFact(...args),
}));

const SAMPLE_PREVIEW = {
  session_id: 'sess-1',
  total_tokens: 1200,
  total_chars: 4800,
  sections: [
    { key: 'system_rider', tokens: 200, chars: 800, content: 'System rider text' },
    { key: 'scoped_instructions', tokens: 100, chars: 400, content: 'Project rules' },
    { key: 'active_skills', tokens: 150, chars: 600, content: 'Skill alpha' },
    { key: 'pinned_context', tokens: 50, chars: 200, content: 'README.md' },
    { key: 'task_ledger_delta', tokens: 80, chars: 320, content: 'Task delta' },
    {
      key: 'memory_and_kb_facts',
      tokens: 120,
      chars: 480,
      content: 'Fact preview',
      facts: [{ id: 'fact-1', label: 'Build rule', source: 'memory', content: 'Use cargo nextest' }],
    },
    { key: 'compaction_summary', tokens: 200, chars: 800, content: 'Rolling summary' },
    { key: 'message_window', tokens: 300, chars: 1200, content: 'Recent messages' },
  ],
};

const SAMPLE_CAPSULE = {
  project_id: 'proj-alpha',
  slug: 'alpha',
  display_name: 'Alpha',
  priority_tier: 'foreground_interactive',
  repo_bindings: [{ repository_id: 'vox', root_path: '/repo', access_mode: 'workspace_isolated', integration_bookmark: 'main' }],
  scoped_instructions: 'Initial scoped instructions',
  pinned_kb_shards: [],
  protected_bookmarks: ['main'],
  created_at_ms: 1700000000000,
};

describe('PromptEnvelopeInspectorModal (PROMPT-OBS-02..06)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockPreview.mockResolvedValue(SAMPLE_PREVIEW);
    mockCompactionGet.mockResolvedValue({ session_id: 'sess-1', summary_text: 'Initial summary' });
    mockCompactionSet.mockImplementation(async (params: { summaryText?: string; reset?: boolean }) => ({
      session_id: 'sess-1',
      summary_text: params.reset ? '' : params.summaryText ?? '',
    }));
    mockCompactNow.mockResolvedValue({ session_id: 'sess-1', compact_message_index: 4 });
    mockOverlayGet.mockResolvedValue('Initial overlay');
    mockOverlaySet.mockResolvedValue(undefined);
    mockExcludedGet.mockResolvedValue([]);
    mockExcludedSet.mockResolvedValue(undefined);
    mockGetSessionContextPins.mockResolvedValue([{ id: 'p-1', label: 'docs/spec.md', value: 'docs/spec.md' }]);
    mockSetSessionContextPins.mockImplementation(async (_sid: string, pins: unknown[]) => pins);
    mockInvokeMcpTool.mockImplementation(async (tool: string) => {
      if (tool === 'vox_project_capsule_get') return { is_error: false, result: { success: true, data: SAMPLE_CAPSULE } };
      if (tool === 'vox_project_capsule_upsert') return { is_error: false, result: { success: true, data: SAMPLE_CAPSULE } };
      return { is_error: false, result: { success: true, data: {} } };
    });
  });

  it('renders all 8 envelope sections with token/char counts and closes on Escape', async () => {
    const onClose = vi.fn();
    render(<PromptEnvelopeInspectorModal open onClose={onClose} sessionId="sess-1" />);

    expect(await screen.findByTestId('prompt-envelope-inspector-modal')).toHaveAttribute('role', 'dialog');
    for (const key of [
      'system_rider',
      'scoped_instructions',
      'active_skills',
      'pinned_context',
      'task_ledger_delta',
      'memory_and_kb_facts',
      'compaction_summary',
      'message_window',
    ]) {
      expect(await screen.findByTestId(`envelope-section-${key}`)).toBeInTheDocument();
    }
    expect(screen.getByTestId('envelope-section-system_rider')).toHaveTextContent('200 tok');
    expect(screen.getByTestId('envelope-capsule-readonly-note')).toBeInTheDocument();

    fireEvent.keyDown(window, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('supports compaction save, reset, compact now, and overlay save', async () => {
    const onSaved = vi.fn();
    render(<PromptEnvelopeInspectorModal open onClose={vi.fn()} sessionId="sess-1" onSaved={onSaved} />);

    const compactionArea = await screen.findByTestId('envelope-compaction-textarea');
    await waitFor(() => expect(compactionArea).toHaveValue('Initial summary'));

    fireEvent.change(compactionArea, { target: { value: 'Updated summary' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save Summary' }));
    await waitFor(() =>
      expect(mockCompactionSet).toHaveBeenCalledWith(
        expect.objectContaining({ sessionId: 'sess-1', summaryText: 'Updated summary', reset: false }),
      ),
    );
    expect(await screen.findByTestId('envelope-status-banner')).toHaveTextContent('Compaction summary saved.');

    fireEvent.click(screen.getByRole('button', { name: 'Reset' }));
    await waitFor(() =>
      expect(mockCompactionSet).toHaveBeenCalledWith(
        expect.objectContaining({ sessionId: 'sess-1', reset: true }),
      ),
    );
    await waitFor(() => expect(compactionArea).toHaveValue(''));

    fireEvent.click(screen.getByRole('button', { name: 'Compact Now' }));
    await waitFor(() =>
      expect(mockCompactNow).toHaveBeenCalledWith(expect.objectContaining({ sessionId: 'sess-1' })),
    );

    const overlayArea = screen.getByTestId('envelope-overlay-textarea');
    fireEvent.change(overlayArea, { target: { value: 'Be concise.' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save Overlay' }));
    await waitFor(() => expect(mockOverlaySet).toHaveBeenCalledWith('sess-1', 'Be concise.', null));
    expect(onSaved).toHaveBeenCalled();
  });

  it('supports fact pin, exclude/include toggle, and pin add/remove', async () => {
    render(<PromptEnvelopeInspectorModal open onClose={vi.fn()} sessionId="sess-1" />);

    const factRow = await screen.findByTestId('envelope-fact-fact-1');
    fireEvent.click(within(factRow).getByRole('button', { name: 'Exclude' }));
    await waitFor(() => expect(mockExcludedSet).toHaveBeenCalledWith('sess-1', ['fact-1'], null));
    expect(await within(factRow).findByRole('button', { name: 'Include' })).toBeInTheDocument();

    fireEvent.click(within(factRow).getByRole('button', { name: 'Include' }));
    await waitFor(() => expect(mockExcludedSet).toHaveBeenCalledWith('sess-1', [], null));

    fireEvent.click(within(factRow).getByRole('button', { name: 'Pin' }));
    await waitFor(() =>
      expect(mockSetSessionContextPins).toHaveBeenCalledWith(
        'sess-1',
        expect.arrayContaining([expect.objectContaining({ id: 'fact:fact-1', label: 'Build rule' })]),
      ),
    );

    fireEvent.change(screen.getByLabelText('New context pin label'), { target: { value: 'notes.md' } });
    fireEvent.click(screen.getByRole('button', { name: 'Add Pin' }));
    await waitFor(() =>
      expect(mockSetSessionContextPins).toHaveBeenCalledWith(
        'sess-1',
        expect.arrayContaining([expect.objectContaining({ label: 'notes.md' })]),
      ),
    );
  });

  it('loads and saves project scoped_instructions when projectId is present', async () => {
    render(<PromptEnvelopeInspectorModal open onClose={vi.fn()} sessionId="sess-1" projectId="proj-alpha" />);

    const editor = await screen.findByTestId('envelope-scoped-instructions-textarea');
    await waitFor(() => expect(editor).toHaveValue('Initial scoped instructions'));

    fireEvent.change(editor, { target: { value: 'Updated scoped instructions' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save Scoped Instructions' }));
    await waitFor(() =>
      expect(mockInvokeMcpTool).toHaveBeenCalledWith(
        'vox_project_capsule_upsert',
        expect.objectContaining({
          project_id: 'proj-alpha',
          scoped_instructions: 'Updated scoped instructions',
        }),
      ),
    );
  });

  it('surfaces RPC errors honestly instead of swallowing them', async () => {
    mockPreview.mockRejectedValueOnce(new Error('envelope backend down'));
    render(<PromptEnvelopeInspectorModal open onClose={vi.fn()} sessionId="sess-1" />);

    expect(await screen.findByTestId('envelope-error-banner')).toHaveTextContent('envelope backend down');
  });

  it('guards against stale responses when sessionId changes mid-flight', async () => {
    let resolveFirst!: (val: typeof SAMPLE_PREVIEW) => void;
    const firstPromise = new Promise<typeof SAMPLE_PREVIEW>((resolve) => {
      resolveFirst = resolve;
    });
    const secondPreview = {
      ...SAMPLE_PREVIEW,
      session_id: 'sess-2',
      sections: [
        { key: 'system_rider', tokens: 999, chars: 3996, content: 'Fresh sess-2 rider' },
      ],
    };

    mockPreview.mockImplementation((params: { sessionId: string }) =>
      params.sessionId === 'sess-1' ? firstPromise : Promise.resolve(secondPreview),
    );
    mockCompactionGet.mockImplementation(async (params: { sessionId: string }) => ({
      session_id: params.sessionId,
      summary_text: params.sessionId === 'sess-2' ? 'Summary sess-2' : 'Stale sess-1',
    }));

    const { rerender } = render(
      <PromptEnvelopeInspectorModal open onClose={vi.fn()} sessionId="sess-1" />,
    );
    rerender(<PromptEnvelopeInspectorModal open onClose={vi.fn()} sessionId="sess-2" />);

    await waitFor(() =>
      expect(screen.getByTestId('envelope-section-system_rider')).toHaveTextContent('Fresh sess-2 rider'),
    );

    resolveFirst({
      ...SAMPLE_PREVIEW,
      sections: [{ key: 'system_rider', tokens: 1, chars: 4, content: 'STALE sess-1 rider' }],
    });
    await Promise.resolve();

    expect(screen.getByTestId('envelope-section-system_rider')).toHaveTextContent('Fresh sess-2 rider');
    expect(screen.getByTestId('envelope-section-system_rider')).not.toHaveTextContent('STALE sess-1 rider');
  });

  it('edits a memory fact inline via updateContextMemoryFact and reloads envelope', async () => {
    mockUpdateFact.mockReset();
    mockUpdateFact.mockResolvedValue(undefined);
    render(
      <PromptEnvelopeInspectorModal
        open
        onClose={vi.fn()}
        sessionId="sess-1"
        projectId="proj-1"
        repositoryId="repo-1"
      />,
    );
    const editBtn = await screen.findByTestId('envelope-edit-fact-fact-1');
    fireEvent.click(editBtn);
    const input = await screen.findByTestId('envelope-edit-fact-input-fact-1');
    fireEvent.change(input, { target: { value: 'Use cargo nextest -p <crate>' } });
    fireEvent.click(screen.getByTestId('envelope-save-fact-fact-1'));
    await waitFor(() => {
      expect(mockUpdateFact).toHaveBeenCalledWith({
        key: 'Build rule',
        value: 'Use cargo nextest -p <crate>',
        projectId: 'proj-1',
        repositoryId: 'repo-1',
      });
    });
  });
});
