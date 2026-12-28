import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import { voxTransport } from '../../../transport';
import {
  MESH_CONNECT_DISMISSED_KEY,
  MESH_CONNECT_PREF_KEY,
  MESH_CONNECT_REPLAY_EVENT,
  useMeshConnectBannerGate,
} from './useMeshConnectBannerGate';

describe('useMeshConnectBannerGate', () => {
  beforeEach(() => {
    localStorage.clear();
    vi.restoreAllMocks();
  });

  it('defaults to visible when not dismissed', () => {
    const { result } = renderHook(() => useMeshConnectBannerGate());
    expect(result.current.visible).toBe(true);
    expect(result.current.persistedDismissed).toBe(false);
    expect(result.current.sessionHidden).toBe(false);
    expect(result.current.manualOpen).toBe(false);
  });

  it('hides for the current session and re-opens via openBanner', () => {
    const { result } = renderHook(() => useMeshConnectBannerGate());
    act(() => result.current.hideForSession());
    expect(result.current.visible).toBe(false);
    expect(result.current.sessionHidden).toBe(true);
    expect(result.current.persistedDismissed).toBe(false);

    act(() => result.current.openBanner());
    expect(result.current.visible).toBe(true);
    expect(result.current.sessionHidden).toBe(false);
    expect(result.current.manualOpen).toBe(true);
  });

  it('persists dismissal to localStorage and voxTransport.setGuiPreference', () => {
    const setPrefSpy = vi.spyOn(voxTransport, 'setGuiPreference').mockResolvedValue(undefined);
    const { result } = renderHook(() => useMeshConnectBannerGate());

    act(() => result.current.dismissPersistently());

    expect(result.current.visible).toBe(false);
    expect(result.current.persistedDismissed).toBe(true);
    expect(result.current.sessionHidden).toBe(true);
    expect(result.current.manualOpen).toBe(false);
    expect(localStorage.getItem(MESH_CONNECT_DISMISSED_KEY)).toBe('true');
    expect(setPrefSpy).toHaveBeenCalledWith(MESH_CONNECT_PREF_KEY, 'true');
  });

  it('restores banner, clears persistence, and dispatches replay event', () => {
    const setPrefSpy = vi.spyOn(voxTransport, 'setGuiPreference').mockResolvedValue(undefined);
    const replayListener = vi.fn();
    window.addEventListener(MESH_CONNECT_REPLAY_EVENT, replayListener);

    const { result } = renderHook(() => useMeshConnectBannerGate());
    act(() => result.current.dismissPersistently());
    expect(result.current.visible).toBe(false);

    act(() => result.current.restoreBanner());

    expect(result.current.visible).toBe(true);
    expect(result.current.persistedDismissed).toBe(false);
    expect(result.current.sessionHidden).toBe(false);
    expect(result.current.manualOpen).toBe(true);
    expect(localStorage.getItem(MESH_CONNECT_DISMISSED_KEY)).toBe('false');
    expect(setPrefSpy).toHaveBeenCalledWith(MESH_CONNECT_PREF_KEY, 'false');
    expect(replayListener).toHaveBeenCalledTimes(1);

    window.removeEventListener(MESH_CONNECT_REPLAY_EVENT, replayListener);
  });

  it('syncs a mounted hook when MESH_CONNECT_REPLAY_EVENT is dispatched from another instance', () => {
    const meshHook = renderHook(() => useMeshConnectBannerGate());
    const settingsHook = renderHook(() => useMeshConnectBannerGate());

    act(() => meshHook.result.current.dismissPersistently());
    expect(meshHook.result.current.visible).toBe(false);
    expect(settingsHook.result.current.persistedDismissed).toBe(true);

    act(() => settingsHook.result.current.restoreBanner());
    expect(meshHook.result.current.visible).toBe(true);
    expect(meshHook.result.current.persistedDismissed).toBe(false);
    expect(meshHook.result.current.manualOpen).toBe(true);
  });
});
