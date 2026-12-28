import React, { useEffect, useState } from 'react';
import {
  Check,
  Copy,
  Download,
  EyeOff,
  KeyRound,
  Plus,
  Radar,
  RefreshCw,
  ShieldOff,
  Terminal,
  X,
} from 'lucide-react';
import { WhatWhyTooltip } from '../../project-tabs/WhatWhyTooltip';
import { cn } from '../../../lib/cn';

export interface EnrollmentTokenSummary {
  tokenId: string;
  tokenPreview?: string;
  expiresAtMs: number;
  label?: string | null;
  revoked?: boolean;
}

export interface DiscoveredPeerItem {
  id: string;
  hostName: string;
  address: string;
  source: 'lan' | 'tailscale';
  needsTicket: boolean;
  osLabel?: string | null;
}

export interface QuickTrustPeerInput {
  nodeId: string;
  pubkeyHex: string;
  label?: string;
  addr?: string;
}

export interface MeshConnectComputerCardProps {
  activeToken: EnrollmentTokenSummary | null;
  mintingToken?: boolean;
  discoveredPeers: DiscoveredPeerItem[];
  discovering?: boolean;
  addingPeerId?: string | null;
  onMintToken: () => void;
  onRevokeToken: (tokenId: string) => void;
  onRefreshDiscovery: () => void;
  onAddDiscoveredPeer: (peer: DiscoveredPeerItem) => void;
  onCopyCommand: (label: string, text: string) => void;
  onCopyOneLiner?: (os: 'unix' | 'windows', label?: string) => void | Promise<void>;
  onQuickTrustPeer?: (input: QuickTrustPeerInput) => void | Promise<boolean>;
  onSelectInstaller?: (os: 'macos' | 'linux' | 'windows') => void;
  onHideSession?: () => void;
  onDismissPersistent?: () => void;
  joinTicketPreview?: string | null;
  className?: string;
}

function sanitizeLabel(raw: string): string {
  return raw
    .trim()
    .replace(/[^a-zA-Z0-9._-]/g, '-')
    .replace(/-+/g, '-')
    .replace(/^-|-$/g, '')
    .slice(0, 48);
}

function formatSafeTicketArg(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed || trimmed === '<ticket>') return '<ticket>';
  if (/^[a-zA-Z0-9._-]+$/.test(trimmed)) return trimmed;
  return `'${trimmed.replace(/'/g, "'\\''")}'`;
}

type BootstrapOs = 'unix' | 'windows';

const INSTALL_COMMANDS: Record<BootstrapOs, string> = {
  unix: 'curl -fsSL https://voxlang.org/voxup | sh',
  windows: 'irm https://voxlang.org/voxup.ps1 | iex',
};

const INSTALLER_OPTIONS: Array<{
  os: 'macos' | 'linux' | 'windows';
  label: string;
  detail: string;
}> = [
  { os: 'macos', label: 'macOS (Apple Silicon)', detail: 'arm64' },
  { os: 'linux', label: 'Linux (x86_64)', detail: 'x86_64' },
  { os: 'windows', label: 'Windows (x64)', detail: 'x86_64' },
];

function formatExpiryCountdown(expiresAtMs: number, nowMs: number): {
  expired: boolean;
  label: string;
  isoTimestamp: string;
} {
  const safeDate = new Date(expiresAtMs);
  const isoTimestamp = Number.isNaN(safeDate.getTime())
    ? 'Unknown'
    : safeDate.toLocaleString();
  const remainingMs = expiresAtMs - nowMs;
  if (remainingMs <= 0) {
    return { expired: true, label: 'Expired', isoTimestamp };
  }
  const totalSeconds = Math.floor(remainingMs / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) {
    return {
      expired: false,
      label: `Expires in ${hours}h ${minutes}m`,
      isoTimestamp,
    };
  }
  if (minutes > 0) {
    return {
      expired: false,
      label: `Expires in ${minutes}m ${seconds}s`,
      isoTimestamp,
    };
  }
  return {
    expired: false,
    label: `Expires in ${seconds}s`,
    isoTimestamp,
  };
}

async function copyTextWithFallback(text: string): Promise<boolean> {
  if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Fall through to legacy selection copy when clipboard API is denied.
    }
  }
  if (typeof document === 'undefined') {
    return false;
  }
  const textarea = document.createElement('textarea');
  textarea.value = text;
  textarea.setAttribute('readonly', '');
  textarea.style.position = 'fixed';
  textarea.style.left = '-9999px';
  textarea.style.top = '0';
  document.body.appendChild(textarea);
  try {
    textarea.select();
    return document.execCommand('copy');
  } catch {
    return false;
  } finally {
    document.body.removeChild(textarea);
  }
}

export function MeshConnectComputerCard({
  activeToken,
  mintingToken = false,
  discoveredPeers,
  discovering = false,
  addingPeerId = null,
  onMintToken,
  onRevokeToken,
  onRefreshDiscovery,
  onAddDiscoveredPeer,
  onCopyCommand,
  onCopyOneLiner,
  onQuickTrustPeer,
  onSelectInstaller,
  onHideSession,
  onDismissPersistent,
  joinTicketPreview = null,
  className,
}: MeshConnectComputerCardProps) {
  const [selectedOs, setSelectedOs] = useState<BootstrapOs>('unix');
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [nowMs, setNowMs] = useState<number>(() => Date.now());
  const [customLabel, setCustomLabel] = useState('');
  const [pairKey, setPairKey] = useState('');
  const [pairAddr, setPairAddr] = useState('');
  const [pairing, setPairing] = useState(false);

  useEffect(() => {
    if (!activeToken || activeToken.revoked) return;
    const id = window.setInterval(() => {
      setNowMs(Date.now());
    }, 1000);
    return () => window.clearInterval(id);
  }, [activeToken]);

  useEffect(() => {
    if (!copiedKey) return;
    const id = window.setTimeout(() => {
      setCopiedKey(null);
    }, 2000);
    return () => window.clearTimeout(id);
  }, [copiedKey]);

  const installCommand = INSTALL_COMMANDS[selectedOs];
  const ticketValue = formatSafeTicketArg(joinTicketPreview ?? '');
  const safeLabel = sanitizeLabel(customLabel);
  const labelArg = safeLabel || '<host>';
  const joinCommand = `vox mesh join ${ticketValue} --yes --label ${labelArg}`;

  const handleCopy = async (key: string, label: string, text: string) => {
    const ok = await copyTextWithFallback(text);
    if (ok) {
      setCopiedKey(key);
    }
    onCopyCommand(label, text);
  };

  const handleOneLinerClick = () => {
    if (onCopyOneLiner) {
      void onCopyOneLiner(selectedOs, safeLabel || undefined);
      setCopiedKey('oneliner');
      return;
    }
    const chained =
      selectedOs === 'windows'
        ? `${installCommand}; ${joinCommand}`
        : `${installCommand} && ${joinCommand}`;
    void handleCopy('oneliner', '1-step setup command', chained);
  };

  const handleQuickPairSubmit = async (e?: React.FormEvent) => {
    e?.preventDefault();
    const rawKey = pairKey.trim();
    if (!rawKey || !onQuickTrustPeer) return;
    setPairing(true);
    try {
      const derivedId =
        safeLabel || sanitizeLabel(rawKey.slice(0, 12)) || 'peer-node';
      const ok = await onQuickTrustPeer({
        nodeId: derivedId,
        pubkeyHex: rawKey,
        label: safeLabel || undefined,
        addr: pairAddr.trim() || undefined,
      });
      if (ok !== false) {
        setPairKey('');
        setPairAddr('');
      }
    } finally {
      setPairing(false);
    }
  };

  const expiry = activeToken
    ? formatExpiryCountdown(activeToken.expiresAtMs, nowMs)
    : null;
  const hasLiveToken = Boolean(activeToken && !activeToken.revoked && !expiry?.expired);

  return (
    <section
      aria-label="Connect a computer to the mesh"
      data-testid="mesh-connect-computer-banner"
      className={cn(
        'vox-marble-tablet flex flex-col gap-2.5 rounded-lg border border-border-subtle bg-bg-elevated p-2.5 text-text-primary',
        className,
      )}
    >
      {/* Compact Header Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-2">
        <div className="flex min-w-0 flex-wrap items-center gap-1.5">
          <Terminal className="size-3.5 shrink-0 text-brass" strokeWidth={1.75} aria-hidden="true" />
          <h3 className="text-xs font-semibold tracking-tight text-text-primary">
            Connect a Computer
          </h3>
          <WhatWhyTooltip
            term="Node Enrollment"
            what="Installs Vox on another machine and joins it to your encrypted Populi mesh using a short-lived ticket."
            why="Time-bounded tickets and explicit opt-in prevent unauthorized machines from joining your compute pool."
          />
          <span className="text-[11px] text-text-muted">
            Reset anytime in Settings / Onboarding
          </span>
          <span className="text-[11px] text-text-muted">
            · Requires{' '}
            <code className="rounded bg-bg-surface px-1 py-0.5 font-mono text-[11px] text-text-secondary">
              vox-ml-cli --features populi
            </code>
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            data-testid="mesh-connect-hide-session"
            onClick={() => onHideSession?.()}
            className="inline-flex h-6 items-center gap-1 rounded-md border border-border-subtle bg-bg-surface px-2 text-[11px] font-medium text-text-secondary transition-colors hover:border-border-strong hover:text-text-primary focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
          >
            <EyeOff className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
            <span>Hide</span>
          </button>
          <button
            type="button"
            data-testid="mesh-connect-dismiss-persistent"
            onClick={() => onDismissPersistent?.()}
            className="inline-flex h-6 items-center gap-1 rounded-md border border-border-subtle bg-bg-surface px-2 text-[11px] font-medium text-text-secondary transition-colors hover:border-border-strong hover:text-text-primary focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
          >
            <X className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
            <span>Don&apos;t show again</span>
          </button>
        </div>
      </div>

      {/* 3-Zone Horizontal Body */}
      <div className="grid grid-cols-1 gap-2.5 @3xl/surface:grid-cols-3">
        {/* Zone 1: OS Switcher + Install & Join Commands */}
        <div className="flex min-w-0 flex-col gap-2 rounded-md border border-border-subtle bg-bg-surface/60 p-2">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[11px] font-semibold uppercase tracking-wide text-text-secondary">
              Install &amp; Join
            </span>
            <div
              role="tablist"
              aria-label="Bootstrap operating system"
              className="inline-flex items-center gap-0.5 rounded-md border border-border-subtle bg-bg-elevated p-0.5"
            >
              <button
                type="button"
                role="tab"
                aria-selected={selectedOs === 'unix'}
                onClick={() => setSelectedOs('unix')}
                className={cn(
                  'rounded px-1.5 py-0.5 text-[11px] font-medium transition-colors focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
                  selectedOs === 'unix'
                    ? 'bg-brass/15 text-text-primary ring-1 ring-brass/40'
                    : 'text-text-secondary hover:text-text-primary',
                )}
              >
                macOS / Linux
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={selectedOs === 'windows'}
                onClick={() => setSelectedOs('windows')}
                className={cn(
                  'rounded px-1.5 py-0.5 text-[11px] font-medium transition-colors focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
                  selectedOs === 'windows'
                    ? 'bg-brass/15 text-text-primary ring-1 ring-brass/40'
                    : 'text-text-secondary hover:text-text-primary',
                )}
              >
                Windows
              </button>
            </div>
          </div>

          <div className="space-y-1">
            <div className="flex items-center justify-between gap-1.5">
              <span className="text-[11px] font-medium text-text-secondary">
                1. Install ({selectedOs === 'unix' ? 'macOS / Linux' : 'PowerShell'})
              </span>
              <button
                type="button"
                onClick={() => void handleCopy('install', 'Install command', installCommand)}
                className="inline-flex h-6 items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-1.5 text-[11px] font-medium text-text-primary transition-colors hover:border-brass/50 focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
              >
                {copiedKey === 'install' ? (
                  <Check className="size-3 text-success" aria-hidden="true" />
                ) : (
                  <Copy className="size-3 text-text-secondary" aria-hidden="true" />
                )}
                <span>{copiedKey === 'install' ? 'Copied' : 'Copy Command'}</span>
              </button>
            </div>
            <div
              className="overflow-x-auto rounded border border-border-subtle bg-bg-elevated px-2 py-1"
              tabIndex={0}
            >
              <code className="block break-all font-mono text-[11px] text-text-primary">
                {installCommand}
              </code>
            </div>
          </div>

          <div className="space-y-1">
            <div className="flex items-center justify-between gap-1.5">
              <span className="text-[11px] font-medium text-text-secondary">
                2. Join Mesh
              </span>
              <button
                type="button"
                onClick={() => void handleCopy('join', 'Join command', joinCommand)}
                className="inline-flex h-6 items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-1.5 text-[11px] font-medium text-text-primary transition-colors hover:border-brass/50 focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
              >
                {copiedKey === 'join' ? (
                  <Check className="size-3 text-success" aria-hidden="true" />
                ) : (
                  <Copy className="size-3 text-text-secondary" aria-hidden="true" />
                )}
                <span>{copiedKey === 'join' ? 'Copied' : 'Copy Command'}</span>
              </button>
            </div>
            <div
              className="overflow-x-auto rounded border border-border-subtle bg-bg-elevated px-2 py-1"
              tabIndex={0}
            >
              <code className="block break-all font-mono text-[11px] text-text-primary">
                {joinCommand}
              </code>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-1.5 border-t border-border-subtle pt-1.5">
            <input
              type="text"
              value={customLabel}
              onChange={(e) => setCustomLabel(e.target.value)}
              placeholder="Label (e.g. studio-mac)"
              aria-label="Node label for join command"
              data-testid="mesh-connect-label-input"
              className="h-6 min-w-[140px] flex-1 rounded border border-input bg-bg-elevated px-2 font-mono text-[11px] text-text-primary placeholder:text-text-muted focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
            />
            <button
              type="button"
              data-testid="mesh-connect-copy-oneliner"
              onClick={handleOneLinerClick}
              className="inline-flex h-6 items-center gap-1 rounded border border-brass/50 bg-brass/15 px-2 text-[11px] font-medium text-text-primary transition-colors hover:bg-brass/25 focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
            >
              {copiedKey === 'oneliner' ? (
                <Check className="size-3 text-success" aria-hidden="true" />
              ) : (
                <Copy className="size-3 text-brass" aria-hidden="true" />
              )}
              <span>{copiedKey === 'oneliner' ? 'Copied Setup' : 'Copy 1-Step Setup'}</span>
            </button>
          </div>
        </div>

        {/* Zone 2: Enrollment Token + OS Installers */}
        <div className="flex min-w-0 flex-col gap-2 rounded-md border border-border-subtle bg-bg-surface/60 p-2">
          <div className="flex flex-wrap items-center justify-between gap-1.5">
            <div className="flex items-center gap-1.5">
              <KeyRound className="size-3.5 shrink-0 text-brass" aria-hidden="true" />
              <span className="text-[11px] font-semibold uppercase tracking-wide text-text-secondary">
                Enrollment Token
              </span>
              {activeToken?.revoked ? (
                <span className="rounded border border-danger/40 bg-danger/10 px-1.5 py-0.5 text-[11px] font-medium text-danger">
                  Revoked
                </span>
              ) : hasLiveToken ? (
                <span className="rounded border border-success/40 bg-success/10 px-1.5 py-0.5 text-[11px] font-medium text-success">
                  Active
                </span>
              ) : null}
            </div>
            <WhatWhyTooltip
              term="Enrollment Tokens"
              what="Creates or revokes a short-lived authorization token for onboarding a remote node."
              why="Revoking a token immediately invalidates it before expiration if shared on the wrong host."
            />
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="min-w-0 text-[11px] text-text-muted">
              {activeToken ? (
                <div className="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
                  <span className="font-mono text-text-secondary">
                    {activeToken.tokenPreview ?? activeToken.tokenId}
                  </span>
                  {activeToken.label ? <span>({activeToken.label})</span> : null}
                  {expiry && !activeToken.revoked ? (
                    <span title={expiry.isoTimestamp}>{expiry.label}</span>
                  ) : null}
                </div>
              ) : (
                <span>No active enrollment token minted.</span>
              )}
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={mintingToken}
                onClick={onMintToken}
                className="inline-flex h-6 items-center gap-1 rounded border border-brass/50 bg-brass/15 px-2 text-[11px] font-medium text-text-primary transition-colors hover:bg-brass/25 disabled:cursor-not-allowed disabled:opacity-60 focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
              >
                <KeyRound className="size-3" aria-hidden="true" />
                <span>{mintingToken ? 'Minting...' : 'Mint Token'}</span>
              </button>
              {activeToken && !activeToken.revoked ? (
                <button
                  type="button"
                  onClick={() => onRevokeToken(activeToken.tokenId)}
                  className="inline-flex h-6 items-center gap-1 rounded border border-danger/40 bg-danger/10 px-2 text-[11px] font-medium text-danger transition-colors hover:bg-danger/20 focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
                >
                  <ShieldOff className="size-3" aria-hidden="true" />
                  <span>Revoke</span>
                </button>
              ) : null}
            </div>
          </div>

          <div className="space-y-1.5 border-t border-border-subtle pt-2">
            <div className="flex flex-wrap items-center justify-between gap-1">
              <span className="text-[11px] font-semibold uppercase tracking-wide text-text-secondary">
                Installers
              </span>
              <span className="text-[11px] text-text-muted">
                aarch64 Linux prebuilt binaries are pending.
              </span>
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {INSTALLER_OPTIONS.map((item) => (
                <button
                  key={item.os}
                  type="button"
                  onClick={() => onSelectInstaller?.(item.os)}
                  className="inline-flex h-6 items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-2 text-[11px] font-medium text-text-primary transition-colors hover:border-brass/50 focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
                >
                  <Download className="size-3 text-text-secondary" aria-hidden="true" />
                  <span>{item.label}</span>
                </button>
              ))}
            </div>
          </div>
        </div>

        {/* Zone 3: Local Auto-Discovery */}
        <div className="flex min-w-0 flex-col gap-2 rounded-md border border-border-subtle bg-bg-surface/60 p-2">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-1.5">
              <Radar className="size-3.5 text-brass" aria-hidden="true" />
              <h4 className="text-[11px] font-semibold uppercase tracking-wide text-text-secondary">
                Local Auto-Discovery
              </h4>
            </div>
            <button
              type="button"
              disabled={discovering}
              onClick={onRefreshDiscovery}
              className="inline-flex h-6 items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-2 text-[11px] font-medium text-text-primary transition-colors hover:border-brass/50 disabled:cursor-not-allowed disabled:opacity-60 focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
            >
              <RefreshCw
                className={cn('size-3 text-text-secondary', discovering && 'animate-spin')}
                aria-hidden="true"
              />
              <span>{discovering ? 'Scanning...' : 'Refresh'}</span>
            </button>
          </div>

          {onQuickTrustPeer && (
            <form
              data-testid="mesh-quick-pair-form"
              onSubmit={(e) => void handleQuickPairSubmit(e)}
              className="flex flex-col gap-1.5 rounded border border-border-subtle bg-bg-elevated/50 p-1.5"
            >
              <input
                type="text"
                value={pairKey}
                onChange={(e) => setPairKey(e.target.value)}
                placeholder="Paste Ed25519 key (hex or base64)"
                aria-label="Peer Ed25519 public key"
                data-testid="mesh-quick-pair-key"
                className="h-6 w-full rounded border border-input bg-bg-surface px-2 font-mono text-[11px] text-text-primary placeholder:text-text-muted focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
              />
              <div className="flex items-center gap-1.5">
                <input
                  type="text"
                  value={pairAddr}
                  onChange={(e) => setPairAddr(e.target.value)}
                  placeholder="IP:port (optional)"
                  aria-label="Peer socket address"
                  data-testid="mesh-quick-pair-addr"
                  className="h-6 min-w-0 flex-1 rounded border border-input bg-bg-surface px-2 font-mono text-[11px] text-text-primary placeholder:text-text-muted focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
                />
                <button
                  type="button"
                  onClick={() => void handleQuickPairSubmit()}
                  disabled={pairing || !pairKey.trim()}
                  data-testid="mesh-quick-pair-submit"
                  className="inline-flex h-6 shrink-0 items-center gap-1 rounded border border-brass/50 bg-brass/15 px-2 text-[11px] font-medium text-text-primary transition-colors hover:bg-brass/25 disabled:cursor-not-allowed disabled:opacity-50"
                >
                  <KeyRound className="size-3" aria-hidden="true" />
                  <span>{pairing ? 'Trusting...' : 'Trust Peer'}</span>
                </button>
              </div>
            </form>
          )}

          {discoveredPeers.length === 0 ? (
            <div className="rounded border border-dashed border-border-subtle bg-bg-elevated/40 px-2.5 py-2.5 text-center text-[11px] text-text-muted">
              No LAN or Tailscale peers discovered yet.
            </div>
          ) : (
            <ul className="divide-y divide-border-subtle rounded border border-border-subtle bg-bg-elevated/60">
              {discoveredPeers.map((peer) => {
                const isAdding = addingPeerId === peer.id;
                return (
                  <li
                    key={peer.id}
                    className="flex flex-wrap items-center justify-between gap-2 px-2 py-1.5"
                  >
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-1">
                        <span className="truncate text-[11px] font-semibold text-text-primary">
                          {peer.hostName}
                        </span>
                        <span className="rounded border border-border-subtle bg-bg-surface px-1 py-0.5 text-[11px] font-medium uppercase text-text-secondary">
                          {peer.source}
                        </span>
                        <span
                          className={cn(
                            'rounded border px-1 py-0.5 text-[11px] font-medium',
                            peer.needsTicket
                              ? 'border-warning/40 bg-warning/10 text-warning'
                              : 'border-success/40 bg-success/10 text-success',
                          )}
                        >
                          {peer.needsTicket ? 'Needs Ticket' : 'Ready'}
                        </span>
                      </div>
                      <div className="flex flex-wrap items-center gap-x-1.5 text-[11px] text-text-muted">
                        <span className="font-mono">{peer.address}</span>
                        {peer.osLabel ? <span>· {peer.osLabel}</span> : null}
                      </div>
                    </div>
                    <button
                      type="button"
                      disabled={isAdding}
                      onClick={() => onAddDiscoveredPeer(peer)}
                      className="inline-flex h-6 items-center gap-1 rounded border border-brass/50 bg-brass/15 px-2 text-[11px] font-medium text-text-primary transition-colors hover:bg-brass/25 disabled:cursor-not-allowed disabled:opacity-60 focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
                    >
                      <Plus className="size-3" aria-hidden="true" />
                      <span>{isAdding ? 'Adding...' : 'Add Node'}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>
      </div>
    </section>
  );
}
