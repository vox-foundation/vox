import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { useMeshNodesFull } from '../../../hooks/useMeshNodes';
import {
  conciliumPilotAction,
  conciliumPlacement,
  invokeCmd,
  listenAgentEvents,
  listenOrchStatus,
  probeMeshPeer,
  voxTransport,
} from '../../../transport';
import {
  applyMeshNodeLifecycle,
  discoverMeshPeers,
  mintMeshEnrollmentToken,
  revokeMeshEnrollmentToken,
  type MeshDiscoveredPeerDto,
  type MeshEnrollmentTokenDto,
  type MeshNodeLifecycleAction,
} from '../../../transport/meshManagerRpc';
import {
  fetchPitySchedulerStatus,
  type PitySchedulerStatusDto,
} from '../../../transport/projectTabsRpc';
import type { HybridComputeNodeCardDto, PopuliPlacementDto } from '../../../types/concilium';
import type { Toast } from '../../../types/tauri';
import type { MeshNode } from '../Mesh/MeshView';
import type { DiscoveredPeerItem, EnrollmentTokenSummary } from './MeshConnectComputerCard';
import type { MeshPacketReceipt } from './MeshTopologyMatrixCard';
import {
  clampGossipCadence,
  type ProbeKey,
  type ProbeState,
} from './PeerAttestationInspector';

const PREF_CADENCE = 'vox.populi.gossip_cadence_ms.v1';

export function usePopuliTopologyData(params: {
  embedded: boolean;
  entrySurface: 'populi' | 'mesh';
  pushToast: (item: Toast) => void;
  selectedNodeId: string | null;
  selectedWorkerId: string | null;
  peerFilter: 'all' | 'online' | 'degraded';
}) {
  const { embedded, entrySurface, pushToast, selectedNodeId, selectedWorkerId, peerFilter } =
    params;
  const [migratingNodeId, setMigratingNodeId] = useState<string | null>(null);
  const [gossipCadenceMs, setGossipCadenceMs] = useState<number>(250);
  const [probes, setProbes] = useState<Partial<Record<ProbeKey, ProbeState>>>({});
  const [probing, setProbing] = useState<boolean>(false);
  const [placement, setPlacement] = useState<PopuliPlacementDto | null>(null);
  const [pendingCount, setPendingCount] = useState<number | null>(null);
  const [peerProbing, setPeerProbing] = useState(false);

  const [activeToken, setActiveToken] = useState<EnrollmentTokenSummary | null>(null);
  const [rawTokenValue, setRawTokenValue] = useState<string | null>(null);
  const [mintingToken, setMintingToken] = useState(false);
  const [discoveredPeers, setDiscoveredPeers] = useState<DiscoveredPeerItem[]>([]);
  const [discovering, setDiscovering] = useState(false);
  const [addingPeerId, setAddingPeerId] = useState<string | null>(null);
  const [busyNodeId, setBusyNodeId] = useState<string | null>(null);
  const [pityStatus, setPityStatus] = useState<PitySchedulerStatusDto | null>(null);
  const [probingNodeId, setProbingNodeId] = useState<string | null>(null);
  const [lastPacketReceipt, setLastPacketReceipt] = useState<MeshPacketReceipt | null>(null);
  const [trustedNodeIds, setTrustedNodeIds] = useState<Set<string>>(() => new Set());

  const mountedRef = useRef<boolean>(true);
  const pushToastRef = useRef(pushToast);
  pushToastRef.current = pushToast;
  const probeSeqRef = useRef<number>(0);
  const writeSeqRef = useRef<number>(0);
  const confirmedSeqRef = useRef<number>(0);
  const confirmedCadenceRef = useRef<number>(250);
  const pushInFlightRef = useRef<boolean>(false);
  const pushPendingRef = useRef<boolean>(false);

  const handleNodesError = useCallback(
    (err: unknown) => {
      if (!mountedRef.current) return;
      pushToastRef.current({
        tone: 'warn',
        title: entrySurface === 'mesh' ? 'Mesh refresh failed' : 'Populi mesh poll failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    },
    [entrySurface],
  );

  // Zero 5000ms blind intervals: embedded: true runs one initial fetch; updates arrive via events or manual refresh.
  const {
    nodes,
    meta,
    loading,
    refresh: refreshNodes,
  } = useMeshNodesFull(0, {
    embedded: true,
    onError: handleNodesError,
  });

  const refreshPlacement = useCallback(async () => {
    try {
      const dto = await conciliumPlacement();
      if (mountedRef.current && dto && Array.isArray(dto.nodes)) setPlacement(dto);
    } catch {
      // Honest empty placement when daemon or placement RPC is unavailable.
    }
  }, []);

  const refreshQueue = useCallback(async () => {
    try {
      const res = await invokeCmd<{ result?: { pending_count?: number | null } }>(
        'invoke_mcp_tool',
        { tool: 'vox_mesh_queue_stats', args: {} },
      );
      if (mountedRef.current && typeof res?.result?.pending_count === 'number') {
        setPendingCount(res.result.pending_count);
      }
    } catch {
      // Non-fatal: falls back to meta.queue_depth.
    }
  }, []);

  const refreshPityStatus = useCallback(async () => {
    try {
      const status = await fetchPitySchedulerStatus();
      if (mountedRef.current && status && Array.isArray(status.entries)) {
        setPityStatus(status);
      }
    } catch {
      // Non-fatal when scheduler status RPC is unavailable.
    }
  }, []);

  const refreshTrustedNodes = useCallback(async () => {
    try {
      const list = await invokeCmd<Array<{ nodeId?: string; node_id?: string }>>(
        'list_trusted_nodes',
      );
      if (mountedRef.current && Array.isArray(list)) {
        const next = new Set<string>();
        for (const item of list) {
          const id = (item.nodeId ?? item.node_id ?? '').trim();
          if (id) next.add(id);
        }
        setTrustedNodeIds(next);
      }
    } catch {
      // Non-fatal in browser preview or Remote Axis mode.
    }
  }, []);

  useEffect(() => {
    mountedRef.current = true;
    let cancelled = false;
    void refreshPlacement();
    void refreshQueue();
    void refreshPityStatus();
    void refreshTrustedNodes();
    if (!embedded) {
      void discoverMeshPeers()
        .then((res) => {
          if (cancelled || !mountedRef.current) return;
          setDiscoveredPeers(
            res.peers.map((p: MeshDiscoveredPeerDto) => ({
              id: p.id,
              hostName: p.host_name,
              address: p.address,
              source: p.source === 'tailscale' ? 'tailscale' : 'lan',
              needsTicket: p.needs_ticket,
              osLabel: p.os_label,
            })),
          );
        })
        .catch(() => {});
    }
    if (typeof voxTransport.getGuiPreference === 'function') {
      void voxTransport
        .getGuiPreference(PREF_CADENCE)
        .then((raw) => {
          if (cancelled || !mountedRef.current || raw === null || writeSeqRef.current > 0) return;
          const c = clampGossipCadence(raw, 250);
          confirmedCadenceRef.current = c;
          setGossipCadenceMs(c);
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
      mountedRef.current = false;
    };
  }, [refreshPlacement, refreshQueue, refreshPityStatus]);

  useEffect(() => {
    if (embedded) return;
    let disposed = false;
    const unsubs: Array<() => void> = [];
    const drainPush = async () => {
      if (disposed || !mountedRef.current) return;
      if (pushInFlightRef.current) {
        pushPendingRef.current = true;
        return;
      }
      pushInFlightRef.current = true;
      try {
        do {
          pushPendingRef.current = false;
          await Promise.all([
            refreshPlacement(),
            refreshQueue(),
            refreshPityStatus(),
            refreshNodes(),
          ]);
        } while (!disposed && mountedRef.current && pushPendingRef.current);
      } finally {
        pushInFlightRef.current = false;
      }
    };
    const onPush = () => {
      void drainPush();
    };
    void listenAgentEvents(onPush)
      .then((u) => (disposed ? u() : unsubs.push(u)))
      .catch(() => {});
    void listenOrchStatus(onPush)
      .then((u) => (disposed ? u() : unsubs.push(u)))
      .catch(() => {});
    return () => {
      disposed = true;
      for (const u of unsubs) u();
    };
  }, [embedded, refreshNodes, refreshPlacement, refreshQueue, refreshPityStatus]);

  const runOverlayProbes = useCallback(
    async (alsoRefresh = false) => {
      const reqId = ++probeSeqRef.current;
      setProbing(true);
      const specs: Array<{ key: ProbeKey; path: string[] }> = [
        { key: 'status', path: ['populi', 'status'] },
        { key: 'registry', path: ['populi', 'registry-snapshot'] },
      ];
      const next: Partial<Record<ProbeKey, ProbeState>> = {};
      await Promise.all([
        ...specs.map(async (spec) => {
          try {
            const out = await voxTransport.executeCommand(spec.path, {});
            next[spec.key] = {
              kind: 'ok',
              stdout: out.stdout,
              stderr: out.stderr,
              exit_code: out.exit_code,
            };
          } catch (err) {
            next[spec.key] = { kind: 'error', message: sanitizeErrorForToast(err) };
          }
        }),
        ...(alsoRefresh
          ? [refreshNodes(), refreshPlacement(), refreshQueue(), refreshPityStatus()]
          : []),
      ]);
      if (!mountedRef.current || reqId !== probeSeqRef.current) return;
      setProbes(next);
      setProbing(false);
      const failures = Object.values(next).filter(
        (r) => r?.kind === 'error' || (r?.kind === 'ok' && r.exit_code !== 0),
      ).length;
      if (failures > 0) {
        pushToastRef.current({
          tone: 'warn',
          title: 'Vox Populi',
          body: `${failures} of 2 QUIC overlay probes reported warnings.`,
          cause: 'backend-error',
        });
      }
    },
    [refreshNodes, refreshPlacement, refreshQueue, refreshPityStatus],
  );

  useEffect(() => {
    void runOverlayProbes(false);
  }, [runOverlayProbes]);

  const commitCadence = useCallback((next: number) => {
    const clamped = clampGossipCadence(String(next), 250);
    const reqId = ++writeSeqRef.current;
    setGossipCadenceMs(clamped);
    void voxTransport
      .setGuiPreference(PREF_CADENCE, String(clamped))
      .then(() => {
        if (reqId > confirmedSeqRef.current) {
          confirmedSeqRef.current = reqId;
          confirmedCadenceRef.current = clamped;
        }
      })
      .catch((err) => {
        if (reqId !== writeSeqRef.current || !mountedRef.current) return;
        setGossipCadenceMs(confirmedCadenceRef.current);
        pushToastRef.current({
          tone: 'warn',
          title: 'Gossip cadence rollback',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
      });
  }, []);

  const computeNodes = useMemo(
    () => (placement && placement.nodes.length > 0 ? placement.nodes : []),
    [placement],
  );
  const allWorkers = useMemo(() => computeNodes.flatMap((n) => n.docked_workers), [computeNodes]);
  const activeWorker = useMemo(
    () => allWorkers.find((w) => w.agent_id === selectedWorkerId) ?? allWorkers[0] ?? null,
    [allWorkers, selectedWorkerId],
  );

  const handleMigrateWorkerHere = useCallback(
    async (node: HybridComputeNodeCardDto) => {
      if (!activeWorker) return;
      setMigratingNodeId(node.node_id);
      try {
        const res = await conciliumPilotAction({
          action: 'swap_agent_compute',
          agent_id: activeWorker.agent_id,
          target_tier: node.tier,
          target_node_id: node.node_id,
        });
        if (mountedRef.current) {
          pushToastRef.current({
            tone: res.ok ? 'ok' : 'warn',
            title: res.ok ? 'Worker compute migrated' : 'Migration rejected',
            body: res.message || `@${activeWorker.roster_name} -> ${node.display_name}`,
            cause: res.ok ? 'backend-ok' : 'backend-error',
          });
        }
        await refreshPlacement();
      } catch (err) {
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'warn',
            title: 'Compute migration failed',
            body: sanitizeErrorForToast(err),
            cause: 'backend-error',
          });
        }
      } finally {
        if (mountedRef.current) setMigratingNodeId(null);
      }
    },
    [activeWorker, refreshPlacement],
  );

  const onlineNodes = useMemo(() => nodes.filter((n) => n.status === 'online'), [nodes]);
  const totalVramGb = useMemo(
    () => nodes.reduce((acc, n) => acc + (n.vram_gb ?? (n.gpu_vram_total_mb ? n.gpu_vram_total_mb / 1024 : 0)), 0),
    [nodes],
  );
  const onlineVramGb = useMemo(
    () =>
      onlineNodes.reduce(
        (acc, n) => acc + (n.vram_gb ?? (n.gpu_vram_total_mb ? n.gpu_vram_total_mb / 1024 : 0)),
        0,
      ),
    [onlineNodes],
  );

  const kpiVramTotalGb = useMemo<number | null>(() => {
    const withVram = nodes.filter(
      (n) =>
        (typeof n.gpu_vram_total_mb === 'number' && n.gpu_vram_total_mb > 0) ||
        (typeof n.vram_gb === 'number' && n.vram_gb > 0),
    );
    if (withVram.length === 0) return null;
    return withVram.reduce(
      (acc, n) =>
        acc + (typeof n.gpu_vram_total_mb === 'number' ? n.gpu_vram_total_mb / 1024 : n.vram_gb ?? 0),
      0,
    );
  }, [nodes]);

  const kpiVramUsedGb = useMemo<number | null>(() => {
    const withFree = nodes.filter(
      (n) =>
        typeof n.gpu_vram_total_mb === 'number' &&
        typeof n.accelerator_free_mb === 'number' &&
        n.gpu_vram_total_mb >= n.accelerator_free_mb,
    );
    if (withFree.length === 0) return null;
    return withFree.reduce(
      (acc, n) => acc + ((n.gpu_vram_total_mb ?? 0) - (n.accelerator_free_mb ?? 0)) / 1024,
      0,
    );
  }, [nodes]);

  const avgLatencyMs = useMemo<number | null>(() => {
    const rtts = onlineNodes
      .map((n) => n.rtt_ms)
      .filter((v): v is number => typeof v === 'number' && Number.isFinite(v));
    if (rtts.length === 0) return null;
    return rtts.reduce((acc, v) => acc + v, 0) / rtts.length;
  }, [onlineNodes]);

  const visibleNodes = useMemo<MeshNode[]>(
    () =>
      peerFilter === 'online'
        ? nodes.filter((n) => n.status === 'online')
        : peerFilter === 'degraded'
          ? nodes.filter((n) => n.status !== 'online')
          : nodes,
    [nodes, peerFilter],
  );
  const inspectedNode = useMemo(
    () =>
      (selectedNodeId ? (nodes.find((n) => n.id === selectedNodeId) ?? null) : null) ??
      visibleNodes[0] ??
      nodes[0] ??
      null,
    [nodes, selectedNodeId, visibleNodes],
  );
  const healthyProbes = useMemo(
    () => Object.values(probes).filter((p) => p?.kind === 'ok' && p.exit_code === 0).length,
    [probes],
  );
  const failedProbes = useMemo(
    () =>
      Object.values(probes).filter(
        (p) => p?.kind === 'error' || (p?.kind === 'ok' && p.exit_code !== 0),
      ).length,
    [probes],
  );
  const refreshAll = useCallback(async () => {
    await Promise.all([refreshNodes(), refreshPlacement(), refreshQueue(), refreshPityStatus()]);
  }, [refreshNodes, refreshPlacement, refreshQueue, refreshPityStatus]);

  const handleProbePeer = useCallback(
    async (nodeId: string) => {
      setPeerProbing(true);
      try {
        await probeMeshPeer(nodeId);
        await refreshNodes();
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'ok',
            title: 'Peer probed',
            body: nodeId,
            cause: 'backend-ok',
          });
        }
      } catch (err) {
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'warn',
            title: 'Peer probe failed',
            body: sanitizeErrorForToast(err),
            cause: 'backend-error',
          });
        }
      } finally {
        if (mountedRef.current) setPeerProbing(false);
      }
    },
    [refreshNodes],
  );

  const handleLifecycleAction = useCallback(
    async (nodeId: string, action: MeshNodeLifecycleAction) => {
      setBusyNodeId(nodeId);
      try {
        const res = await applyMeshNodeLifecycle(nodeId, action);
        await refreshAll();
        if (mountedRef.current) {
          pushToastRef.current({
            tone: res.control_plane_error ? 'warn' : 'ok',
            title: `Node ${action} requested`,
            body: res.control_plane_error ?? nodeId,
            cause: res.control_plane_error ? 'backend-error' : 'backend-ok',
          });
        }
      } catch (err) {
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'warn',
            title: `Node ${action} failed`,
            body: sanitizeErrorForToast(err),
            cause: 'backend-error',
          });
        }
      } finally {
        if (mountedRef.current) setBusyNodeId(null);
      }
    },
    [refreshAll],
  );

  const handleTogglePeerTrust = useCallback(
    async (node: MeshNode) => {
      const currentlyTrusted = trustedNodeIds.has(node.id);
      try {
        if (currentlyTrusted) {
          await invokeCmd<boolean>('untrust_mesh_node', { nodeId: node.id });
          if (mountedRef.current) {
            pushToastRef.current({
              tone: 'ok',
              title: 'Peer untrusted',
              body: node.id,
              cause: 'backend-ok',
            });
          }
        } else {
          const pubkey = node.ed25519_pub_key_b64?.trim();
          if (!pubkey) {
            if (mountedRef.current) {
              pushToastRef.current({
                tone: 'warn',
                title: 'Cannot trust peer',
                body: 'Peer did not advertise an Ed25519 public key.',
                cause: 'validation',
              });
            }
            return;
          }
          const addrs = node.listen_addr ? [node.listen_addr] : undefined;
          await invokeCmd<boolean>('trust_mesh_node', {
            nodeId: node.id,
            pubkeyHex: pubkey,
            label: node.host_triple ?? null,
            addrs,
          });
          if (mountedRef.current) {
            pushToastRef.current({
              tone: 'ok',
              title: 'Peer trusted',
              body: node.id,
              cause: 'backend-ok',
            });
          }
        }
        await Promise.all([refreshTrustedNodes(), refreshAll()]);
      } catch (err) {
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'warn',
            title: 'Trust update failed',
            body: sanitizeErrorForToast(err),
            cause: 'backend-error',
          });
        }
      }
    },
    [refreshAll, refreshTrustedNodes, trustedNodeIds],
  );

  const handleQuickTrustPeer = useCallback(
    async (input: { nodeId: string; pubkeyHex: string; label?: string; addr?: string }) => {
      try {
        const addrs = input.addr?.trim() ? [input.addr.trim()] : undefined;
        await invokeCmd<boolean>('trust_mesh_node', {
          nodeId: input.nodeId.trim(),
          pubkeyHex: input.pubkeyHex.trim(),
          label: input.label?.trim() || null,
          addrs,
        });
        await refreshAll();
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'ok',
            title: 'Peer trusted',
            body: input.label?.trim() || input.nodeId.trim(),
            cause: 'backend-ok',
          });
        }
        return true;
      } catch (err) {
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'warn',
            title: 'Quick pair failed',
            body: sanitizeErrorForToast(err),
            cause: 'backend-error',
          });
        }
        return false;
      }
    },
    [refreshAll],
  );

  const handleBatchLifecycle = useCallback(
    async (targets: string[], action: 'pause' | 'resume') => {
      const unique = Array.from(new Set(targets));
      if (unique.length === 0 || busyNodeId) return;
      let failed = 0;
      for (const id of unique) {
        setBusyNodeId(id);
        try {
          const res = await applyMeshNodeLifecycle(id, action);
          if (res.control_plane_error) {
            failed += 1;
          }
        } catch {
          failed += 1;
        }
      }
      if (mountedRef.current) setBusyNodeId(null);
      await refreshAll();
      if (mountedRef.current) {
        pushToastRef.current({
          tone: failed > 0 ? 'warn' : 'ok',
          title: `Batch ${action} complete`,
          body:
            failed > 0
              ? `${unique.length - failed}/${unique.length} updated (${failed} failed).`
              : `${unique.length} remote node(s) updated.`,
          cause: failed > 0 ? 'backend-error' : 'backend-ok',
        });
      }
    },
    [busyNodeId, refreshAll],
  );

  useEffect(() => {
    if (!activeToken || !rawTokenValue || activeToken.revoked) return;
    const remaining = activeToken.expiresAtMs - Date.now();
    if (remaining <= 0) {
      setRawTokenValue(null);
      return;
    }
    const id = window.setTimeout(() => {
      setRawTokenValue(null);
    }, remaining);
    return () => window.clearTimeout(id);
  }, [activeToken, rawTokenValue]);

  const handlePinPeerModel = useCallback(async (nodeId: string, modelId: string) => {
    try {
      await voxTransport.setGuiPreference(`populi.peer.pin.${nodeId}`, modelId);
      if (modelId) {
        await voxTransport.setActiveModel(modelId);
      }
      if (mountedRef.current) {
        pushToastRef.current({
          tone: 'ok',
          title: 'Peer model pinned',
          body: `${nodeId} -> ${modelId}`,
          cause: 'backend-ok',
        });
      }
    } catch (err) {
      if (mountedRef.current) {
        pushToastRef.current({
          tone: 'warn',
          title: 'Pin model failed',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
      }
    }
  }, []);

  const handleMintToken = useCallback(async () => {
    setMintingToken(true);
    try {
      const token: MeshEnrollmentTokenDto = await mintMeshEnrollmentToken(900);
      if (mountedRef.current) {
        setActiveToken({
          tokenId: token.token_id,
          tokenPreview: token.token.slice(0, 12),
          expiresAtMs: token.expires_at_ms,
          label: token.label ?? null,
          revoked: false,
        });
        setRawTokenValue(token.token);
        pushToastRef.current({
          tone: 'ok',
          title: 'Enrollment token minted',
          body: `Token ${token.token_id} active.`,
          cause: 'backend-ok',
        });
      }
    } catch (err) {
      if (mountedRef.current) {
        pushToastRef.current({
          tone: 'warn',
          title: 'Token mint failed',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
      }
    } finally {
      if (mountedRef.current) setMintingToken(false);
    }
  }, []);

  const handleRevokeToken = useCallback(async (tokenId: string) => {
    try {
      await revokeMeshEnrollmentToken(tokenId);
      if (mountedRef.current) {
        setActiveToken((prev) =>
          prev && prev.tokenId === tokenId ? { ...prev, revoked: true } : prev,
        );
        setRawTokenValue(null);
        pushToastRef.current({
          tone: 'ok',
          title: 'Enrollment token revoked',
          body: tokenId,
          cause: 'backend-ok',
        });
      }
    } catch (err) {
      if (mountedRef.current) {
        pushToastRef.current({
          tone: 'warn',
          title: 'Token revoke failed',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
      }
    }
  }, []);

  const handleRefreshDiscovery = useCallback(async () => {
    setDiscovering(true);
    try {
      const res = await discoverMeshPeers();
      if (!mountedRef.current) return;
      setDiscoveredPeers(
        res.peers.map((p: MeshDiscoveredPeerDto) => ({
          id: p.id,
          hostName: p.host_name,
          address: p.address,
          source: p.source === 'tailscale' ? 'tailscale' : 'lan',
          needsTicket: p.needs_ticket,
          osLabel: p.os_label,
        })),
      );
      if (res.error) {
        pushToastRef.current({
          tone: 'warn',
          title: 'Peer discovery notice',
          body: res.error,
          cause: 'backend-error',
        });
      }
    } catch (err) {
      if (mountedRef.current) {
        pushToastRef.current({
          tone: 'warn',
          title: 'Peer discovery failed',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
      }
    } finally {
      if (mountedRef.current) setDiscovering(false);
    }
  }, []);

  const handleSendTestBits = useCallback(
    async (nodeId: string) => {
      setProbingNodeId(nodeId);
      const started = typeof performance !== 'undefined' ? performance.now() : Date.now();
      try {
        await probeMeshPeer(nodeId);
        const ended = typeof performance !== 'undefined' ? performance.now() : Date.now();
        const rttMs = Math.max(0, Math.round(ended - started));
        if (mountedRef.current) {
          setLastPacketReceipt({
            targetId: nodeId,
            bytes: 64,
            rttMs,
            ok: true,
            atMs: Date.now(),
          });
          pushToastRef.current({
            tone: 'ok',
            title: 'Test bits acknowledged',
            body: `64B pulse to ${nodeId} (${rttMs}ms)`,
            cause: 'backend-ok',
          });
        }
        await refreshNodes();
      } catch (err) {
        if (mountedRef.current) {
          setLastPacketReceipt({
            targetId: nodeId,
            bytes: 64,
            rttMs: null,
            ok: false,
            atMs: Date.now(),
          });
          pushToastRef.current({
            tone: 'warn',
            title: 'Test bits failed',
            body: sanitizeErrorForToast(err),
            cause: 'backend-error',
          });
        }
      } finally {
        if (mountedRef.current) setProbingNodeId(null);
      }
    },
    [refreshNodes],
  );

  const handleBroadcastBits = useCallback(async () => {
    setProbingNodeId('all');
    const started = typeof performance !== 'undefined' ? performance.now() : Date.now();
    try {
      await refreshNodes();
      const ended = typeof performance !== 'undefined' ? performance.now() : Date.now();
      const rttMs = Math.max(0, Math.round(ended - started));
      if (mountedRef.current) {
        setLastPacketReceipt({
          targetId: 'cluster',
          bytes: 0,
          rttMs,
          ok: true,
          atMs: Date.now(),
        });
        pushToastRef.current({
          tone: 'ok',
          title: 'Cluster status refreshed',
          body: `Refreshed node directory (${rttMs}ms)`,
          cause: 'backend-ok',
        });
      }
    } catch (err) {
      if (mountedRef.current) {
        setLastPacketReceipt({
          targetId: 'cluster',
          bytes: 0,
          rttMs: null,
          ok: false,
          atMs: Date.now(),
        });
        pushToastRef.current({
          tone: 'warn',
          title: 'Cluster refresh failed',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
      }
    } finally {
      if (mountedRef.current) setProbingNodeId(null);
    }
  }, [refreshNodes]);

  const handleAddDiscoveredPeer = useCallback(
    async (peer: DiscoveredPeerItem) => {
      setAddingPeerId(peer.id);
      try {
        // Always mint a fresh single-use enrollment token per peer so onboarding
        // a second machine never hits 410 Gone (token already consumed).
        const minted = await mintMeshEnrollmentToken(900, peer.hostName);
        const tokenStr = minted.token;
        if (mountedRef.current) {
          setActiveToken({
            tokenId: minted.token_id,
            tokenPreview: minted.token.slice(0, 12),
            expiresAtMs: minted.expires_at_ms,
            label: minted.label ?? null,
            revoked: false,
          });
          setRawTokenValue(minted.token);
        }
        const safeHost =
          peer.hostName
            .trim()
            .replace(/[^a-zA-Z0-9._-]/g, '-')
            .replace(/-+/g, '-')
            .replace(/^-|-$/g, '')
            .slice(0, 48) || 'peer';
        const safeToken = `'${tokenStr.replace(/'/g, "'\\''")}'`;
        const joinCmd = `vox mesh join ${safeToken} --yes --label ${safeHost}`;
        let copied = false;
        if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
          try {
            await navigator.clipboard.writeText(joinCmd);
            copied = true;
          } catch {
            copied = false;
          }
        }
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'ok',
            title: copied ? 'Join command copied' : 'Join ticket minted',
            body: copied
              ? `Single-use command ready for ${peer.hostName} (${tokenStr.slice(0, 12)}...).`
              : `Copy the join command above for ${peer.hostName} (${tokenStr.slice(0, 12)}...).`,
            cause: 'backend-ok',
          });
        }
      } catch (err) {
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'warn',
            title: 'Failed to prepare join ticket',
            body: sanitizeErrorForToast(err),
            cause: 'backend-error',
          });
        }
      } finally {
        if (mountedRef.current) setAddingPeerId(null);
      }
    },
    [],
  );

  const handleCopyOneLiner = useCallback(
    async (os: 'unix' | 'windows', label?: string) => {
      try {
        // Always mint a fresh single-use token so consecutive 1-step copies do not collide.
        const minted = await mintMeshEnrollmentToken(900, label);
        const tokenStr = minted.token;
        if (mountedRef.current) {
          setActiveToken({
            tokenId: minted.token_id,
            tokenPreview: minted.token.slice(0, 12),
            expiresAtMs: minted.expires_at_ms,
            label: minted.label ?? null,
            revoked: false,
          });
          setRawTokenValue(minted.token);
        }
        const safeLabel =
          (label ?? 'worker-node')
            .trim()
            .replace(/[^a-zA-Z0-9._-]/g, '-')
            .replace(/-+/g, '-')
            .replace(/^-|-$/g, '')
            .slice(0, 48) || 'worker-node';
        const oneliner =
          os === 'windows'
            ? `irm https://voxlang.org/voxup.ps1 | iex; vox mesh join '${tokenStr.replace(/'/g, "''")}' --yes --label '${safeLabel}'`
            : `curl -fsSL https://voxlang.org/voxup | sh && vox mesh join '${tokenStr.replace(/'/g, "'\\''")}' --yes --label '${safeLabel}'`;
        let copied = false;
        if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
          try {
            await navigator.clipboard.writeText(oneliner);
            copied = true;
          } catch {
            copied = false;
          }
        }
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'ok',
            title: copied ? '1-step setup command copied' : '1-step token minted',
            body: copied
              ? `Ready to paste in the remote ${os === 'windows' ? 'PowerShell' : 'terminal'}.`
              : `Copy the join command above (single-use token ${tokenStr.slice(0, 12)}...).`,
            cause: 'backend-ok',
          });
        }
      } catch (err) {
        if (mountedRef.current) {
          pushToastRef.current({
            tone: 'warn',
            title: 'Failed to prepare 1-step setup',
            body: sanitizeErrorForToast(err),
            cause: 'backend-error',
          });
        }
      }
    },
    [],
  );

  const handleCopyCommand = useCallback((label: string, _text: string) => {
    pushToastRef.current({
      tone: 'ok',
      title: `${label} copied`,
      body: 'Ready to paste into the remote host terminal.',
      cause: 'backend-ok',
    });
  }, []);

  const handleSelectInstaller = useCallback((os: 'macos' | 'linux' | 'windows') => {
    const cmd =
      os === 'windows'
        ? 'irm https://voxlang.org/voxup.ps1 | iex'
        : 'curl -fsSL https://voxlang.org/voxup | sh';
    pushToastRef.current({
      tone: 'ok',
      title: `${os} installer command`,
      body: cmd,
      cause: 'backend-ok',
    });
  }, []);

  const dispatchConfigured = (meta.source ?? placement?.source) === 'control_plane';

  return {
    nodes,
    meta,
    loading,
    placement,
    computeNodes,
    activeWorker,
    migratingNodeId,
    gossipCadenceMs,
    setGossipCadenceMs,
    commitCadence,
    probes,
    probing: probing || peerProbing,
    runOverlayProbes,
    handleMigrateWorkerHere,
    onlineNodes,
    totalVramGb,
    onlineVramGb,
    kpiVramTotalGb,
    kpiVramUsedGb,
    avgLatencyMs,
    routingMode: dispatchConfigured ? 'Control Plane' : 'Local Mesh',
    visibleNodes,
    inspectedNode,
    healthyProbes,
    failedProbes,
    effectivePending: pendingCount ?? meta.queue_depth ?? null,
    dispatchConfigured,
    refreshAll,
    handleProbePeer,
    handleTogglePeerTrust,
    handlePinPeerModel,
    handleLifecycleAction,
    activeToken,
    rawTokenValue,
    mintingToken,
    discoveredPeers,
    discovering,
    addingPeerId,
    busyNodeId,
    pityStatus,
    probingNodeId,
    lastPacketReceipt,
    handleMintToken,
    handleRevokeToken,
    handleRefreshDiscovery,
    handleAddDiscoveredPeer,
    handleQuickTrustPeer,
    handleBatchLifecycle,
    handleCopyOneLiner,
    handleCopyCommand,
    handleSelectInstaller,
    handleSendTestBits,
    handleBroadcastBits,
  };
}
