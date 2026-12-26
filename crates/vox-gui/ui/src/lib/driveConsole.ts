// Mirror of contracts/gui/drive-console.v1.yaml (kept in sync by the BE parity gate).
import { modeLabel } from './turnEvents';
import { SHELL_PREFERENCE_KEYS } from './shellPersistence';
export type ClutchId = 'free' | 'efficiency' | 'balanced' | 'genius';
export type RiskId = 'high' | 'moderate' | 'low';
export type CvModeId = 'off' | 'auto' | 'dom' | 'vlm' | 'deep_audit';
export type TargetProfileId =
  | 'auto'
  | 'vox_app'
  | 'vox_arch'
  | 'rust_external'
  | 'typescript'
  | 'python'
  | 'go'
  | 'general';
export type SpokePolicyId =
  | 'auto'
  | 'base_plus_harness'
  | 'pin:vox-lang'
  | 'pin:vox-arch'
  | 'pin:harness';
export type OratioDomainId =
  | 'auto'
  | 'general'
  | 'code'
  | 'vox'
  | 'vox_arch'
  | 'rust'
  | 'typescript'
  | 'python'
  | 'go'
  | 'shell';

export const TARGET_PROFILES: readonly TargetProfileId[] = [
  'auto',
  'vox_app',
  'vox_arch',
  'rust_external',
  'typescript',
  'python',
  'go',
  'general',
];

export const TARGET_PROFILE_OPTIONS: ReadonlyArray<{ id: TargetProfileId; label: string; hint: string }> = [
  { id: 'auto', label: 'Target: Auto', hint: 'Auto-detect from active file, prompt cues, and repo fingerprint' },
  { id: 'vox_app', label: 'Vox (.vox)', hint: '.vox application workspace — enables Vox compiler & vox-lang spoke' },
  { id: 'vox_arch', label: 'Vox Arch (Rust)', hint: 'Vox monorepo Rust architecture — enables vox-arch spoke & SSOT rules' },
  { id: 'rust_external', label: 'Rust (External)', hint: 'External Rust codebase — base/cloud model + harness, no Vox-monorepo policies' },
  { id: 'typescript', label: 'TypeScript', hint: 'TypeScript / TSX / Svelte codebase — base/cloud model + harness' },
  { id: 'python', label: 'Python', hint: 'Python codebase — base/cloud model + harness' },
  { id: 'go', label: 'Go', hint: 'Go module codebase — base/cloud model + harness' },
  { id: 'general', label: 'General', hint: 'General engineering / polyglot chat — neutral framing' },
];

export const SPOKE_POLICIES: readonly SpokePolicyId[] = [
  'auto',
  'base_plus_harness',
  'pin:vox-lang',
  'pin:vox-arch',
  'pin:harness',
];

export const SPOKE_POLICY_OPTIONS: ReadonlyArray<{ id: SpokePolicyId; label: string; hint: string }> = [
  { id: 'auto', label: 'Auto (workspace-aware)', hint: 'Uses vox-lang/vox-arch only when workspace matches; base+harness for foreign languages' },
  { id: 'base_plus_harness', label: 'Base + Harness only', hint: 'Exclude all domain LoRA adapters (vox-lang/vox-arch); keep base/cloud + harness' },
  { id: 'pin:vox-lang', label: 'Pin: vox-lang', hint: 'Prefer local MENS vox-lang adapter when available' },
  { id: 'pin:vox-arch', label: 'Pin: vox-arch', hint: 'Prefer local MENS vox-arch adapter when available' },
  { id: 'pin:harness', label: 'Pin: harness', hint: 'Prefer local MENS harness adapter when available' },
];

export const ORATIO_DOMAIN_OPTIONS: ReadonlyArray<{ value: OratioDomainId; label: string }> = [
  { value: 'auto', label: 'Auto (workspace / active file)' },
  { value: 'general', label: 'General prose' },
  { value: 'vox', label: 'Vox (.vox)' },
  { value: 'vox_arch', label: 'Vox Arch (monorepo Rust)' },
  { value: 'rust', label: 'Rust' },
  { value: 'typescript', label: 'TypeScript / JS / Svelte' },
  { value: 'python', label: 'Python' },
  { value: 'go', label: 'Go' },
  { value: 'shell', label: 'Shell / CLI' },
  { value: 'code', label: 'Code (legacy Rust/Vox)' },
];

export const CV_MODES: readonly CvModeId[] = ['off', 'auto', 'dom', 'vlm', 'deep_audit'];

export const CV_MODE_OPTIONS: ReadonlyArray<{ id: CvModeId; label: string; hint: string }> = [
  { id: 'auto', label: 'CV Auto', hint: 'Mode-governed Stage 0 -> Stage 1 DOM -> Stage 2 VLM' },
  { id: 'off', label: 'CV Off', hint: 'Disable automatic post-write visual verification' },
  { id: 'dom', label: 'CV DOM', hint: 'Deterministic Stage 0 VUV + Stage 1 DOM/RGBA only ($0)' },
  { id: 'vlm', label: 'CV VLM', hint: 'Force Stage 2 VLM visual audit (respects Free tier)' },
  { id: 'deep_audit', label: 'CV Deep', hint: '4-viewport + dual-theme + animation delta + tab sweep' },
];

export const CV_MAX_PASSES_MAX = 5;
const modeName = (id: ClutchId): string => modeLabel(id);

export const CLUTCH_DETENTS: { id: ClutchId; label: string; hint: string }[] = [
  { id: 'free',       label: modeName('free'),       hint: 'Free models only' },
  { id: 'efficiency', label: modeName('efficiency'), hint: 'Most out of the tokens you spend; delegates to free agents on simple tasks' },
  { id: 'balanced',   label: modeName('balanced'),   hint: 'Balanced cost/quality' },
  { id: 'genius',     label: modeName('genius'),     hint: 'Most intelligent solutions; budget relaxed' },
];

export const RISK_POSTURES: { id: RiskId; label: string; tone: 'rose' | 'amber' | 'emerald' }[] = [
  { id: 'high',     label: 'High',     tone: 'rose' },
  { id: 'moderate', label: 'Moderate', tone: 'amber' },
  { id: 'low',      label: 'Low',      tone: 'emerald' },
];

export interface ControlState {
  clutch: ClutchId;
  risk: RiskId;
  safetyTokenBudget?: number; // optional override surfaced in the risk popover
}

export function defaultControl(): ControlState {
  return { clutch: 'efficiency', risk: 'moderate' };
}

let latestControlState: ControlState = defaultControl();
const controlListeners = new Set<(state: ControlState) => void>();

export function getLatestControlState(): ControlState {
  return latestControlState;
}

export function publishControlState(next: ControlState): void {
  latestControlState = next;
  for (const listener of controlListeners) {
    listener(latestControlState);
  }
}

export function subscribeControlState(listener: (state: ControlState) => void): () => void {
  controlListeners.add(listener);
  return () => {
    controlListeners.delete(listener);
  };
}

function readInitialModelOverride(): string | null {
  try {
    if (typeof window === 'undefined' || !window.localStorage) return null;
    const raw = window.localStorage.getItem(SHELL_PREFERENCE_KEYS.chatModelOverride);
    if (!raw) return null;
    const parsed = JSON.parse(raw);
    return typeof parsed === 'string' && parsed.trim() ? parsed.trim() : null;
  } catch {
    return null;
  }
}

let latestModelOverride: string | null = readInitialModelOverride();
const modelOverrideListeners = new Set<(modelId: string | null) => void>();

export function getLatestModelOverride(): string | null {
  return latestModelOverride;
}

export function publishModelOverride(next: string | null): void {
  latestModelOverride = next;
  for (const listener of modelOverrideListeners) {
    listener(latestModelOverride);
  }
}

export function subscribeModelOverride(listener: (modelId: string | null) => void): () => void {
  modelOverrideListeners.add(listener);
  return () => {
    modelOverrideListeners.delete(listener);
  };
}

