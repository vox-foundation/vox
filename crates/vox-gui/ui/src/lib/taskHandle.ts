export type TaskOrigin = 'hopper' | 'orchestrator' | 'plan';

export type ParsedTaskHandle =
  | { origin: 'hopper'; itemId: string }
  | { origin: 'orchestrator'; taskId: number }
  | { origin: 'plan'; planSessionId: string; planVersion: number; nodeId: string };

const DIGITS_RE = /^\d+$/;

/**
 * Format a typed task reference into a canonical, origin-prefixed handle string.
 * Plan segments are URI-encoded so ids containing `:` or `@` round-trip losslessly.
 */
export function formatTaskHandle(parsed: ParsedTaskHandle): string {
  switch (parsed.origin) {
    case 'hopper':
      return `hopper:${parsed.itemId}`;
    case 'orchestrator':
      return `orch:${parsed.taskId}`;
    case 'plan':
      return `plan:${encodeURIComponent(parsed.planSessionId)}@${parsed.planVersion}:${encodeURIComponent(parsed.nodeId)}`;
  }
}

/**
 * Parse a canonical origin-prefixed task handle, returning `null` if malformed.
 */
export function parseTaskHandle(handle: string): ParsedTaskHandle | null {
  if (typeof handle !== 'string') return null;
  if (handle.startsWith('hopper:')) {
    const itemId = handle.slice('hopper:'.length);
    return itemId.length > 0 ? { origin: 'hopper', itemId } : null;
  }
  if (handle.startsWith('orch:')) {
    const raw = handle.slice('orch:'.length);
    if (!DIGITS_RE.test(raw)) return null;
    const taskId = Number(raw);
    return Number.isSafeInteger(taskId) ? { origin: 'orchestrator', taskId } : null;
  }
  if (handle.startsWith('plan:')) {
    const rest = handle.slice('plan:'.length);
    const atIdx = rest.indexOf('@');
    if (atIdx <= 0) return null;
    const encSession = rest.slice(0, atIdx);
    const afterAt = rest.slice(atIdx + 1);
    const colonIdx = afterAt.indexOf(':');
    if (colonIdx <= 0) return null;
    const rawVersion = afterAt.slice(0, colonIdx);
    const encNode = afterAt.slice(colonIdx + 1);
    if (!DIGITS_RE.test(rawVersion) || encNode.length === 0) return null;
    if (encSession.includes('@') || encNode.includes(':')) return null;
    const planVersion = Number(rawVersion);
    if (!Number.isSafeInteger(planVersion)) return null;
    try {
      const planSessionId = decodeURIComponent(encSession);
      const nodeId = decodeURIComponent(encNode);
      if (!planSessionId || !nodeId) return null;
      return { origin: 'plan', planSessionId, planVersion, nodeId };
    } catch {
      return null;
    }
  }
  return null;
}

/**
 * Infer a task's origin from an explicit tag, handle prefix, or id shape.
 */
export function inferTaskOrigin(
  id: string | number,
  explicitOrigin?: TaskOrigin | null,
): TaskOrigin {
  if (
    explicitOrigin === 'hopper' ||
    explicitOrigin === 'orchestrator' ||
    explicitOrigin === 'plan'
  ) {
    return explicitOrigin;
  }
  if (typeof id === 'number') {
    return 'orchestrator';
  }
  const parsed = parseTaskHandle(id);
  if (parsed) {
    return parsed.origin;
  }
  if (DIGITS_RE.test(id.trim())) {
    return 'orchestrator';
  }
  return 'hopper';
}
