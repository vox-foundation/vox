/**
 * Human-edit sticky merge for plan/task cockpits (v12.0 TASK-03).
 *
 * When the agent replans, human-edited titles, pins, and statuses must not be
 * silently clobbered. Agent proposals merge under sticky overlays.
 */

export type StickyTaskFields = {
  title?: string;
  status?: string;
  pinned?: boolean;
  /** Epoch ms of last human edit. */
  humanEditedAtMs: number;
};

export type StickyRegistry = Record<string, StickyTaskFields>;

export type MergeableNode = {
  node_id: string;
  description: string;
  status: string;
  pinned?: boolean;
};

/**
 * Record a human edit into the sticky registry.
 */
export function applyHumanStickyEdit(
  registry: StickyRegistry,
  taskId: string,
  patch: Omit<Partial<StickyTaskFields>, 'humanEditedAtMs'> & { humanEditedAtMs?: number },
): StickyRegistry {
  const prev = registry[taskId];
  return {
    ...registry,
    [taskId]: {
      ...prev,
      ...patch,
      humanEditedAtMs: patch.humanEditedAtMs ?? Date.now(),
    },
  };
}

/**
 * Merge agent-proposed nodes with human sticky overlays.
 * - Human title/status/pin win when sticky entry exists.
 * - Nodes only in sticky registry (human-added) are appended if missing from agent list.
 * - Agent may add new nodes freely.
 */
export function mergeAgentPlanNodes<T extends MergeableNode>(
  agentNodes: T[],
  registry: StickyRegistry,
): T[] {
  const byId = new Map(agentNodes.map((n) => [n.node_id, n]));
  const merged: T[] = agentNodes.map((n) => {
    const s = registry[n.node_id];
    if (!s) return n;
    return {
      ...n,
      description: s.title ?? n.description,
      status: s.status ?? n.status,
      pinned: s.pinned ?? n.pinned,
    };
  });

  for (const [id, s] of Object.entries(registry)) {
    if (byId.has(id)) continue;
    if (!s.title) continue;
    // Human-added task not present in agent replan — keep it.
    merged.push({
      node_id: id,
      description: s.title,
      status: s.status ?? 'pending',
      pinned: s.pinned ?? true,
    } as T);
  }

  // Pinned human tasks float first while preserving relative order otherwise.
  return merged.sort((a, b) => {
    const ap = a.pinned || registry[a.node_id]?.pinned ? 1 : 0;
    const bp = b.pinned || registry[b.node_id]?.pinned ? 1 : 0;
    return bp - ap;
  });
}

/**
 * Split one task into two sticky human tasks (original kept with suffix A, new B).
 */
export function splitStickyTask(
  registry: StickyRegistry,
  taskId: string,
  currentTitle: string,
  newId: string,
): StickyRegistry {
  const base = currentTitle.replace(/\s+\(part [AB]\)$/i, '').trim() || currentTitle;
  let next = applyHumanStickyEdit(registry, taskId, {
    title: `${base} (part A)`,
    pinned: true,
  });
  next = applyHumanStickyEdit(next, newId, {
    title: `${base} (part B)`,
    status: 'pending',
    pinned: true,
  });
  return next;
}

export function __emptyStickyRegistry(): StickyRegistry {
  return {};
}
