export type SidebarMode = 'rail' | 'full';

export const SIDEBAR_RAIL_WIDTH = 56;
export const SIDEBAR_FULL_WIDTH = 220;
export const SIDEBAR_MAX_DRAG_WIDTH = 260;
export const SIDEBAR_SNAP_MIDPOINT = 138;

export function normalizeSidebarMode(raw: unknown): SidebarMode {
  if (typeof raw !== 'string') return 'full';
  const cleaned = raw.trim().replace(/^"+|"+$/g, '');
  if (cleaned === 'rail' || cleaned === 'hidden') return 'rail';
  if (cleaned === 'full' || cleaned === 'default' || cleaned === 'wide') return 'full';
  return 'full';
}

export function sidebarWidthForMode(mode: SidebarMode): number {
  return mode === 'rail' ? SIDEBAR_RAIL_WIDTH : SIDEBAR_FULL_WIDTH;
}
