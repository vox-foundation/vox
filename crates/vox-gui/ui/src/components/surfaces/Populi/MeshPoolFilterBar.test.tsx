import React from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { MeshPoolFilterBar } from './MeshPoolFilterBar';

describe('MeshPoolFilterBar', () => {
  it('emits search, GPU-only toggle, density toggle, and displays counts', () => {
    const onSearchChange = vi.fn();
    const onPoolChange = vi.fn();
    const onStatusChange = vi.fn();
    const onGpuOnlyChange = vi.fn();
    const onDensityChange = vi.fn();

    render(
      <MeshPoolFilterBar
        search=""
        onSearchChange={onSearchChange}
        pool="all"
        onPoolChange={onPoolChange}
        status="all"
        onStatusChange={onStatusChange}
        gpuOnly={false}
        onGpuOnlyChange={onGpuOnlyChange}
        density="detailed"
        onDensityChange={onDensityChange}
        totalCount={12}
        filteredCount={4}
      />,
    );

    expect(screen.getByTestId('mesh-filter-count')).toHaveTextContent('4 / 12');

    fireEvent.change(screen.getByTestId('mesh-filter-search'), {
      target: { value: 'gpu-01' },
    });
    expect(onSearchChange).toHaveBeenCalledWith('gpu-01');

    fireEvent.click(screen.getByTestId('mesh-filter-gpu'));
    expect(onGpuOnlyChange).toHaveBeenCalledWith(true);

    fireEvent.click(screen.getByTestId('mesh-density-compact'));
    expect(onDensityChange).toHaveBeenCalledWith('compact');

    fireEvent.click(screen.getByTestId('mesh-density-detailed'));
    expect(onDensityChange).toHaveBeenCalledWith('detailed');
  });

  it('renders VoxSelect triggers for pool and status filters with no raw select elements', () => {
    const onPoolChange = vi.fn();
    const onStatusChange = vi.fn();

    const { container } = render(
      <MeshPoolFilterBar
        search=""
        onSearchChange={vi.fn()}
        pool="lan"
        onPoolChange={onPoolChange}
        status="active"
        onStatusChange={onStatusChange}
        gpuOnly
        onGpuOnlyChange={vi.fn()}
        density="compact"
        onDensityChange={vi.fn()}
        totalCount={8}
        filteredCount={3}
      />,
    );

    expect(container.querySelectorAll('select')).toHaveLength(0);
    expect(screen.getByTestId('mesh-filter-pool')).toHaveAttribute('data-slot', 'select-trigger');
    expect(screen.getByTestId('mesh-filter-pool')).toHaveTextContent('LAN');
    expect(screen.getByTestId('mesh-filter-status')).toHaveAttribute('data-slot', 'select-trigger');
    expect(screen.getByTestId('mesh-filter-status')).toHaveTextContent('Active');
    expect(screen.getByTestId('mesh-filter-gpu')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByTestId('mesh-density-compact')).toHaveAttribute('aria-pressed', 'true');
  });

  it('supports changing pool and status via VoxSelect dropdown options', () => {
    const onPoolChange = vi.fn();
    const onStatusChange = vi.fn();

    render(
      <MeshPoolFilterBar
        search=""
        onSearchChange={vi.fn()}
        pool="all"
        onPoolChange={onPoolChange}
        status="all"
        onStatusChange={onStatusChange}
        gpuOnly={false}
        onGpuOnlyChange={vi.fn()}
        density="detailed"
        onDensityChange={vi.fn()}
        totalCount={10}
        filteredCount={10}
      />,
    );

    fireEvent.keyDown(screen.getByTestId('mesh-filter-pool'), { key: 'ArrowDown' });
    fireEvent.click(screen.getByRole('option', { name: 'Tailscale' }));
    expect(onPoolChange).toHaveBeenCalledWith('tailscale');

    fireEvent.keyDown(screen.getByTestId('mesh-filter-status'), { key: 'ArrowDown' });
    fireEvent.click(screen.getByRole('option', { name: 'Draining' }));
    expect(onStatusChange).toHaveBeenCalledWith('draining');
  });
});
