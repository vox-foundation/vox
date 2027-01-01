import { describe, it, expect, vi } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { AttentionBudgetMeter } from '../AttentionBudgetMeter';

const snap = { max_attention_ms: 3_600_000, spent_ms: 1_800_000, interrupt_freq_per_hour: 5.2,
  total_requests: 0, auto_approved: 0, rejected: 0, last_interrupt_ms: 0, inbox_suppressed_count: 0 };

describe('AttentionBudgetMeter counts', () => {
  it('renders waiting + blocked + auto-steered counts and review inbox link when provided', () => {
    const onOpenNeedsYou = vi.fn();
    render(
      <AttentionBudgetMeter
        budget={snap}
        waitingQuestions={2}
        blockedTasks={1}
        withheldCount={3}
        onOpenNeedsYou={onOpenNeedsYou}
      />,
    );
    expect(screen.getByText(/2 waiting/i)).toBeTruthy();
    expect(screen.getByText(/1 blocked/i)).toBeTruthy();
    expect(screen.getByText(/3 auto-steered/i)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Review inbox/i }));
    expect(onOpenNeedsYou).toHaveBeenCalledTimes(1);
  });
  it('omits count chips when zero / undefined', () => {
    const { container } = render(<AttentionBudgetMeter budget={snap} />);
    expect(container.textContent).not.toMatch(/waiting|auto-steered/i);
  });
});
