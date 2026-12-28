import React from 'react';
import type { Toast } from '../../../types/tauri';
import { PopuliTopologyView } from '../Populi/PopuliTopologyView';

export interface MeshViewProps {
  pushToast: (item: Toast) => void;
  gamifyEnabled?: boolean;
}

/** One node row as summarized by the `vox_mesh_nodes` MCP tool. */
export interface MeshNode {
  id: string;
  status: string;
  vram_gb?: number | null;
  host_triple?: string | null;
  gpu_summary?: string | null;
  gpu_model_name?: string | null;
  gpu_vram_total_mb?: number | null;
  accelerator_free_mb?: number | null;
  cpu_usage_pct?: number | null;
  memory_free_bytes?: number | null;
  disk_free_mb?: number | null;
  packet_loss_pct?: number | null;
  paused?: boolean;
  maintenance?: boolean;
  quarantined?: boolean;
  loaded_llm_models?: string[];
  pool_id?: string | null;
  rtt_ms?: number | null;
  is_local_host?: boolean;
  trust_tier?: string | null;
  ed25519_pub_key_b64?: string | null;
  listen_addr?: string | null;
  advertised_models?: string[];
  last_seen_unix_ms?: number;
}

export function MeshView({ pushToast, gamifyEnabled }: MeshViewProps) {
  return (
    <PopuliTopologyView
      entrySurface="mesh"
      pushToast={pushToast}
      gamifyEnabled={gamifyEnabled}
    />
  );
}
