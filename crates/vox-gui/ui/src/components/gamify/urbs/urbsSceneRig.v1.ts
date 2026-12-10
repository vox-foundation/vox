/**
 * Perspective Image-UV Scene Rig for `v104-urbs-polychrome-roma-{carrara,slate}.webp` (`WATER-MASK-01`).
 *
 * Every coordinate `[u, v]` is normalized in `[0, 1] x [0, 1]` relative to the rendered panorama
 * rectangle (`computeSafePanoramaRect`) inside `LudusSandbox`, ensuring zero parallax separation and
 * zero water/crowd pixels leaking outside painted stone basins, canals, or streets.
 */

export type UvPoint = readonly [number, number];

export interface UvBoundsRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface UrbsWaterPolygonSpec {
  id: 'aqueductTrough' | 'fountainBasin' | 'portusHarborWater';
  polygonUv: readonly UvPoint[];
  /** Oriented centerline `[source -> outfall]` along true perspective slope of water channel. */
  flowAxisUv: readonly UvPoint[];
  kind: 'aqueduct' | 'fountain' | 'harbor';
}

export interface UrbsStreetSplineSpec {
  id:
    | 'viaTemplum'
    | 'gradusAcropolis'
    | 'forumNymphaeum'
    | 'plateaBibliotheca'
    | 'viaAmphitheatrum'
    | 'ripaPortus';
  district: 'compiler' | 'orchestrator' | 'scientia' | 'mens' | 'castrum' | 'portus';
  caste: 'artisan' | 'senator' | 'scholar' | 'legionary';
  uvPoints: readonly UvPoint[];
  minWorkersIdle: number;
  maxWorkersBusy: number;
}

export interface UrbsSkyFlockSpec {
  id: string;
  centerUv: UvPoint;
  rxUv: number;
  ryUv: number;
  birdCount: number;
  cyclesPerPeriod: number;
  tiltRad: number;
}

export interface UrbsTelemetryProfile {
  compilerLoad: number;
  orchestratorLoad: number;
  scientiaLoad: number;
  mensLoad: number;
  castrumLoad: number;
  portusLoad: number;
  aqueductFlow: number;
  isDarkPlate: boolean;
}

function makeEllipseUv(cx: number, cy: number, rx: number, ry: number, segments = 20): UvPoint[] {
  const pts: UvPoint[] = [];
  for (let i = 0; i < segments; i++) {
    const a = (i / segments) * Math.PI * 2;
    pts.push([Number((cx + Math.cos(a) * rx).toFixed(4)), Number((cy + Math.sin(a) * ry).toFixed(4))]);
  }
  return pts;
}

/**
 * Exact water containment polygons calibrated to `v104-urbs-polychrome-roma-{carrara,slate}.webp`.
 * All water caustics, foam crests, ripples, and waterfall sprays clip strictly inside these shapes.
 */
export const URBS_WATER_CHANNEL_POLYGONS: readonly UrbsWaterPolygonSpec[] = [
  {
    id: 'aqueductTrough',
    polygonUv: [
      [0.435, 0.398],
      [0.453, 0.402],
      [0.227, 0.996],
      [0.184, 0.996],
    ],
    flowAxisUv: [
      [0.443, 0.414],
      [0.365, 0.592],
      [0.285, 0.795],
      [0.212, 0.984],
    ],
    kind: 'aqueduct',
  },
  {
    id: 'fountainBasin',
    polygonUv: makeEllipseUv(0.436, 0.835, 0.032, 0.021, 20),
    flowAxisUv: [
      [0.436, 0.818],
      [0.436, 0.850],
    ],
    kind: 'fountain',
  },
  {
    id: 'portusHarborWater',
    polygonUv: [
      [0.652, 0.996],
      [0.692, 0.908],
      [0.764, 0.838],
      [0.860, 0.758],
      [0.906, 0.678],
      [0.896, 0.548],
      [0.924, 0.538],
      [0.998, 0.592],
      [0.998, 0.996],
    ],
    flowAxisUv: [
      [0.925, 0.595],
      [0.885, 0.755],
      [0.745, 0.915],
    ],
    kind: 'harbor',
  },
];

/**
 * Foreground roof and masonry silhouettes subtracted via `"evenodd"` winding clip
 * so animated pedestrians and riders walk naturally behind foreground structures.
 */
export const URBS_FOREGROUND_OCCLUSION_POLYGONS: readonly (readonly UvPoint[])[] = [
  // Foreground terracotta gable roof south-center
  [
    [0.310, 0.998],
    [0.340, 0.882],
    [0.470, 0.902],
    [0.468, 0.998],
  ],
  // Harbor stone warehouse roof
  [
    [0.532, 0.972],
    [0.584, 0.782],
    [0.638, 0.804],
    [0.606, 0.992],
  ],
  // Elevated stone aqueduct piers & channel parapet
  [
    [0.180, 0.998],
    [0.433, 0.396],
    [0.466, 0.415],
    [0.462, 0.505],
    [0.258, 0.998],
  ],
];

/**
 * Perspective road/plaza splines paired to Vox functional subsystems.
 * Idle baseline shows gentle ambient patrol (`2..3` per route); active load increases both density and pace.
 */
export const URBS_STREET_SPLINES: readonly UrbsStreetSplineSpec[] = [
  {
    id: 'viaTemplum',
    district: 'compiler',
    caste: 'artisan',
    uvPoints: [
      [0.152, 0.838],
      [0.232, 0.686],
      [0.312, 0.556],
      [0.378, 0.456],
    ],
    minWorkersIdle: 2,
    maxWorkersBusy: 10,
  },
  {
    id: 'gradusAcropolis',
    district: 'compiler',
    caste: 'artisan',
    uvPoints: [
      [0.168, 0.232],
      [0.218, 0.240],
      [0.254, 0.266],
    ],
    minWorkersIdle: 2,
    maxWorkersBusy: 7,
  },
  {
    id: 'forumNymphaeum',
    district: 'orchestrator',
    caste: 'senator',
    uvPoints: [
      [0.384, 0.842],
      [0.418, 0.768],
      [0.486, 0.746],
      [0.514, 0.654],
    ],
    minWorkersIdle: 3,
    maxWorkersBusy: 14,
  },
  {
    id: 'plateaBibliotheca',
    district: 'scientia',
    caste: 'scholar',
    uvPoints: [
      [0.494, 0.614],
      [0.536, 0.586],
      [0.576, 0.606],
    ],
    minWorkersIdle: 2,
    maxWorkersBusy: 9,
  },
  {
    id: 'viaAmphitheatrum',
    district: 'castrum',
    caste: 'legionary',
    uvPoints: [
      [0.596, 0.666],
      [0.648, 0.506],
      [0.664, 0.396],
      [0.642, 0.336],
    ],
    minWorkersIdle: 2,
    maxWorkersBusy: 12,
  },
  {
    id: 'ripaPortus',
    district: 'portus',
    caste: 'artisan',
    uvPoints: [
      [0.618, 0.886],
      [0.686, 0.824],
      [0.784, 0.746],
      [0.864, 0.666],
    ],
    minWorkersIdle: 2,
    maxWorkersBusy: 11,
  },
];

/** Closed-loop sky crow flocks wheeling clear of temple roofs (`v in [0.03, 0.13]`). */
export const URBS_SKY_FLOCKS: readonly UrbsSkyFlockSpec[] = [
  {
    id: 'flock-acropolis',
    centerUv: [0.365, 0.068],
    rxUv: 0.095,
    ryUv: 0.022,
    birdCount: 5,
    cyclesPerPeriod: 1,
    tiltRad: -0.18,
  },
  {
    id: 'flock-colosseum',
    centerUv: [0.745, 0.088],
    rxUv: 0.105,
    ryUv: 0.025,
    birdCount: 4,
    cyclesPerPeriod: 1,
    tiltRad: 0.22,
  },
];

export const URBS_MONUMENT_EMITTERS = {
  compilerCraneUv: [0.232, 0.178] as UvPoint,
  compilerBraziersUv: [
    [0.145, 0.218] as UvPoint,
    [0.205, 0.208] as UvPoint,
  ],
  mensKilnFireUv: [0.774, 0.718] as UvPoint,
  mensKilnSmokeBaseUv: [0.774, 0.708] as UvPoint,
  libraryLampsUv: [
    [0.512, 0.515] as UvPoint,
    [0.542, 0.512] as UvPoint,
    [0.572, 0.515] as UvPoint,
  ],
  colosseumPennantsUv: [
    [0.785, 0.188] as UvPoint,
    [0.828, 0.185] as UvPoint,
    [0.872, 0.187] as UvPoint,
    [0.912, 0.195] as UvPoint,
  ],
  portusMastPennantsUv: [
    [0.855, 0.842] as UvPoint,
    [0.912, 0.742] as UvPoint,
    [0.958, 0.775] as UvPoint,
  ],
  pantheonOculusUv: [0.558, 0.105] as UvPoint,
} as const;

export function traceUvPolygon(
  ctx: CanvasRenderingContext2D,
  bounds: UvBoundsRect,
  polygonUv: readonly UvPoint[],
): void {
  if (polygonUv.length < 3) return;
  const [u0, v0] = polygonUv[0]!;
  ctx.moveTo(bounds.x + u0 * bounds.width, bounds.y + v0 * bounds.height);
  for (let i = 1; i < polygonUv.length; i++) {
    const [u, v] = polygonUv[i]!;
    ctx.lineTo?.(bounds.x + u * bounds.width, bounds.y + v * bounds.height);
  }
  ctx.closePath?.();
}

/** Clips an `evenodd` region covering the panorama minus foreground roof/aqueduct occluders. */
export function applyForegroundOcclusionClip(
  ctx: CanvasRenderingContext2D,
  bounds: UvBoundsRect,
): void {
  if (typeof ctx.clip !== 'function') return;
  ctx.beginPath();
  ctx.rect?.(bounds.x, bounds.y, bounds.width, bounds.height);
  for (const poly of URBS_FOREGROUND_OCCLUSION_POLYGONS) {
    traceUvPolygon(ctx, bounds, poly);
  }
  try {
    (ctx as CanvasRenderingContext2D & { clip: (rule?: CanvasFillRule) => void }).clip('evenodd');
  } catch {
    ctx.clip();
  }
}

export function pointInUvPolygon(u: number, v: number, polygonUv: readonly UvPoint[]): boolean {
  let inside = false;
  for (let i = 0, j = polygonUv.length - 1; i < polygonUv.length; j = i++) {
    const [xi, yi] = polygonUv[i]!;
    const [xj, yj] = polygonUv[j]!;
    const intersect = yi > v !== yj > v && u < ((xj - xi) * (v - yi)) / (yj - yi + 1e-12) + xi;
    if (intersect) inside = !inside;
  }
  return inside;
}
