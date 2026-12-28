import React, { useMemo, useState } from 'react';
import { PlusCircle } from 'lucide-react';
import type { Toast } from '../../../types/tauri';
import { useIsEmbeddedSurface } from '../../dashboard/EmbeddedSurfaceContext';
import { MasterDetailWorkbench } from '../../ui/BentoGrid';
import { Icon } from '../../ui/Icons';
import { RomanSurfaceHeader } from '../../ui/RomanSurfaceHeader';
import type { MeshNode } from '../Mesh/MeshView';
import { useMeshConnectBannerGate } from '../Onboarding/useMeshConnectBannerGate';
import { FileAffinityLockMatrix } from './FileAffinityLockMatrix';
import { HybridComputeNodeCard } from './HybridComputeNodeCard';
import { MeshConnectComputerCard } from './MeshConnectComputerCard';
import {
  MeshNodeStatusQueuePanel,
  type MeshStatusNodeCardData,
} from './MeshNodeStatusQueuePanel';
import {
  MeshPoolFilterBar,
  type MeshDensityMode,
  type MeshPoolFilter,
  type MeshStatusFilter,
} from './MeshPoolFilterBar';
import { MeshTopKpiStrip } from './MeshTopKpiStrip';
import {
  MeshTopologyMatrixCard,
  type TopologyMatrixNode,
} from './MeshTopologyMatrixCard';
import { PeerAttestationInspector } from './PeerAttestationInspector';
import { PopuliDispatchWorkbench } from './PopuliDispatchWorkbench';
import { PopuliPeerMasterPanel } from './PopuliPeerMasterPanel';
import { buildPopuliHeaderGauges } from './populiHeaderGauges';
import { usePopuliTopologyData } from './usePopuliTopologyData';

export interface PopuliTopologyViewProps {
  pushToast: (item: Toast) => void;
  gamifyEnabled?: boolean;
  entrySurface?: 'populi' | 'mesh';
}

function inferPool(node: MeshNode): 'local' | 'lan' | 'tailscale' | 'cloud' {
  const poolRaw = (node.pool_id ?? '').toLowerCase();
  if (poolRaw === 'local' || poolRaw === 'lan' || poolRaw === 'tailscale' || poolRaw === 'cloud') {
    return poolRaw;
  }
  if (node.is_local_host) return 'local';
  const idLower = node.id.toLowerCase();
  if (idLower.includes('cloud')) return 'cloud';
  if (idLower.includes('ts-') || idLower.includes('tailscale')) return 'tailscale';
  if (idLower.includes('lan') || idLower.includes('peer')) return 'lan';
  return 'local';
}

function inferTopologyStatus(
  node: MeshNode,
): TopologyMatrixNode['status'] {
  if (node.quarantined || node.status === 'quarantined') return 'quarantined';
  if (node.paused || node.status === 'paused') return 'paused';
  if (node.maintenance || node.status === 'maintenance' || node.status === 'draining') {
    return 'draining';
  }
  if (node.status === 'degraded') return 'degraded';
  if (node.status === 'online') return 'active';
  return 'offline';
}

function inferQueueStatus(
  node: MeshNode,
): MeshStatusNodeCardData['status'] {
  if (node.quarantined || node.status === 'quarantined') return 'quarantined';
  if (node.paused || node.status === 'paused') return 'paused';
  if (node.maintenance || node.status === 'maintenance' || node.status === 'draining') {
    return 'draining';
  }
  if (node.status === 'degraded') return 'degraded';
  if (node.status === 'online') return 'active';
  return 'offline';
}

function formatVramSummary(node: MeshNode): string | null {
  if (typeof node.gpu_vram_total_mb === 'number' && node.gpu_vram_total_mb > 0) {
    return `${(node.gpu_vram_total_mb / 1024).toFixed(0)} GB`;
  }
  if (typeof node.vram_gb === 'number' && node.vram_gb > 0) {
    return `${node.vram_gb} GB`;
  }
  return null;
}

export function PopuliTopologyView({
  pushToast,
  gamifyEnabled,
  entrySurface = 'populi',
}: PopuliTopologyViewProps) {
  const embedded = useIsEmbeddedSurface();
  const [peerFilter, setPeerFilter] = useState<'all' | 'online' | 'degraded'>('all');
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
  const [selectedWorkerId, setSelectedWorkerId] = useState<string | null>(null);

  const [search, setSearch] = useState('');
  const [poolFilter, setPoolFilter] = useState<MeshPoolFilter>('all');
  const [statusFilter, setStatusFilter] = useState<MeshStatusFilter>('all');
  const [gpuOnly, setGpuOnly] = useState(false);
  const [density, setDensity] = useState<MeshDensityMode>('detailed');
  const [preferredTargetNodeId, setPreferredTargetNodeId] = useState<string | null>(null);
  const bannerGate = useMeshConnectBannerGate();

  const data = usePopuliTopologyData({
    embedded,
    entrySurface,
    pushToast,
    selectedNodeId,
    selectedWorkerId,
    peerFilter,
  });

  const headerGauges = buildPopuliHeaderGauges({
    entrySurface,
    nodes: data.nodes,
    onlineNodes: data.onlineNodes,
    peerFilter,
    setPeerFilter,
    effectivePending: data.effectivePending,
    sourceName: data.meta.source ?? data.placement?.source,
    dispatchConfigured: data.dispatchConfigured,
    onlineVramGb: data.onlineVramGb,
    totalVramGb: data.totalVramGb,
    healthyProbes: data.healthyProbes,
    failedProbes: data.failedProbes,
    refreshAll: data.refreshAll,
  });

  const topologyNodes = useMemo<TopologyMatrixNode[]>(
    () =>
      data.visibleNodes.map((n) => ({
        id: n.id,
        label: n.id,
        subtitle: n.gpu_model_name ?? n.gpu_summary ?? n.host_triple ?? undefined,
        pool: inferPool(n),
        status: inferTopologyStatus(n),
        rttMs: typeof n.rtt_ms === 'number' ? n.rtt_ms : null,
        vramSummary: formatVramSummary(n),
        isLocalHost: n.is_local_host,
        cpuPct: typeof n.cpu_usage_pct === 'number' ? n.cpu_usage_pct : null,
        vramTotalGb:
          typeof n.gpu_vram_total_mb === 'number'
            ? n.gpu_vram_total_mb / 1024
            : typeof n.vram_gb === 'number'
              ? n.vram_gb
              : null,
        vramUsedGb:
          typeof n.gpu_vram_total_mb === 'number' &&
          typeof n.accelerator_free_mb === 'number' &&
          n.gpu_vram_total_mb >= n.accelerator_free_mb
            ? (n.gpu_vram_total_mb - n.accelerator_free_mb) / 1024
            : null,
        memoryFreeGb:
          typeof n.memory_free_bytes === 'number'
            ? n.memory_free_bytes / (1024 * 1024 * 1024)
            : null,
        diskFreeGb: typeof n.disk_free_mb === 'number' ? n.disk_free_mb / 1024 : null,
        packetLossPct: typeof n.packet_loss_pct === 'number' ? n.packet_loss_pct : null,
        loadedModels:
          n.loaded_llm_models && n.loaded_llm_models.length > 0
            ? n.loaded_llm_models
            : n.advertised_models,
        hostTriple: n.host_triple ?? null,
      })),
    [data.visibleNodes],
  );

  const statusCards = useMemo<MeshStatusNodeCardData[]>(
    () =>
      data.nodes.map((n) => {
        const vramTotalGb =
          typeof n.gpu_vram_total_mb === 'number'
            ? n.gpu_vram_total_mb / 1024
            : typeof n.vram_gb === 'number'
              ? n.vram_gb
              : null;
        const vramUsedGb =
          typeof n.gpu_vram_total_mb === 'number' &&
          typeof n.accelerator_free_mb === 'number' &&
          n.gpu_vram_total_mb >= n.accelerator_free_mb
            ? (n.gpu_vram_total_mb - n.accelerator_free_mb) / 1024
            : null;
        const loadedModels =
          n.loaded_llm_models && n.loaded_llm_models.length > 0
            ? n.loaded_llm_models
            : n.advertised_models;
        const healthWarnings: string[] = [];
        if (n.quarantined || n.status === 'quarantined') healthWarnings.push('Quarantined');
        if (typeof n.packet_loss_pct === 'number' && n.packet_loss_pct > 2) {
          healthWarnings.push(`Packet loss ${n.packet_loss_pct.toFixed(1)}%`);
        }
        return {
          id: n.id,
          label: n.id,
          pool: inferPool(n),
          status: inferQueueStatus(n),
          isLocalHost: n.is_local_host,
          cpuPct: typeof n.cpu_usage_pct === 'number' ? n.cpu_usage_pct : null,
          vramUsedGb,
          vramTotalGb,
          memoryFreeGb:
            typeof n.memory_free_bytes === 'number'
              ? n.memory_free_bytes / (1024 * 1024 * 1024)
              : null,
          diskFreeGb: typeof n.disk_free_mb === 'number' ? n.disk_free_mb / 1024 : null,
          packetLossPct: typeof n.packet_loss_pct === 'number' ? n.packet_loss_pct : null,
          rttMs: typeof n.rtt_ms === 'number' ? n.rtt_ms : null,
          loadedModels,
          healthWarnings,
        };
      }),
    [data.nodes],
  );

  const filteredStatusCards = useMemo(() => {
    const q = search.trim().toLowerCase();
    return statusCards.filter((card) => {
      if (poolFilter !== 'all' && card.pool !== poolFilter) return false;
      if (statusFilter !== 'all') {
        if (statusFilter === 'offline' && card.status !== 'offline') {
          return false;
        }
        if (statusFilter !== 'offline' && card.status !== statusFilter) return false;
      }
      if (gpuOnly && (card.vramTotalGb === null || card.vramTotalGb <= 0)) return false;
      if (q.length > 0) {
        const haystack = [
          card.id,
          card.label,
          card.pool,
          ...(card.loadedModels ?? []),
        ]
          .join(' ')
          .toLowerCase();
        if (!haystack.includes(q)) return false;
      }
      return true;
    });
  }, [statusCards, search, poolFilter, statusFilter, gpuOnly]);

  const sourceLabel = (data.meta.source ?? data.placement?.source ?? 'LOCAL').toUpperCase();

  return (
    <section
      data-slot="populi-topology-view"
      data-testid="populi-mesh-bento-view"
      data-peer-filter={peerFilter}
      data-entry-surface={entrySurface}
      className="@container/surface flex min-h-0 min-w-0 flex-1 flex-col gap-2.5"
    >
      <RomanSurfaceHeader
        domainTag={entrySurface === 'mesh' ? 'AGENTS · MESH' : 'COMPUTE · NODES'}
        title={entrySurface === 'mesh' ? 'Agent Mesh' : 'Compute Nodes & Mesh'}
        subtitle="Monitor worker nodes, cluster health, and shared file locks."
        waxSealBadge={data.probing ? 'PROBING' : data.failedProbes > 0 ? 'ERROR' : 'QUORUM OK'}
        icon={<Icon.users className="size-5 text-brass" aria-hidden="true" />}
        gauges={headerGauges}
        actions={
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              data-slot="button"
              data-testid="mesh-open-connect-drawer-btn"
              aria-expanded={bannerGate.visible}
              onClick={() =>
                bannerGate.visible ? bannerGate.hideForSession() : bannerGate.openBanner()
              }
              className="inline-flex items-center gap-1.5 rounded-md border border-brass/50 bg-bg-elevated px-2.5 py-1 font-display text-[11px] font-bold tracking-wider text-text-primary uppercase hover:border-brass"
            >
              <PlusCircle className="size-3 text-brass" aria-hidden="true" />
              <span>Connect</span>
            </button>
            <button
              type="button"
              data-slot="button"
              data-testid="populi-refresh-btn"
              onClick={data.refreshAll}
              className="inline-flex items-center gap-1.5 rounded-md border border-border-strong bg-bg-elevated px-2.5 py-1 font-display text-[11px] font-bold tracking-wider text-text-primary uppercase hover:border-brass"
            >
              <Icon.refresh className="size-3" aria-hidden="true" />
              <span>Refresh</span>
            </button>
          </div>
        }
      />

      <MeshTopKpiStrip
        vramUsedGb={data.kpiVramUsedGb}
        vramTotalGb={data.kpiVramTotalGb}
        nodesOnline={data.onlineNodes.length}
        nodesTotal={data.nodes.length}
        avgLatencyMs={data.avgLatencyMs}
        routingMode={data.routingMode}
        activeJobs={data.effectivePending}
      />

      {bannerGate.visible && (
        <MeshConnectComputerCard
          activeToken={data.activeToken}
          mintingToken={data.mintingToken}
          discoveredPeers={data.discoveredPeers}
          discovering={data.discovering}
          addingPeerId={data.addingPeerId}
          joinTicketPreview={data.rawTokenValue}
          onMintToken={() => void data.handleMintToken()}
          onRevokeToken={(tokenId) => void data.handleRevokeToken(tokenId)}
          onRefreshDiscovery={() => void data.handleRefreshDiscovery()}
          onAddDiscoveredPeer={(peer) => void data.handleAddDiscoveredPeer(peer)}
          onCopyCommand={data.handleCopyCommand}
          onCopyOneLiner={(os, label) => void data.handleCopyOneLiner(os, label)}
          onQuickTrustPeer={(input) => data.handleQuickTrustPeer(input)}
          onSelectInstaller={data.handleSelectInstaller}
          onHideSession={bannerGate.hideForSession}
          onDismissPersistent={bannerGate.dismissPersistently}
        />
      )}

      <div className="grid grid-cols-1 items-start gap-2.5 @5xl/surface:grid-cols-12">
        <div className="min-w-0 @5xl/surface:col-span-8">
          <MeshTopologyMatrixCard
            nodes={topologyNodes}
            selectedNodeId={data.inspectedNode?.id ?? null}
            sourceLabel={sourceLabel}
            gossipCadenceMs={data.gossipCadenceMs}
            probingNodeId={data.probingNodeId}
            lastPacketReceipt={data.lastPacketReceipt}
            onSelectNode={setSelectedNodeId}
            onSendTestBits={(id) => void data.handleSendTestBits(id)}
            onBroadcastBits={() => void data.handleBroadcastBits()}
            onLifecycleAction={(nodeId, action) => void data.handleLifecycleAction(nodeId, action)}
            onTargetDispatch={(nodeId) => {
              setPreferredTargetNodeId(nodeId);
              document
                .querySelector('[data-testid="populi-dispatch-workbench"]')
                ?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
            }}
          />
        </div>

        <div className="flex min-w-0 flex-col gap-2.5 @5xl/surface:col-span-4">
          <MeshPoolFilterBar
            search={search}
            onSearchChange={setSearch}
            pool={poolFilter}
            onPoolChange={setPoolFilter}
            status={statusFilter}
            onStatusChange={setStatusFilter}
            gpuOnly={gpuOnly}
            onGpuOnlyChange={setGpuOnly}
            density={density}
            onDensityChange={setDensity}
            totalCount={statusCards.length}
            filteredCount={filteredStatusCards.length}
            remoteEligibleCount={
              filteredStatusCards.filter((c) => !c.isLocalHost).length
            }
            onBatchLifecycle={(action) =>
              void data.handleBatchLifecycle(
                filteredStatusCards.filter((c) => !c.isLocalHost).map((c) => c.id),
                action,
              )
            }
            onResetFilters={() => {
              setSearch('');
              setPoolFilter('all');
              setStatusFilter('all');
              setGpuOnly(false);
            }}
          />
          <MeshNodeStatusQueuePanel
            nodes={filteredStatusCards}
            density={density}
            busyNodeId={data.busyNodeId}
            pityStatus={data.pityStatus}
            onLifecycleAction={(nodeId, action) => void data.handleLifecycleAction(nodeId, action)}
            onSelectNode={setSelectedNodeId}
          />
        </div>
      </div>

      <div
        data-testid="populi-hybrid-compute-grid"
        className="grid grid-cols-1 gap-3 @3xl/surface:grid-cols-3"
      >
        {data.computeNodes.map((cNode) => (
          <HybridComputeNodeCard
            key={cNode.node_id}
            node={cNode}
            selectedWorkerId={data.activeWorker?.agent_id ?? null}
            selectedWorkerName={data.activeWorker?.roster_name ?? null}
            migratingTargetNodeId={data.migratingNodeId}
            isInspected={data.inspectedNode?.id === cNode.node_id}
            onSelectWorker={setSelectedWorkerId}
            onMigrateWorkerHere={(target) => void data.handleMigrateWorkerHere(target)}
            onInspectNode={setSelectedNodeId}
          />
        ))}
      </div>

      <FileAffinityLockMatrix
        locks={data.placement?.lock_matrix ?? []}
        headSeq={data.placement?.head_seq}
      />

      <MasterDetailWorkbench
        storageKey="vox.layout.populi.v4"
        detailTitle="Peer Attestation Inspector"
        detailDescription="Ed25519 peer identity, GPU capacity, advertised models, and local registry snapshot."
        hasActiveDetail={Boolean(selectedNodeId)}
        master={
          <PopuliPeerMasterPanel
            peerFilter={peerFilter}
            onPeerFilterChange={setPeerFilter}
            nodesCount={data.nodes.length}
            visibleNodes={data.visibleNodes}
            inspectedNodeId={data.inspectedNode?.id ?? null}
            effectivePending={data.effectivePending}
            loading={data.loading}
            onSelectNode={setSelectedNodeId}
          />
        }
        detail={
          <PeerAttestationInspector
            inspectedNode={data.inspectedNode}
            probes={data.probes}
            probing={data.probing}
            onProbePeer={data.handleProbePeer}
            onToggleTrust={data.handleTogglePeerTrust}
            onPinPeerModel={data.handlePinPeerModel}
          />
        }
      />

      <PopuliDispatchWorkbench
        nodes={data.nodes}
        dispatchConfigured={data.dispatchConfigured}
        gossipCadenceMs={data.gossipCadenceMs}
        probing={data.probing}
        probes={data.probes}
        gamifyEnabled={gamifyEnabled}
        preferredTargetNodeId={preferredTargetNodeId}
        pushToast={pushToast}
        onCadenceChange={data.setGossipCadenceMs}
        onCadenceCommit={data.commitCadence}
        onRunProbes={() => data.runOverlayProbes(true)}
        onAfterDispatch={data.refreshAll}
      />
    </section>
  );
}
