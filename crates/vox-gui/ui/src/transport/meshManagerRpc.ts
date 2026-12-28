/**
 * Typed RPC layer for Mesh Manager (v12.9 Wave 2):
 * - Enriched node telemetry (`vox_mesh_nodes`)
 * - Single-use enrollment token mint & revoke (`vox_mesh_mint_token`, `vox_mesh_revoke_token`)
 * - Honest Tailscale peer discovery (`vox_mesh_discover_peers`)
 * - Remote node lifecycle controls with self-node guard (`vox_mesh_node_lifecycle`)
 *
 * Strictly routes all backend calls through `voxTransport.invokeMcpTool` via
 * `callHonestMcpTool` (zero direct `@tauri-apps/api/*` imports, zero silent catches).
 */

import { backendAvailable } from '../lib/backendGuard';
import { BROWSER_PREVIEW_REASON, callHonestMcpTool } from './t3Wave3Shared';

export type MeshNodeStatus = 'online' | 'paused' | 'maintenance' | 'quarantined';
export type MeshNodeLifecycleAction =
  | 'pause'
  | 'resume'
  | 'drain'
  | 'quarantine'
  | 'unquarantine'
  | 'remove'
  | 'readmit';

export interface MeshNodeTelemetryDto {
  readonly id: string;
  readonly status: MeshNodeStatus;
  readonly host_triple?: string | null;
  readonly gpu_summary: string;
  readonly gpu_model_name?: string | null;
  readonly gpu_vram_total_mb?: number | null;
  readonly accelerator_free_mb?: number | null;
  readonly gpu_total_count?: number | null;
  readonly gpu_allocatable_count?: number | null;
  readonly gpu_truth_layer?: string | null;
  readonly cpu_usage_pct?: number | null;
  readonly memory_free_bytes?: number | null;
  readonly disk_free_mb?: number | null;
  readonly packet_loss_pct?: number | null;
  readonly paused: boolean;
  readonly maintenance: boolean;
  readonly quarantined: boolean;
  readonly loaded_llm_models: readonly string[];
  readonly pool_id?: string | null;
  readonly rtt_ms?: number | null;
  readonly is_local_host: boolean;
  readonly trust_tier?: string | null;
  readonly ed25519_pub_key_b64?: string | null;
  readonly advertised_models: readonly string[];
  readonly last_seen_unix_ms: number;
  readonly version: string;
  readonly listen_addr?: string | null;
}

export interface MeshNodesResponseDto {
  readonly source: 'control_plane' | 'local_registry';
  readonly control_url?: string | null;
  readonly control_plane_error?: string | null;
  readonly nodes: readonly MeshNodeTelemetryDto[];
  readonly queue_depth?: number | null;
  readonly node_count: number;
  readonly preview_reason?: string;
}

export interface MeshEnrollmentTokenDto {
  readonly token_id: string;
  readonly token: string;
  readonly expires_at_ms: number;
  readonly label?: string | null;
}

export interface MeshRevokeTokenResultDto {
  readonly token_id: string;
  readonly revoked: boolean;
}

export interface MeshDiscoveredPeerDto {
  readonly id: string;
  readonly host_name: string;
  readonly address: string;
  readonly source: string;
  readonly needs_ticket: boolean;
  readonly os_label: string;
}

export interface MeshPeerDiscoveryResultDto {
  readonly peers: readonly MeshDiscoveredPeerDto[];
  readonly tailscale_available: boolean;
  readonly error?: string | null;
  readonly preview_reason?: string;
}

export interface MeshNodeLifecycleResultDto {
  readonly node_id: string;
  readonly action: MeshNodeLifecycleAction;
  readonly override_persisted: boolean;
  readonly control_plane_applied: boolean;
  readonly control_plane_error?: string | null;
}

export async function fetchMeshNodes(nodeId?: string): Promise<MeshNodesResponseDto> {
  if (!backendAvailable()) {
    return {
      source: 'local_registry',
      nodes: [],
      node_count: 0,
      queue_depth: 0,
      preview_reason: BROWSER_PREVIEW_REASON,
    };
  }
  const args: Record<string, unknown> = nodeId ? { node_id: nodeId } : {};
  return callHonestMcpTool<Partial<MeshNodesResponseDto>, MeshNodesResponseDto>(
    'vox_mesh_nodes',
    args,
    (data) => {
      if (!data || !Array.isArray(data.nodes)) return null;
      return {
        source: data.source === 'control_plane' ? 'control_plane' : 'local_registry',
        control_url: data.control_url ?? null,
        control_plane_error: data.control_plane_error ?? null,
        nodes: data.nodes,
        queue_depth: data.queue_depth ?? null,
        node_count: typeof data.node_count === 'number' ? data.node_count : data.nodes.length,
      };
    },
  );
}

export async function mintMeshEnrollmentToken(
  ttlSecs = 900,
  label?: string,
): Promise<MeshEnrollmentTokenDto> {
  if (!backendAvailable()) {
    throw new Error(
      `Cannot mint mesh enrollment token in browser preview (${BROWSER_PREVIEW_REASON}).`,
    );
  }
  const args: Record<string, unknown> = { ttl_secs: ttlSecs };
  if (label && label.trim()) {
    args.label = label.trim();
  }
  return callHonestMcpTool<Partial<MeshEnrollmentTokenDto>, MeshEnrollmentTokenDto>(
    'vox_mesh_mint_token',
    args,
    (data) => {
      if (!data || typeof data.token_id !== 'string' || typeof data.token !== 'string') {
        return null;
      }
      return {
        token_id: data.token_id,
        token: data.token,
        expires_at_ms: typeof data.expires_at_ms === 'number' ? data.expires_at_ms : 0,
        label: data.label ?? null,
      };
    },
  );
}

export async function revokeMeshEnrollmentToken(
  tokenId: string,
): Promise<MeshRevokeTokenResultDto> {
  if (!backendAvailable()) {
    throw new Error(
      `Cannot revoke mesh enrollment token in browser preview (${BROWSER_PREVIEW_REASON}).`,
    );
  }
  return callHonestMcpTool<Partial<MeshRevokeTokenResultDto>, MeshRevokeTokenResultDto>(
    'vox_mesh_revoke_token',
    { token_id: tokenId },
    (data) => {
      if (!data || typeof data.token_id !== 'string' || typeof data.revoked !== 'boolean') {
        return null;
      }
      return { token_id: data.token_id, revoked: data.revoked };
    },
  );
}

export async function discoverMeshPeers(): Promise<MeshPeerDiscoveryResultDto> {
  if (!backendAvailable()) {
    return {
      peers: [],
      tailscale_available: false,
      error: BROWSER_PREVIEW_REASON,
      preview_reason: BROWSER_PREVIEW_REASON,
    };
  }
  return callHonestMcpTool<Partial<MeshPeerDiscoveryResultDto>, MeshPeerDiscoveryResultDto>(
    'vox_mesh_discover_peers',
    {},
    (data) => {
      if (!data || !Array.isArray(data.peers)) return null;
      return {
        peers: data.peers,
        tailscale_available: Boolean(data.tailscale_available),
        error: data.error ?? null,
      };
    },
  );
}

export async function applyMeshNodeLifecycle(
  nodeId: string,
  action: MeshNodeLifecycleAction,
): Promise<MeshNodeLifecycleResultDto> {
  if (!backendAvailable()) {
    throw new Error(
      `Cannot apply mesh node lifecycle action in browser preview (${BROWSER_PREVIEW_REASON}).`,
    );
  }
  return callHonestMcpTool<Partial<MeshNodeLifecycleResultDto>, MeshNodeLifecycleResultDto>(
    'vox_mesh_node_lifecycle',
    { node_id: nodeId, action },
    (data) => {
      if (!data || typeof data.node_id !== 'string' || typeof data.action !== 'string') {
        return null;
      }
      return {
        node_id: data.node_id,
        action: data.action as MeshNodeLifecycleAction,
        override_persisted: Boolean(data.override_persisted),
        control_plane_applied: Boolean(data.control_plane_applied),
        control_plane_error: data.control_plane_error ?? null,
      };
    },
  );
}
