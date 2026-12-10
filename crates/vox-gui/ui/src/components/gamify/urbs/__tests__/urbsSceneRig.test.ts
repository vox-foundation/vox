import { describe, expect, it } from 'vitest';
import {
  URBS_FOREGROUND_OCCLUSION_POLYGONS,
  URBS_MONUMENT_EMITTERS,
  URBS_SKY_FLOCKS,
  URBS_STREET_SPLINES,
  URBS_WATER_CHANNEL_POLYGONS,
  pointInUvPolygon,
} from '../urbsSceneRig.v1';

describe('urbsSceneRig.v1', () => {
  it('contains all water flow axes inside their perspective clip polygons', () => {
    for (const poly of URBS_WATER_CHANNEL_POLYGONS) {
      expect(poly.polygonUv.length).toBeGreaterThanOrEqual(4);
      for (const [u, v] of poly.flowAxisUv) {
        expect(pointInUvPolygon(u, v, poly.polygonUv)).toBe(true);
      }
    }
  });

  it('keeps street routes clear of the elevated aqueduct water trough and keeps sky flocks above roofs', () => {
    const aqueduct = URBS_WATER_CHANNEL_POLYGONS.find((p) => p.id === 'aqueductTrough')!;
    for (const street of URBS_STREET_SPLINES) {
      expect(street.uvPoints.length).toBeGreaterThanOrEqual(3);
      expect(street.maxWorkersBusy).toBeGreaterThan(street.minWorkersIdle * 2);
      for (const [u, v] of street.uvPoints) {
        expect(pointInUvPolygon(u, v, aqueduct.polygonUv)).toBe(false);
      }
    }

    for (const flock of URBS_SKY_FLOCKS) {
      expect(flock.centerUv[1] - flock.ryUv).toBeGreaterThanOrEqual(0.02);
      expect(flock.centerUv[1] + flock.ryUv).toBeLessThanOrEqual(0.14);
      expect(flock.cyclesPerPeriod).toBe(Math.round(flock.cyclesPerPeriod));
    }

    expect(URBS_FOREGROUND_OCCLUSION_POLYGONS.length).toBe(3);
    expect(URBS_MONUMENT_EMITTERS.mensKilnFireUv[0]).toBeGreaterThan(0.65);
  });
});
