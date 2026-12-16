import { expect, test } from 'bun:test';
import { Vector3 } from 'three';
import { generateCountrysideMap } from '@shared/maps/countryside/generateCountrysideMap';
import { buildCountrysideRiverMesh, getBridgeWaterClearance } from '@shared/maps/countryside/countrysideRiverMesh';
import { getTravelElevation } from '@shared/simulation/BridgeTravelElevation';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';

test('converts seed 46 to a deterministic playable 10 km countryside map', () => {
  const map = generateCountrysideMap(46);
  expect(map).toEqual(generateCountrysideMap(46));
  expect([map.seed, map.width, map.height]).toEqual([46, 10_000, 10_000]);
  expect(map.terrain.length * map.cellSize).toBe(map.height);
  expect(map.terrain.every(row => row.length * map.cellSize === map.width)).toBe(true);
  expect(map.bridges.map(bridge => bridge.id)).toEqual(['main', 'farm']);
  expect(map.captureZones[0]).toMatchObject({
    name: 'Valley crossroads', owner: 'neutral', pointsPerTick: 4,
  });
  expect(Math.hypot(map.captureZones[0]!.objectiveX! - 107, map.captureZones[0]!.objectiveZ! + 1024)).toBeLessThan(10);
  expect(map.deploymentZones.map(zone => zone.team)).toEqual(['player', 'enemy']);
  expect(map.entryPoints.map(entry => entry.team)).toEqual(['player', 'enemy']);
  expect(map.resupplyPoints.map(point => point.team)).toEqual(['player', 'enemy']);
  expect(map.countryside?.paddocks.length).toBeGreaterThanOrEqual(36);
  expect(map.countryside?.farmAccess.farmsteads).toHaveLength(2);
  expect(map.countryside?.windbreaks).toHaveLength(10);
});

test('shares six reachable objectives equally across the two banks and both bridge approaches', () => {
  for (const seed of [11, 44, 46, 48]) {
    const map = generateCountrysideMap(seed);
    const nav = getGroundNavigation(map);
    const starts = map.deploymentZones.map(d => new Vector3((d.minX+d.maxX)/2, 0, (d.minZ+d.maxZ)/2));
    const banks: number[][] = [[], []];
    expect(map.captureZones.map(c => c.id)).toEqual(['zone_A', 'zone_B', 'zone_C', 'zone_D', 'zone_E', 'zone_F']);
    for (const [index, zone] of map.captureZones.entries()) {
      const flag = { x: zone.objectiveX!, z: zone.objectiveZ! };
      const section = map.countryside!.river.reduce((a, b) => Math.abs(a.z-flag.z) < Math.abs(b.z-flag.z) ? a : b);
      expect(flag.x < section.west || flag.x > section.east).toBeTrue();
      banks[flag.x < section.west ? 0 : 1]!.push(zone.pointsPerTick);
      expect(nav.contains(flag)).toBeTrue();
      for (const other of map.captureZones.slice(0, index)) {
        expect(Math.hypot(flag.x-other.objectiveX!, flag.z-other.objectiveZ!)).toBeGreaterThan(500);
      }
      for (const start of starts) {
        const end = nav.findPath(start, new Vector3(flag.x, 0, flag.z))?.at(-1);
        expect(end, `seed ${seed} to ${zone.name}`).toMatchObject(flag);
      }
    }
    for (const scores of banks) {
      expect(scores).toHaveLength(3);
      for (const value of scores) expect([2, 4, 6]).toContain(value);
    }
    for (const id of ['west-town', 'east-town', 'west-farm', 'east-farm']) {
      const site = map.settlements.find(s => s.id === id)!;
      expect(map.captureZones.find(c => c.id === site.captureZoneId)).toMatchObject({
        objectiveX: site.position.x, objectiveZ: site.position.z,
      });
    }
    for (const bridge of map.bridges) {
      expect(map.captureZones.some(c => Math.abs(c.x-bridge.x) + bridge.length / 2 < c.width / 2 &&
        Math.abs(c.z-bridge.z) < c.height / 2)).toBeTrue();
    }
  }
});

test('serializes farm gates, fence cuts and shared road junctions', () => {
  const map = generateCountrysideMap(44);
  const features = map.countryside!;
  const fieldsWithAccess = new Set(features.farmAccess.gates.flatMap(gate => gate.fields));
  expect(fieldsWithAccess.size).toBe(features.paddocks.length);
  const farmTrackIds = new Set(features.farmAccess.tracks.map(track => track.id));
  for (const { point } of features.farmAccess.roadConnections) {
    expect(map.roads.filter(road => [road.points[0], road.points.at(-1)].includes(point)))
      .toEqual(expect.arrayContaining([expect.objectContaining({ type: 'dirt' })]));
    expect(map.roads.filter(road => road.id && !farmTrackIds.has(road.id))
      .filter(road => [road.points[0], road.points.at(-1)].includes(point))).toHaveLength(2);
  }
  for (const bridge of map.bridges) {
    expect(bridge.deckElevations).toHaveLength(2);
    const dx = Math.cos(bridge.angle) * bridge.length / 2;
    const dz = Math.sin(bridge.angle) * bridge.length / 2;
    for (const sign of [-1, 1]) {
      expect(map.roads.some(({ points }) => [points[0]!, points.at(-1)!].some(point =>
        Math.hypot(point.x - bridge.x - sign * dx, point.z - bridge.z - sign * dz) < 1e-6))).toBe(true);
    }
  }
  expect(JSON.parse(JSON.stringify(features))).toEqual(features);
});

test('makes the valley objective a lived-in market village and populates both banks along lanes', () => {
  for (const seed of [44, 46, 48]) {
    const map = generateCountrysideMap(seed);
    const objective = map.captureZones[0]!;
    const market = map.settlements.find(settlement => settlement.id === 'valley-market');
    expect(market?.position, `market center, seed ${seed}`).toEqual({ x: objective.objectiveX!, z: objective.objectiveZ! });
    expect(market!.buildings.filter(building => Math.abs(building.x - objective.x) < objective.width / 2
      && Math.abs(building.z - objective.z) < objective.height / 2).length, `market frontages, seed ${seed}`)
      .toBeGreaterThanOrEqual(6);
    expect(market!.buildings.some(building => building.category === 'commercial')).toBe(true);

    for (const side of ['west', 'east']) {
      const villages = map.settlements.filter(settlement => settlement.id.startsWith(`${side}-road-village-`));
      expect(villages.length, `${side} villages, seed ${seed}`).toBeGreaterThanOrEqual(2);
      expect(villages.every(village => village.buildings.length >= 8)).toBe(true);
    }
  }
});

test('both bridge decks clear the full rendered water surface in varied seed layouts', () => {
  for (const seed of [42, 44, 46, 48, 1_329_928_815]) {
    const map = generateCountrysideMap(seed);
    const mesh = buildCountrysideRiverMesh(map);
    expect(mesh.positions.length).toBeGreaterThan(1000);
    for (const bridge of map.bridges) {
      const clearance = getBridgeWaterClearance(bridge, bridge.deckElevations!, mesh);
      expect(clearance).toBeGreaterThanOrEqual(0.84);
      expect(clearance).toBeLessThan(12);
    }
    const first = mesh.indices[0]! * 3;
    const second = mesh.indices[1]! * 3;
    const third = mesh.indices[2]! * 3;
    const { positions } = mesh;
    const winding = (positions[second + 2]! - positions[first + 2]!) * (positions[third]! - positions[first]!)
      - (positions[second]! - positions[first]!) * (positions[third + 2]! - positions[first + 2]!);
    expect(winding).toBeGreaterThan(0);
  }
});

test('a shared gate on an angled paddock boundary admits vehicles through both sides', () => {
  const map = generateCountrysideMap(363647294);
  const nav = getGroundNavigation(map);
  const { paddocks, farmAccess } = map.countryside!;
  const shared = farmAccess.gates.find(({ fields, start, end }) => fields.length === 2
    && Math.abs(start.x - end.x) > 0.5 && Math.abs(start.z - end.z) > 0.5)!;
  expect(shared).toBeDefined();
  const { point, start, end } = shared;
  const dx = end.x - start.x;
  const dz = end.z - start.z;
  const side = 3 / Math.hypot(dx, dz);
  expect(nav.canMoveDirectly({ x: point.x + dz * side, z: point.z - dx * side },
    { x: point.x - dz * side, z: point.z + dx * side })).toBe(true);

  const points = paddocks[shared.fields[1]!]!.points;
  const center = points.reduce((sum, point) => ({
    x: sum.x + point.x / points.length,
    z: sum.z + point.z / points.length,
  }), { x: 0, z: 0 });
  const position = ({ x, z }: { x: number; z: number }) => new Vector3(x, getTravelElevation(map, x, z), z);
  for (const { minX, maxX, minZ, maxZ } of map.deploymentZones) {
    const deployment = position({ x: (minX + maxX) / 2, z: (minZ + maxZ) / 2 });
    const path = nav.findPath(deployment, position(center));
    expect(path?.at(-1)).toEqual(position(center));
  }
});

test('farm feeders reserve a clear entrance through roadside development', () => {
  const map = generateCountrysideMap(4068947928);
  const navigation = getGroundNavigation(map);
  for (const track of map.countryside!.farmAccess.tracks) {
    expect(track.points.slice(1).every((point, index) =>
      navigation.canMoveDirectly(track.points[index]!, point)), track.id).toBe(true);
  }
});

test('builds a climb from the river flats to the terraces on both sides of the valley', () => {
  for (const seed of [44, 46, 48]) {
    const map = generateCountrysideMap(seed);
    for (const z of [-3800, -2400, 400, 1800, 3200]) {
      const bank = map.countryside!.river.find(section => section.z === z)!;
      for (const side of [-1, 1]) {
        const edge = side < 0 ? bank.west : bank.east;
        const low = getTerrainElevation(map, edge + side * 110, z);
        const high = getTerrainElevation(map, edge + side * 640, z);
        expect(high - low, `seed ${seed}, z ${z}, bank ${side}`).toBeGreaterThan(6);
      }
    }
  }
});
