/**
 * Deterministic Integer-Harmonic Periodic Loop Clock (`LOOP-01..03`).
 *
 * Guarantees exact bit-level loop closure (`frame(0) === frame(LIVING_ROME_LOOP_PERIOD_MS)`)
 * across all water ripples, street crowds, smoke plumes, torch flicker, and sky crow orbits,
 * while supporting deterministic frame stepping via `globalThis.__VOX_DETERMINISTIC_LOOP_MS__`
 * for multi-frame temporal CV verification.
 */

export const LIVING_ROME_LOOP_PERIOD_MS = 8000;

export interface PeriodicPhaseState {
  /** Normalized periodic phase in `[0, 1)`. Both `t = 0` and `t = T` yield `0`. */
  phase01: number;
  /** Periodic angle in radians `[0, 2π)`. */
  tau: number;
  /** Effective clock timestamp in milliseconds (honors `__VOX_DETERMINISTIC_LOOP_MS__`). */
  effectiveMs: number;
}

declare global {
  interface Window {
    __VOX_DETERMINISTIC_LOOP_MS__?: number;
    __VOX_URBS_TELEMETRY_OVERRIDE__?: 'idle' | 'highLoad' | null;
  }
}

export function resolveDeterministicClockMs(nowMs: number): number {
  const g = globalThis as { __VOX_DETERMINISTIC_LOOP_MS__?: unknown };
  if (typeof g.__VOX_DETERMINISTIC_LOOP_MS__ === 'number' && Number.isFinite(g.__VOX_DETERMINISTIC_LOOP_MS__)) {
    return g.__VOX_DETERMINISTIC_LOOP_MS__;
  }
  return Number.isFinite(nowMs) ? nowMs : 0;
}

export function resolveTelemetryOverride(): 'idle' | 'highLoad' | null {
  const g = globalThis as { __VOX_URBS_TELEMETRY_OVERRIDE__?: unknown };
  if (g.__VOX_URBS_TELEMETRY_OVERRIDE__ === 'idle' || g.__VOX_URBS_TELEMETRY_OVERRIDE__ === 'highLoad') {
    return g.__VOX_URBS_TELEMETRY_OVERRIDE__;
  }
  return null;
}

export function resolvePeriodicPhase(
  nowMs: number,
  periodMs: number = LIVING_ROME_LOOP_PERIOD_MS,
): PeriodicPhaseState {
  const safePeriod = Math.max(1, periodMs);
  const effectiveMs = resolveDeterministicClockMs(nowMs);
  const wrappedMs = ((effectiveMs % safePeriod) + safePeriod) % safePeriod;
  // Snap sub-epsilon floating remainder near exact period boundary so phase(T) === phase(0)
  const rawPhase = wrappedMs / safePeriod;
  const phase01 = rawPhase >= 1 - 1e-12 || rawPhase < 1e-12 ? 0 : rawPhase;
  return {
    phase01,
    tau: phase01 * Math.PI * 2,
    effectiveMs,
  };
}

/** Integer-frequency periodic sine harmonic over `[0, 1)`: equal at `phase01 = 0` and `phase01 = 1`. */
export function harmonicSin(phase01: number, cyclesInt: number, phaseOffsetRad = 0): number {
  const k = Math.round(cyclesInt);
  return Math.sin(Math.PI * 2 * k * phase01 + phaseOffsetRad);
}

/** Integer-frequency periodic cosine harmonic over `[0, 1)`: equal at `phase01 = 0` and `phase01 = 1`. */
export function harmonicCos(phase01: number, cyclesInt: number, phaseOffsetRad = 0): number {
  const k = Math.round(cyclesInt);
  return Math.cos(Math.PI * 2 * k * phase01 + phaseOffsetRad);
}

/** Integer-cycle sawtooth progress in `[0, 1)` over the period: identical at `0` and `T`. */
export function periodicProgress(
  phase01: number,
  cyclesPerPeriodInt: number,
  offset01 = 0,
): number {
  const k = Math.max(1, Math.round(Math.abs(cyclesPerPeriodInt)));
  const raw = k * phase01 + offset01;
  const mod = ((raw % 1) + 1) % 1;
  return mod >= 1 - 1e-12 ? 0 : mod;
}

/** Symmetric round-trip `[0 -> 1 -> 0]` curve over one cycle so entities never snap at loop seam. */
export function pingPong01(progress01: number): number {
  const p = ((progress01 % 1) + 1) % 1;
  return p <= 0.5 ? p * 2 : (1 - p) * 2;
}
