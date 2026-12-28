import React from 'react';
import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MeshTopKpiStrip } from './MeshTopKpiStrip';

describe('MeshTopKpiStrip', () => {
  it('renders populated KPI metrics including VRAM, nodes, latency, routing mode, and active jobs', () => {
    render(
      <MeshTopKpiStrip
        vramUsedGb={18.1}
        vramTotalGb={128.0}
        nodesOnline={3}
        nodesTotal={4}
        avgLatencyMs={28}
        routingMode="Local First"
        activeJobs={5}
      />,
    );

    expect(screen.getByTestId('mesh-kpi-vram-value')).toHaveTextContent('18.1 / 128.0 GB');
    expect(screen.getByTestId('mesh-kpi-nodes-online-value')).toHaveTextContent('3 / 4');
    expect(screen.getByTestId('mesh-kpi-avg-latency-value')).toHaveTextContent('28ms');
    expect(screen.getByTestId('mesh-kpi-routing-mode-value')).toHaveTextContent('Local First');
    expect(screen.getByTestId('mesh-kpi-active-jobs-value')).toHaveTextContent('5');
    expect(screen.getByText('Routing Mode')).toBeInTheDocument();
  });

  it('renders honest em-dash placeholders when nullable metrics are null without fabricating values', () => {
    render(
      <MeshTopKpiStrip
        vramUsedGb={null}
        vramTotalGb={null}
        nodesOnline={0}
        nodesTotal={2}
        avgLatencyMs={null}
        routingMode="Hybrid Balanced"
        activeJobs={null}
      />,
    );

    expect(screen.getByTestId('mesh-kpi-vram-value')).toHaveTextContent('—');
    expect(screen.getByTestId('mesh-kpi-avg-latency-value')).toHaveTextContent('—');
    expect(screen.getByTestId('mesh-kpi-active-jobs-value')).toHaveTextContent('—');
    expect(screen.getByTestId('mesh-kpi-nodes-online-value')).toHaveTextContent('0 / 2');
  });

  it('renders WhatWhyTooltip trigger buttons as siblings with accessible labels and never nests buttons', () => {
    const { container } = render(
      <MeshTopKpiStrip
        vramUsedGb={8}
        vramTotalGb={24}
        nodesOnline={1}
        nodesTotal={1}
        avgLatencyMs={12}
        routingMode="Local Only"
        activeJobs={1}
      />,
    );

    expect(screen.getByRole('button', { name: 'About VRAM' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'About Nodes Online' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'About Avg Latency' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'About Routing Mode' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'About Jobs Active' })).toBeInTheDocument();
    expect(container.querySelector('button button')).toBeNull();
  });
});
