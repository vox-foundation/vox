import React from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { CapabilitiesPanel } from './CapabilitiesPanel';

describe('CapabilitiesPanel', () => {
  it('renders collapsed summary and expands to show GSD precedence, sync badges, and controls', async () => {
    const onUnloadSkill = vi.fn();
    const onTriggerModeChange = vi.fn();
    const onSaveOverlay = vi.fn();
    const onUnloadMcp = vi.fn();
    const onEvictSpoke = vi.fn();

    render(
      <CapabilitiesPanel
        skills={[
          {
            id: 'gsd-plan-phase',
            name: 'gsd-plan-phase',
            precedence: 'gsd_primary',
            triggerMode: 'auto_trigger',
            syncState: 'in_sync',
            active: true,
            estimatedTokens: 320,
            passRateLiftPct: 12,
            suggestedTweak: null,
            instructions: 'Plan atomic slices cleanly.',
            scopeFilter: 'vox',
          },
          {
            id: 'brainstorming',
            name: 'brainstorming',
            precedence: 'brainstorm_upstream',
            triggerMode: 'manual_slash_only',
            syncState: 'local_only',
            active: false,
            estimatedTokens: 510,
            passRateLiftPct: null,
            suggestedTweak: 'Tighten anti-triggers',
            instructions: 'Explore options before GSD.',
          },
        ]}
        mcpServers={[
          { id: 'mcp__github', name: 'github', toolCount: 6, estimatedTokens: 840, active: true },
        ]}
        spokes={[
          { id: 'vox-arch', vramMb: 2400, active: true },
        ]}
        onUnloadSkill={onUnloadSkill}
        onTriggerModeChange={onTriggerModeChange}
        onSaveOverlay={onSaveOverlay}
        onUnloadMcp={onUnloadMcp}
        onEvictSpoke={onEvictSpoke}
      />,
    );

    const toggle = screen.getByTestId('chat-capabilities-toggle');
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(toggle).toHaveAttribute('title', expect.stringContaining('What it is:'));
    expect(toggle).toHaveAttribute('title', expect.stringContaining('Why it exists:'));
    fireEvent.click(toggle);

    expect(screen.getByText('GSD Primary')).toBeInTheDocument();
    expect(screen.getByText('Brainstorm Pre-GSD')).toBeInTheDocument();
    expect(screen.getByText('Unproven · 510 tok')).toBeInTheDocument();
    expect(screen.getByText('+12% pass lift · 320 tok')).toBeInTheDocument();
    expect(screen.getByText('Suggested tweak: Tighten anti-triggers')).toBeInTheDocument();

    fireEvent.keyDown(screen.getByTestId('capability-trigger-gsd-plan-phase'), {
      key: 'ArrowDown',
    });
    const pinnedOpt = await screen.findByRole('option', { name: /Pinned On/i });
    fireEvent.click(pinnedOpt);
    expect(onTriggerModeChange).toHaveBeenCalledWith('gsd-plan-phase', 'pinned_on');

    fireEvent.click(screen.getByTestId('capability-edit-gsd-plan-phase'));
    fireEvent.change(screen.getByLabelText('Overlay instructions for gsd-plan-phase'), {
      target: { value: 'Updated local overlay rule' },
    });
    fireEvent.click(screen.getByTestId('capability-save-gsd-plan-phase'));
    expect(onSaveOverlay).toHaveBeenCalledWith('gsd-plan-phase', 'Updated local overlay rule', 'vox');

    fireEvent.click(screen.getByTestId('capability-unload-skill-gsd-plan-phase'));
    expect(onUnloadSkill).toHaveBeenCalledWith('gsd-plan-phase');

    fireEvent.click(screen.getByTestId('capability-unload-mcp-mcp__github'));
    expect(onUnloadMcp).toHaveBeenCalledWith('mcp__github');

    fireEvent.click(screen.getByTestId('capability-evict-spoke-vox-arch'));
    expect(onEvictSpoke).toHaveBeenCalledWith('vox-arch');
  });
});
