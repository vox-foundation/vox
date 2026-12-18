import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  predictComplete,
  predictFeedback,
  predictStatus,
  type PredictCompleteDto,
  type PredictKind,
  type PredictStatusDto,
} from '../../../../transport';
import { useGhostRequest } from '../../../ui/ghost/useGhostRequest';
import { deriveRuleChips, type PredictionChip, type RuleChipMessage } from './ruleChips';

export const PREDICTION_PREFS_STORAGE_KEY = 'vox.loquela.prediction_prefs.v1';
export const D664_FLOOR_MARGIN = 0.15;

export type PredictionPrefs = Partial<Record<PredictKind, boolean>>;

export type PredictStatusKindEntry = PredictStatusDto['kinds'][number];

/**
 * D-664-floor: a model-backed prediction kind defaults ON iff
 * `entry.enabled && (entry.offline.pass_rate - entry.offline.echo_pass_rate >= 0.15)`.
 */
export function meetsD664Floor(entry: PredictStatusKindEntry | undefined): boolean {
  if (!entry || !entry.enabled || !entry.offline) return false;
  return entry.offline.pass_rate - entry.offline.echo_pass_rate >= D664_FLOOR_MARGIN - 1e-9;
}

export function loadPredictionPrefs(): PredictionPrefs {
  try {
    if (typeof window === 'undefined' || typeof window.localStorage?.getItem !== 'function') {
      return {};
    }
    const raw = window.localStorage.getItem(PREDICTION_PREFS_STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {};
    const obj = parsed as Record<string, unknown>;
    const out: PredictionPrefs = {};
    for (const kind of ['reply_chips', 'next_prompt', 'live_ghost'] as const) {
      if (typeof obj[kind] === 'boolean') out[kind] = obj[kind];
    }
    return out;
  } catch {
    return {};
  }
}

export function savePredictionPrefs(prefs: PredictionPrefs): void {
  try {
    if (typeof window === 'undefined' || typeof window.localStorage?.setItem !== 'function') {
      return;
    }
    window.localStorage.setItem(PREDICTION_PREFS_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // ignore storage failures in restricted contexts
  }
}

export interface UseComposerPredictionOptions {
  sessionId?: string;
  draftText: string;
  messages?: ReadonlyArray<RuleChipMessage>;
  hasFailedTermBlocks?: boolean;
  taskInProgress?: boolean;
  suppressGhost?: boolean;
}

export interface UseComposerPredictionResult {
  status: PredictStatusDto | null;
  statusLoading: boolean;
  toggles: Record<PredictKind, boolean>;
  userOverrides: PredictionPrefs;
  setKindToggle: (kind: PredictKind, next: boolean) => void;
  resetKindToggle: (kind: PredictKind) => void;
  chips: PredictionChip[];
  nextPrompt: string | null;
  liveGhost: string;
  shownCounts: Record<PredictKind, number>;
  acceptChip: (chip: PredictionChip) => string;
  acceptNextPrompt: () => string | null;
  acceptLiveGhost: () => string;
  dismissKind: (kind: PredictKind) => void;
  refreshStatus: (runBenchmark?: boolean) => Promise<void>;
}

function isValidStatusDto(dto: unknown): dto is PredictStatusDto {
  return Boolean(
    dto &&
      typeof dto === 'object' &&
      !Array.isArray(dto) &&
      Array.isArray((dto as PredictStatusDto).kinds),
  );
}

export function useComposerPrediction({
  sessionId,
  draftText,
  messages = [],
  hasFailedTermBlocks = false,
  taskInProgress = false,
  suppressGhost = false,
}: UseComposerPredictionOptions): UseComposerPredictionResult {
  const effectiveSessionId = sessionId && sessionId.trim().length > 0 ? sessionId.trim() : 'default';

  const [status, setStatus] = useState<PredictStatusDto | null>(null);
  const [statusLoading, setStatusLoading] = useState(false);
  const [userOverrides, setUserOverrides] = useState<PredictionPrefs>(() => loadPredictionPrefs());
  const [shownCounts, setShownCounts] = useState<Record<PredictKind, number>>({
    reply_chips: 0,
    next_prompt: 0,
    live_ghost: 0,
  });
  const [dismissedTurnKey, setDismissedTurnKey] = useState<{
    reply_chips?: string;
    next_prompt?: string;
  }>({});

  const activeShownRef = useRef<Record<PredictKind, boolean>>({
    reply_chips: false,
    next_prompt: false,
    live_ghost: false,
  });

  const refreshStatus = useCallback(async (runBenchmark = false) => {
    setStatusLoading(true);
    try {
      const res = await predictStatus(runBenchmark);
      if (isValidStatusDto(res)) {
        setStatus(res);
      }
    } catch {
      // keep existing status (null on cold start / unmocked unit tests)
    } finally {
      setStatusLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshStatus(false);
  }, [refreshStatus]);

  const kindEntries = useMemo(() => {
    const map: Partial<Record<PredictKind, PredictStatusKindEntry>> = {};
    for (const entry of status?.kinds ?? []) {
      map[entry.kind] = entry;
    }
    return map;
  }, [status]);

  const toggles = useMemo<Record<PredictKind, boolean>>(
    () => ({
      reply_chips: userOverrides.reply_chips ?? meetsD664Floor(kindEntries.reply_chips),
      next_prompt: userOverrides.next_prompt ?? meetsD664Floor(kindEntries.next_prompt),
      live_ghost: userOverrides.live_ghost ?? meetsD664Floor(kindEntries.live_ghost),
    }),
    [userOverrides, kindEntries],
  );

  const canCallModel = useCallback(
    (kind: PredictKind): boolean => toggles[kind] && Boolean(kindEntries[kind]?.enabled),
    [toggles, kindEntries],
  );

  const setKindToggle = useCallback((kind: PredictKind, next: boolean) => {
    setUserOverrides((prev) => {
      const updated: PredictionPrefs = { ...prev, [kind]: next };
      savePredictionPrefs(updated);
      return updated;
    });
  }, []);

  const resetKindToggle = useCallback((kind: PredictKind) => {
    setUserOverrides((prev) => {
      const updated: PredictionPrefs = { ...prev };
      delete updated[kind];
      savePredictionPrefs(updated);
      return updated;
    });
  }, []);

  const lastMsg = messages.length > 0 ? messages[messages.length - 1] : undefined;
  const turnKey = `${effectiveSessionId}:${messages.length}:${lastMsg?.role ?? ''}:${lastMsg?.status ?? ''}:${(lastMsg?.text ?? '').length}`;
  const isTurnIdle = !taskInProgress && draftText.trim().length === 0;

  const replyChipsReq = useGhostRequest<PredictCompleteDto>({
    enabled:
      canCallModel('reply_chips') &&
      isTurnIdle &&
      dismissedTurnKey.reply_chips !== turnKey,
    queryKey: turnKey,
    debounceMs: 60,
    fetcher: () => predictComplete(effectiveSessionId, 'reply_chips'),
    isSuperseded: (res) => res.status !== 'ok' || !res.chips?.length,
  });

  const nextPromptReq = useGhostRequest<PredictCompleteDto>({
    enabled:
      canCallModel('next_prompt') &&
      isTurnIdle &&
      dismissedTurnKey.next_prompt !== turnKey,
    queryKey: turnKey,
    debounceMs: 80,
    fetcher: () => predictComplete(effectiveSessionId, 'next_prompt'),
    isSuperseded: (res) => res.status !== 'ok' || !res.text?.trim(),
  });

  const liveGhostReq = useGhostRequest<PredictCompleteDto>({
    enabled:
      canCallModel('live_ghost') &&
      !suppressGhost &&
      !taskInProgress &&
      draftText.trim().length > 0,
    queryKey: `${effectiveSessionId}:${draftText}`,
    debounceMs: 160,
    fetcher: () => predictComplete(effectiveSessionId, 'live_ghost', draftText),
    isSuperseded: (res) => res.status !== 'ok' || !res.text,
  });

  const modelChips = useMemo<PredictionChip[]>(() => {
    if (!canCallModel('reply_chips') || !isTurnIdle || dismissedTurnKey.reply_chips === turnKey) {
      return [];
    }
    const raw = replyChipsReq.data?.chips ?? [];
    return raw
      .map((label) => label.trim())
      .filter((label) => label.length > 0)
      .slice(0, 3)
      .map((label, idx) => ({
        id: `model-reply-${idx}-${label.toLowerCase().replace(/[^a-z0-9]+/g, '-')}`,
        label,
        prompt: label,
        origin: 'model' as const,
        kind: 'reply' as const,
      }));
  }, [canCallModel, isTurnIdle, dismissedTurnKey.reply_chips, turnKey, replyChipsReq.data]);

  // Rule-based zero-LLM chips stay enabled unless the user explicitly turned off chips.
  const ruleChipsEnabled = userOverrides.reply_chips !== false;
  const ruleChips = useMemo<PredictionChip[]>(() => {
    if (!ruleChipsEnabled || dismissedTurnKey.reply_chips === turnKey) return [];
    return deriveRuleChips({
      messages,
      hasFailedTermBlocks,
      taskInProgress,
      draftText,
    });
  }, [ruleChipsEnabled, dismissedTurnKey.reply_chips, turnKey, messages, hasFailedTermBlocks, taskInProgress, draftText]);

  const chips = useMemo<PredictionChip[]>(() => {
    const merged: PredictionChip[] = [...modelChips];
    const seen = new Set(merged.map((c) => c.label.toLowerCase()));
    for (const rc of ruleChips) {
      if (!seen.has(rc.label.toLowerCase())) {
        seen.add(rc.label.toLowerCase());
        merged.push(rc);
      }
    }
    return merged.slice(0, 4);
  }, [modelChips, ruleChips]);

  const nextPrompt = useMemo<string | null>(() => {
    if (!canCallModel('next_prompt') || !isTurnIdle || dismissedTurnKey.next_prompt === turnKey) {
      return null;
    }
    const txt = nextPromptReq.data?.text?.trim() ?? '';
    return txt.length > 0 ? txt : null;
  }, [canCallModel, isTurnIdle, dismissedTurnKey.next_prompt, turnKey, nextPromptReq.data]);

  const liveGhost = useMemo<string>(() => {
    if (!canCallModel('live_ghost') || suppressGhost || taskInProgress || draftText.trim().length === 0) {
      return '';
    }
    return liveGhostReq.data?.text ?? '';
  }, [canCallModel, suppressGhost, taskInProgress, draftText, liveGhostReq.data]);

  useEffect(() => {
    if (modelChips.length > 0) {
      if (!activeShownRef.current.reply_chips) {
        activeShownRef.current.reply_chips = true;
        setShownCounts((prev) => ({ ...prev, reply_chips: prev.reply_chips + 1 }));
      }
    } else {
      activeShownRef.current.reply_chips = false;
    }
  }, [modelChips]);

  useEffect(() => {
    if (nextPrompt) {
      if (!activeShownRef.current.next_prompt) {
        activeShownRef.current.next_prompt = true;
        setShownCounts((prev) => ({ ...prev, next_prompt: prev.next_prompt + 1 }));
      }
    } else {
      activeShownRef.current.next_prompt = false;
    }
  }, [nextPrompt]);

  useEffect(() => {
    if (liveGhost) {
      if (!activeShownRef.current.live_ghost) {
        activeShownRef.current.live_ghost = true;
        setShownCounts((prev) => ({ ...prev, live_ghost: prev.live_ghost + 1 }));
      }
    } else {
      activeShownRef.current.live_ghost = false;
    }
  }, [liveGhost]);

  const emitFeedback = useCallback((kind: PredictKind, outcome: 'accepted' | 'dismissed') => {
    void Promise.resolve(predictFeedback(kind, outcome)).catch(() => {});
  }, []);

  const acceptChip = useCallback(
    (chip: PredictionChip): string => {
      if (chip.origin === 'model') {
        activeShownRef.current.reply_chips = false;
        emitFeedback('reply_chips', 'accepted');
      }
      setDismissedTurnKey((prev) => ({ ...prev, reply_chips: turnKey }));
      replyChipsReq.clear();
      return chip.prompt;
    },
    [emitFeedback, replyChipsReq, turnKey],
  );

  const acceptNextPrompt = useCallback((): string | null => {
    if (!nextPrompt) return null;
    const text = nextPrompt;
    activeShownRef.current.next_prompt = false;
    emitFeedback('next_prompt', 'accepted');
    setDismissedTurnKey((prev) => ({ ...prev, next_prompt: turnKey }));
    nextPromptReq.clear();
    return text;
  }, [emitFeedback, nextPrompt, nextPromptReq, turnKey]);

  const acceptLiveGhost = useCallback((): string => {
    if (!liveGhost) return '';
    const suffix = liveGhost;
    activeShownRef.current.live_ghost = false;
    emitFeedback('live_ghost', 'accepted');
    liveGhostReq.clear();
    return suffix;
  }, [emitFeedback, liveGhost, liveGhostReq]);

  const dismissKind = useCallback(
    (kind: PredictKind) => {
      const wasShown = activeShownRef.current[kind];
      activeShownRef.current[kind] = false;
      if (kind === 'live_ghost') {
        liveGhostReq.dismiss();
      } else if (kind === 'next_prompt') {
        setDismissedTurnKey((prev) => ({ ...prev, next_prompt: turnKey }));
        nextPromptReq.dismiss();
      } else {
        setDismissedTurnKey((prev) => ({ ...prev, reply_chips: turnKey }));
        replyChipsReq.dismiss();
      }
      if (wasShown) {
        emitFeedback(kind, 'dismissed');
      }
    },
    [emitFeedback, liveGhostReq, nextPromptReq, replyChipsReq, turnKey],
  );

  return {
    status,
    statusLoading,
    toggles,
    userOverrides,
    setKindToggle,
    resetKindToggle,
    chips,
    nextPrompt,
    liveGhost,
    shownCounts,
    acceptChip,
    acceptNextPrompt,
    acceptLiveGhost,
    dismissKind,
    refreshStatus,
  };
}
