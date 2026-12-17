import { CommandCatalogEntry } from './catalog';

export interface Peer {
  id: string;
  name: string;
  backend: string;
  online: boolean;
  vram_gb?: number;
  tok_per_sec?: number;
}

export interface KPI {
  label: string;
  /** Numeric for ratio bars (budget); a preformatted string for display-only KPIs (e.g. mesh "3.2 GB/s"). */
  value: number | string;
  cap: number;
  spark: number[];
}

/** Orchestrator-fed metric for dashboard chart widgets (queue depth, etc.). */
export interface DashboardMetricKpi {
  value: number;
  spark: number[];
}

export interface Agent {
  id: string;
  codename: string;
  phase: string;
  /** 0–1 when known; null → indeterminate progress UI. */
  progress: number | null;
  task: string;
  cost: number;
  /** Per-agent cap when daemon reports it; null → show em-dash, no fake bar. */
  budget: number | null;
  eta: string;
  skill?: string;
}

export interface StreamItem {
  id: string;
  kind: 'validated' | 'in-progress' | 'doubted' | 'speculative' | 'system' | 'agent';
  tag: string;
  title: string;
  body: string;
  ts: string;
  /** Numeric orchestrator task id — present only for task-related events; used to gate doubt/overrule controls. */
  taskId?: number;
  metadata?: Record<string, any>;
}

/** A chat-turn-visible event derived from a tool call's RESULT (never its
 *  arguments alone) — see Rust `turn_event_for_result`
 *  (`crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs`). Shape
 *  is intentionally open (`kind` is a free string, not a union) so an
 *  unrecognized future `kind` renders as a no-op chip instead of a crash —
 *  see `ChatTurnEventRow`. */
export interface TurnEventDto {
  kind: string;
  /** Present when `kind === 'skill_activated'`. Always a validated slug or
   *  the literal `"unknown"` — never raw, untrusted tool-call content. */
  skill_id?: string;
  [key: string]: unknown;
}

/** One candidate model considered during turn routing, with compact score breakdown. */
export interface ProvenanceCandidateScoreDto {
  id: string;
  provider: string;
  tier: 'local' | 'mesh' | 'free_cloud' | 'paid_cloud' | string;
  is_free: boolean;
  score: number;
  parts?: {
    quality?: number;
    efficiency?: number;
    latency?: number;
    bonuses?: number;
    other?: number;
    [key: string]: unknown;
  };
}

/** One cascade fallback hop taken before final resolution. */
export interface ProvenanceFallbackHopDto {
  from_model: string;
  to_model: string;
  reason: string;
  latency_ms?: number;
}

/** Rich provenance metadata persisted on assistant replies and emitted on routing decisions. */
export interface ChatTurnProvenanceDto {
  tier?: 'local' | 'mesh' | 'free_cloud' | 'paid_cloud' | string;
  provider?: string;
  endpoint_label?: string;
  via_gateway?: string | null;
  resolved_from?: 'catalog' | 'bootstrap' | 'local' | 'mesh' | string;
  selection_source?: string;
  reason?: string;
  mode?: string;
  top_candidates?: ProvenanceCandidateScoreDto[];
  fallback_hops?: ProvenanceFallbackHopDto[];
  repaired_by_model?: string | null;
  ttft_ms?: number | null;
  tpot_ms?: number | null;
  tokens_in?: number | null;
  tokens_out?: number | null;
  cost_usd?: number | null;
}

export interface LudusAlert {
  id: string;
  level: 'ok' | 'warn' | 'info' | 'error';
  title: string;
  body: string;
}

export interface GraphNode {
  id: string;
  label: string;
  phase: string;
  x: number;
  y: number;
}

export interface GraphEdge {
  from: string;
  to: string;
  flow: number;
}

export interface AgentGraph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface DashboardData {
  peers: Peer[];
  kpis: {
    budgetBurn: KPI;
    mesh: KPI;
    queueDepth: DashboardMetricKpi;
  };
  agents: Agent[];
  stream: StreamItem[];
  alerts: LudusAlert[];
  contextChips: string[];
  skills: CommandCatalogEntry[];
  /** Optional pre-computed agent topology graph. AgentFlow will generate one from
   *  live agent data if this is absent. */
  graph?: AgentGraph;
}
