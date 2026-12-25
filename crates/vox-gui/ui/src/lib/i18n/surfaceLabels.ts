import * as m from '../../paraglide/messages';
import { getLocale } from '../../paraglide/runtime';

export const SURFACE_NAV_LABEL_KEYS: Readonly<Record<string, string>> = {
  activity: 'axis_surface_activity_label',
  browser: 'axis_surface_browser_label',
  chat: 'axis_surface_chat_label',
  coderabbit: 'axis_surface_coderabbit_label',
  console: 'axis_surface_console_label',
  dashboard: 'axis_surface_dashboard_label',
  flow: 'axis_surface_flow_label',
  harness: 'axis_surface_harness_label',
  mercatus: 'axis_surface_mercatus_label',
  mesh: 'axis_surface_mesh_label',
  'needs-you': 'axis_surface_needs_you_label',
  policies: 'axis_surface_policies_label',
  publications: 'axis_surface_publications_label',
  runs: 'axis_surface_runs_label',
  'sub-agents': 'axis_surface_sub_agents_label',
  tasks: 'axis_surface_tasks_label',
  'harness-health': 'axis_surface_harness_health_label',
  catalog: 'axis_surface_catalog_label',
  settings: 'axis_surface_settings_label',
  'vox-search': 'axis_surface_vox_search_label',
  explorer: 'axis_surface_explorer_label',
  gamify: 'axis_surface_gamify_label',
  memory: 'axis_surface_memory_label',
  mens: 'axis_surface_mens_label',
  models: 'axis_surface_models_label',
  gsd: 'axis_surface_gsd_label',
  populi: 'axis_surface_populi_label',
  repository: 'axis_surface_repository_label',
  research: 'axis_surface_research_label',
  scientia: 'axis_surface_scientia_label',
  approvals: 'axis_surface_approvals_label',
  skills: 'axis_surface_skills_label',
  oratio: 'axis_surface_oratio_label',
};

const MESSAGE_TABLE = m as unknown as Readonly<Record<string, () => string>>;

/**
 * Resolve a localized display label for a `SURFACE_REGISTRY` `viewKey`.
 * Preserves existing English / `vox.lang=la` `LEXICON` fallback when active locale is `en`.
 */
export function getLocalizedSurfaceLabel(viewKey: string, fallback: string): string {
  const key = SURFACE_NAV_LABEL_KEYS[viewKey];
  if (!key) return fallback;
  try {
    if (getLocale() === 'en') return fallback;
    const fn = MESSAGE_TABLE[key];
    if (typeof fn === 'function') {
      const value = fn();
      if (value) return value;
    }
  } catch {
    return fallback;
  }
  return fallback;
}
