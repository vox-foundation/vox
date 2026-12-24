import React from 'react';
import { describe, expect, it } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { HarnessRiver } from './HarnessRiver';

describe('HarnessRiver', () => {
  it('shows empty state when no events', async () => {
    render(<HarnessRiver />);
    expect(await screen.findByTestId('harness-river-empty')).toBeTruthy();
  });

  it('filters and opens payload', async () => {
    render(
      <HarnessRiver
        seedEvents={[
          {
            id: 'e1',
            tsMs: 1,
            kind: 'tool',
            label: 'read_file',
            payload: { path: 'x.ts' },
          },
          {
            id: 'e2',
            tsMs: 2,
            kind: 'child',
            label: 'helper-a running',
            childId: 'helper-a',
          },
        ]}
      />,
    );
    expect(await screen.findByTestId('harness-river-list')).toBeTruthy();
    fireEvent.click(screen.getByTestId('harness-river-filter'));
    fireEvent.click(await screen.findByRole('option', { name: 'Tools' }));
    expect(screen.getByTestId('harness-river-row-e1')).toBeTruthy();
    expect(screen.queryByTestId('harness-river-row-e2')).toBeNull();
    fireEvent.click(screen.getByTestId('harness-river-row-e1'));
    expect(screen.getByTestId('harness-river-payload').textContent).toMatch(/x\.ts/);
  });
});
