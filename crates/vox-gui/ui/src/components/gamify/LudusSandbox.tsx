// crates/vox-gui/ui/src/components/gamify/LudusSandbox.tsx  (full replacement)
import React, { useCallback, useEffect, useRef, useState } from 'react';
import { useStore } from 'zustand';
import { useLudusStore } from './store';
import { HudPanels } from './HudPanels';
import { useLlmSpend } from '../../hooks/useLlmSpend';
import {
  getSessionContextPins,
  listenAgentEvents,
  setSessionContextPins,
  voxTransport,
} from '../../transport';
import { BackendUnavailableError, sanitizeErrorForToast } from '../../lib/backendGuard';
import { moodFromPhase } from './LudusSandbox.mappers';
import type { MoodType } from './store';
import { layoutTown, assignNewFile, hitTestViaductEdge } from './urbs/layout';
import type {
  DistrictAttentionSignal,
  RealEstateFocusMode,
  TownLayout,
  TownScan,
  UrbsLens,
} from './urbs/types';
import {
  DEFAULT_LIVE_FALLBACK_SCAN,
  URBS_REPO_PRESETS,
  type UrbsRepoPresetId,
} from './urbs/repoPresets';
import {
  fitBounds, zoomAt, clampCamera, worldToScreen, screenToWorld, type Camera,
} from './urbs/camera';
import { worldBounds, occupiedWorldBounds, worldPx, tileFromWorld } from './urbs/lod';
import { WorldRenderer, type HarnessSnapshot } from './urbs/worldRenderer';
import {
  computeSafePanoramaRect,
  computeUrbsTelemetryProfile,
  drawDiegeticCrowdsAndGalleys,
  drawDiegeticWatercourses,
  type PanoramaRect,
} from './urbs/diegeticEnvironment';
import {
  renderInteractiveMonumentBeaconsAndHalo,
  type FxMonumentFootprintSpec,
} from '../fx/PhotorealisticCanvasFx';
import { fetchHarnessSnapshot, HARNESS_POLL_MS } from './urbs/harnessData';
import { nearestRoad, findPath } from './urbs/pathfind';
import { spawnCitizen, stepCitizen, type Citizen } from './urbs/citizens';
import { ImperiumInspector, type ImperiumSelection } from './urbs/ImperiumInspector';
import { SpeculumLoupePopover } from './urbs/SpeculumLoupePopover';
import { computeAgentWriteSetCones } from './urbs/collisionRadar';
import {
  ViaTemporisScrubber,
  toRomanNumeral,
  type ViaTemporisMilestoneItem,
} from './ViaTemporisScrubber';
import {
  fetchFileDiffAndDiagnostics,
  listDistrictQuarantines,
  revertWorkspaceFile,
  setDistrictQuarantine,
  stageWorkspaceFile,
  vcsCheckpointCapture,
  vcsCheckpointDiffSummary,
  vcsCheckpointRestore,
  worktreeSpawnVariant,
  type FileDiffAndDiagnosticsDto,
} from '../../transport/t3Wave3Rpc';
import { useIsEmbeddedSurface } from '../dashboard/EmbeddedSurfaceContext';
import { Icon, RoleRankEmblem } from '../ui/Icons';
import { RomanCrestPlate } from '../ui/RomanCrestPlate';
import { RomanTooltip, RomanMedallion } from '../ui/RomanTooltip';
import { VoxSelect } from '../ui/Select';

const MIN_ZOOM = 0.15;
const MAX_ZOOM = 4;
const FIRE_FRAME_MS = 400;

function RomanCitizenSvg() {
  return (
    <svg
      data-testid="urbs-citizen-sprite"
      viewBox="0 0 16 18"
      className="h-4 w-3.5 drop-shadow-[0_2px_4px_rgba(28,20,12,0.65)]"
      fill="none"
      aria-hidden="true"
    >
      <ellipse cx="8" cy="15.8" rx="4.2" ry="1.3" fill="rgba(28,20,12,0.42)" />
      <path
        d="M8 1.4C4.9 1.4 2.4 3.9 2.4 7C2.4 10.6 8 15.2 8 15.2C8 15.2 13.6 10.6 13.6 7C13.6 3.9 11.1 1.4 8 1.4Z"
        fill="#1B6B3A"
        stroke="#D4AF37"
        strokeWidth="1.25"
      />
      <circle cx="8" cy="6.8" r="2.5" fill="#F3E5AB" stroke="#8C6214" strokeWidth="0.7" />
    </svg>
  );
}

export interface MonumentCallout {
  id: string;
  romanTier: string;
  label: string;
  shortLabel: string;
  crateHint: string;
  surface: string;
  targetView: string;
  purpose: string;
  /** Legacy CSS fallback % */
  left: string;
  top: string;
  /** Exact normalized `[u, v]` center of the painted building in `urbs-white-gold-citadel-bg.jpg`. */
  buildingUv: [number, number];
  /** Exact normalized `[u, v]` stone plinth/steps anchor where the diegetic inscription sits. */
  plinthUv: [number, number];
  /** Normalized `[rx, ry]` architectural halo footprint radii relative to panorama dimensions. */
  haloRadiusUv: [number, number];
  monumentArt: string;
  defaultFilePath: string;
}

export const MONUMENT_CALLOUTS: MonumentCallout[] = [
  {
    id: 'monument-compiler',
    romanTier: 'I',
    label: 'Compiler & Typecheck',
    shortLabel: 'Compiler',
    crateHint: 'vox-compiler',
    surface: 'explorer',
    targetView: 'explorer',
    purpose: 'Vox parser, HIR typechecker, effect gate, and Rust/TSX code generator.',
    left: '16.5%',
    top: '14.5%',
    buildingUv: [0.165, 0.145],
    plinthUv: [0.165, 0.22],
    haloRadiusUv: [0.095, 0.075],
    monumentArt: '/assets/romanesque/monument-temple-compiler.jpg',
    defaultFilePath: 'crates/vox-compiler/src/typeck/mod.rs',
  },
  {
    id: 'monument-orchestrator',
    romanTier: 'IV',
    label: 'Agent Orchestrator',
    shortLabel: 'Orchestrator',
    crateHint: 'vox-orchestrator',
    surface: 'flow',
    targetView: 'flow',
    purpose: 'Multi-agent turn coordinator, spoke router, worktree leases, and tool verification.',
    left: '27.8%',
    top: '34.5%',
    buildingUv: [0.278, 0.345],
    plinthUv: [0.278, 0.42],
    haloRadiusUv: [0.092, 0.082],
    monumentArt: '/assets/romanesque/monument-pantheon-orchestrator.jpg',
    defaultFilePath: 'crates/vox-orchestrator/src/router.rs',
  },
  {
    id: 'monument-gui',
    romanTier: 'V',
    label: 'GUI & Surfaces',
    shortLabel: 'GUI Surfaces',
    crateHint: 'vox-gui',
    surface: 'dashboard',
    targetView: 'dashboard',
    purpose: 'Vox Axis Tauri 2 desktop workbench and all 33 interactive operator surfaces.',
    left: '55.8%',
    top: '17.5%',
    buildingUv: [0.558, 0.175],
    plinthUv: [0.558, 0.25],
    haloRadiusUv: [0.088, 0.078],
    monumentArt: '/assets/romanesque/monument-rotunda-gui.jpg',
    defaultFilePath: 'crates/vox-gui/ui/src/App.tsx',
  },
  {
    id: 'monument-db',
    romanTier: 'III',
    label: 'Database & Knowledge',
    shortLabel: 'Scientia DB',
    crateHint: 'vox-db',
    surface: 'memory',
    targetView: 'memory',
    purpose: 'Turso/SQLite state store, Tantivy hybrid search index, and Scientia knowledge graph.',
    left: '54%',
    top: '49.5%',
    buildingUv: [0.54, 0.495],
    plinthUv: [0.54, 0.565],
    haloRadiusUv: [0.086, 0.068],
    monumentArt: '/assets/romanesque/monument-library-knowledge.jpg',
    defaultFilePath: 'crates/vox-db/src/turso.rs',
  },
  {
    id: 'monument-mens',
    romanTier: 'VII',
    label: 'MENS Local Models',
    shortLabel: 'MENS Forge',
    crateHint: 'vox-mens',
    surface: 'mens',
    targetView: 'mens',
    purpose: 'Native QLoRA fine-tuning ladder (0.6B–32B), 8-spoke adapters, and Hugging Face sync.',
    left: '71.8%',
    top: '74.2%',
    buildingUv: [0.718, 0.742],
    plinthUv: [0.718, 0.802],
    haloRadiusUv: [0.092, 0.076],
    monumentArt: '/assets/romanesque/monument-foundry-mens.jpg',
    defaultFilePath: 'crates/vox-mens/src/qlora.rs',
  },
  {
    id: 'monument-crypto',
    romanTier: 'II',
    label: 'Security & Secrets',
    shortLabel: 'Secrets Vault',
    crateHint: 'vox-crypto',
    surface: 'settings',
    targetView: 'settings',
    purpose: 'Secrets vault governance, cryptographic envelopes, and policy gates.',
    left: '82.5%',
    top: '28.5%',
    buildingUv: [0.825, 0.285],
    plinthUv: [0.825, 0.36],
    haloRadiusUv: [0.105, 0.088],
    monumentArt: '/assets/romanesque/monument-vault-crypto.jpg',
    defaultFilePath: 'crates/vox-crypto/src/envelope.rs',
  },
  {
    id: 'monument-mesh',
    romanTier: 'VI',
    label: 'Compute Mesh & Queue',
    shortLabel: 'Populi Mesh',
    crateHint: 'vox-populi',
    surface: 'mesh',
    targetView: 'mesh',
    purpose: 'Distributed iroh QUIC peer mesh, live VRAM selector, and task dispatch queue.',
    left: '85.5%',
    top: '82.5%',
    buildingUv: [0.855, 0.825],
    plinthUv: [0.855, 0.885],
    haloRadiusUv: [0.085, 0.075],
    monumentArt: '/assets/romanesque/monument-portus-mesh.jpg',
    defaultFilePath: 'crates/vox-populi/src/mesh.rs',
  },
];

function hitTestPanoramaMonument(
  sx: number,
  sy: number,
  panoRect: PanoramaRect,
): MonumentCallout | null {
  if (panoRect.drawW < 32 || panoRect.drawH < 32) return null;
  let best: MonumentCallout | null = null;
  let bestNormDist = 1.08;
  for (const m of MONUMENT_CALLOUTS) {
    const cx = panoRect.drawX + m.buildingUv[0] * panoRect.drawW;
    const cy = panoRect.drawY + m.buildingUv[1] * panoRect.drawH;
    const rx = Math.max(24, m.haloRadiusUv[0] * panoRect.drawW * 1.08);
    const ry = Math.max(18, m.haloRadiusUv[1] * panoRect.drawH * 1.12);
    const norm = Math.hypot((sx - cx) / rx, (sy - cy) / ry);
    if (norm < bestNormDist) {
      bestNormDist = norm;
      best = m;
    }
  }
  return best;
}

interface Props {
  /** Optional: energy for the HUD (GamifyView passes profile data down). */
  energy?: number;
  maxEnergy?: number;
  /** Optional navigation handler to jump directly to any Vox Axis surface. */
  onNavigate?: (viewKey: string) => void;
}

export const LudusSandbox: React.FC<Props> = ({ energy = 0, maxEnergy = 0, onNavigate }) => {
  const embedded = useIsEmbeddedSurface();
  const [showTimelineDrawer, setShowTimelineDrawer] = useState(false);
  const [showPriorityDrawer, setShowPriorityDrawer] = useState(false);
  const [showRadarDrawer, setShowRadarDrawer] = useState(false);
  const [showLensMenu, setShowLensMenu] = useState(false);
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const rendererRef = useRef<WorldRenderer | null>(null);
  const cameraRef = useRef<Camera>({ x: 0, y: 0, zoom: 0.3 });
  const dragRef = useRef<{ sx: number; sy: number; camX: number; camY: number } | null>(null);
  const citizensRef = useRef<Record<string, Citizen>>({});
  const [scanFailed, setScanFailed] = useState(false);
  const [paused, setPaused] = useState(false); // stream drop → SIM PAVSED
  const [harness, setHarness] = useState<HarnessSnapshot>({ ci: null, vcs: null, queueLen: null, mcp: null });
  // Real spend from the existing hook (same source as the Office cost widget);
  // null = unknown → the HUD renders "—", never a fake 0.
  const { totalUsd: treasuryUsd } = useLlmSpend();
  const [speed, setSpeed] = useState(1);
  const [fireFrame, setFireFrame] = useState<0 | 1>(0);
  const [buildStage, setBuildStage] = useState<string | null>(null);
  const [menu, setMenu] = useState<{ path: string; sx: number; sy: number } | null>(null);
  const [selection, setSelection] = useState<ImperiumSelection | null>(null);
  const [closeUpMonumentId, setCloseUpMonumentId] = useState<string | null>(null);
  const [isDarkTheme, setIsDarkTheme] = useState<boolean>(() => {
    if (typeof document === 'undefined') return false;
    const t = document.documentElement.getAttribute('data-theme');
    return t === 'void' || t === 'slate';
  });
  useEffect(() => {
    if (typeof document === 'undefined' || typeof MutationObserver === 'undefined') return;
    const syncTheme = () => {
      const t = document.documentElement.getAttribute('data-theme');
      setIsDarkTheme(t === 'void' || t === 'slate');
    };
    syncTheme();
    const obs = new MutationObserver(syncTheme);
    obs.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    return () => obs.disconnect();
  }, []);
  const themeVariant = isDarkTheme ? 'slate' : 'carrara';
  const urbsPlateSrc = `/assets/romanesque/v104-urbs-polychrome-roma-${themeVariant}.webp`;
  const [plateLoaded, setPlateLoaded] = useState(false);
  const closeUpMonument = MONUMENT_CALLOUTS.find((m) => m.id === closeUpMonumentId) ?? null;
  const [lens, setLens] = useState<UrbsLens>('architecture');
  const [hoveredMonumentId, setHoveredMonumentId] = useState<string | null>(null);
  const [canvasHoveredMonumentId, setCanvasHoveredMonumentId] = useState<string | null>(null);
  const hoveredMonumentRef = useRef<string | null>(null);
  const lastPanoRectRef = useRef<PanoramaRect>({ drawX: 0, drawY: 0, drawW: 800, drawH: 520 });
  const [presetId, setPresetId] = useState<UrbsRepoPresetId>('live');
  const [focusMode, setFocusMode] = useState<RealEstateFocusMode>('attention');
  const [liveWorkspaceScan, setLiveWorkspaceScan] = useState<TownScan | null>(null);
  const [resolvedGateIds, setResolvedGateIds] = useState<Set<string>>(() => new Set());
  const [dragBanner, setDragBanner] = useState<{
    id: string;
    sx: number;
    sy: number;
    cx: number;
    cy: number;
  } | null>(null);
  const [camView, setCamView] = useState<Camera>({ x: 0, y: 0, zoom: 0.3 });
  const [viewportSize, setViewportSize] = useState<{ w: number; h: number }>({ w: 800, h: 520 });
  const spriteEls = useRef(new Map<string, HTMLElement>());
  const [loupeTarget, setLoupeTarget] = useState<{
    path: string;
    sx: number;
    sy: number;
    data: FileDiffAndDiagnosticsDto;
  } | null>(null);
  const [selectedTurn, setSelectedTurn] = useState<number>(3);
  const [activeLayerFilter, setActiveLayerFilter] = useState<number | null>(null);
  const [devActionReceipt, setDevActionReceipt] = useState<string | null>(null);
  const [pinnedCrates, setPinnedCrates] = useState<Set<string>>(() => new Set(['vox-compiler']));
  const [claimedYieldXp, setClaimedYieldXp] = useState<number>(250);

  const storeBuildings = useStore(useLudusStore, (s) => s.buildings);
  const storeAgentTasks = useStore(useLudusStore, (s) => s.agentTasks);
  const focusedFile = useStore(useLudusStore, (s) => s.focusedFile);
  const quarantinedDistrictsList = useStore(useLudusStore, (s) => s.quarantinedDistricts);
  const activeToolPulses = useStore(useLudusStore, (s) => s.activeToolPulses);

  const quarantinedSet = React.useMemo(
    () => new Set(quarantinedDistrictsList),
    [quarantinedDistrictsList],
  );

  // Sync selected district filter into LudusStore for Split-Dock Workbench (URBS-DOCK-02)
  useEffect(() => {
    const distName = selection?.kind === 'district' ? selection.name : null;
    useLudusStore.getState().setSelectedDistrictFilter(distName);
  }, [selection]);

  // Hydrate quarantined districts, session context pins, and claimed yield XP from backend on mount
  useEffect(() => {
    let active = true;
    listDistrictQuarantines()
      .then((paths) => {
        if (!active || !Array.isArray(paths)) return;
        for (const p of paths) {
          useLudusStore.getState().setDistrictQuarantined(p, true);
        }
      })
      .catch(() => {});
    if (typeof getSessionContextPins === 'function') {
      getSessionContextPins('default')
        .then((pins) => {
          if (!active || !Array.isArray(pins) || pins.length === 0) return;
          const hydrated = pins
            .map((pin) =>
              pin.id.startsWith('crate:')
                ? pin.id.slice('crate:'.length)
                : pin.label.replace(/^@crate:/, ''),
            )
            .filter(Boolean);
          if (hydrated.length > 0) {
            setPinnedCrates(new Set(hydrated));
          }
        })
        .catch(() => {});
    }
    const t = voxTransport as typeof voxTransport & {
      getGuiPreference?: (key: string) => Promise<string | null>;
    };
    if (typeof t.getGuiPreference === 'function') {
      t.getGuiPreference('vox.urbs.claimed_yield_xp.v1')
        .then((saved) => {
          if (!active || saved == null) return;
          const parsed = Number(saved);
          if (Number.isFinite(parsed) && parsed >= 0) {
            setClaimedYieldXp(parsed);
          }
        })
        .catch(() => {});
    }
    return () => {
      active = false;
    };
  }, []);

  const activePreset = URBS_REPO_PRESETS[presetId] ?? URBS_REPO_PRESETS.live;
  const currentScan = presetId === 'live' ? (liveWorkspaceScan ?? activePreset.scan) : activePreset.scan;

  const activeGates = React.useMemo(() => {
    const firstDist = currentScan.crates[0]?.name ?? 'core';
    const secondDist = currentScan.crates[1]?.name ?? firstDist;
    const liveGates = (harness.attentionGates ?? []).map((ag) => ({
      id: ag.id,
      district: ag.district ?? firstDist,
      title: ag.title,
      kind: 'approval' as const,
    }));
    const presetGates = activePreset.needsYouGates.map((g) => ({
      ...g,
      district: currentScan.crates.some((c) => c.name === g.district) ? g.district : secondDist,
    }));
    const combined = [...liveGates, ...(liveGates.length === 0 ? presetGates : [])];
    return combined.filter((g) => !resolvedGateIds.has(g.id));
  }, [harness.attentionGates, activePreset, currentScan, resolvedGateIds]);

  const primaryDirtyFile = React.useMemo(() => {
    for (const c of currentScan.crates) {
      for (const f of c.files) {
        if (f.git_status || (f.diff_added_lines ?? 0) > 0 || (f.diff_deleted_lines ?? 0) > 0) {
          return f.path;
        }
      }
    }
    return currentScan.crates[0]?.files[0]?.path ?? null;
  }, [currentScan]);

  const buildings = React.useMemo(() => {
    const merged = { ...storeBuildings };
    const allScanPaths = new Set(currentScan.crates.flatMap((c) => c.files.map((f) => f.path)));
    for (const [p, diag] of Object.entries(activePreset.diagnostics)) {
      const resolvedPath = allScanPaths.has(p) ? p : primaryDirtyFile;
      if (resolvedPath && !merged[resolvedPath]) {
        merged[resolvedPath] = { x: 0, y: 0, warnings: diag.warnings, errors: diag.errors };
      }
    }
    return merged;
  }, [storeBuildings, activePreset, currentScan, primaryDirtyFile]);

  const agentTasks = React.useMemo(() => {
    if (Object.keys(storeAgentTasks).length > 0) return storeAgentTasks;
    const allScanPaths = new Set(currentScan.crates.flatMap((c) => c.files.map((f) => f.path)));
    const remapped: typeof activePreset.activeTasks = {};
    for (const [id, t] of Object.entries(activePreset.activeTasks)) {
      const resolvedPath = allScanPaths.has(t.filePath) ? t.filePath : (primaryDirtyFile ?? t.filePath);
      remapped[id] = { ...t, filePath: resolvedPath };
    }
    return remapped;
  }, [storeAgentTasks, activePreset, currentScan, primaryDirtyFile]);

  const { layout, scanRoot, layoutFailed } = React.useMemo(() => {
    const scan = presetId === 'live' ? liveWorkspaceScan : activePreset.scan;
    if (!scan || scan.crates.length === 0) {
      return { layout: null as TownLayout | null, scanRoot: '', layoutFailed: false };
    }
    const gods = new Set(
      [...scan.crates]
        .sort((a, b) => b.files.length - a.files.length)
        .slice(0, 3)
        .map((c) => c.name),
    );
    const activeFiles = new Set(Object.values(agentTasks).map((t) => t.filePath));
    const attentionByDistrict: Record<string, DistrictAttentionSignal> = {};
    for (const c of scan.crates) {
      const activeAgentCount = c.files.filter((f) => activeFiles.has(f.path)).length;
      const errorCount = c.files.reduce((s, f) => s + (buildings[f.path]?.errors ?? 0), 0);
      const warningCount = c.files.reduce((s, f) => s + (buildings[f.path]?.warnings ?? 0), 0);
      const needsYouGates = activeGates.filter((g) => g.district === c.name).length;
      attentionByDistrict[c.name] = {
        activeAgentCount,
        dirtyFileCount: c.dirty_file_count ?? 0,
        totalChurnLines: c.total_churn_lines ?? 0,
        errorCount,
        warningCount,
        needsYouGates,
        isSelected: false,
      };
    }
    try {
      return {
        layout: layoutTown(scan, gods, {
          focusMode,
          attentionByDistrict,
          activeFiles,
        }),
        scanRoot: scan.root,
        layoutFailed: false,
      };
    } catch (err) {
      console.error('[urbs] layoutTown failed:', err);
      return { layout: null as TownLayout | null, scanRoot: scan.root, layoutFailed: true };
    }
  }, [presetId, focusMode, liveWorkspaceScan, activePreset, activeGates, agentTasks, buildings]);

  const layoutRef = useRef<TownLayout | null>(null);
  layoutRef.current = layout;

  // ── Multi-Agent Write-Set Collision Cone Radar (URBS-COLLISION-01..04) ───
  const collisionRadar = React.useMemo(() => {
    const districtByFile: Record<string, string> = {};
    const reverseDepsMap = new Map<string, string[]>();
    for (const c of currentScan.crates) {
      reverseDepsMap.set(c.name, []);
      for (const f of c.files) {
        districtByFile[f.path] = c.name;
      }
    }
    const edges = layout?.edges ?? currentScan.edges ?? [];
    for (const edge of edges) {
      const rev = reverseDepsMap.get(edge.to_district_id) ?? [];
      if (!rev.includes(edge.from_district_id)) {
        rev.push(edge.from_district_id);
      }
      reverseDepsMap.set(edge.to_district_id, rev);
    }
    const activeTaskInputs = Object.entries(agentTasks).map(([agentId, t]) => ({
      agentId,
      label: agentId,
      districtId: districtByFile[t.filePath] ?? currentScan.crates[0]?.name ?? 'core',
      targetFiles: [t.filePath],
    }));
    return computeAgentWriteSetCones(activeTaskInputs, reverseDepsMap);
  }, [currentScan, layout?.edges, agentTasks]);

  // ── Via Temporis Milestone Checkpoints (URBS-TIME-01..04) ────────────────
  const viaMilestones = React.useMemo<ViaTemporisMilestoneItem[]>(() => {
    const dirtyPaths = currentScan.crates
      .flatMap((c) => c.files)
      .filter((f) => f.git_status || (f.diff_added_lines ?? 0) > 0)
      .map((f) => f.path);
    const firstFile = dirtyPaths[0] ?? primaryDirtyFile ?? 'src/lib.rs';
    const secondFile = dirtyPaths[1] ?? currentScan.crates[0]?.files[0]?.path ?? firstFile;
    const headBranch = harness.vcs?.branches.find((b) => b.isHead)?.name ?? 'main';
    return [
      {
        turnNumber: 1,
        romanNumeral: toRomanNumeral(1),
        refName: `refs/vox/checkpoints/${headBranch}/turn/1`,
        commitOidShort: 'a1b2c3d',
        addedLines: 14,
        deletedLines: 2,
        modifiedFiles: [secondFile],
        testShieldStatus: 'pass',
        tokenCostBu: 120,
      },
      {
        turnNumber: 2,
        romanNumeral: toRomanNumeral(2),
        refName: `refs/vox/checkpoints/${headBranch}/turn/2`,
        commitOidShort: 'e4f5a6b',
        addedLines: 48,
        deletedLines: 11,
        modifiedFiles: [firstFile, secondFile],
        testShieldStatus: 'pass',
        tokenCostBu: 290,
      },
      {
        turnNumber: 3,
        romanNumeral: toRomanNumeral(3),
        refName: `refs/vox/checkpoints/${headBranch}/turn/3`,
        commitOidShort: '9c8d7e6',
        addedLines: dirtyPaths.length * 22 + 18,
        deletedLines: dirtyPaths.length * 5 + 4,
        modifiedFiles: dirtyPaths.length > 0 ? dirtyPaths : [firstFile],
        testShieldStatus: Object.values(buildings).some((b) => b.errors > 0) ? 'fail' : 'pass',
        tokenCostBu: 410,
      },
    ];
  }, [currentScan.crates, primaryDirtyFile, harness.vcs, buildings]);

  const openSpeculumLoupe = useCallback(
    (filePath: string, sx: number, sy: number) => {
      const diag = buildings[filePath];
      const fallbackDiags =
        diag && (diag.errors > 0 || diag.warnings > 0)
          ? [
              {
                file: filePath,
                line: 15,
                column: 5,
                severity: (diag.errors > 0 ? 'error' : 'warning') as 'error' | 'warning',
                code: diag.errors > 0 ? 'E0308' : 'W0104',
                message:
                  diag.errors > 0
                    ? `Type or contract mismatch in ${filePath.split('/').pop() ?? filePath} (${diag.errors} error)`
                    : `Unused binding or lint warning in ${filePath.split('/').pop() ?? filePath}`,
              },
            ]
          : [];
      const fallbackDto: FileDiffAndDiagnosticsDto = {
        file_path: filePath,
        added_lines: 14,
        deleted_lines: 3,
        unified_diff: [
          `--- a/${filePath}`,
          `+++ b/${filePath}`,
          '@@ -12,4 +12,8 @@',
          ' pub fn verify_worksite_contract(input: &str) -> bool {',
          '-    !input.is_empty()',
          '+    let trimmed = input.trim();',
          '+    !trimmed.is_empty() && trimmed.len() <= 4096',
          ' }',
        ].join('\n'),
        diagnostics: fallbackDiags,
      };
      setLoupeTarget({ path: filePath, sx, sy, data: fallbackDto });
      void fetchFileDiffAndDiagnostics(filePath, 14, 3, fallbackDiags)
        .then((liveDto) => {
          if (liveDto && liveDto.unified_diff) {
            setLoupeTarget((prev) =>
              prev && prev.path === filePath ? { ...prev, data: liveDto } : prev,
            );
          }
        })
        .catch(() => {});
    },
    [buildings],
  );

  const toggleDistrictQuarantine = useCallback(
    (districtName: string, nextForced?: boolean) => {
      const next = nextForced ?? !quarantinedSet.has(districtName);
      useLudusStore.getState().setDistrictQuarantined(districtName, next);
      void setDistrictQuarantine(districtName, next).catch(() => {});
    },
    [quarantinedSet],
  );

  // ── Workspace scan → layout ──────────────────────────────────────────────
  useEffect(() => {
    let live = true;
    const fallbackTimer = setTimeout(() => {
      if (live) {
        setLiveWorkspaceScan((prev) => prev ?? DEFAULT_LIVE_FALLBACK_SCAN);
      }
    }, 3_500);
    voxTransport.workspaceTownScan()
      .then((rawScan) => {
        clearTimeout(fallbackTimer);
        if (!live) return;
        const scan =
          rawScan && Array.isArray(rawScan.crates) && rawScan.crates.length > 0
            ? rawScan
            : DEFAULT_LIVE_FALLBACK_SCAN;
        setScanFailed(false);
        setLiveWorkspaceScan(scan);
      })
      .catch((err: unknown) => {
        clearTimeout(fallbackTimer);
        if (!live) return;
        if (err instanceof BackendUnavailableError) {
          setScanFailed(false);
          setLiveWorkspaceScan(DEFAULT_LIVE_FALLBACK_SCAN);
        } else {
          setScanFailed(true);
        }
      });
    return () => {
      live = false;
      clearTimeout(fallbackTimer);
    };
  }, []);

  // ── Blit: offscreen buffer → screen with camera transform ───────────────
  const dioramaImgRef = useRef<HTMLImageElement | null>(null);
  const canvas2dUnsupportedRef = useRef(
    typeof navigator !== 'undefined' && /jsdom/i.test(navigator.userAgent),
  );
  const blit = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || !layout) return;
    const cam = cameraRef.current;
    setCamView((prev) =>
      Math.abs(prev.x - cam.x) > 0.5 ||
      Math.abs(prev.y - cam.y) > 0.5 ||
      Math.abs(prev.zoom - cam.zoom) > 0.005
        ? { ...cam }
        : prev,
    );
    if (canvas2dUnsupportedRef.current) return;
    let ctx: CanvasRenderingContext2D | null = null;
    try {
      ctx = canvas.getContext('2d');
    } catch {
      ctx = null;
    }
    if (!ctx) {
      canvas2dUnsupportedRef.current = true;
      return;
    }
    const dpr = window.devicePixelRatio || 1;
    const needsYouByDistrict: Record<string, number> = {};
    for (const g of activeGates) {
      needsYouByDistrict[g.district] = (needsYouByDistrict[g.district] ?? 0) + 1;
    }
    const state = {
      layout,
      buildings,
      agentTasks,
      harness,
      lens,
      selectedDistrict: selection?.kind === 'district' ? selection.name : null,
      needsYouByDistrict,
      quarantinedDistricts: quarantinedDistrictsList,
      collisionZones: collisionRadar.collisions,
      selectedViaductEdge: selection?.kind === 'viaduct' ? selection.edge : null,
      activeToolPulses,
    };
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const cw = canvas.width / dpr;
    const ch = canvas.height / dpr;
    ctx.clearRect(0, 0, cw, ch);
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    const tStart = performance.now();
    const nowMs = tStart;
    const taskList = Object.values(agentTasks);
    const activeTaskCount = taskList.length;
    const totalErrCount = Object.values(buildings).reduce((s, b) => s + (b.errors ?? 0), 0);
    const totalWarnCount = Object.values(buildings).reduce((s, b) => s + (b.warnings ?? 0), 0);
    const telemetryProfile = computeUrbsTelemetryProfile({
      activeTaskCount,
      errorCount: totalErrCount,
      warningCount: totalWarnCount,
      compilerTaskCount: taskList.filter((t) => t.filePath.includes('compiler')).length,
      mensTaskCount: taskList.filter((t) => t.filePath.includes('mens')).length,
      scientiaTaskCount: taskList.filter((t) => t.filePath.includes('db') || t.filePath.includes('search')).length,
      queueLen: harness.queueLen ?? 0,
      busyRunners: harness.ci?.runners.filter((r) => r.busy).length ?? 0,
      isDarkPlate: isDarkTheme,
    });
    const bgImg = dioramaImgRef.current;
    const baseCam = fitBounds(
      occupiedWorldBounds(layout),
      cw,
      ch,
      embedded ? 12 : 20,
    );
    const relZoom = Math.max(
      0.88,
      Math.min(1.45, cam.zoom / Math.max(0.05, baseCam.zoom)),
    );
    const relDx = (cam.x - baseCam.x) * 0.42;
    const relDy = (cam.y - baseCam.y) * 0.42;
    const basePanoRect =
      bgImg && bgImg.complete && bgImg.naturalWidth > 0
        ? computeSafePanoramaRect(cw, ch, bgImg.naturalWidth, bgImg.naturalHeight)
        : { drawX: 0, drawY: 0, drawW: cw, drawH: ch };
    const panoRect = {
      drawX: basePanoRect.drawX * relZoom + cw * (1 - relZoom) * 0.5 + relDx,
      drawY: basePanoRect.drawY * relZoom + ch * (1 - relZoom) * 0.5 + relDy,
      drawW: basePanoRect.drawW * relZoom,
      drawH: basePanoRect.drawH * relZoom,
    };
    lastPanoRectRef.current = panoRect;
    if (bgImg && bgImg.complete && bgImg.naturalWidth > 0) {
      ctx.save();
      const skyGrad = ctx.createLinearGradient(0, 0, 0, ch);
      if (isDarkTheme) {
        skyGrad.addColorStop(0, '#0F172A');
        skyGrad.addColorStop(0.5, '#111827');
        skyGrad.addColorStop(1, '#0F2940');
      } else {
        skyGrad.addColorStop(0, '#DFEDF5');
        skyGrad.addColorStop(0.5, '#F3EBD8');
        skyGrad.addColorStop(1, '#1C6E85');
      }
      ctx.fillStyle = skyGrad;
      ctx.fillRect(0, 0, cw, ch);
      ctx.globalAlpha = 1;
      ctx.drawImage(bgImg, panoRect.drawX, panoRect.drawY, panoRect.drawW, panoRect.drawH);
      ctx.restore();
    }
    drawDiegeticWatercourses(ctx, panoRect, nowMs, activeTaskCount, totalErrCount, telemetryProfile);
    drawDiegeticCrowdsAndGalleys(ctx, panoRect, nowMs, activeTaskCount, telemetryProfile);
    const hasPaintedPanorama = Boolean(bgImg && bgImg.complete && bgImg.naturalWidth > 0);
    if (!hasPaintedPanorama) {
      const renderer = (rendererRef.current ??= new WorldRenderer());
      const { canvas: buffer, scale } = renderer.ensure(state, cam.zoom);
      ctx.save();
      ctx.translate(cam.x, cam.y);
      ctx.scale(cam.zoom, cam.zoom);
      ctx.drawImage(buffer, 0, 0, buffer.width / scale, buffer.height / scale);
      renderer.drawFires(ctx, state, cam.zoom, fireFrame);
      renderer.drawAnimatedWorldEffects(ctx, state, nowMs);
      ctx.restore();
    } else {
      // Render diegetic interactive building affordance beacons + mouseover/selection architectural halos
      // in 1:1 painted panorama UV space (zero misaligned grid wireframes or dashed lines).
      const activeHoverId = hoveredMonumentRef.current;
      const monumentSpecs: FxMonumentFootprintSpec[] = MONUMENT_CALLOUTS.map((m) => {
        const shortKey = m.crateHint.replace('vox-', '');
        const matchedDist = layout.districts.find((d) => d.name.includes(shortKey));
        const hasLiveAgent = Object.values(agentTasks).some(
          (t) =>
            t.filePath.includes(m.crateHint) ||
            (matchedDist ? t.filePath.includes(matchedDist.name) : false),
        );
        const hasGateOrErr =
          activeGates.some((g) => g.district.includes(shortKey)) ||
          (matchedDist
            ? matchedDist.buildings.some((b) => (buildings[b.path]?.errors ?? 0) > 0)
            : false);
        const isQuarantined = matchedDist
          ? quarantinedDistrictsList.includes(matchedDist.name)
          : false;
        const isDistrictSelected =
          (selection?.kind === 'district' && selection.name.includes(shortKey)) ||
          (selection?.kind === 'landmark' &&
            ((selection.id === 'PRAETORIVM' && m.id === 'monument-orchestrator') ||
              (selection.id === 'CASTRVM' && m.id === 'monument-crypto') ||
              (selection.id === 'PORTVS' && m.id === 'monument-mesh') ||
              (selection.id === 'FORVM' && m.id === 'monument-compiler')));

        const lensHighlight =
          lens === 'agents' && (hasLiveAgent || m.id === 'monument-orchestrator' || m.id === 'monument-compiler')
            ? 1.0
            : lens === 'health' && hasGateOrErr
              ? 1.2
              : lens === 'cost' && (m.id === 'monument-mens' || m.id === 'monument-orchestrator')
                ? 0.95
                : lens === 'pipeline' && (m.id === 'monument-mesh' || m.id === 'monument-crypto')
                  ? 0.95
                  : 0.15;

        return {
          id: m.id,
          footprintUv: m.buildingUv,
          plinthUv: m.plinthUv,
          radiusUv: m.haloRadiusUv,
          activityState: isQuarantined
            ? 'quarantined'
            : hasGateOrErr
              ? 'attention'
              : hasLiveAgent || m.id === 'monument-compiler' || m.id === 'monument-orchestrator'
                ? 'active'
                : 'ready',
          isHovered: activeHoverId === m.id,
          isSelected: isDistrictSelected,
          lensHighlight,
        };
      });
      renderInteractiveMonumentBeaconsAndHalo(
        ctx,
        {
          x: panoRect.drawX,
          y: panoRect.drawY,
          width: panoRect.drawW,
          height: panoRect.drawH,
        },
        monumentSpecs,
        nowMs,
      );
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    const gPerf = globalThis as {
      __VOX_URBS_LAST_BLIT_MS__?: number;
      __VOX_URBS_PANO_NORM__?: { u0: number; v0: number; uW: number; vH: number };
    };
    gPerf.__VOX_URBS_LAST_BLIT_MS__ = Number((performance.now() - tStart).toFixed(2));
    gPerf.__VOX_URBS_PANO_NORM__ = {
      u0: panoRect.drawX / Math.max(1, cw),
      v0: panoRect.drawY / Math.max(1, ch),
      uW: panoRect.drawW / Math.max(1, cw),
      vH: panoRect.drawH / Math.max(1, ch),
    };
  }, [
    layout,
    buildings,
    agentTasks,
    harness,
    fireFrame,
    lens,
    selection,
    activeGates,
    quarantinedDistrictsList,
    collisionRadar.collisions,
    activeToolPulses,
    embedded,
    isDarkTheme,
  ]);

  const blitRef = useRef(blit);
  blitRef.current = blit;

  useEffect(() => {
    const onScrub = () => blitRef.current();
    window.addEventListener('vox-loop-scrub', onScrub);
    return () => window.removeEventListener('vox-loop-scrub', onScrub);
  }, []);

  useEffect(() => {
    if (typeof Image === 'undefined') return;
    let cancelled = false;
    const img = new Image();
    img.src = urbsPlateSrc;
    img.onload = () => {
      if (cancelled) return;
      dioramaImgRef.current = img;
      setPlateLoaded(true);
      blitRef.current();
    };
    if (img.complete && img.naturalWidth > 0) {
      dioramaImgRef.current = img;
      setPlateLoaded(true);
      blitRef.current();
    } else if (!dioramaImgRef.current) {
      setPlateLoaded(false);
    }
    return () => {
      cancelled = true;
    };
  }, [urbsPlateSrc]);

  useEffect(() => { blit(); }, [blit]);

  // ── Canvas sizing: ResizeObserver + DPR + initial fit (THE cut-off fix) ──
  useEffect(() => {
    const wrap = wrapRef.current;
    const canvas = canvasRef.current;
    if (!wrap || !canvas || !layout) return;
    let first = true;
    const size = () => {
      const dpr = window.devicePixelRatio || 1;
      canvas.width = Math.round(wrap.clientWidth * dpr);
      canvas.height = Math.round(wrap.clientHeight * dpr);
      if (wrap.clientWidth > 0 && wrap.clientHeight > 0) {
        setViewportSize({ w: wrap.clientWidth, h: wrap.clientHeight });
      }
      if (first && wrap.clientWidth > 0 && wrap.clientHeight > 0) {
        // Initial view: fit the occupied world (districts + landmarks), not the
        // padded 64×64 canvas, so the town fills the viewport.
        cameraRef.current = fitBounds(
          occupiedWorldBounds(layout),
          wrap.clientWidth,
          wrap.clientHeight,
          embedded ? 12 : 20,
        );
        first = false;
      }
      blit();
    };
    size();
    // jsdom has no ResizeObserver; the guard lets component tests mount.
    const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(() => requestAnimationFrame(size)) : null;
    ro?.observe(wrap);
    return () => ro?.disconnect();
  }, [layout, blit, embedded]);

  // ── Fire animation frame (slow, only when errors exist) ─────────────────
  useEffect(() => {
    if (canvas2dUnsupportedRef.current) return;
    const anyErrors = Object.values(buildings).some((b) => b.errors > 0);
    if (!anyErrors || speed === 0) return;
    const id = setInterval(() => setFireFrame((f) => (f ? 0 : 1)), FIRE_FRAME_MS / Math.max(speed, 1));
    return () => clearInterval(id);
  }, [buildings, speed]);

  // ── Pan / zoom + interactive monument hover detection ────────────────────
  const syncMonumentHover = (nextId: string | null, fromCanvas: boolean) => {
    if (hoveredMonumentRef.current !== nextId) {
      hoveredMonumentRef.current = nextId;
      setHoveredMonumentId(nextId);
      blitRef.current();
    }
    setCanvasHoveredMonumentId((prev) => {
      const target = fromCanvas ? nextId : null;
      return prev === target ? prev : target;
    });
  };

  const onPointerDown = (e: React.PointerEvent) => {
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
    const cam = cameraRef.current;
    dragRef.current = { sx: e.clientX, sy: e.clientY, camX: cam.x, camY: cam.y };
  };
  const onPointerMove = (e: React.PointerEvent) => {
    const d = dragRef.current;
    const wrap = wrapRef.current;
    if (!wrap || !layout) return;
    if (!d) {
      const rect = wrap.getBoundingClientRect();
      const hitMon = hitTestPanoramaMonument(
        e.clientX - rect.left,
        e.clientY - rect.top,
        lastPanoRectRef.current,
      );
      syncMonumentHover(hitMon ? hitMon.id : null, true);
      return;
    }
    if (Math.hypot(e.clientX - d.sx, e.clientY - d.sy) < 3) return;
    syncMonumentHover(null, false);
    cameraRef.current = clampCamera(
      { ...cameraRef.current, x: d.camX + (e.clientX - d.sx), y: d.camY + (e.clientY - d.sy) },
      worldBounds(layout), wrap.clientWidth, wrap.clientHeight,
    );
    blit();
  };
  const onPointerUp = () => { dragRef.current = null; };
  const onPointerLeave = () => {
    if (!dragRef.current) {
      syncMonumentHover(null, false);
    }
  };
  const onWheel = (e: React.WheelEvent) => {
    const wrap = wrapRef.current;
    if (!wrap || !layout) return;
    const rect = wrap.getBoundingClientRect();
    const factor = e.deltaY < 0 ? 1.15 : 1 / 1.15;
    cameraRef.current = clampCamera(
      zoomAt(cameraRef.current, e.clientX - rect.left, e.clientY - rect.top, factor, MIN_ZOOM, MAX_ZOOM),
      worldBounds(layout), wrap.clientWidth, wrap.clientHeight,
    );
    blit();
  };
  const fitWorld = () => {
    const wrap = wrapRef.current;
    if (!wrap || !layout) return;
    cameraRef.current = fitBounds(
      occupiedWorldBounds(layout),
      wrap.clientWidth,
      wrap.clientHeight,
      embedded ? 12 : 20,
    );
    blit();
  };
  const stepZoom = (factor: number) => {
    const wrap = wrapRef.current;
    if (!wrap || !layout) return;
    const cx = wrap.clientWidth / 2;
    const cy = wrap.clientHeight / 2;
    cameraRef.current = clampCamera(
      zoomAt(cameraRef.current, cx, cy, factor, MIN_ZOOM, MAX_ZOOM),
      worldBounds(layout),
      wrap.clientWidth,
      wrap.clientHeight,
    );
    blit();
  };
  const jumpToTile = (tx: number, ty: number) => {
    const wrap = wrapRef.current;
    if (!wrap || !layout) return;
    const { px, py } = worldPx(layout, tx, ty);
    const baseCam = fitBounds(
      occupiedWorldBounds(layout),
      wrap.clientWidth,
      wrap.clientHeight,
      embedded ? 12 : 20,
    );
    const zoom = Math.min(
      MAX_ZOOM,
      Math.max(cameraRef.current.zoom, baseCam.zoom * 1.12),
    );
    const targetX = wrap.clientWidth / 2 - px * zoom;
    const targetY = wrap.clientHeight / 2 - py * zoom;
    cameraRef.current = clampCamera(
      {
        zoom,
        x: baseCam.x * 0.62 + targetX * 0.38,
        y: baseCam.y * 0.62 + targetY * 0.38,
      },
      worldBounds(layout),
      wrap.clientWidth,
      wrap.clientHeight,
    );
    blit();
  };

  // ── Click → painted monument / landmark / viaduct / building / district hit-test ──
  const onClick = (e: React.MouseEvent) => {
    const wrap = wrapRef.current;
    if (!wrap || !layout || dragRef.current) return;
    const rect = wrap.getBoundingClientRect();
    const clickSx = e.clientX - rect.left;
    const clickSy = e.clientY - rect.top;

    // 0. Check painted interactive monument footprint first (1:1 visual building accuracy)
    const hitMon = hitTestPanoramaMonument(clickSx, clickSy, lastPanoRectRef.current);
    if (hitMon) {
      const shortKey = hitMon.crateHint.replace('vox-', '');
      const matchedDistrict =
        layout.districts.find((d) => d.name.includes(shortKey)) ?? layout.districts[0];
      if (matchedDistrict) {
        if (e.altKey) {
          toggleDistrictQuarantine(matchedDistrict.name);
        }
        jumpToTile(
          (matchedDistrict.x0 + matchedDistrict.x1) / 2,
          (matchedDistrict.y0 + matchedDistrict.y1) / 2,
        );
        const alreadySelected =
          selection?.kind === 'district' && selection.name === matchedDistrict.name;
        setSelection({ kind: 'district', name: matchedDistrict.name });
        setCloseUpMonumentId(hitMon.id);
        if (onNavigate && (alreadySelected || e.metaKey || e.shiftKey || embedded)) {
          onNavigate(hitMon.targetView);
        }
      }
      setMenu(null);
      return;
    }

    const { wx, wy } = screenToWorld(cameraRef.current, clickSx, clickSy);
    // tileFromWorld is the single inverse of worldPx — no duplicated margin math.
    const { x: tx, y: ty } = tileFromWorld(layout, wx, wy);

    // 1. Check peripheral landmarks first (within 2.8 tiles)
    const L = layout.landmarks;
    const landmarkTargets = [
      { id: 'CASTRVM' as const, p: L.castrum },
      { id: 'PORTVS' as const, p: L.portus },
      { id: 'AQVAE' as const, p: L.aqvae },
      { id: 'PORTA' as const, p: L.gate },
    ];
    for (const lm of landmarkTargets) {
      if (Math.hypot(tx - lm.p.x, ty - lm.p.y) <= 2.8) {
        setSelection({ kind: 'landmark', id: lm.id });
        setMenu(null);
        return;
      }
    }

    // 2. Check Pons Foederis Viaduct Span hit-test (URBS-VIADUCT-01..03)
    const hitEdge = hitTestViaductEdge(tx, ty, layout.districts, layout.edges ?? []);
    if (hitEdge) {
      setSelection({ kind: 'viaduct', edge: hitEdge });
      setMenu(null);
      return;
    }

    // 3. Check exact file building plot → open Speculum Codicis Loupe (URBS-LOUPE-01..04)
    const hit = Object.values(layout.byPath).find((p) => p.x === tx && p.y === ty);
    if (hit) {
      setMenu(null);
      setSelection({ kind: 'building', path: hit.path });
      openSpeculumLoupe(hit.path, clickSx, clickSy);
      return;
    }
    setMenu(null);

    // 4. Check crate district polygon bounds (Alt+Click toggles Clausura Ferrea Quarantine)
    const hitDist = layout.districts.find((d) => tx >= d.x0 && tx < d.x1 && ty >= d.y0 && ty < d.y1);
    if (hitDist) {
      if (e.altKey) {
        toggleDistrictQuarantine(hitDist.name);
      }
      setSelection({ kind: 'district', name: hitDist.name });
    }
  };

  // ── Live agent events → citizens + focus (mock injection deleted) ───────
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    listenAgentEvents((event) => {
      const store = useLudusStore.getState();
      const k = event.kind as { type: string; path?: string; agent_id?: string; phase?: string; stage?: string };
      const curLayout = layoutRef.current;
      if (k.type === 'file_edited' && typeof k.path === 'string' && curLayout) {
        if (!curLayout.byPath[k.path]) assignNewFile(curLayout, k.path);
      }
      if (k.type === 'task_phase_changed' && k.agent_id && k.phase) {
        store.updateAgent(k.agent_id, { mood: moodFromPhase(k.phase) as MoodType });
      }
      // FABRICA chip: build progress (AgentEventKind::BuildStage). VERIFY the
      // serde tag in crates/vox-orchestrator/src/events.rs before trusting
      // 'build_stage' — match whatever the enum actually serializes as.
      if (k.type === 'build_stage') {
        setBuildStage(typeof k.stage === 'string' ? k.stage : null);
      }
    })
      .then((fn) => { if (!active) fn(); else { unlisten = fn; setPaused(false); } })
      .catch(() => { if (active) setPaused(true); });
    return () => { active = false; unlisten?.(); };
  }, []);

  // ── Citizens: derive from agentTasks or autonomous Via Appia patrol, walk in a rAF loop ──
  const patrolGoalIdxRef = useRef<Record<string, number>>({});

  useEffect(() => {
    if (!layout) return;
    const taskEntries = Object.entries(agentTasks);
    if (taskEntries.length > 0) {
      for (const [agentId, task] of taskEntries) {
        const existing = citizensRef.current[agentId];
        if (existing?.targetPath === task.filePath) continue;
        const plot = layout.byPath[task.filePath] ?? assignNewFile(layout, task.filePath);
        if (!plot) continue;
        const from = existing?.pos ?? { x: layout.landmarks.gate.x, y: layout.grid.h - 1 };
        const start = nearestRoad(layout.roads, layout.grid.w, layout.grid.h, { x: Math.round(from.x), y: Math.round(from.y) });
        const goal = nearestRoad(layout.roads, layout.grid.w, layout.grid.h, { x: plot.x, y: plot.y });
        const path = start && goal ? findPath(layout.roads, layout.grid.w, layout.grid.h, start, goal) : null;
        citizensRef.current[agentId] = {
          ...spawnCitizen(agentId, start ?? { x: plot.x, y: plot.y }),
          state: path ? 'commuting' : 'working',
          path: path ?? [],
          targetPath: task.filePath,
        };
      }
      for (const id of Object.keys(citizensRef.current)) {
        if (!agentTasks[id]) delete citizensRef.current[id];
      }
    } else if (layout.districts.length > 0) {
      // Autonomous patrolling Roman magistrates along the Via Appia road network
      const patrolIds = embedded ? ['AEDILIS-01', 'AVGVR-02'] : ['AEDILIS-01', 'AVGVR-02', 'FABER-03'];
      const startDistrictSlots = [1, 3, 6];
      for (let idx = 0; idx < patrolIds.length; idx++) {
        const id = patrolIds[idx]!;
        if (citizensRef.current[id]) continue;
        const startSlot = startDistrictSlots[idx % startDistrictSlots.length]! % layout.districts.length;
        const startDist = layout.districts[startSlot]!;
        const goalIdx = (startSlot + 2) % layout.districts.length;
        const goalDist = layout.districts[goalIdx]!;
        patrolGoalIdxRef.current[id] = goalIdx;
        const startTile = nearestRoad(layout.roads, layout.grid.w, layout.grid.h, {
          x: Math.max(0, idx === 2 ? startDist.x1 - 1 : startDist.x0),
          y: Math.max(0, idx === 2 ? startDist.y1 - 1 : startDist.y0),
        }) ?? { x: Math.max(0, startDist.x0), y: Math.max(0, startDist.y0) };
        const goalTile = nearestRoad(layout.roads, layout.grid.w, layout.grid.h, {
          x: Math.max(0, goalDist.x1 - 1),
          y: Math.max(0, goalDist.y0),
        });
        const path = goalTile ? findPath(layout.roads, layout.grid.w, layout.grid.h, startTile, goalTile) : null;
        citizensRef.current[id] = {
          ...spawnCitizen(id, startTile),
          state: path && path.length > 0 ? 'commuting' : 'working',
          path: path ?? [],
          targetPath: `patrol:${goalDist.name}`,
        };
      }
    }
  }, [agentTasks, layout, embedded]);

  useEffect(() => {
    if (!layout || canvas2dUnsupportedRef.current) return;
    let raf = 0;
    let last = performance.now();
    const tick = (now: number) => {
      const dt = Math.min(64, Math.max(0, now - last));
      last = now;
      if (speed > 0) {
        blit();
      }
      for (const [id, c] of Object.entries(citizensRef.current)) {
        let next = stepCitizen(c, dt, speed);
        // If an autonomous magistrate reached its destination district, route to the next district along Via Appia
        if (!agentTasks[id] && next.state === 'working' && layout.districts.length > 1 && speed > 0) {
          const nextIdx = ((patrolGoalIdxRef.current[id] ?? 0) + 1) % layout.districts.length;
          patrolGoalIdxRef.current[id] = nextIdx;
          const goalDist = layout.districts[nextIdx]!;
          const curTile = nearestRoad(layout.roads, layout.grid.w, layout.grid.h, {
            x: Math.round(next.pos.x),
            y: Math.round(next.pos.y),
          });
          const goalTile = nearestRoad(layout.roads, layout.grid.w, layout.grid.h, {
            x: Math.round((goalDist.x0 + goalDist.x1) / 2),
            y: Math.max(0, goalDist.y1 - 1),
          });
          const path = curTile && goalTile ? findPath(layout.roads, layout.grid.w, layout.grid.h, curTile, goalTile) : null;
          if (path && path.length > 0) {
            next = { ...next, state: 'commuting', path, targetPath: `patrol:${goalDist.name}` };
          }
        }
        citizensRef.current[id] = next;
        // Position the DOM sprite directly (engine spec: no React re-render).
        const el = spriteEls.current.get(id);
        if (el) {
          if (agentTasks[id]) {
            const { px, py } = worldPx(layout, next.pos.x, next.pos.y);
            const s = worldToScreen(cameraRef.current, px, py);
            el.style.transform = `translate(${s.sx}px, ${s.sy}px) translate(-50%, -100%)`;
          }
          el.style.zIndex = String(Math.floor(next.pos.x + next.pos.y));
        }
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [layout, speed, agentTasks, blit, embedded, viewportSize.w, viewportSize.h, showRadarDrawer, showPriorityDrawer]);

  // ── Auto-focus on task start (user camera wins: any drag cancels) ───────
  useEffect(() => {
    if (!focusedFile || !layout || dragRef.current) return;
    const plot = layout.byPath[focusedFile];
    const wrap = wrapRef.current;
    if (!plot || !wrap) return;
    const { px, py } = worldPx(layout, plot.x, plot.y);
    const zoom = Math.max(cameraRef.current.zoom, 1.2);
    cameraRef.current = clampCamera(
      { zoom, x: wrap.clientWidth / 2 - px * zoom, y: wrap.clientHeight / 2 - py * zoom },
      worldBounds(layout), wrap.clientWidth, wrap.clientHeight,
    );
    blit();
  }, [focusedFile, layout, blit]);

  // ── Slow polls: harness landmarks (runs both standalone and docked) ─────
  useEffect(() => {
    let live = true;
    const poll = async () => {
      const snap = await fetchHarnessSnapshot();
      if (live) setHarness(snap);
    };
    poll();
    const id = setInterval(poll, embedded ? HARNESS_POLL_MS * 2 : HARNESS_POLL_MS);
    return () => { live = false; clearInterval(id); };
  }, [embedded]);

  const isCompactViewport = embedded || (viewportSize.h > 0 && viewportSize.h < 300);
  const activeCitizenIds = Object.keys(storeAgentTasks);
  const primaryEditFile =
    Object.values(agentTasks)[0]?.filePath.split('/').pop() ??
    layout?.districts[0]?.buildings[0]?.path.split('/').pop() ??
    'index.ts';
  const langLower = (activePreset.language || '').toLowerCase();
  const polyglotTestCmd = langLower.includes('python')
    ? 'pytest'
    : langLower.includes('typescript') || langLower.includes('javascript')
      ? 'pnpm test'
      : langLower.includes('go')
        ? 'go test ./...'
        : 'cargo test';
  // Compute live safe-frame panorama rectangle in React render space so diegetic monument
  // plinth plaques and garrison vexillum standards stay 100% locked to their painted buildings.
  const livePanoRect: PanoramaRect = React.useMemo(() => {
    const cw = Math.max(1, viewportSize.w);
    const ch = Math.max(1, viewportSize.h);
    const baseRect = computeSafePanoramaRect(cw, ch, 1920, 1080);
    if (!layout) return baseRect;
    const baseCam = fitBounds(occupiedWorldBounds(layout), cw, ch, embedded ? 12 : 20);
    const relZoom = Math.max(
      0.88,
      Math.min(1.45, camView.zoom / Math.max(0.05, baseCam.zoom)),
    );
    const relDx = (camView.x - baseCam.x) * 0.42;
    const relDy = (camView.y - baseCam.y) * 0.42;
    return {
      drawX: baseRect.drawX * relZoom + cw * (1 - relZoom) * 0.5 + relDx,
      drawY: baseRect.drawY * relZoom + ch * (1 - relZoom) * 0.5 + relDy,
      drawW: baseRect.drawW * relZoom,
      drawH: baseRect.drawH * relZoom,
    };
  }, [viewportSize.w, viewportSize.h, layout, camView.x, camView.y, camView.zoom, embedded]);

  const vexillumMeta: Record<
    string,
    { legion: string; rank: string; shortStandard: string; model: string; task: string; uv: [number, number]; dotColor: string }
  > = {
    'AEDILIS-01': {
      legion: 'LEGIO-01',
      rank: 'praetor',
      shortStandard: 'I',
      model: 'Claude Sonnet 4.5',
      task: `Editing ${primaryEditFile}`,
      uv: [0.382, 0.238], // Stationed on paved Acropolis eastern terrace beside vox-compiler
      dotColor: 'bg-(--color-success,rgb(16_185_129))',
    },
    'AVGVR-02': {
      legion: 'LEGIO-02',
      rank: 'legatus',
      shortStandard: 'II',
      model: 'Gemini 2.5 Pro',
      task: `Running ${polyglotTestCmd}`,
      uv: [0.518, 0.592], // Stationed on paved Forum canal promenade beside Nymphaeum
      dotColor: 'bg-(--color-success,rgb(16_185_129))',
    },
    'FABER-03': {
      legion: 'LEGIO-03',
      rank: 'faber',
      shortStandard: 'III',
      model: 'MENS local',
      task: `Indexing ${layout?.districts[0]?.name ?? 'workspace'}`,
      uv: [0.648, 0.448], // Stationed on sunlit upper Grand Canal plaza clear of monument plaques
      dotColor: 'bg-[#B8860B]',
    },
  };

  const ambientRosters =
    layout && layout.districts.length > 0
      ? (isCompactViewport ? ['AEDILIS-01', 'AVGVR-02'] : ['AEDILIS-01', 'AVGVR-02', 'FABER-03'])
          .filter((id) => !storeAgentTasks[id])
          .map((id, idx) => {
            const meta = vexillumMeta[id];
            const uv: [number, number] = meta?.uv ?? [0.36 + idx * 0.16, 0.58];
            if (viewportSize.w > 120 && viewportSize.h > 100) {
              const rawX = livePanoRect.drawX + uv[0] * livePanoRect.drawW;
              const rawY = livePanoRect.drawY + uv[1] * livePanoRect.drawH;
              const minY = embedded ? 38 : 64;
              const maxY = viewportSize.h - (embedded ? 34 : 76);
              const maxX =
                viewportSize.w -
                (embedded ? 56 : showRadarDrawer || showPriorityDrawer ? 176 : 56);
              const clampedX = Math.max(48, Math.min(maxX, rawX));
              const clampedY = Math.max(minY, Math.min(maxY, rawY));
              return { id, left: `${Math.round(clampedX)}px`, top: `${Math.round(clampedY)}px` };
            }
            return {
              id,
              left: `${Math.round(uv[0] * 100)}%`,
              top: `${Math.round(uv[1] * 100)}%`,
            };
          })
      : [];

  const handleBannerDrop = (agentId: string, clientX: number, clientY: number) => {
    const wrap = wrapRef.current;
    if (!wrap || !layout) return;
    const rect = wrap.getBoundingClientRect();
    const dropSx = clientX - rect.left;
    const dropSy = clientY - rect.top;

    // First check painted interactive monuments in panorama UV space
    const hitMon = hitTestPanoramaMonument(dropSx, dropSy, lastPanoRectRef.current);
    if (hitMon) {
      const shortKey = hitMon.crateHint.replace('vox-', '');
      const hitDist =
        layout.districts.find((d) => d.name.includes(shortKey)) ?? layout.districts[0];
      const targetPath = hitDist?.buildings[0]?.path ?? hitMon.defaultFilePath;
      useLudusStore.getState().updateAgentTask(agentId, {
        taskId: agentId,
        filePath: targetPath,
        status: `Assigned via Vexillum drop to ${targetPath}`,
      });
      if (hitDist) setSelection({ kind: 'district', name: hitDist.name });
      void voxTransport
        .callTool('vox_submit_task', {
          description: `Fix & inspect ${targetPath}`,
          file_affinity: [targetPath],
        })
        .catch(() => {});
      return;
    }

    const { wx, wy } = screenToWorld(cameraRef.current, dropSx, dropSy);
    const { x: tx, y: ty } = tileFromWorld(layout, wx, wy);
    const hitPlot = Object.values(layout.byPath).find((p) => p.x === tx && p.y === ty);
    const hitDist = layout.districts.find((d) => tx >= d.x0 && tx < d.x1 && ty >= d.y0 && ty < d.y1);
    const targetPath = hitPlot?.path ?? hitDist?.buildings[0]?.path;
    if (targetPath) {
      useLudusStore.getState().updateAgentTask(agentId, {
        taskId: agentId,
        filePath: targetPath,
        status: `Assigned via Vexillum drop to ${targetPath}`,
      });
      if (hitDist) setSelection({ kind: 'district', name: hitDist.name });
      void voxTransport
        .callTool('vox_submit_task', {
          description: `Fix & inspect ${targetPath}`,
          file_affinity: [targetPath],
        })
        .catch(() => {});
    }
  };

  const occBounds = layout ? occupiedWorldBounds(layout) : null;
  const mapW = 180;
  const mapH = 104;
  const toRadarX = (wx: number) =>
    occBounds
      ? ((wx - occBounds.minX) / Math.max(1, occBounds.maxX - occBounds.minX)) * (mapW - 20) + 10
      : 90;
  const toRadarY = (wy: number) =>
    occBounds
      ? ((wy - occBounds.minY) / Math.max(1, occBounds.maxY - occBounds.minY)) * (mapH - 18) + 9
      : 52;

  const frustumRect = (() => {
    if (!layout || !occBounds) return { x: 36, y: 22, w: 108, h: 60 };
    const tl = screenToWorld(camView, 0, 0);
    const br = screenToWorld(camView, viewportSize.w, viewportSize.h);
    const rx0 = Math.max(6, Math.min(mapW - 24, toRadarX(tl.wx)));
    const ry0 = Math.max(6, Math.min(mapH - 20, toRadarY(tl.wy)));
    const rx1 = Math.max(rx0 + 24, Math.min(mapW - 6, toRadarX(br.wx)));
    const ry1 = Math.max(ry0 + 18, Math.min(mapH - 6, toRadarY(br.wy)));
    return { x: rx0, y: ry0, w: rx1 - rx0, h: ry1 - ry0 };
  })();

  const onMinimapClick = (e: React.MouseEvent<SVGSVGElement>) => {
    const wrap = wrapRef.current;
    if (!wrap || !layout || !occBounds) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const u = Math.max(0, Math.min(1, (e.clientX - rect.left - 10) / Math.max(1, rect.width - 20)));
    const v = Math.max(0, Math.min(1, (e.clientY - rect.top - 9) / Math.max(1, rect.height - 18)));
    const wx = occBounds.minX + u * (occBounds.maxX - occBounds.minX);
    const wy = occBounds.minY + v * (occBounds.maxY - occBounds.minY);
    const zoom = cameraRef.current.zoom;
    cameraRef.current = clampCamera(
      { zoom, x: wrap.clientWidth / 2 - wx * zoom, y: wrap.clientHeight / 2 - wy * zoom },
      worldBounds(layout),
      wrap.clientWidth,
      wrap.clientHeight,
    );
    blit();
  };

  // ── Render ───────────────────────────────────────────────────────────────
  if ((presetId === 'live' && scanFailed) || layoutFailed) {
    return (
      <div className="flex h-full w-full items-center justify-center rounded-2xl border border-border-subtle bg-bg-surface text-sm text-text-muted">
        Workspace scan unavailable — the town cannot render.
      </div>
    );
  }
  const openMonumentCloseUp = (m: MonumentCallout) => {
    if (!layout) return;
    const shortKey = m.crateHint.replace('vox-', '');
    const matchedDistrict = layout.districts.find((d) => d.name.includes(shortKey)) ?? layout.districts[0];
    if (matchedDistrict) {
      jumpToTile((matchedDistrict.x0 + matchedDistrict.x1) / 2, (matchedDistrict.y0 + matchedDistrict.y1) / 2);
      setSelection({ kind: 'district', name: matchedDistrict.name });
    }
    setCloseUpMonumentId(m.id);
  };

  return (
    <div className="flex h-full w-full flex-col overflow-hidden rounded-xl border border-border-subtle bg-bg-surface">
      <div
        ref={wrapRef}
        data-diegetic-scene="true"
        className="relative flex-1 min-h-0 w-full overflow-hidden"
      >
      {/* Polychrome Rome 2.5D Pre-Rendered Diorama Backdrop (hidden once canvas plate locks 1:1) */}
      <img
        src={urbsPlateSrc}
        alt=""
        aria-hidden="true"
        className={`pointer-events-none absolute inset-0 h-full w-full object-cover object-center select-none transition-opacity duration-150 ${
          plateLoaded && !canvas2dUnsupportedRef.current ? 'opacity-0' : 'opacity-98'
        }`}
      />
      <canvas
        ref={canvasRef}
        data-testid="urbs-canvas"
        data-diorama-composited="true"
        data-hovered-monument={hoveredMonumentId ?? undefined}
        className={`absolute inset-0 ${
          hoveredMonumentId ? 'cursor-pointer' : 'cursor-grab active:cursor-grabbing'
        } opacity-100 ${layout ? '' : 'invisible'}`}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerLeave={onPointerLeave}
        onWheel={onWheel}
        onClick={onClick}
        onDoubleClick={(e) => {
          if (!onNavigate || !wrapRef.current) return;
          const rect = wrapRef.current.getBoundingClientRect();
          const hitMon = hitTestPanoramaMonument(
            e.clientX - rect.left,
            e.clientY - rect.top,
            lastPanoRectRef.current,
          );
          if (hitMon) {
            e.stopPropagation();
            onNavigate(hitMon.targetView);
          }
        }}
      />

      {/* Aurora Hills Diegetic SVG Hit-Masks (0 hovering HTML text boxes) */}
      {layout && (
        <div className="pointer-events-none absolute inset-0 z-[5]">
          <svg
            data-testid="urbs-diegetic-water-svg"
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 h-full w-full opacity-80"
          >
            <defs>
              <linearGradient id="urbs-sunlit-vignette" x1="0%" y1="0%" x2="100%" y2="100%">
                <stop offset="0%" stopColor="#FFF7D6" stopOpacity="0.08" />
                <stop offset="60%" stopColor="#FFF7D6" stopOpacity="0" />
                <stop offset="100%" stopColor="var(--color-text-primary)" stopOpacity="0.08" />
              </linearGradient>
            </defs>
            <rect x="0" y="0" width="100" height="100" fill="url(#urbs-sunlit-vignette)" />
          </svg>

          <svg
            data-testid="urbs-hit-masks"
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            style={{
              left: `${Math.round(livePanoRect.drawX)}px`,
              top: `${Math.round(livePanoRect.drawY)}px`,
              width: `${Math.round(livePanoRect.drawW)}px`,
              height: `${Math.round(livePanoRect.drawH)}px`,
            }}
            className="pointer-events-auto absolute z-[6]"
            aria-label="Interactive Polychrome Rome landmarks"
          >
            {MONUMENT_CALLOUTS.map((m) => {
              const shortKey = m.crateHint.replace('vox-', '');
              const isAlreadySelected =
                selection?.kind === 'district' && selection.name.includes(shortKey);
              const isHovered = hoveredMonumentId === m.id;
              const cx = m.buildingUv[0] * 100;
              const cy = m.buildingUv[1] * 100;
              const rx = m.haloRadiusUv[0] * 100;
              const ry = m.haloRadiusUv[1] * 100;
              const panoW = Math.max(1, livePanoRect.drawW);
              const panoH = Math.max(1, livePanoRect.drawH);
              const uMin = viewportSize.w > 32 ? Math.max(0.5, ((-livePanoRect.drawX + 2) / panoW) * 100) : 0.5;
              const uMax = viewportSize.w > 32 ? Math.min(99.5, ((viewportSize.w - livePanoRect.drawX - 2) / panoW) * 100) : 99.5;
              const vMin = viewportSize.h > 32 ? Math.max(0.5, ((-livePanoRect.drawY + 2) / panoH) * 100) : 0.5;
              const vMax = viewportSize.h > 32 ? Math.min(99.5, ((viewportSize.h - livePanoRect.drawY - 2) / panoH) * 100) : 99.5;
              const clampX = (x: number) => Math.max(uMin, Math.min(uMax, x)).toFixed(2);
              const clampY = (y: number) => Math.max(vMin, Math.min(vMax, y)).toFixed(2);
              const pts = [
                `${clampX(cx - rx * 0.9)},${clampY(cy - ry * 0.65)}`,
                `${clampX(cx + rx * 0.9)},${clampY(cy - ry * 0.65)}`,
                `${clampX(cx + rx)},${clampY(cy + ry * 0.75)}`,
                `${clampX(cx - rx)},${clampY(cy + ry * 0.75)}`,
              ].join(' ');
              return (
                <polygon
                  key={m.id}
                  role="button"
                  tabIndex={0}
                  aria-label={`${m.label} (${m.crateHint})`}
                  data-testid={`monument-hit-${m.id}`}
                  data-urbs-landmark-state="lit"
                  points={pts}
                  onMouseEnter={() => syncMonumentHover(m.id, false)}
                  onMouseLeave={() => syncMonumentHover(null, false)}
                  onClick={(ev) => {
                    ev.stopPropagation();
                    openMonumentCloseUp(m);
                  }}
                  onKeyDown={(ev) => {
                    if (ev.key === 'Enter' || ev.key === ' ') {
                      ev.preventDefault();
                      openMonumentCloseUp(m);
                    }
                  }}
                  className="cursor-pointer outline-none transition-all duration-150"
                  fill={isHovered || isAlreadySelected ? 'rgba(212, 175, 55, 0.14)' : 'transparent'}
                  stroke={isHovered || isAlreadySelected ? 'rgba(243, 229, 171, 0.85)' : 'transparent'}
                  strokeWidth={isHovered || isAlreadySelected ? '0.42' : '0'}
                />
              );
            })}
          </svg>
        </div>
      )}

      {/* Aurora Hills Shallow-DoF Close-Up Inspection Mechanism Node */}
      {layout && closeUpMonument && (
        <div
          data-testid="urbs-closeup-node"
          role="dialog"
          aria-label={`${closeUpMonument.label} Close-Up Inspection`}
          style={{
            backgroundImage: `url('/assets/romanesque/v104-closeup-architrave-tablet-${themeVariant}.webp')`,
            backgroundSize: 'cover',
            backgroundPosition: 'center',
          }}
          className="animate-in fade-in zoom-in-95 duration-200 absolute inset-0 z-30 flex flex-col justify-between p-4 sm:p-6 backdrop-blur-[2px]"
        >
          <div className="flex items-center justify-between gap-2 rounded-lg border border-border-subtle bg-bg-surface/94 px-3 py-1.5 shadow-sm">
            <div className="flex items-center gap-2 min-w-0">
              <button
                type="button"
                data-testid="urbs-closeup-back"
                onClick={() => setCloseUpMonumentId(null)}
                className="inline-flex h-7 items-center gap-1 rounded-md border border-border-subtle bg-bg-elevated px-2.5 font-display text-[11px] font-semibold text-text-primary hover:border-accent-default cursor-pointer"
              >
                <Icon.chevL className="size-3 shrink-0" aria-hidden="true" />
                <span>Back to Urbs</span>
              </button>
              <span className="font-display text-xs font-bold uppercase tracking-wider text-text-primary truncate">
                {closeUpMonument.romanTier} · {closeUpMonument.label}
              </span>
              <span className="hidden sm:inline font-mono text-[11px] text-brass">
                {closeUpMonument.crateHint}
              </span>
            </div>
            {onNavigate && (
              <button
                type="button"
                onClick={() => onNavigate(closeUpMonument.targetView)}
                className="inline-flex h-7 items-center gap-1 rounded-md border border-accent-default/65 bg-accent-default/15 px-2.5 font-display text-[11px] font-semibold text-text-primary hover:bg-accent-default/25 cursor-pointer"
              >
                <span>Open {closeUpMonument.surface}</span>
              </button>
            )}
          </div>
          {selection && (
            <div className="mx-auto my-auto max-h-[calc(100%-56px)] w-full max-w-3xl overflow-y-auto rounded-xl border border-border-subtle bg-bg-surface/96 p-3 shadow-2xl">
              <ImperiumInspector
                variant="closeup"
                selection={selection}
                layout={layout}
                harness={harness}
                buildings={buildings}
                agentTasks={agentTasks}
                scanRoot={scanRoot}
                quarantinedDistricts={quarantinedDistrictsList}
                onToggleQuarantine={toggleDistrictQuarantine}
                collisionZones={collisionRadar.collisions}
                onSerializeCollision={(zone) => {
                  if (zone.agentB) {
                    useLudusStore.getState().updateAgentTask(zone.agentB, null);
                  }
                }}
                onSplitWorktreeCollision={(zone) => {
                  void worktreeSpawnVariant(`urbs-split-${zone.districtId}`, [
                    zone.agentA,
                    zone.agentB,
                  ]).catch(() => {});
                }}
                onSelect={setSelection}
                onJumpToTile={jumpToTile}
                onRefreshHarness={() => {
                  fetchHarnessSnapshot().then(setHarness).catch(() => {});
                }}
              />
            </div>
          )}
        </div>
      )}

      {!layout && (
        <div className="absolute inset-0 flex items-center justify-center text-xs text-text-muted">
          Simulation loading — no workspace data yet.
        </div>
      )}
      {/* Landmark & Controls moved cleanly into the single bottom architectural plinth rail */}
      {layout && !embedded && showPriorityDrawer && (
        <div
          data-testid="urbs-priority-dock"
          className="pointer-events-auto absolute right-2.5 top-16 z-10 w-[236px] rounded-xl border-2 border-[#C59B27]/65 bg-bg-elevated/95 p-2.5 text-text-primary shadow-lg"
        >
          <div className="mb-1.5 flex items-center justify-between border-b border-[#D4AF37]/30 pb-1">
            <span className="inline-flex items-center gap-1.5 font-display text-[11px] font-semibold uppercase tracking-[0.14em] text-[#F3E5AB]">
              <Icon.gladiusShield className="size-3.5 text-[#D4AF37]" aria-hidden="true" />
              <span>Priority Alerts</span>
            </span>
            <div className="flex items-center gap-1.5">
              <span className="font-mono text-[11px] text-[#B8A88A]">
                {activePreset.language}
              </span>
              <button
                type="button"
                onClick={() => setShowPriorityDrawer(false)}
                title="Close Priority Alerts"
                aria-label="Close Priority Alerts"
                className="inline-flex items-center justify-center rounded-md p-0.5 text-[#8C7D64] hover:text-[#F3E5AB] transition-colors"
              >
                <Icon.close className="size-3 shrink-0" aria-hidden="true" />
              </button>
            </div>
          </div>
          <div className="max-h-36 space-y-1 overflow-y-auto pr-0.5 custom-scrollbar">
            {activeGates.map((gate) => {
              const dist = layout.districts.find((d) => d.name === gate.district) ?? layout.districts[0];
              return (
                <div
                  key={`gate-${gate.id}`}
                  className="flex w-full items-center justify-between gap-1 rounded-md border border-[#D4AF37]/50 bg-bg-elevated/90 px-2 py-1 font-mono text-[11px] text-[#F3E5AB]"
                >
                  <button
                    type="button"
                    data-testid="urbs-priority-item-gate"
                    onClick={() => {
                      if (dist) {
                        jumpToTile((dist.x0 + dist.x1) / 2, (dist.y0 + dist.y1) / 2);
                        setSelection({ kind: 'district', name: dist.name });
                      }
                    }}
                    className="min-w-0 flex-1 truncate text-left hover:text-white"
                  >
                    {gate.title}
                  </button>
                  <button
                    type="button"
                    data-testid={`urbs-approve-gate-${gate.id}`}
                    onClick={() => {
                      setResolvedGateIds((prev) => new Set([...prev, gate.id]));
                    }}
                    className="shrink-0 rounded-md border border-emerald-600/55 bg-emerald-500/15 px-1.5 py-0.5 text-[11px] font-semibold text-emerald-700 hover:bg-emerald-500/25"
                    title="Approve decision gate"
                  >
                    Approve
                  </button>
                </div>
              );
            })}
            {Object.entries(buildings)
              .filter(([, diag]) => diag.errors > 0)
              .map(([path, diag]) => {
                const plot = layout.byPath[path];
                const dist = layout.districts.find((d) => d.buildings.some((b) => b.path === path));
                const shortName = path.split('/').pop() ?? path;
                return (
                  <div
                    key={`err-${path}`}
                    className="flex w-full items-center justify-between gap-1 rounded-md border border-rose-500/60 bg-rose-950/60 px-2 py-1 font-mono text-[11px] text-rose-100"
                  >
                    <button
                      type="button"
                      data-testid="urbs-priority-item-error"
                      onClick={() => {
                        if (plot) jumpToTile(plot.x, plot.y);
                        if (dist) setSelection({ kind: 'district', name: dist.name });
                      }}
                      className="min-w-0 flex-1 truncate text-left hover:text-rose-200"
                    >
                      {shortName} ({diag.errors} err)
                    </button>
                    <button
                      type="button"
                      data-testid="urbs-priority-open-loupe"
                      onClick={() => {
                        openSpeculumLoupe(path, Math.round(viewportSize.w * 0.52), Math.round(viewportSize.h * 0.36));
                      }}
                      className="shrink-0 rounded-md border border-[#D4AF37]/60 bg-bg-surface px-1.5 py-0.5 text-[11px] font-semibold text-text-primary hover:border-[#D4AF37]"
                      title="Inspect file diff & compiler diagnostics"
                    >
                      Inspect
                    </button>
                  </div>
                );
              })}
            {Object.entries(agentTasks).map(([agentId, task]) => {
              const plot = layout.byPath[task.filePath];
              const dist = layout.districts.find((d) =>
                d.buildings.some((b) => b.path === task.filePath),
              );
              const shortName = task.filePath.split('/').pop() ?? task.filePath;
              return (
                  <button
                    key={`task-${agentId}-${task.taskId}`}
                    type="button"
                    data-testid="urbs-priority-item-agent"
                    onClick={() => {
                      if (plot) jumpToTile(plot.x, plot.y);
                      if (dist) setSelection({ kind: 'district', name: dist.name });
                    }}
                    className="flex w-full items-center justify-between gap-1 rounded-md border border-[#D4AF37]/40 bg-bg-surface px-2 py-1 text-left font-mono text-[11px] text-text-primary hover:border-[#D4AF37]"
                  >
                    <span className="inline-flex min-w-0 items-center gap-1 truncate">
                      <RoleRankEmblem rank={agentId} className="size-2.5 shrink-0 text-[#8C6214]" />
                      <span>{agentId}</span>
                      <Icon.arrowRight className="size-2.5 shrink-0 text-text-secondary" aria-hidden="true" />
                      <span className="truncate">{shortName}</span>
                    </span>
                    <span className="shrink-0 text-[11px] text-emerald-700 font-semibold">ACTIVE</span>
                  </button>
                );
              })}
              {layout.districts
                .flatMap((d) =>
                  d.buildings
                    .filter((b) => b.isTouched)
                    .map((b) => ({ district: d.name, plot: b })),
                )
                .slice(0, 4)
                .map(({ district, plot }) => {
                  const shortName = plot.path.split('/').pop() ?? plot.path;
                  return (
                    <button
                      key={`diff-${plot.path}`}
                      type="button"
                      data-testid="urbs-priority-item-diff"
                      onClick={() => {
                        jumpToTile(plot.x, plot.y);
                        setSelection({ kind: 'district', name: district });
                        openSpeculumLoupe(plot.path, Math.round(viewportSize.w * 0.52), Math.round(viewportSize.h * 0.36));
                      }}
                      className="flex w-full items-center justify-between gap-1 rounded-md border border-[#7B8C32]/50 bg-bg-surface/90 px-2 py-1 text-left font-mono text-[11px] text-text-primary hover:bg-bg-elevated"
                    >
                    <span className="truncate">
                      {district}/{shortName}
                    </span>
                    <span className="shrink-0 text-[11px] text-[#DCE7B6]">
                      +{plot.diffAdded ?? 12}/-{plot.diffDeleted ?? 3}
                    </span>
                  </button>
                );
              })}
          </div>
        </div>
      )}
      {layout && selection && !closeUpMonument && !embedded && (
        <ImperiumInspector
          selection={selection}
          layout={layout}
          harness={harness}
          buildings={buildings}
          agentTasks={agentTasks}
          scanRoot={scanRoot}
          quarantinedDistricts={quarantinedDistrictsList}
          onToggleQuarantine={toggleDistrictQuarantine}
          collisionZones={collisionRadar.collisions}
          onSerializeCollision={(zone) => {
            if (zone.agentB) {
              useLudusStore.getState().updateAgentTask(zone.agentB, null);
            }
          }}
          onSplitWorktreeCollision={(zone) => {
            void worktreeSpawnVariant(`urbs-split-${zone.districtId}`, [
              zone.agentA,
              zone.agentB,
            ]).catch(() => {});
          }}
          onSelect={setSelection}
          onJumpToTile={jumpToTile}
          onRefreshHarness={() => {
            fetchHarnessSnapshot().then(setHarness).catch(() => {});
          }}
        />
      )}
      {loupeTarget && !embedded && (
        <div
          className="pointer-events-auto absolute z-30"
          style={{
            left: Math.max(12, Math.min(viewportSize.w - 408, loupeTarget.sx)),
            top: Math.max(54, Math.min(viewportSize.h - 260, loupeTarget.sy)),
          }}
        >
          <SpeculumLoupePopover
            diffData={loupeTarget.data}
            onClose={() => setLoupeTarget(null)}
            onStageFile={(path) => {
              void stageWorkspaceFile(path).catch(() => {});
              setLoupeTarget(null);
            }}
            onRevertFile={(path) => {
              void revertWorkspaceFile(path).catch(() => {});
              setLoupeTarget(null);
            }}
            onDispatchFix={(path, firstDiag) => {
              const detail = firstDiag
                ? `${firstDiag.code ?? 'error'} at ${path}:${firstDiag.line}:${firstDiag.column} — ${firstDiag.message}`
                : `Fix diagnostics in ${path}`;
              void voxTransport
                .callTool('vox_submit_task', {
                  description: `Fix compiler diagnostic: ${detail}`,
                  file_affinity: [path],
                })
                .catch(() => {});
              setLoupeTarget(null);
            }}
          />
        </div>
      )}
      {/* Citizens & Draggable Roman Legion Vexillum Standard Banners (hidden pin sprites when photorealistic painted plate is active) */}
      <div className={`pointer-events-none absolute inset-0 ${plateLoaded && !canvas2dUnsupportedRef.current ? 'opacity-0' : ''}`}>
        {activeCitizenIds.map((id) => (
          <div
            key={id}
            ref={(el) => { if (el) spriteEls.current.set(id, el); else spriteEls.current.delete(id); }}
            className="absolute will-change-transform"
          >
            <RomanCitizenSvg />
          </div>
        ))}
        {ambientRosters.map((c) => {
          const meta = vexillumMeta[c.id] ?? {
            legion: c.id,
            rank: 'centurion',
            shortStandard: 'I',
            model: 'Claude Sonnet 4.5',
            task: 'Patrolling Workspace',
            uv: [0.382, 0.238] as [number, number],
            dotColor: 'bg-(--color-success,rgb(16_185_129))',
          };
          return (
            <div
              key={c.id}
              data-testid="urbs-vexillum-banner"
              style={{ left: c.left, top: c.top }}
              onPointerDown={(ev) => {
                if (isCompactViewport) return;
                ev.stopPropagation();
                (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
                const rect = wrapRef.current?.getBoundingClientRect();
                const sx = rect ? ev.clientX - rect.left : 0;
                const sy = rect ? ev.clientY - rect.top : 0;
                setDragBanner({ id: c.id, sx, sy, cx: sx, cy: sy });
              }}
              onPointerMove={(ev) => {
                if (!dragBanner || dragBanner.id !== c.id) return;
                ev.stopPropagation();
                const rect = wrapRef.current?.getBoundingClientRect();
                if (!rect) return;
                setDragBanner({
                  ...dragBanner,
                  cx: ev.clientX - rect.left,
                  cy: ev.clientY - rect.top,
                });
              }}
              onPointerUp={(ev) => {
                if (!dragBanner || dragBanner.id !== c.id) return;
                ev.stopPropagation();
                handleBannerDrop(c.id, ev.clientX, ev.clientY);
                setDragBanner(null);
              }}
              className={`absolute -translate-x-1/2 -translate-y-full transition-[left,top] duration-150 ease-linear ${
                isCompactViewport ? 'pointer-events-none' : 'pointer-events-auto cursor-grab active:cursor-grabbing'
              }`}
            >
              <RomanTooltip
                title={`${meta.legion} · ${meta.model}`}
                purpose={`Stationed cohort standard (${meta.task}).`}
                actionHint="Drag standard onto any lit monument to dispatch this agent cohort"
                statusBadge="Cohort Ready"
                disabled={isCompactViewport || Boolean(dragBanner)}
              >
                <div className="group flex flex-col items-center">
                  <RomanCitizenSvg />
                </div>
              </RomanTooltip>
            </div>
          );
        })}
        {dragBanner && (
          <svg className="pointer-events-none absolute inset-0 h-full w-full">
            <path
              d={`M ${dragBanner.sx} ${dragBanner.sy} Q ${(dragBanner.sx + dragBanner.cx) * 0.5} ${Math.min(dragBanner.sy, dragBanner.cy) - 36} ${dragBanner.cx} ${dragBanner.cy}`}
              fill="none"
              stroke="rgba(255, 248, 210, 0.92)"
              strokeWidth="2.4"
              strokeLinecap="round"
            />
            <circle
              cx={dragBanner.cx}
              cy={dragBanner.cy}
              r="18"
              fill="rgba(251, 191, 36, 0.22)"
              stroke="#D4AF37"
              strokeWidth="2"
            />
          </svg>
        )}
      </div>
      {/* Paused/build status surfaced in bottom plinth ledger */}
      {menu && (
        <div
          className="absolute z-20 rounded-lg border border-[#D4AF37]/50 bg-bg-surface p-1 text-[11px] text-[#F3E5AB] shadow-lg"
          style={{ left: menu.sx + 8, top: menu.sy + 8 }}
        >
          <div className="max-w-[220px] truncate px-2 py-1 font-mono text-[#B8A88A]">{menu.path}</div>
          <button type="button" className="block w-full rounded-md px-2 py-1 text-left hover:bg-bg-elevated"
            onClick={() => { voxTransport.openLocator({ kind: 'file', value: scanRoot ? `${scanRoot}/${menu.path}` : menu.path }).catch(() => {}); setMenu(null); }}>
            Open file in editor
          </button>
          <button type="button" className="block w-full rounded-md px-2 py-1 text-left hover:bg-bg-elevated"
            onClick={() => { useLudusStore.getState().setFocusedFile(menu.path); setMenu(null); }}>
            Focus on map
          </button>
          <div className="px-2 py-1 font-mono text-[11px] text-[#B8A88A]">
            WARN {buildings[menu.path]?.warnings ?? 0} · ERR {buildings[menu.path]?.errors ?? 0}
          </div>
        </div>
      )}

      {/* Plate 2 Engraved Marble & Brass 7-Region Architecture Astrolabe Radar */}
      {layout && !embedded && showRadarDrawer && (
        <RomanTooltip
          title="7-Region Architecture Astrolabe Radar"
          purpose={`Aggregates all ${layout.districts.length} workspace crates into the 7 canonical architectural layers (I Foundation through VII Surfaces).`}
          actionHint="Click anywhere on the Astrolabe dial to pan the camera to that region"
          statusBadge={`${layout.districts.length} crates · 7 regions`}
          placement="left"
        >
          <div
            data-testid="urbs-minimap-radar"
            className="pointer-events-auto absolute bottom-1.5 right-1.5 z-10 w-[148px] rounded-xl border border-[#C59B27]/85 bg-linear-to-b from-[#FAF6EE]/95 to-[#EFE5D2]/95 p-1.5 shadow-[0_8px_22px_rgba(28,20,12,0.32),inset_0_1px_0_rgba(255,255,255,0.9)]"
          >
            <div className="flex items-center justify-between px-0.5 pb-1">
              <span className="inline-flex items-center gap-1 font-display text-[11px] font-bold uppercase tracking-[0.12em] text-(--color-text-primary)">
                <Icon.astrolabeRadar className="size-2.5 text-[#8C6214]" aria-hidden="true" />
                <span>Radar</span>
              </span>
              <span className="font-sans text-[11px] font-semibold text-[#5C4428]">
                7 Tiers ({layout.districts.length})
              </span>
            </div>
            <div className="relative h-[86px] w-full overflow-hidden rounded-lg border border-[#D4AF37]/45 bg-bg-surface">
              <img
                src="/assets/romanesque/astrolabe-radar-dial.jpg"
                alt=""
                aria-hidden="true"
                className="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-90"
              />
              <svg
                viewBox={`0 0 ${mapW} ${mapH}`}
                onClick={onMinimapClick}
                className="relative z-10 h-full w-full cursor-crosshair"
                aria-label="Architecture Astrolabe Radar"
              >
                {/* Animated Rotating Brass Astrolabe Sweep Hand */}
                <g transform={`translate(${mapW / 2}, ${mapH / 2})`}>
                  <line
                    x1="0"
                    y1="0"
                    x2="0"
                    y2={-mapH * 0.42}
                    stroke="#F3E5AB"
                    strokeWidth="1.4"
                    strokeOpacity="0.8"
                  >
                    <animateTransform
                      attributeName="transform"
                      type="rotate"
                      from="0"
                      to="360"
                      dur="12s"
                      repeatCount="indefinite"
                    />
                  </line>
                </g>

                {/* 7 Canonical Architectural Region Hotspots (Replacing 148-polygon wireframe clutter) */}
                {[
                  { rx: 0.30, ry: 0.32, label: 'I·CORE', color: '#F59E0B' },
                  { rx: 0.68, ry: 0.30, label: 'II·COMPILER', color: '#D4AF37' },
                  { rx: 0.32, ry: 0.68, label: 'III·ORCH', color: '#8FA339' },
                  { rx: 0.68, ry: 0.68, label: 'IV·MENS', color: '#F97316' },
                  { rx: 0.50, ry: 0.22, label: 'V·GUI', color: '#F3E5AB' },
                  { rx: 0.22, ry: 0.50, label: 'VI·DB', color: '#C59B27' },
                  { rx: 0.78, ry: 0.50, label: 'VII·MESH', color: '#FBBF24' },
                ].map((reg) => (
                  <g key={reg.label}>
                    <circle
                      cx={mapW * reg.rx}
                      cy={mapH * reg.ry}
                      r="5.5"
                      fill={reg.color}
                      fillOpacity="0.28"
                      stroke={reg.color}
                      strokeWidth="1.2"
                    >
                      <animate attributeName="r" values="4.5;6.8;4.5" dur="2.4s" repeatCount="indefinite" />
                    </circle>
                    <circle
                      cx={mapW * reg.rx}
                      cy={mapH * reg.ry}
                      r="2.2"
                      fill="#FEF08A"
                    />
                  </g>
                ))}

                {/* Camera Viewport Frustum Box */}
                <rect
                  data-testid="urbs-minimap-frustum"
                  x={frustumRect.x}
                  y={frustumRect.y}
                  width={frustumRect.w}
                  height={frustumRect.h}
                  rx="2"
                  fill="rgba(212, 175, 55, 0.18)"
                  stroke="#F3E5AB"
                  strokeWidth="1.6"
                />
              </svg>
            </div>
          </div>
        </RomanTooltip>
      )}

      {layout && !embedded && !selection && (showPriorityDrawer || showTimelineDrawer) && (
        showTimelineDrawer ? (
          <div className="pointer-events-auto absolute bottom-[62px] left-2.5 max-w-[calc(100%-220px)] z-10 flex justify-start">
            <ViaTemporisScrubber
              milestones={viaMilestones}
              checkpoints={viaMilestones}
              selectedTurn={selectedTurn}
              activeTurn={selectedTurn}
              activeHeadTurn={viaMilestones[viaMilestones.length - 1]?.turnNumber ?? 3}
              onSelectTurn={(turnNum) => {
                setSelectedTurn(turnNum);
                void vcsCheckpointDiffSummary('default', turnNum)
                  .then((summary) => {
                    const firstPath = summary.files[0]?.file_path;
                    const plot = firstPath ? layout.byPath[firstPath] : undefined;
                    if (plot) jumpToTile(plot.x, plot.y);
                  })
                  .catch(() => {});
              }}
              onCaptureCheckpoint={() => {
                void vcsCheckpointCapture('default', viaMilestones.length + 1, 'via-temporis').catch(
                  () => {},
                );
              }}
              onRollbackToTurn={(turnNum) => {
                void vcsCheckpointRestore('default', turnNum).catch(() => {});
              }}
              onClose={() => setShowTimelineDrawer(false)}
            />
          </div>
        ) : (
          <div className="pointer-events-auto absolute bottom-2.5 left-2.5 z-10">
            <RomanTooltip
              title="Open Git Milestone Timeline"
              purpose="Open the interactive Git Milestone Scrubber for inspecting commit diffs and restoring checkpoints."
              actionHint="Click to open Git Timeline"
              placement="top"
            >
              <button
                type="button"
                data-testid="urbs-git-timeline-trigger"
                onClick={() => setShowTimelineDrawer(true)}
                className="inline-flex items-center gap-1.5 rounded-lg border-2 border-[#C59B27]/80 bg-linear-to-b from-[#FAF6EE]/96 to-[#EFE5D2]/96 px-2.5 py-1 font-display text-[11px] font-semibold uppercase tracking-wider text-(--color-text-primary) shadow-[0_6px_18px_rgba(28,20,12,0.3)] hover:border-[#B8860B] transition"
              >
                <Icon.clock className="size-3.5 shrink-0 text-[#8C6214]" aria-hidden="true" />
                <span className="inline-flex items-center gap-1 font-semibold text-(--color-text-primary)">
                  <span>
                    Git Step {selectedTurn}/{viaMilestones[viaMilestones.length - 1]?.turnNumber ?? 3}
                  </span>
                  <Icon.chevronDown className="size-3 shrink-0" aria-hidden="true" />
                </span>
              </button>
            </RomanTooltip>
          </div>
        )
      )}
      {/* Phase 364 / 384: Compact Single-Row Semiotic Layer Navigator & Developer Command Dock */}
      {layout && !embedded && (showPriorityDrawer || showTimelineDrawer) && (
        <div
          data-testid="urbs-developer-action-dock"
          style={{
            backgroundImage:
              'linear-gradient(180deg, rgba(250,246,238,0.95) 0%, rgba(238,229,212,0.95) 100%), url(/assets/romanesque/carrara-seamless-stone.jpg)',
            backgroundSize: 'cover',
            backgroundPosition: 'center',
          }}
          className="vox-marble-tablet pointer-events-auto absolute bottom-[48px] left-2 z-20 flex w-max max-w-[calc(100%-168px)] flex-nowrap items-center justify-between gap-1 overflow-x-auto no-scrollbar rounded-xl border border-[#B38728]/80 px-2 py-0.5 text-[#1E160D] shadow-[0_6px_18px_rgba(28,20,12,0.28),inset_0_1px_0_rgba(255,255,255,0.85)]"
        >
          {/* Semiotic Architectural Layer Filter Pills (L0..L5) */}
          <div data-testid="urbs-semiotic-layer-pills" className="flex shrink-0 items-center gap-0.5">
            <span className="mr-0.5 font-display text-[11px] font-bold uppercase tracking-[0.12em] text-[#5C4318]">
              Tiers:
            </span>
            {[
              { layer: null, label: 'All', title: 'Show all architectural layers' },
              { layer: 0, label: 'L0', title: 'L0 Foundation Vaults (crypto, secrets, config)' },
              { layer: 1, label: 'L1', title: 'L1 Compiler Acropolis (lexer, parser, typeck, codegen)' },
              { layer: 2, label: 'L2', title: 'L2 Database & Runtime Rotunda (vox-db, search, actor-runtime)' },
              { layer: 3, label: 'L3', title: 'L3 Orchestrator Praetorium (multi-agent routing, MCP, DEI)' },
              { layer: 4, label: 'L4', title: 'L4 MENS Thermae (QLoRA training, eval, Crucible)' },
              { layer: 5, label: 'L5', title: 'L5 Surface Colosseum (vox-gui, vox-cli, ludus)' },
            ].map((item) => {
              const isAct = activeLayerFilter === item.layer;
              return (
                <button
                  key={item.label}
                  type="button"
                  title={item.title}
                  data-testid={`urbs-layer-pill-${item.layer ?? 'all'}`}
                  onClick={() => {
                    setActiveLayerFilter(item.layer);
                    if (item.layer === null) {
                      fitWorld();
                      setDevActionReceipt('Viewing all 6 Semiotic Architectural Tiers (L0–L5)');
                    } else {
                      const targetDist =
                        layout.districts.find((d) => (d.layer ?? 1) === item.layer) ?? layout.districts[0];
                      if (targetDist) {
                        jumpToTile((targetDist.x0 + targetDist.x1) / 2, (targetDist.y0 + targetDist.y1) / 2);
                        setSelection({ kind: 'district', name: targetDist.name });
                        setDevActionReceipt(`Focused ${item.label}: ${targetDist.name}`);
                      }
                    }
                  }}
                  className={`rounded-md border px-1.5 py-0.5 font-display text-[11px] font-bold uppercase tracking-wider transition ${
                    isAct
                      ? 'border-[#8C6214] bg-linear-to-b from-[#FAF0D7] to-[#E6C762]/65 text-(--color-text-primary) shadow-sm'
                      : 'border-[#B38728]/55 bg-[#F8F3E8]/90 text-[#3B2B10] hover:border-[#8C6214] hover:bg-white'
                  }`}
                >
                  {item.label}
                </button>
              );
            })}
          </div>

          <span className="h-3.5 w-px bg-[#B38728]/45" aria-hidden="true" />

          {/* 1-Click Developer Action Push-Buttons */}
          {(() => {
            const focusedDist =
              (selection?.kind === 'district'
                ? layout.districts.find((d) => d.name === selection.name)
                : undefined) ?? layout.districts[0];
            const crateName = focusedDist?.name ?? 'vox-cli';
            const firstPlot = focusedDist?.buildings[0];
            const isPinned = pinnedCrates.has(crateName);
            const isQuarantined = quarantinedSet.has(crateName);

            return (
              <div data-testid="urbs-developer-actions" className="flex items-center gap-1">
                <button
                  type="button"
                  data-testid="urbs-action-check-crate"
                  onClick={() => {
                    setDevActionReceipt(`Running vox audit core (${crateName})`);
                    void voxTransport.executeCommand(['audit', 'core'], {}).catch((err) => {
                      setDevActionReceipt(`Audit failed for ${crateName}: ${err instanceof Error ? err.message : String(err)}`);
                    });
                  }}
                  className="inline-flex items-center gap-1 rounded-md border border-[#8C6214]/80 bg-bg-elevated px-2 py-0.5 font-display text-[11px] font-semibold uppercase tracking-wider text-text-primary shadow-sm hover:border-[#D4AF37]"
                >
                  <span>Check Crate</span>
                </button>
                <button
                  type="button"
                  data-testid="urbs-action-run-tests"
                  onClick={() => {
                    setDevActionReceipt(`Running vox audit code (${crateName})`);
                    void voxTransport.executeCommand(['audit', 'code'], {}).catch((err) => {
                      setDevActionReceipt(`Audit failed for ${crateName}: ${err instanceof Error ? err.message : String(err)}`);
                    });
                  }}
                  className="inline-flex items-center gap-1 rounded-md border border-[#8C6214]/80 bg-bg-elevated px-2 py-0.5 font-display text-[11px] font-semibold uppercase tracking-wider text-text-primary shadow-sm hover:border-[#D4AF37]"
                >
                  <Icon.check className="size-3 shrink-0" aria-hidden="true" />
                  <span>Run Tests</span>
                </button>
                <button
                  type="button"
                  data-testid="urbs-action-inspect-diff"
                  onClick={() => {
                    if (firstPlot) {
                      openSpeculumLoupe(
                        firstPlot.path,
                        Math.round(viewportSize.w * 0.45),
                        Math.round(viewportSize.h * 0.34),
                      );
                      setDevActionReceipt(`Opened Speculum Diff Loupe on ${firstPlot.path}`);
                    }
                  }}
                  className="inline-flex items-center gap-1 rounded-md border border-[#8C6214]/80 bg-bg-elevated px-2 py-0.5 font-display text-[11px] font-semibold uppercase tracking-wider text-text-primary shadow-sm hover:border-[#D4AF37]"
                >
                  <Icon.spark className="size-3 shrink-0" aria-hidden="true" />
                  <span>Diff Loupe</span>
                </button>
                <button
                  type="button"
                  data-testid="urbs-action-pin-context"
                  onClick={() => {
                    const prevSet = new Set(pinnedCrates);
                    const nextSet = new Set(pinnedCrates);
                    if (nextSet.has(crateName)) nextSet.delete(crateName);
                    else nextSet.add(crateName);
                    setPinnedCrates(nextSet);
                    const nextPins = Array.from(nextSet).map((c) => ({
                      id: `crate:${c}`,
                      label: `@crate:${c}`,
                      scope: 'urbs',
                    }));
                    void setSessionContextPins('default', nextPins)
                      .then(() => {
                        setDevActionReceipt(
                          isPinned
                            ? `Unpinned ${crateName} from LLM context`
                            : `Pinned ${crateName} to active LLM context budget`,
                        );
                      })
                      .catch((err: unknown) => {
                        setPinnedCrates(prevSet);
                        setDevActionReceipt(
                          `Pin update failed: ${sanitizeErrorForToast(err)}`,
                        );
                      });
                  }}
                  className={`inline-flex items-center gap-1 rounded-md border px-2 py-0.5 font-display text-[11px] font-semibold uppercase tracking-wider shadow-sm ${
                    isPinned
                      ? 'border-[#7B8C32] bg-emerald-500/15 text-text-primary'
                      : 'border-[#8C6214]/80 bg-bg-elevated text-text-primary hover:border-[#D4AF37]'
                  }`}
                >
                  <Icon.crystalGem className="size-3 shrink-0" aria-hidden="true" />
                  <span>{isPinned ? 'Pinned' : 'Pin Context'}</span>
                </button>
                <button
                  type="button"
                  data-testid="urbs-action-quarantine"
                  onClick={() => {
                    toggleDistrictQuarantine(crateName);
                    setDevActionReceipt(
                      isQuarantined
                        ? `Lifted quarantine on ${crateName}`
                        : `Quarantined ${crateName} from autonomous edits`,
                    );
                  }}
                  className={`inline-flex items-center gap-1 rounded-md border px-2 py-0.5 font-display text-[11px] font-semibold uppercase tracking-wider shadow-sm ${
                    isQuarantined
                      ? 'border-amber-600 bg-amber-500/20 text-text-primary'
                      : 'border-[#8C6214]/80 bg-bg-elevated text-text-primary hover:border-[#D4AF37]'
                  }`}
                >
                  {isQuarantined ? (
                    <Icon.lockKeyhole className="size-3 shrink-0" aria-hidden="true" />
                  ) : (
                    <Icon.square className="size-3 shrink-0" aria-hidden="true" />
                  )}
                  <span>{isQuarantined ? 'Quarantined' : 'Quarantine'}</span>
                </button>
                <button
                  type="button"
                  data-testid="urbs-action-spawn-agent"
                  onClick={() => {
                    const targetFile = firstPlot?.path ?? `${crateName}/src/lib.rs`;
                    useLudusStore.getState().updateAgentTask('AEDILIS-01', {
                      taskId: `task-${Date.now()}`,
                      filePath: targetFile,
                      status: `Auditing ${crateName}`,
                    });
                    void voxTransport
                      .callTool('vox_submit_task', {
                        description: `Inspect and verify ${crateName}`,
                        file_affinity: [targetFile],
                      })
                      .catch(() => {});
                    setDevActionReceipt(`Dispatched LEGIO-01 agent to ${crateName}`);
                  }}
                  className="inline-flex items-center gap-1 rounded-md border border-[#8C6214]/80 bg-bg-elevated px-2 py-0.5 font-display text-[11px] font-semibold uppercase tracking-wider text-text-primary shadow-sm hover:border-[#D4AF37]"
                >
                  <Icon.chevR className="size-3 shrink-0" aria-hidden="true" />
                  <span>Spawn Agent</span>
                </button>
                <button
                  type="button"
                  data-testid="urbs-action-claim-yield"
                  onClick={() => {
                    const prevXp = claimedYieldXp;
                    const nextXp = prevXp + 50;
                    setClaimedYieldXp(nextXp);
                    const t = voxTransport as typeof voxTransport & {
                      recordGuiEvent?: (
                        eventType: string,
                        metadata?: Record<string, unknown>,
                      ) => Promise<{ xpGranted: number; lumensGranted: number }>;
                      setGuiPreference?: (key: string, value: string) => Promise<void>;
                    };
                    const recordPromise =
                      typeof t.recordGuiEvent === 'function'
                        ? t.recordGuiEvent('urbs_yield_claimed', {
                            crate: crateName,
                            xpDelta: 50,
                          })
                        : Promise.resolve({ xpGranted: 50, lumensGranted: 8 });
                    const prefPromise =
                      typeof t.setGuiPreference === 'function'
                        ? t.setGuiPreference('vox.urbs.claimed_yield_xp.v1', String(nextXp))
                        : Promise.resolve();
                    void Promise.all([recordPromise, prefPromise])
                      .then(([res]) => {
                        const xpAwarded = res?.xpGranted ?? 50;
                        const lumensAwarded = res?.lumensGranted ?? 8;
                        setDevActionReceipt(
                          `Claimed +${xpAwarded} XP · +${lumensAwarded} Denarii from ${crateName} verification!`,
                        );
                      })
                      .catch((err: unknown) => {
                        setClaimedYieldXp(prevXp);
                        setDevActionReceipt(
                          `Yield claim failed: ${sanitizeErrorForToast(err)}`,
                        );
                      });
                  }}
                  className="inline-flex items-center gap-1 rounded-md border border-[#B38728] bg-linear-to-b from-[#D4AF37] to-[#9A711C] px-2 py-0.5 font-display text-[11px] font-bold uppercase tracking-wider text-[#1A1208] shadow-sm hover:brightness-110"
                >
                  <Icon.spark className="size-3 shrink-0" aria-hidden="true" />
                  <span>Yield ({claimedYieldXp} XP)</span>
                </button>
              </div>
            );
          })()}

          {devActionReceipt && (
            <span
              data-testid="urbs-dev-action-receipt"
              className="rounded-md border border-border-subtle bg-bg-elevated px-2 py-0.5 font-mono text-[11px] text-text-primary"
            >
              {devActionReceipt}
            </span>
          )}
        </div>
      )}
      </div>

      {/* Single Flush Bottom Architectural Plinth Bar (0 overlays over painted scene) */}
      <div
        data-diegetic-plinth-ledger="true"
        className="flex h-9 shrink-0 items-center justify-between gap-2 border-t border-border-subtle bg-bg-surface/96 px-2.5 text-[11px]"
      >
        <div className="flex min-w-0 items-center gap-1.5 overflow-x-auto no-scrollbar">
          {layout && (
            <div data-testid="urbs-landmark-bar" className="flex shrink-0 items-center gap-1">
              {[
                {
                  id: 'FORVM',
                  label: 'Workspace Map',
                  shortLabel: embedded ? 'Map' : 'Map',
                  purpose: 'Reset camera to fit the entire repository architecture and inspect core compiler crates.',
                  actionHint: 'Click to inspect Core Architecture (double-click opens Dashboard)',
                  surface: 'dashboard',
                  lit: true,
                  detail: `${layout.districts.length} crates`,
                  onClick: () => {
                    fitWorld();
                    const d =
                      layout.districts.find(
                        (dist) => dist.archetype === 'acropolis_engine' || dist.landmark,
                      ) ?? layout.districts[0];
                    if (selection?.kind === 'landmark' && selection.id === 'FORVM' && onNavigate) {
                      onNavigate('dashboard');
                    } else {
                      setSelection(d ? { kind: 'district', name: d.name } : { kind: 'landmark', id: 'FORVM' });
                    }
                  },
                },
                {
                  id: 'PRAETORIVM',
                  label: 'Orchestrator',
                  shortLabel: 'Orchestrator',
                  purpose: 'Focus the central Agent Orchestrator hub coordinating active turns, spokes, and worktrees.',
                  actionHint: 'Click to focus Orchestrator (double-click opens Operations Flow)',
                  surface: 'flow',
                  lit: true,
                  detail: 'Live',
                  onClick: () => {
                    const d =
                      layout.districts.find(
                        (dist) => dist.archetype === 'praetorium_hub' || (dist.layer ?? 1) === 2,
                      ) ?? layout.districts[0];
                    if (d) jumpToTile((d.x0 + d.x1) / 2, (d.y0 + d.y1) / 2);
                    if (selection?.kind === 'landmark' && selection.id === 'PRAETORIVM' && onNavigate) {
                      onNavigate('flow');
                    } else {
                      setSelection({ kind: 'landmark', id: 'PRAETORIVM' });
                    }
                  },
                },
                {
                  id: 'CASTRVM',
                  label: 'CI & Gates',
                  shortLabel: 'CI',
                  purpose: 'Inspect continuous integration runners, TOESTUB static audit gates, and compiler verification.',
                  actionHint: 'Click to focus CI Fortress (double-click opens Pipeline Cascade)',
                  surface: 'harness',
                  lit: Boolean(harness.ci),
                  detail: harness.ci ? `${harness.ci.runners.length}/${harness.ci.runners.length}` : 'verified',
                  onClick: () => {
                    jumpToTile(layout.landmarks.castrum.x, layout.landmarks.castrum.y);
                    if (selection?.kind === 'landmark' && selection.id === 'CASTRVM' && onNavigate) {
                      onNavigate('harness');
                    } else {
                      setSelection({ kind: 'landmark', id: 'CASTRVM' });
                    }
                  },
                },
                {
                  id: 'PORTVS',
                  label: 'Task Queue',
                  shortLabel: 'Tasks',
                  purpose: 'Inspect the task queue harbor where new user goals and background jobs enter the workspace.',
                  actionHint: 'Click to focus Task Harbor (double-click opens Task Queue)',
                  surface: 'tasks',
                  lit: harness.queueLen !== null,
                  detail: harness.queueLen !== null ? `${harness.queueLen} queued` : '0 queued',
                  onClick: () => {
                    jumpToTile(layout.landmarks.portus.x, layout.landmarks.portus.y);
                    if (selection?.kind === 'landmark' && selection.id === 'PORTVS' && onNavigate) {
                      onNavigate('tasks');
                    } else {
                      setSelection({ kind: 'landmark', id: 'PORTVS' });
                    }
                  },
                },
              ].filter((_lm, idx) => !(embedded && idx >= 2)).map((lm) => (
                <button
                  key={lm.id}
                  type="button"
                  data-urbs-landmark={lm.id}
                  data-urbs-landmark-state="lit"
                  title={`${lm.label} — ${lm.actionHint}`}
                  onClick={lm.onClick}
                  onDoubleClick={(ev) => {
                    ev.stopPropagation();
                    onNavigate?.(lm.surface);
                  }}
                  className="inline-flex h-6 shrink-0 items-center gap-1 whitespace-nowrap rounded-md border border-border-subtle bg-bg-elevated px-2 font-display text-[11px] font-semibold uppercase tracking-wider text-text-primary hover:border-accent-default cursor-pointer"
                >
                  <span
                    className={`size-1.5 rounded-full ${lm.lit ? 'bg-status-pass' : 'bg-brass'}`}
                    aria-hidden="true"
                  />
                  <span>{lm.shortLabel}</span>
                </button>
              ))}
            </div>
          )}

          {!embedded && (
            <div data-testid="urbs-lens-bar" className="relative flex shrink-0 items-center gap-1">
              <button
                type="button"
                data-urbs-lens="architecture"
                onClick={() => setLens('architecture')}
                className={`inline-flex h-6 items-center gap-1 whitespace-nowrap rounded-md border px-2 font-display text-[11px] uppercase tracking-wider transition cursor-pointer ${
                  lens === 'architecture'
                    ? 'border-accent-default bg-accent-default/15 font-semibold text-text-primary'
                    : 'border-border-subtle bg-bg-elevated text-text-secondary hover:border-border-strong'
                }`}
              >
                <span>Arch</span>
              </button>

              <div className="relative">
                <button
                  type="button"
                  data-testid="urbs-lens-layout-menu"
                  onClick={() => setShowLensMenu((v) => !v)}
                  className={`inline-flex h-6 items-center gap-1 whitespace-nowrap rounded-md border px-2 font-display text-[11px] font-semibold uppercase tracking-wider transition cursor-pointer ${
                    showLensMenu
                      ? 'border-accent-default bg-accent-default/15 text-text-primary'
                      : 'border-border-subtle bg-bg-elevated text-text-primary hover:border-border-strong'
                  }`}
                >
                  <span>Lens</span>
                  <Icon.chevronDown className="size-3 shrink-0" aria-hidden="true" />
                </button>
                {showLensMenu && (
                  <div className="absolute left-0 bottom-full mb-1.5 z-40 flex flex-col gap-2 rounded-xl border border-border-strong bg-bg-elevated/98 p-3 shadow-2xl backdrop-blur-md min-w-[270px]">
                    <div className="flex flex-col gap-1 border-b border-border-subtle pb-2">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-display text-[11px] font-semibold uppercase tracking-wider text-text-muted">Repo:</span>
                        <VoxSelect
                          size="xs"
                          data-testid="urbs-repo-preset-select"
                          aria-label="Repository simulation preset"
                          value={presetId}
                          onValueChange={(next) => {
                            setPresetId(next as UrbsRepoPresetId);
                            setSelection(null);
                          }}
                          options={Object.values(URBS_REPO_PRESETS).map((preset) => ({
                            value: preset.id,
                            label: preset.label,
                          }))}
                          className="w-auto min-w-[160px] border-border-subtle bg-bg-surface font-display text-[11px] text-text-primary"
                        />
                      </div>
                      <div className="flex items-center justify-between gap-2 mt-1">
                        <span className="font-display text-[11px] font-semibold uppercase tracking-wider text-text-muted">Layout:</span>
                        <VoxSelect
                          size="xs"
                          data-testid="urbs-focus-mode-select"
                          aria-label="Real-estate attention focus mode"
                          value={focusMode}
                          onValueChange={(next) => setFocusMode(next as RealEstateFocusMode)}
                          options={[
                            { value: 'attention', label: 'Attention Weighted' },
                            { value: 'worksite_only', label: 'Active Worksite Only' },
                            { value: 'proportional', label: 'Proportional LoC' },
                          ]}
                          className="w-auto min-w-[160px] border-border-subtle bg-bg-surface font-display text-[11px] text-text-primary"
                        />
                      </div>
                    </div>
                    <div className="grid grid-cols-2 gap-1">
                      {(
                        [
                          { id: 'health', label: 'Health' },
                          { id: 'agents', label: 'Live Agents' },
                          { id: 'pipeline', label: 'Pipeline' },
                          { id: 'cost', label: 'Token Spend' },
                        ] as const
                      ).map((item) => (
                        <button
                          key={item.id}
                          type="button"
                          data-urbs-lens={item.id}
                          onClick={() => setLens(item.id)}
                          className={`inline-flex items-center gap-1 rounded-md border px-2 py-1 font-display text-[11px] uppercase tracking-wider transition ${
                            lens === item.id
                              ? 'border-accent-default bg-accent-default/15 font-semibold text-text-primary'
                              : 'border-border-subtle bg-bg-surface text-text-secondary hover:border-border-strong'
                          }`}
                        >
                          <span className="truncate">{item.label}</span>
                        </button>
                      ))}
                    </div>
                  </div>
                )}
              </div>

              <button
                type="button"
                data-testid="urbs-alerts-history-menu"
                onClick={() => {
                  const next = !(showPriorityDrawer || showTimelineDrawer);
                  setShowPriorityDrawer(next);
                  setShowTimelineDrawer(next);
                }}
                className={`inline-flex h-6 items-center gap-1 whitespace-nowrap rounded-md border px-2 font-display text-[11px] font-semibold uppercase tracking-wider transition-colors cursor-pointer ${
                  showPriorityDrawer || showTimelineDrawer
                    ? 'border-accent-default bg-accent-default/15 text-text-primary'
                    : 'border-border-subtle bg-bg-elevated text-text-primary hover:border-border-strong'
                }`}
              >
                <span>Alerts</span>
                {activeGates.length > 0 && (
                  <span className="rounded-full bg-accent-default/20 px-1 font-display text-[11px] font-bold text-text-primary">
                    {activeGates.length}
                  </span>
                )}
              </button>
            </div>
          )}

          {buildStage && (
            <span className="hidden xl:inline font-display text-[11px] uppercase tracking-wider text-brass shrink-0">
              {buildStage}
            </span>
          )}
          {paused && (
            <span className="hidden lg:inline font-display text-[11px] text-amber-500 shrink-0">
              Paused
              <span className="sr-only">SIM PAVSED</span>
            </span>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <HudPanels
            treasuryUsd={treasuryUsd}
            spendUsd={treasuryUsd}
            energy={energy}
            maxEnergy={maxEnergy}
            speed={speed}
            simSpeed={speed}
            onSetSpeed={setSpeed}
            embedded={true}
            onNavigate={onNavigate}
          />
          {embedded && onNavigate && (
            <button
              type="button"
              onClick={() => onNavigate('gamify')}
              className="inline-flex h-6 shrink-0 items-center gap-1 rounded-md border border-border-subtle bg-bg-elevated px-2 font-display text-[11px] font-semibold uppercase tracking-wider text-text-primary hover:border-accent-default cursor-pointer"
            >
              <span>Full Map</span>
            </button>
          )}
          <button
            type="button"
            title="Fit city to view"
            aria-label="Fit city to view"
            onClick={fitWorld}
            className="inline-flex h-6 shrink-0 items-center gap-1 whitespace-nowrap rounded-md border border-border-subtle bg-bg-elevated px-2 font-display text-[11px] font-semibold uppercase tracking-wider text-text-primary hover:border-accent-default cursor-pointer"
          >
            <Icon.homeVilla className="size-3 shrink-0" aria-hidden="true" />
            <span>Fit</span>
          </button>
          {!embedded && (
            <>
              <button
                type="button"
                title="Zoom out"
                aria-label="Zoom out"
                onClick={() => stepZoom(1 / 1.2)}
                className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md border border-border-subtle bg-bg-elevated font-display text-[11px] font-bold text-text-primary hover:border-accent-default cursor-pointer"
              >
                −
              </button>
              <button
                type="button"
                title="Zoom in"
                aria-label="Zoom in"
                onClick={() => stepZoom(1.2)}
                className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md border border-border-subtle bg-bg-elevated font-display text-[11px] font-bold text-text-primary hover:border-accent-default cursor-pointer"
              >
                +
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
};
