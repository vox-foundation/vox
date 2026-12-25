import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import {
  listProjectCapsules,
  type ProjectCapsuleDto,
} from '../../transport/projectTabsRpc';

export interface ProjectTabContextValue {
  projects: readonly ProjectCapsuleDto[];
  activeProjectId: string | null;
  activeProject: ProjectCapsuleDto | null;
  setActiveProjectId: (projectId: string) => void;
  loading: boolean;
  error: string | null;
  refresh: () => Promise<void>;
}

const ProjectTabContext = createContext<ProjectTabContextValue | null>(null);

export interface ProjectTabProviderProps {
  children: React.ReactNode;
  initialProjects?: readonly ProjectCapsuleDto[];
  initialActiveProjectId?: string | null;
}

/**
 * Single owner for active multi-repo Project Tab state (`CDX-08`).
 * Mounted at `AppShell.tsx` and shared by `ProjectTabsBar` and
 * `ProjectCommandCenterPanel` inside `RepositoryView.tsx` without prop-drilling.
 */
export function ProjectTabProvider({
  children,
  initialProjects,
  initialActiveProjectId = null,
}: ProjectTabProviderProps) {
  const [projects, setProjects] = useState<readonly ProjectCapsuleDto[]>(initialProjects ?? []);
  const [activeProjectId, setActiveProjectIdState] = useState<string | null>(
    initialActiveProjectId ?? initialProjects?.[0]?.project_id ?? null,
  );
  const [loading, setLoading] = useState<boolean>(initialProjects === undefined);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const next = await listProjectCapsules();
      setProjects(next);
      setActiveProjectIdState((current) => {
        if (current && next.some((p) => p.project_id === current)) return current;
        return next[0]?.project_id ?? null;
      });
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to load project capsules');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (initialProjects !== undefined) return;
    void refresh();
  }, [initialProjects, refresh]);

  const setActiveProjectId = useCallback((projectId: string) => {
    setActiveProjectIdState(projectId);
  }, []);

  const activeProject = useMemo(
    () => projects.find((p) => p.project_id === activeProjectId) ?? projects[0] ?? null,
    [projects, activeProjectId],
  );

  const value = useMemo<ProjectTabContextValue>(
    () => ({
      projects,
      activeProjectId: activeProject?.project_id ?? activeProjectId,
      activeProject,
      setActiveProjectId,
      loading,
      error,
      refresh,
    }),
    [projects, activeProject, activeProjectId, setActiveProjectId, loading, error, refresh],
  );

  return <ProjectTabContext.Provider value={value}>{children}</ProjectTabContext.Provider>;
}

const FALLBACK_CONTEXT: ProjectTabContextValue = {
  projects: [],
  activeProjectId: null,
  activeProject: null,
  setActiveProjectId: () => {},
  loading: false,
  error: null,
  refresh: async () => {},
};

/**
 * Consume the active Project Tab state. Returns a safe empty fallback when
 * rendered outside `ProjectTabProvider` (for example in isolated unit tests).
 */
export function useProjectTabs(): ProjectTabContextValue {
  return useContext(ProjectTabContext) ?? FALLBACK_CONTEXT;
}
