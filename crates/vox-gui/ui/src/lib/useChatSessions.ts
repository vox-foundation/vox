import { useCallback, useEffect, useState } from 'react';
import { invokeCmd } from '../transport';

export interface ChatSession {
  session_id: string;
  title: string;
  updated_at: string;
  message_count: number;
  conversation_id: number;
  repository_id: string | null;
}

interface ArchiveOptions {
  wasActive?: boolean;
  onReassign?: (nextActiveSessionId: string) => void;
}

export interface UseChatSessionsScope {
  projectId?: string | null;
  repositoryId?: string | null;
}

export function useChatSessions(
  onLoadError?: (err: unknown) => void,
  scope?: UseChatSessionsScope,
) {
  const [sessions, setSessions] = useState<ChatSession[]>([]);
  const [includeArchived, setIncludeArchived] = useState(false);
  const projectId = scope?.projectId?.trim() || null;
  const repositoryId = scope?.repositoryId?.trim() || null;

  const load = useCallback(async (opts?: { includeArchived?: boolean }) => {
    const args: Record<string, unknown> = {
      limit: 200,
      includeArchived: opts?.includeArchived ?? includeArchived,
    };
    if (projectId) args.projectId = projectId;
    if (repositoryId) args.repositoryId = repositoryId;
    const list = await invokeCmd<ChatSession[]>('chat_list_sessions', args);
    const valid = Array.isArray(list) ? list.filter((s): s is ChatSession => Boolean(s?.session_id)) : [];
    setSessions(valid);
    return valid;
  }, [includeArchived, projectId, repositoryId]);

  useEffect(() => {
    load().catch(err => onLoadError?.(err));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- reload on mount or scope change
  }, [projectId, repositoryId]);

  const upsertSession = useCallback((s: ChatSession) => {
    if (!s?.session_id) return;
    setSessions(prev => [s, ...prev.filter(item => item.session_id !== s.session_id)]);
  }, []);

  // No optimistic update: on failure, invokeCmd() rejects and this function rethrows without
  // touching `sessions` state, matching ChatSurface.tsx's existing await-then-update-on-success
  // pattern (there is no rollback anywhere in the current codebase to replicate).
  const createSession = useCallback(async (title?: string) => {
    const args: Record<string, unknown> = { title };
    if (projectId) args.projectId = projectId;
    if (repositoryId) args.repositoryId = repositoryId;
    const created = await invokeCmd<ChatSession>('chat_create_session', args);
    if (created?.session_id) {
      setSessions(prev => [created, ...prev.filter(s => s.session_id !== created.session_id)]);
    }
    return created;
  }, [projectId, repositoryId]);

  const renameSession = useCallback(async (sessionId: string, title: string) => {
    await invokeCmd('chat_rename_session', { sessionId, title });
    setSessions(prev => prev.map(s => (s.session_id === sessionId ? { ...s, title } : s)));
  }, []);

  const archiveSession = useCallback(async (sessionId: string, opts?: ArchiveOptions) => {
    await invokeCmd('chat_archive_session', { sessionId });
    setSessions(prev => {
      const remaining = prev.filter(s => s.session_id !== sessionId);
      if (opts?.wasActive && remaining.length > 0) {
        opts.onReassign?.(remaining[0].session_id);
      }
      return remaining;
    });
  }, []);

  const unarchiveSession = useCallback(async (sessionId: string) => {
    await invokeCmd('chat_unarchive_session', { sessionId });
    await load();
  }, [load]);

  const toggleArchivedView = useCallback(async () => {
    const next = !includeArchived;
    setIncludeArchived(next);
    await load({ includeArchived: next });
  }, [includeArchived, load]);

  return {
    sessions,
    includeArchived,
    createSession,
    upsertSession,
    renameSession,
    archiveSession,
    unarchiveSession,
    toggleArchivedView,
    reload: load,
  };
}
