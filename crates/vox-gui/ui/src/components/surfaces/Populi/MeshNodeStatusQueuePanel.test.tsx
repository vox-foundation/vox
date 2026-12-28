import React from 'react';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { PitySchedulerStatusDto } from '../../../transport/projectTabsRpc';
import {
  MeshNodeStatusQueuePanel,
  type MeshStatusNodeCardData,
} from './MeshNodeStatusQueuePanel';

const LOCAL_NODE: MeshStatusNodeCardData = {
  id: 'local-host',
  label: 'Workstation',
  pool: 'local',
  status: 'active',
  isLocalHost: true,
  cpuPct: 42,
  vramUsedGb: 8.5,
  vramTotalGb: 24,
  memoryFreeGb: 32,
  diskFreeGb: 410,
  packetLossPct: 0,
  rttMs: 1,
  loadedModels: ['qwen3-coder'],
  healthWarnings: ['Low disk headroom'],
};

const REMOTE_UNPROBED_NODE: MeshStatusNodeCardData = {
  id: 'peer-02',
  label: 'Studio Mini',
  pool: 'lan',
  status: 'paused',
  isLocalHost: false,
  cpuPct: null,
  vramUsedGb: null,
  vramTotalGb: null,
  memoryFreeGb: null,
  diskFreeGb: null,
  packetLossPct: null,
  rttMs: null,
};

const ACTIVE_PITY_STATUS: PitySchedulerStatusDto = {
  active_local_model: 'qwen3-coder',
  foreground_share_pct: 70,
  entries: [
    {
      task_id: 'task-starving-1',
      agent_source: 'ui_tab',
      breakdown: {
        task_id: 'task-starving-1',
        project_id: 'proj-alpha',
        tier: 'background_autonomous',
        base_weight: 10,
        wait_ms: 4000,
        grace_remaining_ms: 0,
        pity_bonus: 2.5,
        ceiling_remaining_ms: 10000,
        ceiling_override: false,
        affinity_bonus: 3,
        swap_penalty: 0,
        total_score: 15.5,
        queue_position: 1,
        dispatch_target: 'local_gpu',
        model_resident: 'qwen3-coder',
      },
    },
  ],
};

describe('MeshNodeStatusQueuePanel', () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('disables Pause, Drain, and Remove on isLocalHost nodes and triggers callbacks on remote nodes', () => {
    const onLifecycleAction = vi.fn();

    render(
      <MeshNodeStatusQueuePanel
        nodes={[LOCAL_NODE, REMOTE_UNPROBED_NODE]}
        density="detailed"
        pityStatus={null}
        onLifecycleAction={onLifecycleAction}
      />,
    );

    const localPause = screen.getByTestId('mesh-node-local-host-pause');
    const localDrain = screen.getByTestId('mesh-node-local-host-drain');
    const localRemove = screen.getByTestId('mesh-node-local-host-remove');

    expect(localPause).toBeDisabled();
    expect(localPause).toHaveAttribute('aria-disabled', 'true');
    expect(localPause).toHaveAttribute('title', expect.stringMatching(/self-node guard/i));
    expect(localDrain).toBeDisabled();
    expect(localRemove).toBeDisabled();

    const remoteResume = screen.getByTestId('mesh-node-peer-02-resume');
    const remoteDrain = screen.getByTestId('mesh-node-peer-02-drain');
    const remoteQuarantine = screen.getByTestId('mesh-node-peer-02-quarantine');
    const remoteRemove = screen.getByTestId('mesh-node-peer-02-remove');

    expect(remoteResume).not.toBeDisabled();
    fireEvent.click(remoteResume);
    fireEvent.click(remoteDrain);
    fireEvent.click(remoteQuarantine);

    // First click arms inline confirmation and must NOT fire remove immediately.
    fireEvent.click(remoteRemove);
    expect(onLifecycleAction).not.toHaveBeenCalledWith('peer-02', 'remove');
    fireEvent.click(screen.getByTestId('mesh-node-peer-02-cancel-remove'));
    expect(onLifecycleAction).not.toHaveBeenCalledWith('peer-02', 'remove');

    fireEvent.click(screen.getByTestId('mesh-node-peer-02-remove'));
    fireEvent.click(screen.getByTestId('mesh-node-peer-02-confirm-remove'));

    expect(onLifecycleAction).toHaveBeenCalledWith('peer-02', 'resume');
    expect(onLifecycleAction).toHaveBeenCalledWith('peer-02', 'drain');
    expect(onLifecycleAction).toHaveBeenCalledWith('peer-02', 'quarantine');
    expect(onLifecycleAction).toHaveBeenCalledWith('peer-02', 'remove');
  });

  it('renders em-dash for unprobed null/undefined metrics and displays loaded models and warnings', () => {
    render(
      <MeshNodeStatusQueuePanel
        nodes={[LOCAL_NODE, REMOTE_UNPROBED_NODE]}
        density="detailed"
        pityStatus={null}
        onLifecycleAction={vi.fn()}
      />,
    );

    const remoteCard = screen.getByTestId('mesh-node-card-peer-02');
    expect(remoteCard.querySelectorAll('dd')).toHaveLength(6);
    for (const dd of remoteCard.querySelectorAll('dd')) {
      expect(dd.textContent).toBe('—');
      expect(dd).toHaveAttribute('title', 'Unprobed');
    }

    const localCard = screen.getByTestId('mesh-node-card-local-host');
    expect(localCard).toHaveTextContent('qwen3-coder');
    expect(localCard).toHaveTextContent('Low disk headroom');
  });

  it('renders dense table rows in compact mode and still enforces isLocalHost guard', () => {
    render(
      <MeshNodeStatusQueuePanel
        nodes={[LOCAL_NODE, REMOTE_UNPROBED_NODE]}
        density="compact"
        pityStatus={null}
        onLifecycleAction={vi.fn()}
      />,
    );

    expect(screen.getByTestId('mesh-nodes-compact-list')).toBeInTheDocument();
    expect(screen.getByTestId('mesh-node-row-local-host')).toBeInTheDocument();
    expect(screen.getByTestId('mesh-node-row-peer-02')).toBeInTheDocument();
    expect(screen.getByTestId('mesh-node-local-host-pause')).toBeDisabled();
    expect(screen.getByTestId('mesh-node-local-host-drain')).toBeDisabled();
    expect(screen.getByTestId('mesh-node-local-host-remove')).toBeDisabled();
  });

  it('advances pity-timer aging every 1s only when queue entries exist', () => {
    vi.useFakeTimers();
    const setIntervalSpy = vi.spyOn(window, 'setInterval');
    const clearIntervalSpy = vi.spyOn(window, 'clearInterval');

    const { rerender, unmount } = render(
      <MeshNodeStatusQueuePanel
        nodes={[REMOTE_UNPROBED_NODE]}
        density="detailed"
        pityStatus={{ entries: [], foreground_share_pct: 0 }}
        onLifecycleAction={vi.fn()}
      />,
    );

    expect(screen.getByText('Scheduler queue is idle.')).toBeInTheDocument();
    expect(setIntervalSpy).not.toHaveBeenCalled();

    rerender(
      <MeshNodeStatusQueuePanel
        nodes={[REMOTE_UNPROBED_NODE]}
        density="detailed"
        pityStatus={ACTIVE_PITY_STATUS}
        activeProjectId="proj-alpha"
        onLifecycleAction={vi.fn()}
      />,
    );

    expect(setIntervalSpy).toHaveBeenCalledTimes(1);
    expect(setIntervalSpy).toHaveBeenCalledWith(expect.any(Function), 1000);
    expect(screen.getByText('ceiling 10s')).toBeInTheDocument();

    act(() => {
      vi.advanceTimersByTime(3000);
    });
    expect(screen.getByText('ceiling 7s')).toBeInTheDocument();

    rerender(
      <MeshNodeStatusQueuePanel
        nodes={[REMOTE_UNPROBED_NODE]}
        density="detailed"
        pityStatus={{ entries: [], foreground_share_pct: 0 }}
        onLifecycleAction={vi.fn()}
      />,
    );

    expect(clearIntervalSpy).toHaveBeenCalled();
    unmount();
  });
});
