import { useCallback, useEffect, useRef, useState } from 'react';

export interface GhostRequestContext {
  signal: AbortSignal;
  epoch: number;
  onCancel: (cb: () => void) => void;
}

export interface UseGhostRequestOptions<TResult> {
  enabled: boolean;
  queryKey: string;
  debounceMs?: number;
  fetcher: (ctx: GhostRequestContext) => Promise<TResult | null | undefined>;
  /** Return true when a resolved response was superseded server-side and should be ignored. */
  isSuperseded?: (result: TResult) => boolean;
  onSuperseded?: () => void;
}

export interface UseGhostRequestState<TResult> {
  data: TResult | null;
  loading: boolean;
  dismiss: () => void;
  cancel: () => void;
  clear: () => void;
}

/**
 * Shared debounced/cancellable completion request hook.
 * Uses a monotonic request epoch + `AbortController` + registered cancellation callbacks
 * so stale completions never overwrite newer input and superseded requests cancel cleanly.
 */
export function useGhostRequest<TResult>({
  enabled,
  queryKey,
  debounceMs = 150,
  fetcher,
  isSuperseded,
  onSuperseded,
}: UseGhostRequestOptions<TResult>): UseGhostRequestState<TResult> {
  const [data, setData] = useState<TResult | null>(null);
  const [loading, setLoading] = useState(false);

  const epochRef = useRef(0);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const abortRef = useRef<AbortController | null>(null);
  const cancelCbsRef = useRef<Array<() => void>>([]);

  const fetcherRef = useRef(fetcher);
  fetcherRef.current = fetcher;
  const isSupersededRef = useRef(isSuperseded);
  isSupersededRef.current = isSuperseded;
  const onSupersededRef = useRef(onSuperseded);
  onSupersededRef.current = onSuperseded;

  const abortInFlight = useCallback(() => {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    if (abortRef.current) {
      abortRef.current.abort();
      abortRef.current = null;
    }
    if (cancelCbsRef.current.length > 0) {
      const cbs = cancelCbsRef.current.splice(0);
      for (const cb of cbs) {
        try {
          cb();
        } catch {
          // ignore cleanup errors
        }
      }
    }
  }, []);

  const cancel = useCallback(() => {
    epochRef.current += 1;
    abortInFlight();
    setLoading(false);
  }, [abortInFlight]);

  const clear = useCallback(() => {
    cancel();
    setData(null);
  }, [cancel]);

  const dismiss = useCallback(() => {
    cancel();
    setData(null);
  }, [cancel]);

  useEffect(() => {
    epochRef.current += 1;
    abortInFlight();

    if (!enabled || !queryKey) {
      setData(null);
      setLoading(false);
      return;
    }

    const requestEpoch = epochRef.current;
    // Clear stale ghost immediately when queryKey changes so old completions do not linger.
    setData(null);

    const runFetch = () => {
      timerRef.current = null;
      if (epochRef.current !== requestEpoch) return;

      const controller = new AbortController();
      abortRef.current = controller;
      setLoading(true);

      const onCancel = (cb: () => void) => {
        if (controller.signal.aborted || epochRef.current !== requestEpoch) {
          cb();
          return;
        }
        cancelCbsRef.current.push(cb);
      };

      Promise.resolve(
        fetcherRef.current({ signal: controller.signal, epoch: requestEpoch, onCancel }),
      )
        .then((res) => {
          if (controller.signal.aborted || epochRef.current !== requestEpoch) return;
          if (res != null && isSupersededRef.current?.(res)) {
            onSupersededRef.current?.();
            return;
          }
          setData(res ?? null);
        })
        .catch(() => {
          if (controller.signal.aborted || epochRef.current !== requestEpoch) return;
          setData(null);
        })
        .finally(() => {
          if (epochRef.current === requestEpoch) {
            if (abortRef.current === controller) abortRef.current = null;
            cancelCbsRef.current = [];
            setLoading(false);
          }
        });
    };

    if (debounceMs <= 0) {
      runFetch();
    } else {
      timerRef.current = setTimeout(runFetch, debounceMs);
    }

    return () => {
      epochRef.current += 1;
      abortInFlight();
    };
  }, [enabled, queryKey, debounceMs, abortInFlight]);

  return { data, loading, dismiss, cancel, clear };
}
