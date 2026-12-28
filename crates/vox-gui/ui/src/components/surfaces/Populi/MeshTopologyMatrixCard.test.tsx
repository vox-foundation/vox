import React from 'react';
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { MeshTopologyMatrixCard, type TopologyMatrixNode } from './MeshTopologyMatrixCard';

const SAMPLE_NODES: TopologyMatrixNode[] = [
  {
    id: 'local-mac',
    label: 'Mac Studio M3',
    subtitle: 'Unified 128GB',
    pool: 'local',
    status: 'active',
    rttMs: 1,
    vramSummary: '18.1 / 128 GB',
    isLocalHost: true,
    cpuPct: 24,
    vramUsedGb: 18.1,
    vramTotalGb: 128,
    memoryFreeGb: 94.5,
    diskFreeGb: 612,
    packetLossPct: 0,
    loadedModels: ['qwen3-32b', 'vox-embed-v2', 'ignored-third-model'],
  },
  {
    id: 'lan-rig',
    label: 'RTX 4090 Workstation',
    pool: 'lan',
    status: 'degraded',
    rttMs: 14,
    vramSummary: '12.0 / 24 GB',
    cpuPct: 71,
    vramUsedGb: 12,
    vramTotalGb: 24,
    memoryFreeGb: 31.2,
    diskFreeGb: 240,
    packetLossPct: 1.4,
    loadedModels: ['qwen3-14b-q4'],
  },
  {
    id: 'cloud-gpu',
    label: 'Cloud A100',
    pool: 'cloud',
    status: 'offline',
    rttMs: null,
    vramSummary: null,
  },
];

describe('MeshTopologyMatrixCard', () => {
  it('renders SVG topology with required testids, first rect semantic fill, and Orchestrator hub', () => {
    render(
      <MeshTopologyMatrixCard
        nodes={SAMPLE_NODES}
        selectedNodeId="local-mac"
        sourceLabel="LIVE QUIC"
        gossipCadenceMs={2500}
        onSelectNode={vi.fn()}
      />,
    );

    expect(screen.getByTestId('populi-topology-stage')).toBeInTheDocument();
    expect(screen.getByText('GOSSIP 2500MS')).toBeInTheDocument();
    const svg = screen.getByTestId('populi-quic-topology-svg');
    expect(svg).toBeInTheDocument();
    expect(svg.getAttribute('data-cv-chart')).toBe('true');
    expect(svg.getAttribute('viewBox')).toMatch(/^0 0 780 /);

    const firstRect = svg.querySelector('rect');
    expect(firstRect).not.toBeNull();
    expect(firstRect?.getAttribute('fill')).toBe('var(--color-bg-surface)');

    expect(screen.getByText('Orchestrator')).toBeInTheDocument();
    expect(screen.getByTestId('populi-topology-node-local-mac')).toBeInTheDocument();
    expect(screen.getByTestId('populi-topology-node-lan-rig')).toBeInTheDocument();
    expect(screen.getByTestId('populi-topology-node-cloud-gpu')).toBeInTheDocument();
  });

  it('invokes onSelectNode on click, Enter, and Space key interactions', () => {
    const onSelectNode = vi.fn();
    render(
      <MeshTopologyMatrixCard
        nodes={SAMPLE_NODES}
        selectedNodeId={null}
        sourceLabel="LIVE QUIC"
        onSelectNode={onSelectNode}
      />,
    );

    const lanNode = screen.getByTestId('populi-topology-node-lan-rig');
    fireEvent.click(lanNode);
    expect(onSelectNode).toHaveBeenCalledWith('lan-rig');

    const cloudNode = screen.getByTestId('populi-topology-node-cloud-gpu');
    fireEvent.keyDown(cloudNode, { key: 'Enter' });
    expect(onSelectNode).toHaveBeenCalledWith('cloud-gpu');

    fireEvent.keyDown(lanNode, { key: ' ' });
    expect(onSelectNode).toHaveBeenCalledWith('lan-rig');
    expect(onSelectNode).toHaveBeenCalledTimes(3);
  });

  it('places WhatWhyTooltip in the card header outside SVG node buttons', () => {
    render(
      <MeshTopologyMatrixCard
        nodes={SAMPLE_NODES}
        selectedNodeId="local-mac"
        sourceLabel="LIVE QUIC"
        onSelectNode={vi.fn()}
      />,
    );

    const tooltipBtn = screen.getByRole('button', { name: 'About Mesh Topology' });
    expect(tooltipBtn).toBeInTheDocument();
    const svg = screen.getByTestId('populi-quic-topology-svg');
    expect(svg.contains(tooltipBtn)).toBe(false);
  });

  it('updates mesh-topology-hover-hud with live CPU, VRAM, RTT, and models on hover', () => {
    render(
      <MeshTopologyMatrixCard
        nodes={SAMPLE_NODES}
        selectedNodeId="local-mac"
        sourceLabel="LIVE QUIC"
        onSelectNode={vi.fn()}
      />,
    );

    const hud = screen.getByTestId('mesh-topology-hover-hud');
    expect(within(hud).getByText('Mac Studio M3')).toBeInTheDocument();
    expect(within(hud).getByText('24%')).toBeInTheDocument();
    expect(within(hud).getByText('18.1 / 128 GB')).toBeInTheDocument();
    expect(within(hud).getByText('1ms')).toBeInTheDocument();
    expect(within(hud).getByText('qwen3-32b')).toBeInTheDocument();
    expect(within(hud).getByText('vox-embed-v2')).toBeInTheDocument();
    expect(within(hud).queryByText('ignored-third-model')).not.toBeInTheDocument();

    const lanNode = screen.getByTestId('populi-topology-node-lan-rig');
    fireEvent.mouseEnter(lanNode);
    expect(within(hud).getByText('RTX 4090 Workstation')).toBeInTheDocument();
    expect(within(hud).getByText('71%')).toBeInTheDocument();
    expect(within(hud).getByText('12 / 24 GB')).toBeInTheDocument();
    expect(within(hud).getByText('14ms')).toBeInTheDocument();
    expect(within(hud).getByText('qwen3-14b-q4')).toBeInTheDocument();

    fireEvent.mouseLeave(lanNode);
    expect(within(hud).getByText('Mac Studio M3')).toBeInTheDocument();
  });

  it('wires Send Test Bits to active node and Broadcast Pulse to onBroadcastBits', () => {
    const onSendTestBits = vi.fn();
    const onBroadcastBits = vi.fn();
    render(
      <MeshTopologyMatrixCard
        nodes={SAMPLE_NODES}
        selectedNodeId="local-mac"
        sourceLabel="LIVE QUIC"
        onSelectNode={vi.fn()}
        onSendTestBits={onSendTestBits}
        onBroadcastBits={onBroadcastBits}
      />,
    );

    const sendBtn = screen.getByTestId('mesh-topology-send-bits-btn');
    fireEvent.click(sendBtn);
    expect(onSendTestBits).toHaveBeenCalledWith('local-mac');

    fireEvent.mouseEnter(screen.getByTestId('populi-topology-node-lan-rig'));
    fireEvent.click(sendBtn);
    expect(onSendTestBits).toHaveBeenCalledWith('lan-rig');

    const broadcastBtn = screen.getByTestId('mesh-topology-broadcast-bits-btn');
    fireEvent.click(broadcastBtn);
    expect(onBroadcastBits).toHaveBeenCalledTimes(1);
  });

  it('renders packet receipt pill cleanly for both ok: true and ok: false', () => {
    const { rerender } = render(
      <MeshTopologyMatrixCard
        nodes={SAMPLE_NODES}
        selectedNodeId="local-mac"
        sourceLabel="LIVE QUIC"
        onSelectNode={vi.fn()}
        lastPacketReceipt={{
          targetId: 'lan-rig',
          bytes: 64,
          rttMs: 7,
          ok: true,
          atMs: 1700000000000,
        }}
      />,
    );

    const receipt = screen.getByTestId('mesh-topology-packet-receipt');
    expect(receipt).toHaveTextContent('64B pulse');
    expect(receipt).toHaveTextContent('lan-rig');
    expect(receipt).toHaveTextContent('7ms');

    rerender(
      <MeshTopologyMatrixCard
        nodes={SAMPLE_NODES}
        selectedNodeId="local-mac"
        sourceLabel="LIVE QUIC"
        onSelectNode={vi.fn()}
        lastPacketReceipt={{
          targetId: 'cloud-gpu',
          bytes: 64,
          rttMs: null,
          ok: false,
          atMs: 1700000005000,
        }}
      />,
    );

    const failedReceipt = screen.getByTestId('mesh-topology-packet-receipt');
    expect(failedReceipt).toHaveTextContent('64B pulse');
    expect(failedReceipt).toHaveTextContent('cloud-gpu');
    expect(failedReceipt).toHaveTextContent('failed');
  });

  it('renders an honest empty state when no nodes are connected', () => {
    render(
      <MeshTopologyMatrixCard
        nodes={[]}
        selectedNodeId={null}
        sourceLabel="OFFLINE"
        onSelectNode={vi.fn()}
      />,
    );

    expect(screen.getByTestId('populi-topology-stage')).toBeInTheDocument();
    expect(screen.getByTestId('populi-topology-empty')).toBeInTheDocument();
    expect(screen.getByText('No mesh nodes connected')).toBeInTheDocument();
    expect(screen.getByTestId('populi-quic-topology-svg')).toHaveAttribute(
      'data-cv-chart',
      'true',
    );
    expect(screen.getByTestId('mesh-topology-send-bits-btn')).toBeDisabled();
    expect(screen.getByTestId('mesh-topology-broadcast-bits-btn')).toBeDisabled();
  });
});
