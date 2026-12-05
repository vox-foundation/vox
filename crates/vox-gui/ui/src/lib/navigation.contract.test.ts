/**
 * GUI Route & Surface Registry Contracts (@require / @ensure)
 *
 * Verifies every registered leaf surface in SURFACE_REGISTRY resolves cleanly
 * through navigation helpers, legacy aliases never dead-end, and every
 * top-level parent maps to an active default child.
 */
import { describe, it, expect } from 'vitest';
import { SURFACE_REGISTRY } from '../generated/surfaceRegistry.generated';
import {
  TOP_LEVEL_VIEWS,
  DEFAULT_CHILD_BY_PARENT,
  PARENT_CHILD_MAP,
  LEGACY_VIEW_ALIASES,
} from './navigation';

describe('Navigation & Surface Registry Contracts (@require / @ensure)', () => {
  it('@ensure every TOP_LEVEL_VIEWS entry resolves to a valid default child', () => {
    for (const parent of TOP_LEVEL_VIEWS) {
      const child = DEFAULT_CHILD_BY_PARENT[parent];
      expect(child, `missing DEFAULT_CHILD_BY_PARENT for ${parent}`).toBeTruthy();
      expect(typeof child).toBe('string');
    }
  });

  it('@require every SURFACE_REGISTRY surface viewKey maps to a top-level parent or declares parentSurface', () => {
    const surfaceEntries = SURFACE_REGISTRY.filter((e) => e.viewKey && e.tier !== 'none');
    expect(surfaceEntries.length).toBeGreaterThan(10);

    for (const entry of surfaceEntries) {
      const viewKey = entry.viewKey as string;
      const mapped =
        PARENT_CHILD_MAP[viewKey]?.parent ??
        entry.parentSurface ??
        (TOP_LEVEL_VIEWS.includes(viewKey as any) ? viewKey : null);
      expect(mapped, `orphan viewKey ${viewKey} in SURFACE_REGISTRY`).toBeTruthy();
    }
  });

  it('@ensure every LEGACY_VIEW_ALIASES target resolves to an active non-alias view', () => {
    for (const [legacy, target] of Object.entries(LEGACY_VIEW_ALIASES)) {
      expect(LEGACY_VIEW_ALIASES[target], `alias cycle for ${legacy} -> ${target}`).toBeUndefined();
      const mapped = PARENT_CHILD_MAP[target]?.parent ?? (TOP_LEVEL_VIEWS.includes(target as any) ? target : null);
      expect(mapped, `dead legacy alias ${legacy} -> ${target}`).toBeTruthy();
    }
  });
});
