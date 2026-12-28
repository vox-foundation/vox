import React, { useEffect, useState } from 'react';
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Network,
  Radio,
  Send,
} from 'lucide-react';
import { WhatWhyTooltip } from '../../project-tabs/WhatWhyTooltip';
import { cn } from '../../../lib/cn';

export interface TopologyMatrixNode {
  id: string;
  label: string;
  subtitle?: string;
  pool: 'local' | 'lan' | 'tailscale' | 'cloud';
  status: 'active' | 'paused' | 'draining' | 'offline' | 'degraded' | 'quarantined';
  rttMs: number | null;
  vramSummary?: string | null;
  isLocalHost?: boolean;
  cpuPct?: number | null;
  vramUsedGb?: number | null;
  vramTotalGb?: number | null;
  memoryFreeGb?: number | null;
  diskFreeGb?: number | null;
  packetLossPct?: number | null;
  loadedModels?: string[];
  hostTriple?: string | null;
}

export interface MeshPacketReceipt {
  targetId: string;
  bytes: number;
  rttMs: number | null;
  ok: boolean;
  atMs: number;
}

export interface MeshTopologyMatrixCardProps {
  nodes: TopologyMatrixNode[];
  selectedNodeId: string | null;
  sourceLabel: string;
  gossipCadenceMs?: number;
  onSelectNode: (id: string) => void;
  onSendTestBits?: (nodeId: string) => void | Promise<void>;
  onBroadcastBits?: () => void | Promise<void>;
  onLifecycleAction?: (
    nodeId: string,
    action: 'pause' | 'resume' | 'drain' | 'unquarantine',
  ) => void;
  onTargetDispatch?: (nodeId: string) => void;
  probingNodeId?: string | null;
  lastPacketReceipt?: MeshPacketReceipt | null;
  className?: string;
}

const SVG_WIDTH = 780;
const HUB_X = 24;
const HUB_WIDTH = 168;
const HUB_HEIGHT = 76;
const BASE_NODE_X = 398;
const NODE_WIDTH = 336;
const NODE_HEIGHT = 68;
const ROW_GAP = 14;
const VERTICAL_PADDING = 24;
const ORBITAL_RADII = [112, 198, 286] as const;

function getStatusStrokeVar(status: TopologyMatrixNode['status']): string {
  switch (status) {
    case 'active':
      return 'var(--color-success, var(--color-status-pass))';
    case 'paused':
      return 'var(--color-brass)';
    case 'draining':
    case 'degraded':
      return 'var(--color-warning, var(--color-status-warn))';
    case 'quarantined':
      return 'var(--color-danger)';
    case 'offline':
    default:
      return 'var(--color-border-strong)';
  }
}

function getStatusBadgeClass(status: TopologyMatrixNode['status']): string {
  switch (status) {
    case 'active':
      return 'border-border-subtle bg-bg-elevated text-[var(--color-success,var(--color-status-pass))]';
    case 'paused':
      return 'border-border-subtle bg-bg-elevated text-brass';
    case 'draining':
    case 'degraded':
      return 'border-border-subtle bg-bg-elevated text-[var(--color-warning,var(--color-status-warn))]';
    case 'quarantined':
      return 'border-danger/40 bg-danger/10 text-danger';
    case 'offline':
    default:
      return 'border-border-subtle bg-bg-elevated text-text-secondary';
  }
}

function getStatusLabel(status: TopologyMatrixNode['status']): string {
  switch (status) {
    case 'active':
      return 'Active';
    case 'paused':
      return 'Paused';
    case 'draining':
      return 'Draining';
    case 'degraded':
      return 'Degraded';
    case 'quarantined':
      return 'Quarantined';
    case 'offline':
      return 'Offline';
  }
}

function getPoolLabel(pool: TopologyMatrixNode['pool']): string {
  switch (pool) {
    case 'local':
      return 'LOCAL';
    case 'lan':
      return 'LAN';
    case 'tailscale':
      return 'TAILSCALE';
    case 'cloud':
      return 'CLOUD';
  }
}

function getPoolLaneOffset(pool: TopologyMatrixNode['pool']): number {
  switch (pool) {
    case 'local':
      return 0;
    case 'lan':
      return 6;
    case 'tailscale':
      return 12;
    case 'cloud':
      return 16;
  }
}

function truncateText(value: string, maxChars: number): string {
  if (value.length <= maxChars) return value;
  return `${value.slice(0, maxChars - 1)}…`;
}

function formatVramReadout(node: TopologyMatrixNode): string {
  if (
    typeof node.vramUsedGb === 'number' &&
    typeof node.vramTotalGb === 'number' &&
    node.vramTotalGb > 0
  ) {
    const used = Number.isInteger(node.vramUsedGb)
      ? `${node.vramUsedGb}`
      : node.vramUsedGb.toFixed(1);
    const total = Number.isInteger(node.vramTotalGb)
      ? `${node.vramTotalGb}`
      : node.vramTotalGb.toFixed(1);
    return `${used} / ${total} GB`;
  }
  return node.vramSummary ?? '—';
}

function buildOrbitalArcPath(cx: number, cy: number, radius: number, svgHeight: number): string {
  const maxDy = Math.min(radius - 6, Math.max(24, svgHeight / 2 - 12));
  const dx = Math.sqrt(Math.max(1, radius * radius - maxDy * maxDy));
  const startX = (cx + dx).toFixed(1);
  const startY = (cy - maxDy).toFixed(1);
  const endY = (cy + maxDy).toFixed(1);
  return `M ${startX} ${startY} A ${radius} ${radius} 0 0 1 ${startX} ${endY}`;
}

export function MeshTopologyMatrixCard({
  nodes,
  selectedNodeId,
  sourceLabel,
  gossipCadenceMs,
  onSelectNode,
  onSendTestBits,
  onBroadcastBits,
  onLifecycleAction,
  onTargetDispatch,
  probingNodeId = null,
  lastPacketReceipt = null,
  className,
}: MeshTopologyMatrixCardProps) {
  const [hoveredNodeId, setHoveredNodeId] = useState<string | null>(null);
  const [prefersReducedMotion, setPrefersReducedMotion] = useState(false);

  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
      return;
    }
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    setPrefersReducedMotion(mq.matches);
    const onChange = (event: MediaQueryListEvent) => setPrefersReducedMotion(event.matches);
    mq.addEventListener?.('change', onChange);
    return () => mq.removeEventListener?.('change', onChange);
  }, []);

  const contentHeight =
    nodes.length > 0
      ? VERTICAL_PADDING * 2 + nodes.length * NODE_HEIGHT + Math.max(0, nodes.length - 1) * ROW_GAP
      : 192;
  const svgHeight = Math.max(192, contentHeight);
  const hubCenterY = svgHeight / 2;
  const hubTopY = hubCenterY - HUB_HEIGHT / 2;
  const hubRightX = HUB_X + HUB_WIDTH;

  const hoveredNode = hoveredNodeId
    ? (nodes.find((n) => n.id === hoveredNodeId) ?? null)
    : null;
  const selectedNode = selectedNodeId
    ? (nodes.find((n) => n.id === selectedNodeId) ?? null)
    : null;
  const activeHudNode = hoveredNode ?? selectedNode ?? nodes[0] ?? null;
  const isProbingAny = Boolean(probingNodeId);

  return (
    <section
      data-testid="populi-topology-stage"
      aria-label="Mesh topology matrix"
      className={cn(
        'vox-marble-tablet rounded-lg border border-border-subtle bg-bg-surface p-3',
        className,
      )}
    >
      <div className="mb-2.5 flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <Network className="size-4 shrink-0 text-brass" aria-hidden="true" />
          <h3 className="text-xs font-semibold tracking-wide text-text-primary">Mesh Topology</h3>
          <span className="rounded-md border border-border-subtle bg-bg-elevated px-2 py-0.5 text-[11px] font-medium text-text-secondary">
            {sourceLabel}
          </span>
          {typeof gossipCadenceMs === 'number' && (
            <span className="rounded-md border border-border-subtle bg-bg-elevated px-2 py-0.5 font-mono text-[11px] font-medium text-text-secondary">
              {`GOSSIP ${Math.round(gossipCadenceMs)}MS`}
            </span>
          )}
          <WhatWhyTooltip
            term="Mesh Topology"
            what="Live connection graph linking the local orchestrator hub to registered local, LAN, Tailscale, and cloud compute nodes."
            why="Makes link health, measured round-trip latency, and active routing targets inspectable in one view."
            side="bottom"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {lastPacketReceipt && (
            <span
              data-testid="mesh-topology-packet-receipt"
              className={cn(
                'inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 font-mono text-[11px] font-medium',
                lastPacketReceipt.ok
                  ? 'border-border-subtle bg-bg-elevated text-[var(--color-success,var(--color-status-pass))]'
                  : 'border-border-subtle bg-bg-elevated text-[var(--color-warning,var(--color-status-warn))]',
              )}
            >
              {lastPacketReceipt.ok ? (
                <CheckCircle2 className="size-3.5 shrink-0" aria-hidden="true" />
              ) : (
                <AlertTriangle className="size-3.5 shrink-0" aria-hidden="true" />
              )}
              <span>{`${lastPacketReceipt.bytes}B pulse`}</span>
              <Send className="size-3 shrink-0 opacity-80" aria-hidden="true" />
              <span>{lastPacketReceipt.targetId}</span>
              <span>
                {`· ${
                  lastPacketReceipt.rttMs !== null
                    ? `${Math.round(lastPacketReceipt.rttMs)}ms`
                    : lastPacketReceipt.ok
                      ? 'ok'
                      : 'failed'
                }`}
              </span>
            </span>
          )}

          <button
            type="button"
            data-testid="mesh-topology-send-bits-btn"
            disabled={!activeHudNode || isProbingAny}
            onClick={() => {
              if (activeHudNode) {
                void onSendTestBits?.(activeHudNode.id);
              }
            }}
            className="inline-flex items-center gap-1.5 rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-[11px] font-medium text-text-primary transition-colors hover:border-brass hover:text-brass focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:cursor-not-allowed disabled:opacity-50"
          >
            <Send className="size-3.5 shrink-0" aria-hidden="true" />
            <span>{probingNodeId ? 'Probing…' : 'Send Test Bits'}</span>
          </button>

          <button
            type="button"
            data-testid="mesh-topology-broadcast-bits-btn"
            disabled={nodes.length === 0 || isProbingAny}
            onClick={() => {
              void onBroadcastBits?.();
            }}
            className="inline-flex items-center gap-1.5 rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-[11px] font-medium text-text-primary transition-colors hover:border-brass hover:text-brass focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:cursor-not-allowed disabled:opacity-50"
          >
            <Radio className="size-3.5 shrink-0" aria-hidden="true" />
            <span>Broadcast Pulse</span>
          </button>

          <div className="hidden items-center gap-2.5 pl-1 text-[11px] text-text-secondary sm:flex">
            <span className="inline-flex items-center gap-1.5">
              <span
                className="size-2 rounded-full bg-[var(--color-success,var(--color-status-pass))]"
                aria-hidden="true"
              />
              Active
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span
                className="size-2 rounded-full bg-[var(--color-warning,var(--color-status-warn))]"
                aria-hidden="true"
              />
              Degraded
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span className="size-2 rounded-full bg-border-strong" aria-hidden="true" />
              Offline
            </span>
          </div>
        </div>
      </div>

      <div className="w-full overflow-x-auto">
        <svg
          data-testid="populi-quic-topology-svg"
          data-cv-chart="true"
          viewBox={`0 0 ${SVG_WIDTH} ${svgHeight}`}
          className="block h-auto w-full select-none"
          role="group"
          aria-label="Populi mesh topology diagram"
        >
          <rect
            x="0"
            y="0"
            width={SVG_WIDTH}
            height={svgHeight}
            rx="8"
            fill="var(--color-bg-surface)"
          />

          <g aria-hidden="true">
            {ORBITAL_RADII.map((radius) => (
              <path
                key={radius}
                d={buildOrbitalArcPath(hubRightX, hubCenterY, radius, svgHeight)}
                fill="none"
                stroke="var(--color-border-subtle)"
                strokeDasharray="4 6"
                strokeOpacity="0.45"
                strokeWidth="1"
              />
            ))}
          </g>

          {nodes.length === 0 ? (
            <g data-testid="populi-topology-empty">
              <rect
                x={BASE_NODE_X}
                y={Math.round(svgHeight / 2 - 42)}
                width={NODE_WIDTH}
                height="84"
                rx="8"
                fill="var(--color-bg-elevated)"
                stroke="var(--color-border-strong)"
                strokeDasharray="5 4"
                strokeWidth="1.25"
              />
              <text
                x={BASE_NODE_X + NODE_WIDTH / 2}
                y={Math.round(svgHeight / 2 - 6)}
                textAnchor="middle"
                fill="var(--color-text-primary)"
                fontSize="12"
                fontWeight="600"
              >
                No mesh nodes connected
              </text>
              <text
                x={BASE_NODE_X + NODE_WIDTH / 2}
                y={Math.round(svgHeight / 2 + 14)}
                textAnchor="middle"
                fill="var(--color-text-secondary)"
                fontSize="11"
              >
                Pair a LAN, Tailscale, or cloud node to populate the graph.
              </text>
            </g>
          ) : (
            nodes.map((node, index) => {
              const nodeY = VERTICAL_PADDING + index * (NODE_HEIGHT + ROW_GAP);
              const nodeCenterY = nodeY + NODE_HEIGHT / 2;
              const normalized =
                nodes.length > 1 ? (index / (nodes.length - 1)) * 2 - 1 : 0;
              const organicBow = Math.round((1 - normalized * normalized) * 18);
              const laneOffset = getPoolLaneOffset(node.pool);
              const nodeX = BASE_NODE_X + organicBow + laneOffset;

              const spanX = nodeX - hubRightX;
              const c1x = hubRightX + spanX * 0.42;
              const c2x = hubRightX + spanX * 0.6;
              const pathD = `M ${hubRightX} ${hubCenterY} C ${c1x} ${hubCenterY}, ${c2x} ${nodeCenterY}, ${nodeX} ${nodeCenterY}`;

              const strokeColor = getStatusStrokeVar(node.status);
              const isSelected = selectedNodeId === node.id;
              const isHovered = hoveredNodeId === node.id;
              const isActive = node.status === 'active';
              const isProbingNode = probingNodeId === node.id;
              const isReceiptNode = lastPacketReceipt?.targetId === node.id;
              const isDashed =
                node.status === 'offline' || node.status === 'paused' || node.status === 'draining';
              const showPulse =
                !prefersReducedMotion && (isActive || isProbingNode || isReceiptNode);

              const rttLabel = node.rttMs !== null ? `${Math.round(node.rttMs)}ms` : '—';
              const poolLabel = getPoolLabel(node.pool);
              const metaParts = [
                poolLabel,
                node.vramSummary ? node.vramSummary : null,
                node.subtitle ? node.subtitle : null,
              ].filter((part): part is string => Boolean(part));
              const secondaryLine = truncateText(metaParts.join(' · '), 38);

              const hasVramMetrics =
                typeof node.vramUsedGb === 'number' &&
                typeof node.vramTotalGb === 'number' &&
                node.vramTotalGb > 0;
              const vramRatio = hasVramMetrics
                ? Math.max(0, Math.min(1, (node.vramUsedGb as number) / (node.vramTotalGb as number)))
                : 0;
              const vramBarTrackWidth = NODE_WIDTH - 28;
              const vramBarFillWidth = Math.max(4, Math.round(vramBarTrackWidth * vramRatio));
              const vramFillColor =
                vramRatio >= 0.85
                  ? 'var(--color-warning, var(--color-status-warn))'
                  : 'var(--color-brass)';

              const tagX = nodeX - 12;
              const tagY = nodeY + 14;

              return (
                <g key={node.id}>
                  <path
                    d={pathD}
                    fill="none"
                    stroke={isProbingNode ? 'var(--color-brass)' : strokeColor}
                    strokeWidth={isSelected || isHovered || isProbingNode ? 2.5 : 1.75}
                    strokeDasharray={isDashed ? '5 4' : undefined}
                    strokeOpacity={node.status === 'offline' ? 0.5 : 0.9}
                  />

                  {showPulse && (
                    <circle
                      r={isProbingNode ? 4 : 3}
                      fill={
                        isProbingNode
                          ? 'var(--color-brass)'
                          : 'var(--color-success, var(--color-status-pass))'
                      }
                      opacity="0.95"
                    >
                      <animateMotion
                        dur={isProbingNode ? '0.85s' : '2.4s'}
                        repeatCount="indefinite"
                        path={pathD}
                      />
                    </circle>
                  )}

                  <text
                    x={tagX}
                    y={tagY}
                    textAnchor="end"
                    fill="var(--color-text-secondary)"
                    fontSize="11"
                    fontWeight="600"
                    opacity="0.82"
                  >
                    {poolLabel}
                  </text>

                  <circle
                    cx={nodeX}
                    cy={nodeCenterY}
                    r={isSelected || isHovered ? 4.5 : 3.5}
                    fill={isProbingNode ? 'var(--color-brass)' : strokeColor}
                  />

                  <g
                    role="button"
                    tabIndex={0}
                    data-testid={`populi-topology-node-${node.id}`}
                    aria-pressed={isSelected}
                    aria-label={`Select node ${node.label} (${poolLabel}, ${getStatusLabel(node.status)})`}
                    onClick={() => onSelectNode(node.id)}
                    onMouseEnter={() => setHoveredNodeId(node.id)}
                    onMouseLeave={() =>
                      setHoveredNodeId((prev) => (prev === node.id ? null : prev))
                    }
                    onFocus={() => setHoveredNodeId(node.id)}
                    onBlur={() =>
                      setHoveredNodeId((prev) => (prev === node.id ? null : prev))
                    }
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        onSelectNode(node.id);
                      }
                    }}
                    className="cursor-pointer outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                  >
                    <rect
                      x={nodeX}
                      y={nodeY}
                      width={NODE_WIDTH}
                      height={NODE_HEIGHT}
                      rx="8"
                      fill="var(--color-bg-elevated)"
                      stroke={isSelected || isHovered ? 'var(--color-brass)' : strokeColor}
                      strokeWidth={isSelected || isHovered ? 2.2 : 1.4}
                    />
                    <text
                      x={nodeX + 14}
                      y={nodeY + 22}
                      fill="var(--color-text-primary)"
                      fontSize="12"
                      fontWeight="600"
                    >
                      {truncateText(
                        node.isLocalHost ? `${node.label} (Host)` : node.label,
                        26,
                      )}
                    </text>
                    <text
                      x={nodeX + NODE_WIDTH - 14}
                      y={nodeY + 22}
                      textAnchor="end"
                      fill={strokeColor}
                      fontSize="11"
                      fontWeight="600"
                    >
                      {getStatusLabel(node.status)} · {rttLabel}
                    </text>
                    <text
                      x={nodeX + 14}
                      y={nodeY + 42}
                      fill="var(--color-text-secondary)"
                      fontSize="11"
                    >
                      {secondaryLine}
                    </text>

                    {hasVramMetrics && (
                      <g aria-hidden="true">
                        <rect
                          x={nodeX + 14}
                          y={nodeY + 52}
                          width={vramBarTrackWidth}
                          height="5"
                          rx="2.5"
                          fill="var(--color-bg-surface)"
                          stroke="var(--color-border-subtle)"
                          strokeWidth="0.75"
                        />
                        <rect
                          x={nodeX + 14}
                          y={nodeY + 52}
                          width={vramBarFillWidth}
                          height="5"
                          rx="2.5"
                          fill={vramFillColor}
                        />
                      </g>
                    )}
                  </g>
                </g>
              );
            })
          )}

          <g data-testid="populi-topology-hub">
            <rect
              x={HUB_X}
              y={hubTopY}
              width={HUB_WIDTH}
              height={HUB_HEIGHT}
              rx="8"
              fill="var(--color-bg-elevated)"
              stroke="var(--color-brass)"
              strokeWidth="2"
            />
            <circle cx={hubRightX} cy={hubCenterY} r="4.5" fill="var(--color-brass)" />
            <text
              x={HUB_X + HUB_WIDTH / 2}
              y={hubCenterY - 4}
              textAnchor="middle"
              fill="var(--color-text-primary)"
              fontSize="13"
              fontWeight="700"
            >
              Orchestrator
            </text>
            <text
              x={HUB_X + HUB_WIDTH / 2}
              y={hubCenterY + 15}
              textAnchor="middle"
              fill="var(--color-text-secondary)"
              fontSize="11"
            >
              {truncateText(sourceLabel, 22)}
            </text>
          </g>
        </svg>
      </div>

      <div
        data-testid="mesh-topology-hover-hud"
        className="mt-2.5 flex min-h-[44px] flex-wrap items-center justify-between gap-x-4 gap-y-2 rounded-md border border-border-subtle bg-bg-elevated px-3 py-2 text-[11px]"
      >
        {activeHudNode ? (
          <>
            <div className="flex flex-wrap items-center gap-2">
              <Activity className="size-3.5 shrink-0 text-brass" aria-hidden="true" />
              <span className="font-semibold text-text-primary">{activeHudNode.label}</span>
              <span className="rounded border border-border-subtle bg-bg-surface px-1.5 py-0.5 font-mono text-[11px] font-medium text-text-secondary">
                {getPoolLabel(activeHudNode.pool)}
              </span>
              <span
                className={cn(
                  'rounded border px-1.5 py-0.5 text-[11px] font-medium',
                  getStatusBadgeClass(activeHudNode.status),
                )}
              >
                {getStatusLabel(activeHudNode.status)}
              </span>
            </div>

            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[11px] text-text-secondary">
              <span>
                CPU{' '}
                <strong className="font-semibold text-text-primary">
                  {typeof activeHudNode.cpuPct === 'number'
                    ? `${Math.round(activeHudNode.cpuPct)}%`
                    : '—'}
                </strong>
              </span>
              <span>
                VRAM{' '}
                <strong className="font-semibold text-text-primary">
                  {formatVramReadout(activeHudNode)}
                </strong>
              </span>
              <span>
                RAM Free{' '}
                <strong className="font-semibold text-text-primary">
                  {typeof activeHudNode.memoryFreeGb === 'number'
                    ? `${activeHudNode.memoryFreeGb.toFixed(1)} GB`
                    : '—'}
                </strong>
              </span>
              <span>
                Disk Free{' '}
                <strong className="font-semibold text-text-primary">
                  {typeof activeHudNode.diskFreeGb === 'number'
                    ? `${Math.round(activeHudNode.diskFreeGb)} GB`
                    : '—'}
                </strong>
              </span>
              <span>
                Loss{' '}
                <strong className="font-semibold text-text-primary">
                  {typeof activeHudNode.packetLossPct === 'number'
                    ? `${activeHudNode.packetLossPct.toFixed(1)}%`
                    : '—'}
                </strong>
              </span>
              <span>
                RTT{' '}
                <strong className="font-semibold text-text-primary">
                  {activeHudNode.rttMs !== null ? `${Math.round(activeHudNode.rttMs)}ms` : '—'}
                </strong>
              </span>
            </div>

            {activeHudNode.loadedModels && activeHudNode.loadedModels.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5">
                {activeHudNode.loadedModels.slice(0, 2).map((model) => (
                  <span
                    key={model}
                    className="rounded border border-border-subtle bg-bg-surface px-1.5 py-0.5 font-mono text-[11px] text-text-secondary"
                  >
                    {truncateText(model, 24)}
                  </span>
                ))}
              </div>
            )}

            {(onLifecycleAction || onTargetDispatch) && (
              <div className="ml-auto flex flex-wrap items-center gap-1.5">
                {onLifecycleAction && (
                  <>
                    <button
                      type="button"
                      data-testid="mesh-hud-toggle-pause-btn"
                      disabled={activeHudNode.isLocalHost === true}
                      title={
                        activeHudNode.isLocalHost
                          ? 'Self-node guard: local host cannot be paused from this panel.'
                          : undefined
                      }
                      onClick={() =>
                        onLifecycleAction(
                          activeHudNode.id,
                          activeHudNode.status === 'quarantined'
                            ? 'unquarantine'
                            : activeHudNode.status === 'paused' || activeHudNode.status === 'draining'
                              ? 'resume'
                              : 'pause',
                        )
                      }
                      className="inline-flex h-6 items-center rounded border border-border-subtle bg-bg-surface px-2 text-[11px] font-medium text-text-primary transition-colors hover:border-brass/50 disabled:cursor-not-allowed disabled:opacity-50"
                    >
                      {activeHudNode.status === 'quarantined'
                        ? 'Unquarantine'
                        : activeHudNode.status === 'paused' || activeHudNode.status === 'draining'
                          ? 'Resume'
                          : 'Pause'}
                    </button>
                    <button
                      type="button"
                      data-testid="mesh-hud-drain-btn"
                      disabled={activeHudNode.isLocalHost === true}
                      title={
                        activeHudNode.isLocalHost
                          ? 'Self-node guard: local host cannot be drained from this panel.'
                          : undefined
                      }
                      onClick={() => onLifecycleAction(activeHudNode.id, 'drain')}
                      className="inline-flex h-6 items-center rounded border border-border-subtle bg-bg-surface px-2 text-[11px] font-medium text-text-primary transition-colors hover:border-brass/50 disabled:cursor-not-allowed disabled:opacity-50"
                    >
                      Drain
                    </button>
                  </>
                )}
                {onTargetDispatch && (
                  <button
                    type="button"
                    data-testid="mesh-hud-target-dispatch-btn"
                    onClick={() => onTargetDispatch(activeHudNode.id)}
                    className="inline-flex h-6 items-center rounded border border-brass/50 bg-brass/15 px-2 text-[11px] font-medium text-text-primary transition-colors hover:bg-brass/25"
                  >
                    Target Dispatch
                  </button>
                )}
              </div>
            )}
          </>
        ) : (
          <div className="flex items-center gap-2 text-text-secondary">
            <Activity className="size-3.5 shrink-0 text-text-secondary" aria-hidden="true" />
            <span>Hover or select a mesh node to inspect live CPU, VRAM, disk, and link telemetry.</span>
          </div>
        )}
      </div>
    </section>
  );
}
