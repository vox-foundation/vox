import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import React from 'react';
import { CausalSwimlanePanel } from './CausalSwimlanePanel';
import { DEFAULT_SNAPSHOT } from './conciliumDefaultSnapshot';

/**
 * jsdom has no layout engine, so the overlap regression (rows collapsing into a shrunken flex
 * parent and painting over each other and the #seq board) is pinned on the class contract that
 * prevents it; the real bounding-box check is the Playwright tour capture of `flow`.
 */
describe('CausalSwimlanePanel layout (9 workers)', () => {
  const base = DEFAULT_SNAPSHOT.lanes[0];
  const lanes = Array.from({ length: 9 }, (_, i) => ({ ...base, agent_id: `w${i}`, roster_name: `W${i}` }));

  it('keeps every row at natural height inside a scrollable list', () => {
    render(
      <CausalSwimlanePanel lanes={lanes} wakeupArcs={[]} windowDurationMs={10000} selectedAgentId={null} onSelectAgent={() => {}} />,
    );
    const list = screen.getByTestId('concilium-swimlane-list');
    expect(list.className).toMatch(/\boverflow-y-auto\b/);
    expect(list.className).toMatch(/\bmin-h-0\b/);
    const rows = lanes.map((l) => screen.getByTestId(`swimlane-row-${l.agent_id}`));
    expect(rows).toHaveLength(9);
    for (const r of rows) expect(r.className).toMatch(/\bshrink-0\b/);
  });
});
