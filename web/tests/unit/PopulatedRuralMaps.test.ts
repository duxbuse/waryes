import * as THREE from 'three';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import type { BiomeType } from '../../src/data/types';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';

const ruralBiomes: BiomeType[] = ['rainforest', 'tundra', 'mesa', 'mountains', 'plains'];

describe('Populated rural battlefields', () => {
  beforeEach(() => {
    vi.spyOn(console, 'log').mockImplementation(() => undefined);
    vi.spyOn(console, 'warn').mockImplementation(() => undefined);
  });
  afterEach(() => vi.restoreAllMocks());

  it.each(ruralBiomes)('settles the medium %s battlefield at several inhabited sites', biome => {
    const map = new MapGenerator(46, 'medium', biome).generate();
    const inhabited = map.settlements.filter(site => site.buildings.length >= 4);
    expect(inhabited.length).toBeGreaterThanOrEqual(3);
    expect(inhabited.some(site => site.size === 'village' || site.size === 'town')).toBe(true);
    expect(Math.max(...inhabited.map(a => Math.max(...inhabited.map(b =>
      Math.hypot(a.position.x - b.position.x, a.position.z - b.position.z)))))).toBeGreaterThan(300);
    const supplyObjective = map.captureZones.find(zone => zone.id === 'zone_settlement');
    expect(supplyObjective?.pointsPerTick).toBe(2);
    expect(inhabited.some(site => site.captureZoneId === supplyObjective?.id)).toBe(true);

    const navigation = getGroundNavigation(map);
    const at = (x: number, z: number) => new THREE.Vector3(x, getTerrainElevation(map, x, z), z);
    const goal = at(supplyObjective!.x, supplyObjective!.z);
    for (const zone of map.deploymentZones) {
      const start = at((zone.minX + zone.maxX) / 2, (zone.minZ + zone.maxZ) / 2);
      const route = navigation.findPath(start, goal);
      expect(route?.at(-1)?.equals(goal), `${zone.team} route reaches the settlement objective`).toBe(true);
      expect(route!.every((point, i) => navigation.canMoveDirectly(route![i - 1] ?? start, point))).toBe(true);
    }
  }, 20_000);

  it.each(ruralBiomes)('places an inhabited cluster on the small %s battlefield', biome => {
    const map = new MapGenerator(46, 'small', biome).generate();
    expect(map.settlements.some(site => site.buildings.length >= 3)).toBe(true);
  });

  it('keeps the Mesa market approaches clear of stacked overpasses', () => {
    const map = new MapGenerator(46, 'medium', 'mesa').generate();
    const market = map.captureZones.find(zone => zone.id === 'zone_settlement')!;
    expect(map.bridges.filter(bridge => Math.hypot(bridge.x - market.x, bridge.z - market.z) < 75))
      .toHaveLength(0);
    expect(map.bridges.length).toBeGreaterThan(0);
  });
});
