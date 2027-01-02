import React from 'react';
import { describe, it, expect, vi } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { FeedbackCard } from '../FeedbackCard';

const clar = {
  feedbackId: 'F-1',
  kind: 'clarification' as const,
  prompt: 'schema?',
  options: ['In hopper', 'Separate'],
  gates: [7],
  doubtedTaskId: null,
  surface: 'needs_you' as const,
  infoGainBits: 0.8,
};

const doubt = {
  feedbackId: 'F-2',
  kind: 'doubt' as const,
  prompt: 'suspect',
  options: [],
  gates: [],
  doubtedTaskId: 9,
  surface: 'needs_you' as const,
  infoGainBits: 0,
};

const proposal = {
  feedbackId: 'F-9',
  kind: 'skill_proposal' as const,
  prompt: "Recurring procedure 'read-edit-run': read → edit → run. Consider saving it as a reusable skill.",
  options: ['Dismiss'],
  gates: [],
  doubtedTaskId: null,
  surface: 'needs_you' as const,
  infoGainBits: 0,
};

describe('FeedbackCard', () => {
  it('skill_proposal: Dismiss resolves with skip action', () => {
    const onResolve = vi.fn();
    render(<FeedbackCard row={proposal} onResolve={onResolve} onOpenContext={vi.fn()} />);
    expect(screen.getByText(/Recurring procedure/)).toBeTruthy();
    fireEvent.click(screen.getByText('Dismiss'));
    expect(onResolve).toHaveBeenCalledWith('F-9', { action: 'skip' });
  });

  it('skill_proposal: Save as skill resolves with accept_skill action', () => {
    const onResolve = vi.fn();
    render(<FeedbackCard row={proposal} onResolve={onResolve} onOpenContext={vi.fn()} />);
    fireEvent.click(screen.getByText('Save as skill'));
    expect(onResolve).toHaveBeenCalledWith('F-9', { action: 'accept_skill' });
  });

  it('clarification: option click resolves with answer action', () => {
    const onResolve = vi.fn();
    render(<FeedbackCard row={clar} onResolve={onResolve} onOpenContext={vi.fn()} />);
    fireEvent.click(screen.getByText('Separate'));
    expect(onResolve).toHaveBeenCalledWith('F-1', { action: 'answer', option: 1, text: null });
  });

  it('doubt: overrule resolves with overrule action', () => {
    const onResolve = vi.fn();
    render(<FeedbackCard row={doubt} onResolve={onResolve} onOpenContext={vi.fn()} />);
    fireEvent.click(screen.getByLabelText(/overrule/i));
    expect(onResolve).toHaveBeenCalledWith('F-2', { action: 'overrule' });
  });

  it('clarification: Answer… opens inline free-text input and submits answer text', async () => {
    const onResolve = vi.fn().mockResolvedValue(undefined);
    render(<FeedbackCard row={clar} onResolve={onResolve} onOpenContext={vi.fn()} />);
    fireEvent.click(screen.getByLabelText('Answer in free text'));
    const input = screen.getByLabelText('Clarification answer text');
    fireEvent.change(input, { target: { value: 'Use shared schema' } });
    fireEvent.click(screen.getByRole('button', { name: 'Send Answer' }));
    await waitFor(() =>
      expect(onResolve).toHaveBeenCalledWith('F-1', {
        action: 'answer',
        option: null,
        text: 'Use shared schema',
      }),
    );
  });

  it('withheld: renders Auto-Steered metadata and teaching actions', async () => {
    const onResolve = vi.fn().mockResolvedValue(undefined);
    render(
      <FeedbackCard
        row={{
          ...clar,
          feedbackId: 'F-W1',
          options: [],
          surface: 'withheld',
          channel: 'vox_chat_message',
          pesterKind: 'permission_pester',
          autoSteered: true,
          policyReason: 'permission_pester_suppressed_standard',
          infoGainBits: 0.12,
        }}
        onResolve={onResolve}
        onOpenContext={vi.fn()}
      />,
    );
    expect(screen.getByTestId('feedback-auto-steered-badge-F-W1')).toBeTruthy();
    expect(screen.getByText(/vox_chat_message · permission_pester · 0.12 bits/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Good auto-steer (Keep suppressing)' }));
    expect(onResolve).toHaveBeenCalledWith('F-W1', { action: 'skip' });

    fireEvent.click(screen.getByLabelText('Should have asked — Answer'));
    fireEvent.change(screen.getByLabelText('Clarification answer text'), {
      target: { value: 'Wait for confirmation first' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Send Answer' }));
    await waitFor(() =>
      expect(onResolve).toHaveBeenCalledWith('F-W1', {
        action: 'answer',
        option: null,
        text: 'Wait for confirmation first',
      }),
    );
  });
});
