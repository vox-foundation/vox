import React from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import {
  MeshConnectComputerCard,
  type DiscoveredPeerItem,
  type EnrollmentTokenSummary,
} from './MeshConnectComputerCard';

const ACTIVE_TOKEN: EnrollmentTokenSummary = {
  tokenId: 'tok_abc123',
  tokenPreview: 'vox-enr-...9f21',
  expiresAtMs: Date.now() + 30 * 60 * 1000,
  label: 'studio-mac',
  revoked: false,
};

const PEERS: DiscoveredPeerItem[] = [
  {
    id: 'peer-lan-1',
    hostName: 'workstation-alpha',
    address: '192.168.1.42:4242',
    source: 'lan',
    needsTicket: false,
    osLabel: 'macOS arm64',
  },
  {
    id: 'peer-ts-2',
    hostName: 'gpu-rig-02',
    address: '100.64.0.12:4242',
    source: 'tailscale',
    needsTicket: true,
    osLabel: 'Linux x86_64',
  },
];

describe('MeshConnectComputerCard', () => {
  const writeTextMock = vi.fn().mockResolvedValue(undefined);

  beforeEach(() => {
    writeTextMock.mockClear();
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: writeTextMock },
    });
  });

  function renderCard(overrides?: Partial<React.ComponentProps<typeof MeshConnectComputerCard>>) {
    const props: React.ComponentProps<typeof MeshConnectComputerCard> = {
      activeToken: ACTIVE_TOKEN,
      discoveredPeers: PEERS,
      onMintToken: vi.fn(),
      onRevokeToken: vi.fn(),
      onRefreshDiscovery: vi.fn(),
      onAddDiscoveredPeer: vi.fn(),
      onCopyCommand: vi.fn(),
      onSelectInstaller: vi.fn(),
      onHideSession: vi.fn(),
      onDismissPersistent: vi.fn(),
      joinTicketPreview: 'tkt_demo_01',
      ...overrides,
    };
    const result = render(<MeshConnectComputerCard {...props} />);
    return { ...result, props };
  }

  it('renders zero <pre> tags and uses canonical voxlang.org URLs without vox.network', () => {
    const { container } = renderCard();

    expect(container.querySelectorAll('pre').length).toBe(0);
    expect(container.textContent).not.toContain('vox.network');
    expect(container.textContent).not.toContain('Clutch');
    expect(container.textContent).toContain('curl -fsSL https://voxlang.org/voxup | sh');
    expect(container.textContent).toContain('vox mesh join tkt_demo_01 --yes --label <host>');
    expect(container.textContent).toContain('--features populi');
    expect(container.textContent).toContain('aarch64 Linux prebuilt binaries are pending.');
  });

  it('switches between macOS / Linux and Windows bootstrap commands and copies accurately', async () => {
    const { props, container } = renderCard();

    fireEvent.click(screen.getByRole('tab', { name: 'Windows' }));
    expect(container.textContent).toContain('irm https://voxlang.org/voxup.ps1 | iex');
    expect(container.textContent).not.toContain('vox.network');

    const copyButtons = screen.getAllByRole('button', { name: /Copy Command/i });
    fireEvent.click(copyButtons[0]);
    expect(writeTextMock).toHaveBeenCalledWith('irm https://voxlang.org/voxup.ps1 | iex');
    await waitFor(() => {
      expect(props.onCopyCommand).toHaveBeenCalledWith(
        'Install command',
        'irm https://voxlang.org/voxup.ps1 | iex',
      );
    });

    fireEvent.click(copyButtons[1]);
    expect(writeTextMock).toHaveBeenCalledWith('vox mesh join tkt_demo_01 --yes --label <host>');
    await waitFor(() => {
      expect(props.onCopyCommand).toHaveBeenCalledWith(
        'Join command',
        'vox mesh join tkt_demo_01 --yes --label <host>',
      );
    });
  });

  it('fires Mint Token and Revoke callbacks', () => {
    const { props } = renderCard();

    fireEvent.click(screen.getByRole('button', { name: 'Mint Token' }));
    expect(props.onMintToken).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole('button', { name: 'Revoke' }));
    expect(props.onRevokeToken).toHaveBeenCalledWith('tok_abc123');
  });

  it('renders discovered peers, status pills, honest empty state, and fires Add Node / Refresh callbacks', () => {
    const { props } = renderCard();

    expect(screen.getByText('workstation-alpha')).toBeInTheDocument();
    expect(screen.getByText('Ready')).toBeInTheDocument();
    expect(screen.getByText('gpu-rig-02')).toBeInTheDocument();
    expect(screen.getByText('Needs Ticket')).toBeInTheDocument();

    const addButtons = screen.getAllByRole('button', { name: 'Add Node' });
    fireEvent.click(addButtons[1]);
    expect(props.onAddDiscoveredPeer).toHaveBeenCalledWith(PEERS[1]);

    fireEvent.click(screen.getByRole('button', { name: 'Refresh' }));
    expect(props.onRefreshDiscovery).toHaveBeenCalledTimes(1);

    renderCard({ discoveredPeers: [], activeToken: null });
    expect(screen.getByText('No LAN or Tailscale peers discovered yet.')).toBeInTheDocument();
  });

  it('fires installer selection callbacks for macOS, Linux, and Windows', () => {
    const { props } = renderCard();

    fireEvent.click(screen.getByRole('button', { name: 'macOS (Apple Silicon)' }));
    fireEvent.click(screen.getByRole('button', { name: 'Linux (x86_64)' }));
    fireEvent.click(screen.getByRole('button', { name: 'Windows (x64)' }));

    expect(props.onSelectInstaller).toHaveBeenNthCalledWith(1, 'macos');
    expect(props.onSelectInstaller).toHaveBeenNthCalledWith(2, 'linux');
    expect(props.onSelectInstaller).toHaveBeenNthCalledWith(3, 'windows');
  });

  it('renders dismissible banner with Hide and Don\'t show again callbacks', () => {
    const { props } = renderCard();

    expect(screen.getByTestId('mesh-connect-computer-banner')).toBeInTheDocument();
    expect(screen.getByText('Reset anytime in Settings / Onboarding')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('mesh-connect-hide-session'));
    expect(props.onHideSession).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId('mesh-connect-dismiss-persistent'));
    expect(props.onDismissPersistent).toHaveBeenCalledTimes(1);
  });

  it('sanitizes optional node label, triggers 1-step setup, and submits quick-pair key', async () => {
    const onCopyOneLiner = vi.fn();
    const onQuickTrustPeer = vi.fn().mockResolvedValue(true);
    const { container } = renderCard({ onCopyOneLiner, onQuickTrustPeer });

    fireEvent.change(screen.getByTestId('mesh-connect-label-input'), {
      target: { value: 'Studio Mac!!' },
    });
    expect(container.textContent).toContain('--label Studio-Mac');

    fireEvent.click(screen.getByTestId('mesh-connect-copy-oneliner'));
    expect(onCopyOneLiner).toHaveBeenCalledWith('unix', 'Studio-Mac');

    const hexKey = 'ab'.repeat(32);
    fireEvent.change(screen.getByTestId('mesh-quick-pair-key'), {
      target: { value: hexKey },
    });
    fireEvent.change(screen.getByTestId('mesh-quick-pair-addr'), {
      target: { value: '192.168.1.50:41920' },
    });
    fireEvent.click(screen.getByTestId('mesh-quick-pair-submit'));

    expect(onQuickTrustPeer).toHaveBeenCalledWith({
      nodeId: 'Studio-Mac',
      pubkeyHex: hexKey,
      label: 'Studio-Mac',
      addr: '192.168.1.50:41920',
    });
  });
});
