import { useCallback, useEffect, useState } from 'react';
import { useLocalStorage } from '../../../hooks/useLocalStorage';
import { voxTransport } from '../../../transport';

export const MESH_CONNECT_DISMISSED_KEY = 'vox_mesh_connect_banner_dismissed';
export const MESH_CONNECT_PREF_KEY = 'vox.mesh.connect_banner_dismissed.v1';
export const MESH_CONNECT_REPLAY_EVENT = 'vox:mesh-connect-replay';
export const MESH_CONNECT_SYNC_EVENT = 'vox:mesh-connect-sync';

export interface MeshConnectBannerGateResult {
  visible: boolean;
  persistedDismissed: boolean;
  sessionHidden: boolean;
  manualOpen: boolean;
  openBanner: () => void;
  hideForSession: () => void;
  dismissPersistently: () => void;
  restoreBanner: () => void;
}

function parseDismissedValue(raw: string | null): boolean | null {
  if (raw === 'true') return true;
  if (raw === 'false') return false;
  return null;
}

/** Visibility gate + local/backend persistence for the Mesh computer connection banner. */
export function useMeshConnectBannerGate(): MeshConnectBannerGateResult {
  const [persistedDismissed, setPersistedDismissed] = useLocalStorage<boolean>(
    MESH_CONNECT_DISMISSED_KEY,
    false,
  );
  const [sessionHidden, setSessionHidden] = useState(false);
  const [manualOpen, setManualOpen] = useState(false);

  useEffect(() => {
    if (typeof voxTransport?.getGuiPreference !== 'function') return;
    let cancelled = false;
    void Promise.resolve(voxTransport.getGuiPreference(MESH_CONNECT_PREF_KEY))
      .then((value) => {
        if (cancelled) return;
        const parsed = parseDismissedValue(value);
        if (parsed !== null) {
          setPersistedDismissed(parsed);
        }
      })
      .catch(() => {
        // Offline or unmocked transport; fall back to localStorage value.
      });
    return () => {
      cancelled = true;
    };
  }, [setPersistedDismissed]);

  useEffect(() => {
    if (typeof window === 'undefined') return;

    const handleReplay = () => {
      setSessionHidden(false);
      setManualOpen(true);
    };

    const handleSync = (event: Event) => {
      if (event instanceof CustomEvent && typeof event.detail?.dismissed === 'boolean') {
        setPersistedDismissed(event.detail.dismissed);
        return;
      }
      try {
        const parsed = parseDismissedValue(window.localStorage.getItem(MESH_CONNECT_DISMISSED_KEY));
        if (parsed !== null) {
          setPersistedDismissed(parsed);
        }
      } catch {
        // Ignore storage read failures.
      }
    };

    const handleStorage = (event: StorageEvent) => {
      if (event.key !== MESH_CONNECT_DISMISSED_KEY) return;
      const parsed = parseDismissedValue(event.newValue);
      if (parsed !== null) {
        setPersistedDismissed(parsed);
      }
    };

    window.addEventListener(MESH_CONNECT_REPLAY_EVENT, handleReplay);
    window.addEventListener(MESH_CONNECT_SYNC_EVENT, handleSync);
    window.addEventListener('storage', handleStorage);
    return () => {
      window.removeEventListener(MESH_CONNECT_REPLAY_EVENT, handleReplay);
      window.removeEventListener(MESH_CONNECT_SYNC_EVENT, handleSync);
      window.removeEventListener('storage', handleStorage);
    };
  }, [setPersistedDismissed]);

  const openBanner = useCallback(() => {
    setManualOpen(true);
    setSessionHidden(false);
  }, []);

  const hideForSession = useCallback(() => {
    setManualOpen(false);
    setSessionHidden(true);
  }, []);

  const dismissPersistently = useCallback(() => {
    setPersistedDismissed(true);
    setManualOpen(false);
    setSessionHidden(true);
    if (typeof window !== 'undefined') {
      try {
        window.localStorage.setItem(MESH_CONNECT_DISMISSED_KEY, JSON.stringify(true));
      } catch {
        // Ignore storage write failures.
      }
    }
    if (typeof voxTransport?.setGuiPreference === 'function') {
      void Promise.resolve(voxTransport.setGuiPreference(MESH_CONNECT_PREF_KEY, 'true')).catch(
        () => {},
      );
    }
    if (typeof window !== 'undefined') {
      window.dispatchEvent(
        new CustomEvent(MESH_CONNECT_SYNC_EVENT, { detail: { dismissed: true } }),
      );
    }
  }, [setPersistedDismissed]);

  const restoreBanner = useCallback(() => {
    setPersistedDismissed(false);
    setSessionHidden(false);
    setManualOpen(true);
    if (typeof window !== 'undefined') {
      try {
        window.localStorage.setItem(MESH_CONNECT_DISMISSED_KEY, JSON.stringify(false));
      } catch {
        // Ignore storage write failures.
      }
    }
    if (typeof voxTransport?.setGuiPreference === 'function') {
      void Promise.resolve(voxTransport.setGuiPreference(MESH_CONNECT_PREF_KEY, 'false')).catch(
        () => {},
      );
    }
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent(MESH_CONNECT_REPLAY_EVENT));
      window.dispatchEvent(
        new CustomEvent(MESH_CONNECT_SYNC_EVENT, { detail: { dismissed: false } }),
      );
    }
  }, [setPersistedDismissed]);

  const visible = manualOpen || (!persistedDismissed && !sessionHidden);

  return {
    visible,
    persistedDismissed,
    sessionHidden,
    manualOpen,
    openBanner,
    hideForSession,
    dismissPersistently,
    restoreBanner,
  };
}
