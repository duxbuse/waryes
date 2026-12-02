import { afterEach, describe, expect, it, vi } from 'vitest';
import { MapGenerator } from '../../src/game/map/MapGenerator';
import { MAP_SIZES, type BiomeType, type GameMap, type MapSize } from '../../src/data/types';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';

type MapSummary = ReturnType<typeof summarizeMap>;

type CharacterizedCase = {
  label: string;
  seed: number;
  size: MapSize;
  biome?: BiomeType;
  expected: MapSummary;
};

function summarizeMap(map: GameMap) {
  return {
    biome: map.biome,
    size: map.size,
    width: map.width,
    height: map.height,
    cellSize: map.cellSize,
    terrainRows: map.terrain.length,
    terrainCols: map.terrain[0]?.length ?? 0,
    deploymentZones: map.deploymentZones.length,
    captureZones: map.captureZones.length,
    roads: map.roads.length,
    settlements: map.settlements.length,
    waterBodies: map.waterBodies.length,
    bridges: map.bridges.length,
    entryPoints: map.entryPoints.length,
    resupplyPoints: map.resupplyPoints.length,
  } as const;
}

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

const cases: readonly CharacterizedCase[] = [
  {
    label: 'small cities seed 7',
    seed: 7,
    size: 'small',
    biome: 'cities',
    expected: {
      biome: 'cities',
      size: 'small',
      width: 300,
      height: 300,
      cellSize: 4,
      terrainRows: 75,
      terrainCols: 75,
      deploymentZones: 4,
      captureZones: 2,
      roads: 35,
      settlements: 1,
      waterBodies: 2,
      bridges: 6,
      entryPoints: 10,
      resupplyPoints: 6,
    },
  },
  {
    label: 'medium default biome seed 101112',
    seed: 101112,
    size: 'medium',
    expected: {
      biome: 'rainforest',
      size: 'medium',
      width: 1000,
      height: 1000,
      cellSize: 4,
      terrainRows: 250,
      terrainCols: 250,
      deploymentZones: 5,
      captureZones: 9,
      roads: 5,
      settlements: 1,
      waterBodies: 4,
      bridges: 10,
      entryPoints: 10,
      resupplyPoints: 10,
    },
  },
  {
    label: 'medium plains override seed 4',
    seed: 4,
    size: 'medium',
    biome: 'plains',
    expected: {
      biome: 'plains',
      size: 'medium',
      width: 1000,
      height: 1000,
      cellSize: 4,
      terrainRows: 250,
      terrainCols: 250,
      deploymentZones: 3,
      captureZones: 9,
      roads: 12,
      settlements: 1,
      waterBodies: 4,
      bridges: 7,
      entryPoints: 9,
      resupplyPoints: 10,
    },
  },
];

describe('MapGenerator characterization', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('returns the same structural summary for repeated generation with the same input', () => {
    const first = summarizeMap(new MapGenerator(101112, 'medium').generate());
    const second = summarizeMap(new MapGenerator(101112, 'medium').generate());

    expect(first).toEqual(second);
  });

  it('places a neutral scoring objective when small seed 43092 exhausts normal placement', () => {
    vi.spyOn(console, 'log').mockImplementation(() => undefined);
    vi.spyOn(console, 'warn').mockImplementation(() => undefined);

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

  it('keeps the existing objective on the multiplayer regression map', () => {
    vi.spyOn(console, 'log').mockImplementation(() => undefined);
    vi.spyOn(console, 'warn').mockImplementation(() => undefined);

    const map = new MapGenerator(410675, 'small').generate();
    expect(map.captureZones).toEqual([expect.objectContaining({
      id: 'zone_A',
      name: 'ALPHA',
      x: -118.42479833777972,
      z: -93.77445614313545,
      pointsPerTick: 2,
    })]);
  });

  it.each(cases)('$label', ({ seed, size, biome, expected }) => {
    vi.spyOn(console, 'log').mockImplementation(() => undefined);
    vi.spyOn(console, 'warn').mockImplementation(() => undefined);

    const first = new MapGenerator(seed, size, biome).generate();
    const second = new MapGenerator(seed, size, biome).generate();

    expectCoreGeometry(first);
    expectCoreGeometry(second);

    expect(first.settlements.length).toBeGreaterThan(0);
    expect(first.waterBodies.length).toBeGreaterThan(0);
    expect(first.bridges.length).toBeGreaterThan(0);
    expect(first.entryPoints.length).toBeGreaterThan(0);
    expect(first.resupplyPoints.length).toBeGreaterThan(0);

    expect(summarizeMap(first)).toEqual(expected);
    expect(summarizeMap(second)).toEqual(expected);
    expect(summarizeMap(first)).toEqual(summarizeMap(second));
  });
});
