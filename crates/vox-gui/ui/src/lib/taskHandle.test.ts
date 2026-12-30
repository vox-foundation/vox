import { describe, expect, it } from 'vitest';
import { formatTaskHandle, inferTaskOrigin, parseTaskHandle } from './taskHandle';

describe('taskHandle', () => {
  it('round-trips hopper handles', () => {
    const handle = formatTaskHandle({ origin: 'hopper', itemId: 'h-abc-123' });
    expect(handle).toBe('hopper:h-abc-123');
    expect(parseTaskHandle(handle)).toEqual({ origin: 'hopper', itemId: 'h-abc-123' });
  });

  it('round-trips orchestrator handles', () => {
    const handle = formatTaskHandle({ origin: 'orchestrator', taskId: 42 });
    expect(handle).toBe('orch:42');
    expect(parseTaskHandle(handle)).toEqual({ origin: 'orchestrator', taskId: 42 });
  });

  it('round-trips plan handles including reserved delimiter characters', () => {
    const simple = formatTaskHandle({
      origin: 'plan',
      planSessionId: 'ps-1',
      planVersion: 3,
      nodeId: 'n-7',
    });
    expect(simple).toBe('plan:ps-1@3:n-7');
    expect(parseTaskHandle(simple)).toEqual({
      origin: 'plan',
      planSessionId: 'ps-1',
      planVersion: 3,
      nodeId: 'n-7',
    });

    const special = formatTaskHandle({
      origin: 'plan',
      planSessionId: 'ps:a@b',
      planVersion: 12,
      nodeId: 'n:1@2',
    });
    expect(parseTaskHandle(special)).toEqual({
      origin: 'plan',
      planSessionId: 'ps:a@b',
      planVersion: 12,
      nodeId: 'n:1@2',
    });
  });

  it('returns null for malformed handles', () => {
    expect(parseTaskHandle('')).toBeNull();
    expect(parseTaskHandle('unknown:1')).toBeNull();
    expect(parseTaskHandle('hopper:')).toBeNull();
    expect(parseTaskHandle('orch:abc')).toBeNull();
    expect(parseTaskHandle('orch:-1')).toBeNull();
    expect(parseTaskHandle('orch:')).toBeNull();
    expect(parseTaskHandle('plan:ps@notnum:n1')).toBeNull();
    expect(parseTaskHandle('plan:@1:n1')).toBeNull();
    expect(parseTaskHandle('plan:ps@1:')).toBeNull();
    expect(parseTaskHandle('plan:ps-no-at')).toBeNull();
    expect(parseTaskHandle('plan:%E0%A4%A@1:n1')).toBeNull();
  });

  it('infers task origin with explicit override winning', () => {
    expect(inferTaskOrigin('hopper:1', 'orchestrator')).toBe('orchestrator');
    expect(inferTaskOrigin(42, 'hopper')).toBe('hopper');
    expect(inferTaskOrigin('t1', 'plan')).toBe('plan');
  });

  it('infers task origin from prefixed handles and id shape', () => {
    expect(inferTaskOrigin('hopper:h1')).toBe('hopper');
    expect(inferTaskOrigin('orch:9')).toBe('orchestrator');
    expect(inferTaskOrigin('plan:ps@1:n1')).toBe('plan');
    expect(inferTaskOrigin(7)).toBe('orchestrator');
    expect(inferTaskOrigin('123')).toBe('orchestrator');
    expect(inferTaskOrigin('t1')).toBe('hopper');
  });
});
