import { describe, expect, it } from 'vitest';
import {
  applyHumanStickyEdit,
  mergeAgentPlanNodes,
  splitStickyTask,
  type StickyRegistry,
} from './taskStickyMerge';

describe('taskStickyMerge (TASK-03)', () => {
  it('preserves human-renamed title across agent replan', () => {
    let reg: StickyRegistry = {};
    reg = applyHumanStickyEdit(reg, 'n1', { title: 'Human title' });
    const agent = [
      { node_id: 'n1', description: 'Agent clobber attempt', status: 'pending' },
      { node_id: 'n2', description: 'New agent step', status: 'pending' },
    ];
    const out = mergeAgentPlanNodes(agent, reg);
    expect(out.find((n) => n.node_id === 'n1')?.description).toBe('Human title');
    expect(out.find((n) => n.node_id === 'n2')?.description).toBe('New agent step');
  });

  it('keeps human-added tasks when agent omits them', () => {
    let reg: StickyRegistry = {};
    reg = applyHumanStickyEdit(reg, 'human-only', { title: 'Do the dishes', pinned: true });
    const out = mergeAgentPlanNodes(
      [{ node_id: 'n1', description: 'Agent only', status: 'pending' }],
      reg,
    );
    expect(out.some((n) => n.node_id === 'human-only')).toBe(true);
    expect(out[0]?.node_id).toBe('human-only'); // pinned floats first
  });

  it('splitStickyTask creates part A/B sticky entries', () => {
    let reg: StickyRegistry = {};
    reg = splitStickyTask(reg, 'n1', 'Implement cockpit', 'n1b');
    expect(reg.n1?.title).toBe('Implement cockpit (part A)');
    expect(reg.n1b?.title).toBe('Implement cockpit (part B)');
    expect(reg.n1?.pinned).toBe(true);
  });

  it('human status override survives agent pending replan', () => {
    let reg: StickyRegistry = {};
    reg = applyHumanStickyEdit(reg, 'n1', { title: 'Ship it', status: 'completed' });
    const out = mergeAgentPlanNodes(
      [{ node_id: 'n1', description: 'Ship it', status: 'pending' }],
      reg,
    );
    expect(out[0]?.status).toBe('completed');
  });
});
