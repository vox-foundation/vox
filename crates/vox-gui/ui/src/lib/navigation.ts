import { labelFor, sidebarParentLabel, type Lang } from './lexicon';

/**
 * Resolve a view key to its top-level nav parent and optional child tab.
 * Intent-first grouping: Direct(chat) → Review(runs) → Agents → Knowledge →
 * Workspace → Commands → Compute → Settings.
 */
export const PARENT_CHILD_MAP: Record<string, { parent: string; child?: string }> = {
  // Review — approvals first: the human's review queue.
  approvals: { parent: 'runs', child: 'approvals' },
  'needs-you': { parent: 'runs', child: 'needs-you' },
  runs: { parent: 'runs', child: 'runs' },
  policies: { parent: 'runs', child: 'policies' },
  // Agents — watch/steer the swarm.
  dashboard: { parent: 'agents', child: 'dashboard' },
  gsd: { parent: 'agents', child: 'gsd' },
  flow: { parent: 'agents', child: 'flow' },
  tasks: { parent: 'agents', child: 'tasks' },
  mesh: { parent: 'agents', child: 'mesh' },
  'sub-agents': { parent: 'agents', child: 'sub-agents' },
  // Knowledge — find/recall/review what the system knows.
  memory: { parent: 'knowledge', child: 'memory' },
  scientia: { parent: 'knowledge', child: 'scientia' },
  research: { parent: 'knowledge', child: 'research' },
  activity: { parent: 'knowledge', child: 'activity' },
  publications: { parent: 'knowledge', child: 'publications' },
  'vox-search': { parent: 'knowledge', child: 'vox-search' },
  // Workspace — act on the dev environment.
  console: { parent: 'workspace', child: 'console' },
  repository: { parent: 'workspace', child: 'repository' },
  browser: { parent: 'workspace', child: 'browser' },
  harness: { parent: 'workspace', child: 'harness' },
  'harness-health': { parent: 'workspace', child: 'harness-health' },
  coderabbit: { parent: 'workspace', child: 'coderabbit' },
  // Commands.
  catalog: { parent: 'commands', child: 'catalog' },
  skills: { parent: 'commands', child: 'skills' },
  // Compute.
  models: { parent: 'compute', child: 'models' },
  mens: { parent: 'compute', child: 'mens' },
  populi: { parent: 'compute', child: 'populi' },
  oratio: { parent: 'compute', child: 'oratio' },
  // Settings.
  gamify: { parent: 'settings', child: 'gamify' },
  // Explorer.
  explorer: { parent: 'explorer', child: 'explorer' },
};

/**
 * Migration ledger (gui-ia-blueprint §5): retired view keys resolve to their
 * surviving absorber so old #view= deep-links and bookmarks never dead-end.
 * Silent alias for one release, then hard-remove.
 */
export const LEGACY_VIEW_ALIASES: Record<string, string> = {
  coverage: 'explorer',
  search: 'memory',
  claims: 'scientia',
  review: 'scientia',
  matrix: 'chat',
  'discovery-inbox': 'activity',
  'discovery-review': 'activity',
  'archive-panel': 'activity',
};

/** Discovery preset carried by retired discovery deep-links (read by DiscoverySurface). */
export const DISCOVERY_PRESET_BY_LEGACY_KEY: Record<string, 'inbox' | 'review' | 'archive'> = {
  'discovery-inbox': 'inbox',
  'discovery-review': 'review',
  'archive-panel': 'archive',
};

export const DISCOVERY_PRESET_SEED_KEY = 'vox_discovery_preset_seed';

/** Seed the Discovery preset when a retired discovery key is navigated to. */
export function seedDiscoveryPresetForLegacyKey(viewKey: string): void {
  const preset = DISCOVERY_PRESET_BY_LEGACY_KEY[viewKey];
  if (!preset) return;
  try {
    window.localStorage.setItem(DISCOVERY_PRESET_SEED_KEY, preset);
  } catch {
    /* localStorage unavailable — surface still switches, preset defaults */
  }
}

/** Stable default child when navigating to a top-level parent (breadcrumb / sidebar). */
export const DEFAULT_CHILD_BY_PARENT: Record<string, string> = {
  chat: 'chat',
  runs: 'approvals',
  agents: 'dashboard',
  knowledge: 'memory',
  workspace: 'console',
  commands: 'catalog',
  compute: 'models',
  mercatus: 'mercatus',
  settings: 'settings',
  explorer: 'explorer',
};

export const TOP_LEVEL_VIEWS = [
  'chat',
  'runs',
  'agents',
  'knowledge',
  'workspace',
  'commands',
  'compute',
  'mercatus',
  'settings',
] as const;

/**
 * Concept-Art v4.0 5-Domain Workbench Grouping (`NAV-CONSOLIDATE-01`).
 * Consolidates the 9 top-level parents into 5 primary operational domains while preserving
 * 100% of `TOP_LEVEL_VIEWS` and `PARENT_CHILD_MAP` backward compatibility.
 */
export const WORKBENCH_DOMAINS = [
  { id: 'chat', label: 'Chat', parents: ['chat'] as const },
  { id: 'agents', label: 'Agents & Runs', parents: ['agents', 'runs'] as const },
  { id: 'knowledge', label: 'Knowledge & Research', parents: ['knowledge'] as const },
  { id: 'workspace', label: 'Workspace & Code', parents: ['workspace', 'commands'] as const },
  { id: 'compute', label: 'Compute & Models', parents: ['compute', 'mercatus'] as const },
] as const;

export type TopLevelView = typeof TOP_LEVEL_VIEWS[number];

export type ArchitecturalDomain = 'forum' | 'library' | 'foundry' | 'scriptorium' | 'observatory';

/**
 * Partition every registered surface into one of 5 architectural room domains
 * so each domain receives matching room backdrops and sculpted header friezes.
 */
export function surfaceDomainForView(viewKey: string): ArchitecturalDomain {
  const { parent } = resolveNavigation(viewKey);
  if (parent === 'commands' || parent === 'explorer') return 'scriptorium';
  if (parent === 'workspace') return 'foundry';
  if (parent === 'knowledge') return 'library';
  if (parent === 'compute' || parent === 'mercatus' || parent === 'settings') return 'observatory';
  return 'forum';
}

/** Sub-tab display order per parent (registry rows are alphabetical; UI order is intent order). */
export const CHILD_ORDER_BY_PARENT: Record<string, string[]> = {
  runs: ['approvals', 'needs-you', 'runs', 'policies'],
  agents: ['dashboard', 'gsd', 'flow', 'tasks', 'mesh', 'sub-agents'],
  knowledge: ['memory', 'scientia', 'research', 'activity', 'publications', 'vox-search'],
  workspace: ['console', 'repository', 'browser', 'harness', 'harness-health', 'coderabbit'],
  commands: ['catalog', 'skills'],
  compute: ['models', 'mens', 'populi', 'oratio'],
  settings: ['settings', 'gamify'],
};

/** Sort child view keys by the parent's intent order; unknown keys keep relative order at the end. */
export function orderedChildren(parent: string, children: string[]): string[] {
  const order = CHILD_ORDER_BY_PARENT[parent];
  if (!order) return children;
  const rank = new Map(order.map((k, i) => [k, i]));
  return [...children].sort(
    (a, b) => (rank.get(a) ?? order.length) - (rank.get(b) ?? order.length),
  );
}

/**
 * English labels for nav keys (breadcrumb segments, sidebar children, tab chips), derived from
 * LEXICON — the one label source. A top-level parent uses its `nav:` override (runs → Review).
 */
export const NAV_LABELS: Record<string, string> = Object.fromEntries(
  [...TOP_LEVEL_VIEWS, ...Object.keys(PARENT_CHILD_MAP)].map((key) => [key, sidebarParentLabel(key, 'en')]),
);

export function labelForNavKey(key: string): string {
  return NAV_LABELS[key] ?? key.replace(/-/g, ' ');
}

/**
 * Label of `key` as a child row or tab: the plain LEXICON entry, never the `nav:` parent override
 * (so `runs` reads "Runs" under its "Review" parent). Language-aware, unlike `labelForNavKey`.
 */
export function childLabelFor(key: string, lang: Lang = 'en'): string {
  return labelFor(key, lang);
}

/** Short label for workbench tab bar chips. */
export function tabLabelFor(viewKey: string): string {
  return labelForNavKey(viewKey);
}

export interface BreadcrumbSegment {
  key: string;
  label: string;
}

/** Breadcrumb trail for a resolved view key (parent › child when distinct). */
export function breadcrumbsForView(viewKey: string, lang: Lang = 'en'): BreadcrumbSegment[] {
  const { parent, child } = resolveNavigation(viewKey);
  const parentLabel = sidebarParentLabel(parent, lang);
  const childLabel = childLabelFor(child, lang);
  const segments: BreadcrumbSegment[] = [{ key: parent, label: parentLabel }];
  // A self-child (runs under Review) still gets a segment when its label differs from the parent's.
  if (child !== parent || childLabel !== parentLabel) {
    segments.push({ key: child, label: childLabel });
  }
  return segments;
}

const VIEW_HASH_PREFIX = '#view=';

/** Parse view key from location hash or ?view= query param. */
export function parseViewFromLocation(loc: Pick<Location, 'hash' | 'search'>): string | null {
  if (loc.hash.startsWith(VIEW_HASH_PREFIX)) {
    const key = decodeURIComponent(loc.hash.slice(VIEW_HASH_PREFIX.length));
    return key || null;
  }
  const params = new URLSearchParams(loc.search);
  const q = params.get('view');
  return q && q.length > 0 ? q : null;
}

export function viewToHash(viewKey: string): string {
  return `${VIEW_HASH_PREFIX}${encodeURIComponent(viewKey)}`;
}

export function syncViewToLocation(viewKey: string): void {
  const hash = viewToHash(viewKey);
  if (window.location.hash !== hash) {
    window.history.replaceState(null, '', `${window.location.pathname}${window.location.search}${hash}`);
  }
}

export function resolveNavigation(viewKey: string): { parent: string; child: string } {
  const key = LEGACY_VIEW_ALIASES[viewKey] ?? viewKey;
  const mapped = PARENT_CHILD_MAP[key];
  if (mapped) {
    return { parent: mapped.parent, child: mapped.child ?? key };
  }
  if (TOP_LEVEL_VIEWS.includes(key as TopLevelView)) {
    const defaultChild = DEFAULT_CHILD_BY_PARENT[key] ?? key;
    return {
      parent: key,
      child: defaultChild,
    };
  }
  return { parent: key, child: key };
}
