/**
 * Perspective Image-UV Scene Rig for `v104-aqueduct-castellum-{carrara,slate}.webp` (`WATER-MASK-03`).
 *
 * Calibrated independently for the sunlit Carrara Castellum Divisorium (`carrara`) and nocturnal
 * oil-lamp Castellum (`slate`) plates so every waterfall, ripple, caustic ribbon, and brazier flame
 * stays 100% locked inside real stone channels without bleeding across masonry piers.
 */

import type { UvBoundsRect, UvPoint } from '../../gamify/urbs/urbsSceneRig.v1';

export interface CastellumChannelSpec {
  id: 'cursusI' | 'cursusII' | 'cursusIII';
  tierKey: 'fast' | 'standard' | 'deep';
  gateKey: 'ast' | 'typeck' | 'toestub';
  polygonUv: readonly UvPoint[];
  flowLineUv: readonly UvPoint[];
  waterfallDropUv?: UvPoint;
  cascadeColor: string;
}

export interface CastellumPlateRig {
  variant: 'carrara' | 'slate';
  channels: readonly CastellumChannelSpec[];
  lowerTroughPolygonUv: readonly UvPoint[];
  lowerTroughFlowUv: readonly UvPoint[];
  torchAnchorsUv: readonly UvPoint[];
}

export const CASTELLUM_RIG_CARRARA: CastellumPlateRig = {
  variant: 'carrara',
  channels: [
    {
      id: 'cursusI',
      tierKey: 'fast',
      gateKey: 'ast',
      polygonUv: [
        [0.345, 0.465],
        [0.398, 0.465],
        [0.545, 0.855],
        [0.555, 0.965],
        [0.435, 0.975],
        [0.415, 0.865],
      ],
      flowLineUv: [
        [0.372, 0.485],
        [0.438, 0.675],
        [0.488, 0.860],
        [0.495, 0.955],
      ],
      waterfallDropUv: [0.488, 0.885],
      cascadeColor: 'rgba(224, 247, 250, 0.85)',
    },
    {
      id: 'cursusII',
      tierKey: 'standard',
      gateKey: 'typeck',
      polygonUv: [
        [0.450, 0.452],
        [0.505, 0.450],
        [0.702, 0.832],
        [0.712, 0.948],
        [0.600, 0.958],
        [0.592, 0.842],
      ],
      flowLineUv: [
        [0.478, 0.470],
        [0.568, 0.655],
        [0.646, 0.838],
        [0.652, 0.935],
      ],
      waterfallDropUv: [0.646, 0.865],
      cascadeColor: 'rgba(186, 230, 253, 0.88)',
    },
    {
      id: 'cursusIII',
      tierKey: 'deep',
      gateKey: 'toestub',
      polygonUv: [
        [0.542, 0.442],
        [0.618, 0.440],
        [0.852, 0.802],
        [0.862, 0.918],
        [0.732, 0.928],
        [0.725, 0.812],
      ],
      flowLineUv: [
        [0.580, 0.458],
        [0.688, 0.635],
        [0.790, 0.812],
        [0.796, 0.905],
      ],
      waterfallDropUv: [0.790, 0.840],
      cascadeColor: 'rgba(167, 243, 208, 0.88)',
    },
  ],
  lowerTroughPolygonUv: [
    [0.395, 0.865],
    [0.915, 0.795],
    [0.945, 0.988],
    [0.415, 0.992],
  ],
  lowerTroughFlowUv: [
    [0.445, 0.945],
    [0.675, 0.915],
    [0.905, 0.880],
  ],
  torchAnchorsUv: [],
};

export const CASTELLUM_RIG_SLATE: CastellumPlateRig = {
  variant: 'slate',
  channels: [
    {
      id: 'cursusI',
      tierKey: 'fast',
      gateKey: 'ast',
      polygonUv: [
        [0.295, 0.462],
        [0.368, 0.458],
        [0.448, 0.688],
        [0.355, 0.715],
      ],
      flowLineUv: [
        [0.330, 0.472],
        [0.365, 0.582],
        [0.402, 0.692],
      ],
      waterfallDropUv: [0.402, 0.692],
      cascadeColor: 'rgba(224, 247, 250, 0.82)',
    },
    {
      id: 'cursusII',
      tierKey: 'standard',
      gateKey: 'typeck',
      polygonUv: [
        [0.422, 0.445],
        [0.492, 0.438],
        [0.598, 0.652],
        [0.515, 0.675],
      ],
      flowLineUv: [
        [0.456, 0.452],
        [0.506, 0.558],
        [0.556, 0.658],
      ],
      waterfallDropUv: [0.556, 0.658],
      cascadeColor: 'rgba(186, 230, 253, 0.86)',
    },
    {
      id: 'cursusIII',
      tierKey: 'deep',
      gateKey: 'toestub',
      polygonUv: [
        [0.542, 0.426],
        [0.606, 0.420],
        [0.735, 0.618],
        [0.662, 0.638],
      ],
      flowLineUv: [
        [0.574, 0.432],
        [0.634, 0.528],
        [0.696, 0.625],
      ],
      waterfallDropUv: [0.696, 0.625],
      cascadeColor: 'rgba(167, 243, 208, 0.84)',
    },
  ],
  lowerTroughPolygonUv: [
    [0.295, 0.725],
    [0.785, 0.612],
    [0.942, 0.845],
    [0.705, 0.988],
    [0.352, 0.992],
  ],
  lowerTroughFlowUv: [
    [0.405, 0.765],
    [0.568, 0.718],
    [0.722, 0.688],
  ],
  torchAnchorsUv: [
    [0.262, 0.462],
    [0.674, 0.392],
  ],
};

export function castellumRigForTheme(isDarkTheme: boolean): CastellumPlateRig {
  return isDarkTheme ? CASTELLUM_RIG_SLATE : CASTELLUM_RIG_CARRARA;
}

export function traceCastellumPolygon(
  ctx: CanvasRenderingContext2D,
  bounds: UvBoundsRect,
  polygonUv: readonly UvPoint[],
): void {
  if (polygonUv.length < 3) return;
  ctx.moveTo(bounds.x + polygonUv[0]![0] * bounds.width, bounds.y + polygonUv[0]![1] * bounds.height);
  for (let i = 1; i < polygonUv.length; i++) {
    ctx.lineTo?.(
      bounds.x + polygonUv[i]![0] * bounds.width,
      bounds.y + polygonUv[i]![1] * bounds.height,
    );
  }
  ctx.closePath?.();
}
