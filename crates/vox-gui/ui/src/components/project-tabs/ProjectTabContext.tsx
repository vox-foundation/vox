import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import {
  listProjectCapsules,
  type ProjectCapsuleDto,
  type ProjectRepoBindingDto,
} from '../../transport/projectTabsRpc';

export interface ProjectTabContextValue {
  projects: readonly ProjectCapsuleDto[];
  archivedProjects: readonly ProjectCapsuleDto[];
  showArchived: boolean;
  setShowArchived: (show: boolean) => void;
  activeProjectId: string | null;
  activeProject: ProjectCapsuleDto | null;
  activeRepoIdByProject: Record<string, string>;
  activeRepoBinding: ProjectRepoBindingDto | null;
  setActiveProjectId: (projectId: string) => void;
  setActiveRepoId: (projectId: string, repositoryId: string) => void;
  upsertLocalCapsule: (capsule: ProjectCapsuleDto) => void;
  loading: boolean;
  error: string | null;
  refresh: () => Promise<void>;
}

const ProjectTabContext = createContext<ProjectTabContextValue | null>(null);

function createDefaultProjectCapsule(): ProjectCapsuleDto {
  return {
    project_id: 'default',
    slug: 'default',
    display_name: 'Default Project',
    priority_tier: 'foreground_interactive',
    repo_bindings: [],
    scoped_instructions: '',
    pinned_kb_shards: [],
    protected_bookmarks: [],
    created_at_ms: Date.now(),
  };
}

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
  const [allProjects, setAllProjects] = useState<readonly ProjectCapsuleDto[]>(initialProjects ?? []);
  const [showArchived, setShowArchived] = useState<boolean>(false);
  const [activeProjectId, setActiveProjectIdState] = useState<string | null>(
    initialActiveProjectId ?? initialProjects?.[0]?.project_id ?? null,
  );
  const [activeRepoIdByProject, setActiveRepoIdByProject] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState<boolean>(initialProjects === undefined);
  const [error, setError] = useState<string | null>(null);
  const reqSeqRef = useRef(0);
  const showArchivedRef = useRef(showArchived);
  showArchivedRef.current = showArchived;

  const archivedProjects = useMemo(
    () => allProjects.filter((p) => p.archived === true),
    [allProjects],
  );

  const projects = useMemo(
    () => (showArchived ? allProjects : allProjects.filter((p) => p.archived !== true)),
    [allProjects, showArchived],
  );

  const refresh = useCallback(async () => {
    const seq = ++reqSeqRef.current;
    setLoading(true);
    setError(null);
    try {
      const fetched = await listProjectCapsules();
      if (seq !== reqSeqRef.current) return;
      const next = fetched.length > 0 ? fetched : [createDefaultProjectCapsule()];
      setAllProjects(next);
      const selectable = showArchivedRef.current
        ? next
        : next.filter((p) => p.archived !== true);
      setActiveProjectIdState((current) => {
        if (current && selectable.some((p) => p.project_id === current)) return current;
        return selectable[0]?.project_id ?? null;
      });
    } catch (err) {
      if (seq !== reqSeqRef.current) return;
      setError(err instanceof Error ? err.message : 'Failed to load project capsules');
    } finally {
      if (seq === reqSeqRef.current) {
        setLoading(false);
      }
    }
  }, []);

  useEffect(() => {
    if (initialProjects !== undefined) return;
    void refresh();
  }, [initialProjects, refresh]);

  const setActiveProjectId = useCallback((projectId: string) => {
    setActiveProjectIdState(projectId);
  }, []);

  const setActiveRepoId = useCallback((projectId: string, repositoryId: string) => {
    setActiveRepoIdByProject((prev) =>
      prev[projectId] === repositoryId ? prev : { ...prev, [projectId]: repositoryId },
    );
  }, []);

  const upsertLocalCapsule = useCallback(
    (capsule: ProjectCapsuleDto) => {
      setAllProjects((prev) => {
        const idx = prev.findIndex((p) => p.project_id === capsule.project_id);
        if (idx === -1) return [...prev, capsule];
        const next = [...prev];
        next[idx] = capsule;
        return next;
      });
      if (capsule.archived === true && !showArchived) {
        setActiveProjectIdState((current) =>
          current === capsule.project_id ? null : current,
        );
      }
    },
    [showArchived],
  );

  const activeProject = useMemo(() => {
    if (activeProjectId === null) return projects[0] ?? null;
    return projects.find((p) => p.project_id === activeProjectId) ?? null;
  }, [projects, activeProjectId]);

  const activeRepoBinding = useMemo<ProjectRepoBindingDto | null>(() => {
    if (!activeProject) return null;
    const bindings = activeProject.repo_bindings;
    if (bindings.length === 0) return null;
    const selectedId = activeRepoIdByProject[activeProject.project_id];
    return bindings.find((b) => b.repository_id === selectedId) ?? bindings[0] ?? null;
  }, [activeProject, activeRepoIdByProject]);

  const isHiddenArchived = useMemo(
    () =>
      !showArchived &&
      activeProjectId !== null &&
      archivedProjects.some((p) => p.project_id === activeProjectId),
    [showArchived, activeProjectId, archivedProjects],
  );

  const effectiveActiveProjectId = isHiddenArchived
    ? (activeProject?.project_id ?? null)
    : (activeProjectId ?? activeProject?.project_id ?? null);

  const value = useMemo<ProjectTabContextValue>(
    () => ({
      projects,
      archivedProjects,
      showArchived,
      setShowArchived,
      activeProjectId: effectiveActiveProjectId,
      activeProject,
      activeRepoIdByProject,
      activeRepoBinding,
      setActiveProjectId,
      setActiveRepoId,
      upsertLocalCapsule,
      loading,
      error,
      refresh,
    }),
    [
      projects,
      archivedProjects,
      showArchived,
      activeProject,
      effectiveActiveProjectId,
      activeRepoIdByProject,
      activeRepoBinding,
      setActiveProjectId,
      setActiveRepoId,
      upsertLocalCapsule,
      loading,
      error,
      refresh,
    ],
  );

  return <ProjectTabContext.Provider value={value}>{children}</ProjectTabContext.Provider>;
}

const FALLBACK_CONTEXT: ProjectTabContextValue = {
  projects: [],
  archivedProjects: [],
  showArchived: false,
  setShowArchived: () => {},
  activeProjectId: null,
  activeProject: null,
  activeRepoIdByProject: {},
  activeRepoBinding: null,
  setActiveProjectId: () => {},
  setActiveRepoId: () => {},
  upsertLocalCapsule: () => {},
  loading: false,
  error: null,
  refresh: async () => {},
};

/** Returns true when rendered inside a `ProjectTabProvider`. */
export function useHasProjectTabProvider(): boolean {
  return useContext(ProjectTabContext) !== null;
}

/**
 * Consume the active Project Tab state. Returns a safe empty fallback when
 * rendered outside `ProjectTabProvider` (for example in isolated unit tests).
 */
export function useProjectTabs(): ProjectTabContextValue {
  return useContext(ProjectTabContext) ?? FALLBACK_CONTEXT;
}
