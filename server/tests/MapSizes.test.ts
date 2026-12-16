import { Vector3 } from 'three';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { countUnitsInZone, SimEconomyManager } from '@shared/simulation/SimEconomyManager';
import { getMatchRules } from '@shared/simulation/MatchRules';
import { expect, it } from 'bun:test';
import { DEFAULT_MAP_SIZE, MAP_SIZES, PLAYABLE_MAP_SIZES, mapSizeLabel } from '@shared/data/mapSizes';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { matchRequest } from '../headless/match';
import { auditMap } from '../headless/maps';

it('opens ordinary and automated matches at 100 km, retaining 10 km as the minimum', () => {
  expect(DEFAULT_MAP_SIZE).toBe('xl');
  expect(PLAYABLE_MAP_SIZES.map(mapSizeLabel)).toEqual(['10 km', '100 km', '125 km']);
  expect(matchRequest.parse({ action: 'run_match' }).mapSize).toBe(DEFAULT_MAP_SIZE);
  expect(matchRequest.parse({ action: 'run_match' }).ticks).toBeUndefined();
  expect(matchRequest.parse({ action: 'run_match', ticks: 600 }).ticks).toBe(600);
  for (const size of PLAYABLE_MAP_SIZES) expect(matchRequest.parse({ action: 'run_match', mapSize: size }).mapSize).toBe(size);
});

for (const size of PLAYABLE_MAP_SIZES) {
  it(`uses a bounded terrain grid and multiple reachable objectives on ${size}`, () => {
    const map = new MapGenerator(45, size).generate();
    expect(map.width).toBe(MAP_SIZES[size].width);
    expect(map.height).toBe(map.width);
    expect(map.terrain.length).toBe(250);
    expect(map.terrain[0]!.length * map.cellSize).toBe(map.width);
    expect(map.captureZones.length).toBeGreaterThanOrEqual(6);
    expect(map.captureZones.length).toBeLessThanOrEqual(12);
    expect(MAP_SIZES[size].zones).toBe(12);
    expect(auditMap(map).issues).toEqual([]);
    const nav = getGroundNavigation(map);
    for (const { x, z, length } of map.bridges) {
      const approach = length / 2 + 18;
      expect(nav.canMoveDirectly({ x, z: z - approach }, { x, z: z + approach })).toBe(true);
    }
  });
}

it('pays 1 for the four home sites, 2 along the river and 3 for the isolated western flank', () => {
  const map = new MapGenerator(42, 'xl', 'rainforest').generate();
  expect(map.captureZones.map(q => q.pointsPerTick)).toEqual([2, 2, 2, 2, 1, 1, 3, 3, 1, 1]);
  expect(getMatchRules(map.size, {}, map.captureZones)).toMatchObject({ victoryPoints: 9000, durationSeconds: 6000, tickSeconds: 4 });
  expect(getMatchRules(map.size, { victoryPoints: 500 }, map.captureZones).victoryPoints).toBe(500);
});

it('lets either bank capture a bridge and stops its VP when both banks are held', () => {
  const map = new MapGenerator(42, 'xl', 'rainforest').generate();
  const zone = map.captureZones[2]!;
  const bridge = map.bridges.find(b => Math.abs(b.x - (zone.objectiveX ?? zone.x)) < 30)!;
  const banks = [-1, 1].map(sign => ({
    health: 10, isMounted: false,
    position: { x: bridge.x + 50, z: bridge.z + sign * (bridge.length / 2 + 120) },
  }));
  for (const unit of banks) {
    expect(getGroundNavigation(map).contains(unit.position)).toBeTrue();
    expect(countUnitsInZone(zone, [unit])).toBe(1);
  }
  const economy = new SimEconomyManager();
  const player = banks.slice(0, 1), enemy = banks.slice(1);
  economy.initialize([zone], (site, team) => countUnitsInZone(site, team === 'player' ? player : enemy));
  economy.update(4);
  expect(zone.isContested).toBeTrue();
  player.pop();
  economy.update(4);
  expect(economy.getScore()).toEqual({ player: 0, enemy: 2 });
  player.push(banks[0]!);
  economy.update(4);
  expect(economy.getScore().enemy).toBe(2);
});

it('reaches the wooded edge of a ridge and includes village cover without moving either flag', () => {
  const map = new MapGenerator(42, 'xl', 'rainforest').generate();
  const ridge = map.captureZones[7]!;
  const wood = { x: -45_000, z: -20_200 };
  const index = (value: number) => Math.floor((value + map.width / 2) / map.cellSize);
  expect(map.terrain[index(wood.z)]![index(wood.x)]!.type).toBe('forest');
  expect(getGroundNavigation(map).contains(wood)).toBeTrue();
  expect(countUnitsInZone(ridge, [{ health: 10, isMounted: false, position: wood }])).toBe(1);
  expect([ridge.objectiveX, ridge.objectiveZ]).toEqual([-43_800, -21_400]);
  const town = map.captureZones[4]!;
  expect(map.buildings.filter(b => b.garrisonCapacity && Math.abs(b.x - town.x) < town.width / 2 &&
    Math.abs(b.z - town.z) < town.height / 2).length).toBeGreaterThan(10);
  expect(new Set(map.captureZones.map(q => q.width * q.height)).size).toBeGreaterThanOrEqual(5);
});

it('uses the full six to twelve zone range within 100 km rainforest maps', () => {
  const counts = new Set<number>();
  for (const seed of [7, 8, 12, 6, 42, 2, 4]) {
    const map = new MapGenerator(seed, 'xl', 'rainforest').generate();
    const count = map.captureZones.length;
    counts.add(count);
    expect(map.captureZones.map(q => q.id)).toEqual(
      Array.from({ length: count }, (_, i) => 'zone_' + String.fromCharCode(65 + i)));
    expect(map.settlements.some(s => !s.captureZoneId && s.size !== 'hamlet')).toBe(true);
    expect(map.roads.filter(r => r.id?.startsWith('crossing_'))).toHaveLength(5);
    for (const q of map.captureZones) expect(count <= 8 ? [2, 4, 6] : [1, 2, 3]).toContain(q.pointsPerTick);
    expect(auditMap(map).issues).toEqual([]);
  }
  expect([...counts].sort((a,b) => a-b)).toEqual([6, 7, 8, 9, 10, 11, 12]);
});

it('follows the valley, including a reachable island and a spread of high and low sites', () => {
  const map = new MapGenerator(712779, 'xl').generate();
  expect(map.maxElevation - map.baseElevation).toBeGreaterThan(map.width * 0.012);
  const sites = auditMap(map).objectives;
  const distinct = (axis: 'x' | 'z') => new Set(sites.map(site => Math.round(site[axis] / map.width * 20))).size;
  for (const axis of ['x', 'z'] as const) expect(distinct(axis)).toBeGreaterThanOrEqual(Math.ceil(sites.length * .6));
  expect(map.settlements.filter(s => s.captureZoneId).length).toBeGreaterThanOrEqual(4);
  const island = sites.find(s => {
    const x = Math.floor((s.objectiveX + map.width / 2) / map.cellSize);
    const z = Math.floor((s.objectiveZ + map.height / 2) / map.cellSize);
    const wet = (row: typeof map.terrain[number]) => row[x]!.type === 'river';
    return map.terrain.slice(0, z).some(wet) && map.terrain.slice(z + 1).some(wet) && !wet(map.terrain[z]!);
  });
  expect(island?.playerDistance).toBeGreaterThan(0);
  expect(island?.enemyDistance).toBeGreaterThan(0);
  for (const site of sites) for (const other of sites) {
    if (site !== other) expect(Math.hypot(site.objectiveX - other.objectiveX, site.objectiveZ - other.objectiveZ)).toBeGreaterThan(map.width * 0.095);
  }
});

it('routes ground movement by real crossings and blocks the adjacent open channel', () => {
  const map = new MapGenerator(42, 'xl').generate();
  const nav = getGroundNavigation(map);
  const bridge = map.bridges[0]!;
  const near = new Vector3(bridge.x, 0, bridge.z - bridge.length / 2);
  const far = new Vector3(bridge.x, 0, bridge.z + bridge.length / 2);
  expect(nav.canMoveDirectly(near, far)).toBe(true);
  expect(nav.contains({ x: bridge.x + bridge.width, z: bridge.z })).toBe(false);
  near.x += bridge.width;
  far.x += bridge.width;
  expect(nav.canMoveDirectly(near, far)).toBe(false);
  const route = nav.findPath(near, far);
  expect(route).toBeTruthy();
  expect(route!.every((end, i) => nav.canMoveDirectly(route![i-1] ?? near, end))).toBe(true);
});

it('keeps objectives on their landmarks, with matched points on the two shores', () => {
  const map = new MapGenerator(642920, 'xxl').generate();
  const crossings = map.roads.filter(r => r.id?.startsWith('crossing_'));
  const anchored = map.captureZones.filter(q => crossings.some(r => {
    const [a, b] = r.points;
    return Math.abs(q.x - a!.x) < q.width / 2 && q.z >= a!.z - q.height && q.z <= b!.z + q.height;
  }));
  expect(anchored).toHaveLength(2);
  const inland = map.captureZones.filter(q => !anchored.includes(q));
  for (const side of [-1, 1]) {
    const shore = inland.filter(q => Math.sign(q.z) === side);
    expect(shore.map(q => q.pointsPerTick).sort()).toEqual([2, 4]);
    expect(shore.some(q => q.objectiveType === 'radio_tower')).toBe(true);
  }
  for (const q of inland) {
    const feature = map.terrainFeatures.find(f => f.x === q.objectiveX && f.z === q.objectiveZ);
    expect(feature?.type).toBe(q.objectiveType === 'radio_tower' ? 'ridge' : 'valley');
  }
  for (const site of map.settlements.filter(s => s.captureZoneId)) {
    const q = map.captureZones.find(q => q.id === site.captureZoneId)!;
    expect(Math.hypot(q.objectiveX! - site.position.x, q.objectiveZ! - site.position.z)).toBeLessThan(2);
  }
});

it('seats villages on level ground and puts hamlets along the connecting roads', () => {
  const map = new MapGenerator(42, 'xl').generate();
  for (const site of map.settlements) {
    const position = site.position;
    const elevation = getTerrainElevation(map, position.x, position.z);
    for (const b of site.buildings) {
      expect(Math.abs(getTerrainElevation(map, b.x, b.z) - elevation)).toBeLessThan(1);
    }
  }
  expect(map.settlements.filter(s => !s.captureZoneId && s.size === 'hamlet').length).toBeGreaterThan(4);
});

it('keeps the approach to inland sites comparable even with off-centre deployments', () => {
  const map = new MapGenerator(42, 'xl').generate();
  const distances = (team: 'player' | 'enemy') => {
    const starts = map.deploymentZones.filter(d => d.team === team);
    return map.captureZones.map(q => ({ x: q.objectiveX!, z: q.objectiveZ! }))
      .filter(q => map.terrainFeatures.some(f => f.x === q.x && f.z === q.z)
      && (q.z < 0) === (team === 'player')).map(p =>
      Math.min(...starts.map(d => Math.hypot(
        Math.max(0, d.minX - p.x, p.x - d.maxX), Math.max(0, d.minZ - p.z, p.z - d.maxZ),
      )))
    ).sort((a, b) => a - b);
  };
  const blue = distances('player'), red = distances('enemy');
  const total = (d: number[]) => d.reduce((sum, distance) => sum + distance, 0);
  expect(Math.abs(total(blue) - total(red))).toBeLessThan(map.width * .10);
  expect(Math.abs(blue[0]! - red[0]!)).toBeLessThan(map.width * .045);
});

it('spans the river with short approaches to the banks', () => {
  const map = new MapGenerator(42, 'xl').generate();
  for (const deck of map.bridges) {
    const extra = (deck.length - map.waterBodies[0]!.width) / 2;
    expect(extra).toBeGreaterThan(20);
    expect(extra).toBeLessThan(65);
  }
});

it('marks actual troughs and crests, with terrain names matching the chart letters', () => {
  const map = new MapGenerator(237621, 'xl').generate();
  for (const feature of map.terrainFeatures) {
    const change = feature.params.elevationDelta * (feature.type === 'valley' ? -1 : 1);
    expect(change).toBeGreaterThan(0);
  }
  for (const q of map.captureZones) expect(q.name[0]).toBe(q.id.slice(-1));
  expect(map.captureZones[0]!.name).toMatch(/ Isle$/);
});

it('gives steeply diagonal rivers a crossing on each side of midfield', () => {
  const map = new MapGenerator(791972, 'xl').generate();
  const river = map.waterBodies[0]!.points;
  expect(Math.abs(river[0]!.z - river.at(-1)!.z)).toBeGreaterThan(.32 * map.width);
  const front = map.captureZones.filter(q => /Isle|Bridge/.test(q.name)).map(q => q.z);
  expect(Math.min(...front)).toBeLessThan(0);
  expect(Math.max(...front)).toBeGreaterThan(0);
});

it('spreads reinforcement points across actual highway entrances on each shore', () => {
  const map = new MapGenerator(42, 'xl').generate();
  for (const team of ['player', 'enemy']) {
    const entries = map.resupplyPoints.filter(p => p.team === team);
    const xs = entries.map(p => p.x);
    expect(Math.max(...xs) - Math.min(...xs)).toBeGreaterThan(map.width * .6);
    for (const p of entries) expect(map.roads.some(r => r.points[0]?.x === p.x && r.points[0]?.z === p.z)).toBe(true);
  }
});
