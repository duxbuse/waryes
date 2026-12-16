import { describe, expect, it } from 'bun:test';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { auditMap } from '../headless/maps';

describe('map audit', () => {
  it.each([633586, 158428, 712779])('avoids multi-board detours to valley objectives on seed %i', seed => {
    const map = new MapGenerator(seed, 'xl').generate();
    for (const site of auditMap(map).objectives) {
      expect(site.playerDistance).toBeLessThan(1.5 * map.width);
      expect(site.enemyDistance).toBeLessThan(1.5 * map.width);
    }
  });

  it('flags playable maps outside the six to twelve objective range', () => {
    const map = new MapGenerator(4, 'xl').generate();
    for (const zones of [map.captureZones.slice(0, 5), [...map.captureZones, map.captureZones[0]!]]) {
      expect(auditMap({ ...map, captureZones: zones }).issues).toContain('expected 6–12 objectives');
    }
  });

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
    map.captureZones[0]!.objectiveX = -map.width;
    map.captureZones[2]!.x = map.captureZones[1]!.x;
    map.captureZones[2]!.z = map.captureZones[1]!.z;
    map.captureZones[2]!.objectiveX = -map.width;
    const report = auditMap(map, { victoryPoints: 2000 });
    expect(report.issues).toContain('zone_A crosses the map boundary');
    expect(report.issues).toContain('zone_A cannot be reached by both teams');
    expect(report.issues).toContain('zone_C overlaps zone_B');
    expect(report.issues).toContain('zone_C excludes its flag');
    expect(report.issues).toContain('score target exceeds the map ceiling');
  });
});
