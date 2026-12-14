import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';

describe('shared battlefield generation', () => {
  it('produces plain structured-cloneable data reproducible by the client and server', () => {
    const generate = () => new MapGenerator(42, 'small').generate();
    const map = generate();
    expect(structuredClone(map)).toEqual(generate());
  });
});

describe('scoring layout', () => {
  it('gives small cities a central three-point plaza and two supply sites', () => {
    const map = new MapGenerator(79235, 'small', 'cities').generate();
    const [center, left, right] = map.captureZones;
    expect(center).toMatchObject({ id: 'urban-square-0', pointsPerTick: 3 });
    expect(left).toMatchObject({ objectiveType: 'supply_cache', pointsPerTick: 2 });
    expect(right).toMatchObject({ objectiveType: 'supply_depot', pointsPerTick: 2 });
  });

  it('finds a longer bridge detour across the small river map', () => {
    const map = new MapGenerator(410675, 'small').generate();
    const starts = ['player', 'enemy'].map(team => {
      const d = map.deploymentZones.find(zone => zone.team === team)!;
      return new Vector3((d.minX + d.maxX) / 2, 0, (d.minZ + d.maxZ) / 2);
    });
    starts[1]!.z -= 12;
    expect(getGroundNavigation(map).findPath(starts[0]!, starts[1]!)?.at(-1)).toEqual(starts[1]!);
  });

  it.each([296639, 385166])('connects every edge resupply point to all three sites for seed %i', seed => {
    const map = new MapGenerator(seed, 'small').generate();
    const nav = getGroundNavigation(map);
    expect(map.resupplyPoints).toHaveLength(4);
    for (const entry of map.resupplyPoints) {
      expect(Math.abs(entry.z)).toBe(map.height / 2);
      for (const zone of map.captureZones) {
        expect(nav.findPath(new Vector3(entry.x, 0, entry.z), new Vector3(zone.x, 0, zone.z))).not.toBeNull();
      }
    }
  });

  it.each([42, 43092, 410675, 79235, 158428, 396007, 554393, 8778])(
    'gives both teams routes to three distinct, fully in-bounds small objectives on seed %i',
    seed => {
      const map = new MapGenerator(seed, 'small').generate();
      const navigation = getGroundNavigation(map);
      expect(map.captureZones).toHaveLength(3);
      expect(new Set(map.captureZones.map(zone => zone.id)).size).toBe(3);
      expect(map.captureZones.map(zone => zone.pointsPerTick).sort()).toEqual([2, 2, 3]);
      if (!map.urban) {
        expect(map.captureZones.map(zone => zone.objectiveType)).toEqual(['supply_cache', 'radio_tower', 'supply_depot']);
      }
      for (const zone of map.captureZones) {
        expect(Math.abs(zone.x) + zone.width / 2).toBeLessThan(map.width / 2);
        expect(Math.abs(zone.z) + zone.height / 2).toBeLessThan(map.height / 2);
        expect(map.captureZones.some(other => other !== zone &&
          Math.abs(zone.x - other.x) < (zone.width + other.width) / 2 &&
          Math.abs(zone.z - other.z) < (zone.height + other.height) / 2)).toBe(false);
        expect(map.deploymentZones.some(d => zone.x + zone.width / 2 > d.minX && zone.x - zone.width / 2 < d.maxX &&
          zone.z + zone.height / 2 > d.minZ && zone.z - zone.height / 2 < d.maxZ)).toBe(false);
        const target = new Vector3(zone.x, 0, zone.z);
        for (const side of ['player', 'enemy']) {
          const starts = map.deploymentZones.filter(d => d.team === side)
            .map(d => new Vector3((d.minX + d.maxX) / 2, 0, (d.minZ + d.maxZ) / 2));
          expect(starts.length).toBeGreaterThan(0);
          expect(starts.every(start => navigation.findPath(start, target)?.at(-1)?.equals(target))).toBe(true);
        }
      }
    });

  it('keeps scoring sites reachable from both sides across mountain terrain', () => {
    const map = new MapGenerator(396007, 'medium').generate();
    const nav = getGroundNavigation(map);
    for (const zone of map.captureZones) {
      const goal = new Vector3(zone.x, 0, zone.z);
      for (const side of ['player', 'enemy']) {
        const spawns = map.deploymentZones.filter(deployment => deployment.team === side);
        expect(spawns.some(d => nav.findPath(new Vector3((d.minX + d.maxX) / 2, 0, (d.minZ + d.maxZ) / 2), goal))).toBe(true);
      }
    }
  }, 15000);

  it('keeps the full medium zone footprint inside a battlefield even near the edge', () => {
    const map = new MapGenerator(633586, 'medium').generate();
    expect(map.captureZones).toHaveLength(9);
    for (const zone of map.captureZones) {
      expect(Math.abs(zone.x) + zone.width / 2).toBeLessThan(map.width / 2);
      expect(Math.abs(zone.z) + zone.height / 2).toBeLessThan(map.height / 2);
    }
  }, 15000);
});
