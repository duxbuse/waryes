import { describe, expect, it } from 'vitest';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { MAP_SIZES, type GameMap } from '../../src/data/types';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';

function expectCoreGeometry(map: GameMap) {
  const terrainWidth = map.terrain[0]?.length ?? 0;

  expect(map.terrain.length).toBeGreaterThan(0);
  expect(terrainWidth).toBeGreaterThan(0);
  expect(map.terrain.every((row) => row.length === terrainWidth)).toBe(true);
  expect(map.terrain.length).toBe(Math.round(map.height / map.cellSize));
  expect(terrainWidth).toBe(Math.round(map.width / map.cellSize));
  expect(map.width).toBe(MAP_SIZES[map.size].width);
  expect(map.height).toBe(MAP_SIZES[map.size].height);
}

describe('MapGenerator characterization', () => {
  it('uses the playable Urban street layout for the explicit and seed-selected biome', () => {
    const seed = 9500;
    const map = new MapGenerator(seed, 'small', 'cities').generate();
    expectCoreGeometry(map);
    expect(map.biome).toBe('cities');
    expect(map.urban?.blocks.some(block => block.kind === 'plaza')).toBe(true);
    expect(map.buildings.length).toBeGreaterThan(45);
    expect(map.deploymentZones.map(zone => zone.team)).toEqual(['player', 'enemy']);
    expect(map.captureZones.every(zone => zone.owner === 'neutral' && zone.pointsPerTick > 0)).toBe(true);
    expect(new MapGenerator(seed, 'small').generate()).toEqual(map);
  });

  it('retains river countryside as an explicit 10 km plains option', () => {
    const map = new MapGenerator(46, 'large', 'plains').generate();

    expectCoreGeometry(map);
    expect(map).toMatchObject({ seed: 46, biome: 'plains', countryside: expect.any(Object) });
    expect(map.bridges.map(bridge => bridge.id)).toEqual(['main', 'farm']);
    expect(map.captureZones.some(zone => zone.name === 'Valley crossroads')).toBe(true);
    expect(new MapGenerator(46, 'large').generate().countryside).toBeUndefined();
  });

  it('places a neutral scoring objective when small seed 43092 exhausts normal placement', () => {
    const map = new MapGenerator(43092, 'small').generate();
    expect(map.seed).toBe(43092);
    const objective = map.captureZones.find(zone => zone.pointsPerTick > 0);
    expect(objective).toMatchObject({ owner: 'neutral', captureProgress: 0 });
    const { x, z, width, height } = objective!;
    expect(Math.abs(x) + width / 2).toBeLessThan(map.width / 2);
    expect(Math.abs(z) + height / 2).toBeLessThan(map.height / 2);
    const tile = map.terrain[Math.floor((z + map.height / 2) / map.cellSize)]!
      [Math.floor((x + map.width / 2) / map.cellSize)]!;
    expect(['river', 'water', 'building']).not.toContain(tile.type);

    const reachableTeams = new Set(map.deploymentZones.filter(deployment => {
      const startX = (deployment.minX + deployment.maxX) / 2;
      const startZ = (deployment.minZ + deployment.maxZ) / 2;
      const distance = Math.hypot(x - startX, z - startZ);
      const steps = Math.ceil(distance * 2);
      let previous = getTerrainElevation(map, startX, startZ);
      for (let i = 1; i <= steps; i++) {
        const ratio = i / steps;
        const elevation = getTerrainElevation(map, startX + (x - startX) * ratio, startZ + (z - startZ) * ratio);
        if (Math.abs(elevation - previous) > distance / steps) return false;
        previous = elevation;
      }
      return true;
    }).map(deployment => deployment.team));
    expect(reachableTeams).toEqual(new Set(['player', 'enemy']));
    expect(new MapGenerator(map.seed, 'small').generate().captureZones).toEqual(map.captureZones);
  });

  it('reproduces the three scoring sites on the multiplayer regression map', () => {
    const map = new MapGenerator(410675, 'small').generate();
    expect(map.captureZones).toMatchObject([
      { id: 'zone_A', name: 'ALPHA', x: -86, z: 2, pointsPerTick: 2 },
      { id: 'zone_B', name: 'BRAVO', x: -2, z: -2, pointsPerTick: 3 },
      { id: 'zone_C', name: 'CHARLIE', x: 54, z: 10, pointsPerTick: 2 },
    ]);
  });

  it.each([
    { seed: 101112, override: undefined, biome: 'rainforest', deploymentZones: 5, roads: 13, settlements: 5, bridges: 9 },
    { seed: 4, override: 'plains', biome: 'plains', deploymentZones: 3, roads: 24, settlements: 6, bridges: 7 },
  ] as const)('reproduces the final medium $biome layout for seed $seed', ({
    seed, override, biome, deploymentZones, roads, settlements, bridges,
  }) => {
    const generate = () => new MapGenerator(seed, 'medium', override).generate();
    const map = generate();
    expectCoreGeometry(map);
    expect(map).toMatchObject({ seed, biome, size: 'medium', width: 1000, height: 1000, cellSize: 4 });
    const counts = { deploymentZones, roads, settlements, bridges, captureZones: 9, waterBodies: 8,
      entryPoints: 10, resupplyPoints: 10 };
    for (const [key, count] of Object.entries(counts)) {
      expect(map[key as keyof typeof counts], key).toHaveLength(count);
    }
    expect(map.buildings).toEqual(expect.arrayContaining(map.settlements.flatMap(town => town.buildings)));
    expect(JSON.stringify(generate())).toBe(JSON.stringify(map));
  });
});
