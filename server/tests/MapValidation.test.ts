import { describe, expect, it } from 'bun:test';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { auditMap } from '../headless/maps';

describe('map audit', () => {
  it('checks every scoring site and reports an attainable score for timed games', () => {
    const map = new MapGenerator(42, 'small').generate();
    const report = auditMap(map);
    expect(report.issues).toEqual([]);
    expect(report.scoreCeiling).toBe(1050);
    expect(report.objectives).toHaveLength(3);
    expect(report.objectives.every(zone => zone.playerDistance && zone.enemyDistance)).toBe(true);
  });

  it('rejects off-map objectives, overlaps, blocked routes and impossible thresholds', () => {
    const map = new MapGenerator(42, 'small').generate();
    map.captureZones[0]!.x = -map.width;
    map.captureZones[2]!.x = map.captureZones[1]!.x;
    map.captureZones[2]!.z = map.captureZones[1]!.z;
    const report = auditMap(map, { victoryPoints: 2000 });
    expect(report.issues).toContain('zone_A crosses the map boundary');
    expect(report.issues).toContain('zone_A cannot be reached by both teams');
    expect(report.issues).toContain('zone_C overlaps zone_B');
    expect(report.issues).toContain('score target exceeds the map ceiling');
  });
});
