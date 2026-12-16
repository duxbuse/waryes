import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { getBuildingAccessPoints } from '@shared/simulation/BuildingAccess';
import { isUrbanRiverPoint, sampleUrbanRiver } from '@shared/maps/urban/urbanRiver';
import { getUrbanCityProfile } from '@shared/maps/urban/urbanCityProfiles';
import { Vector3 } from 'three';
import { describe, expect, it } from 'vitest';
import { generateUrbanMap } from '@shared/maps/generation/generateUrbanMap';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';

describe('Urban battlefield generation', () => {
  it.each([
    [7, 6, 'dhaka'], [8, 7, 'buenos-aires'], [12, 8, 'sao-paulo'], [6, 9, 'tokyo'],
    [42, 10, 'mexico-city'], [2, 11, 'dhaka'], [4, 12, 'tokyo'],
  ] as const)('balances city seed %i across %i accessible squares in %s', (seed, count, city) => {
    const map = generateUrbanMap(seed, 'xl', getUrbanCityProfile(city));
    const { captureZones: squares } = map;
    expect(squares).toHaveLength(count);
    const [home, centralVP, isolated] = count <= 8 ? [2, 4, 6] : [1, 2, 3];
    expect(squares[0]).toMatchObject({ id: 'urban-square-0', name: 'Central Square', pointsPerTick: centralVP });
    if (count >= 7) expect(squares.find(s => s.name === 'Foundry Gate')?.pointsPerTick).toBe(isolated);
    if (count >= 9) expect(squares.find(s => s.name === 'North Exchange')?.pointsPerTick).toBe(1);
    const central = squares[0]!;
    expect(map.settlements[0]!.focalPoint).toEqual({ x: central.objectiveX ?? central.x, z: central.objectiveZ ?? central.z });
    const starts = map.deploymentZones.map(d => new Vector3((d.minX + d.maxX) / 2, 0, (d.minZ + d.maxZ) / 2));
    const middle = (starts[0]!.z + starts[1]!.z) / 2;
    if (count % 2) expect(Math.abs((central.objectiveZ ?? central.z) - middle)).toBeLessThan(0.04 * map.height);
    const paired = squares.slice(count % 2);
    expect(paired.filter(s => (s.objectiveZ ?? s.z) < middle)).toHaveLength(paired.length / 2);
    const nav = getGroundNavigation(map);
    for (const square of squares) {
      expect([home, centralVP, isolated]).toContain(square.pointsPerTick);
      const goal = new Vector3(square.objectiveX ?? square.x, 0, square.objectiveZ ?? square.z);
      expect(Math.abs(goal.x - square.x)).toBeLessThanOrEqual(square.width / 2);
      expect(Math.abs(goal.z - square.z)).toBeLessThanOrEqual(square.height / 2);
      const distances = starts.map(start => {
        const path = nav.findPath(start, goal);
        expect(path?.at(-1), square.name).toEqual(goal);
        return path!.reduce((sum, p, i) => sum + p.distanceTo(path![i - 1] ?? start), 0);
      });
      if (paired.includes(square)) expect(distances[0]! < distances[1]!, square.name).toBe(goal.z < middle);
    }
  });

  it.each([
    [42, 'generic', 'xl'], [4, 'seoul', 'xl'], [7, 'generic', 'large'], [42, 'generic', 'large'], [4, 'new-delhi', 'large'],
    [2, 'dhaka', 'large'],
  ] as const)('gives seed %i nearby garrisons on both approaches in %s (%s)', (seed, city, size) => {
    const map = generateUrbanMap(seed, size, getUrbanCityProfile(city));
    const { captureZones } = map;
    const nav = getGroundNavigation(map);
    expect(new Set(captureZones.map(s => s.width * s.height)).size).toBeGreaterThan(1);
    expect(captureZones.some(s => s.x !== (s.objectiveX ?? s.x) || s.z !== (s.objectiveZ ?? s.z))).toBe(true);
    for (const zone of captureZones) {
      const flag = { x: zone.objectiveX ?? zone.x, z: zone.objectiveZ ?? zone.z };
      for (const sign of [-1, 1]) {
        const covered = map.buildings.some(b => b.garrisonCapacity > 0 && (b.z - flag.z) * sign > 0
          && Math.hypot(b.x - flag.x, b.z - flag.z) <= 600
          && Math.abs(b.x - zone.x) <= zone.width / 2 && Math.abs(b.z - zone.z) <= zone.height / 2
          && getBuildingAccessPoints(b).some(p => nav.canMoveDirectly(flag, p)));
        expect(covered, `${zone.name} from ${sign < 0 ? 'north' : 'south'}`).toBe(true);
      }
    }
  });

  it.each([['small', 2], ['medium', 3], ['large', 4]] as const)('grounds the %s layout in one river with %i real crossings', (size, crossingCount) => {
    const map = generateUrbanMap(46, size);
    const river = map.urban?.river;
    expect(river).toBeDefined();
    if (!river) return;
    const { sections, stage } = river;
    expect(sections[0]!.x).toBe(-map.width / 2);
    expect(sections.at(-1)!.x).toBe(map.width / 2);
    expect(sections.every(({ x, north, south }, i) => north < south && (!i || x > sections[i - 1]!.x))).toBe(true);
    const centerline = sections.map(({ x, north, south }) => ({ x, z: (north + south) / 2 }));
    expect(Math.max(...centerline.map(point => point.z)) - Math.min(...centerline.map(point => point.z)))
      .toBeGreaterThan(map.height * 0.07);
    expect(map.waterBodies.some(body => body.type === 'river' && body.points.length === centerline.length)).toBe(true);
    for (const [row, cells] of map.terrain.entries()) {
      for (const [column, cell] of cells.entries()) {
        const x = (column + 0.5) * map.cellSize - map.width / 2;
        const z = (row + 0.5) * map.cellSize - map.height / 2;
        if (isUrbanRiverPoint(river, x, z) && cell.type !== 'river') throw new Error(`Invalid river terrain at ${x}, ${z}`);
        if (isUrbanRiverPoint(river, x - map.cellSize / 2, z - map.cellSize / 2) && cell.elevation >= stage) {
          throw new Error(`Riverbed rises above stage at ${x - map.cellSize / 2}, ${z - map.cellSize / 2}`);
        }
      }
    }

    expect(map.bridges).toHaveLength(crossingCount);
    for (const bridge of map.bridges) {
      const road = map.roads.find(({ id }) => id === bridge.roadId)!;
      const banks = sampleUrbanRiver(river, bridge.x)!;
      expect(bridge.deckElevations?.every(height => height > stage)).toBe(true);
      expect(bridge.z - bridge.length / 2).toBeLessThan(banks.north);
      expect(bridge.z + bridge.length / 2).toBeGreaterThan(banks.south);
      expect(road.points[0]!.z).toBeLessThan(bridge.z - bridge.length / 2);
      expect(road.points.at(-1)!.z).toBeGreaterThan(bridge.z + bridge.length / 2);
      expect(road.points.some(point => Math.abs(point.z - bridge.z + bridge.length / 2) < 1e-5 && point.x === bridge.x)).toBe(true);
      expect(road.points.some(point => Math.abs(point.z - bridge.z - bridge.length / 2) < 1e-5 && point.x === bridge.x)).toBe(true);
    }
    const bridgeRoads = new Set(map.bridges.map(bridge => bridge.roadId));
    expect(map.roads.every(road => bridgeRoads.has(road.id) || road.points.every((point, i) => {
      const previous = road.points[i - 1] ?? point;
      return !isUrbanRiverPoint(river, point.x, point.z)
        && !isUrbanRiverPoint(river, (point.x + previous.x) / 2, (point.z + previous.z) / 2);
    }))).toBe(true);
  });

  it('keeps every bridge approach joined to a street when large blocks absorb local links', () => {
    const map = generateUrbanMap(5, 'large');
    const nav = getGroundNavigation(map);
    for (const bridge of map.bridges) {
      const road = map.roads.find(({ id }) => id === bridge.roadId)!;
      expect(road.points[0]!.z).toBeLessThan(bridge.z - bridge.length / 2);
      expect(road.points.at(-1)!.z).toBeGreaterThan(bridge.z + bridge.length / 2);
      expect(road.points.slice(1).every((point, i) => nav.canMoveDirectly(road.points[i]!, point))).toBe(true);
    }
  });

  it('settles back to straight survey streets outside the waterfront wards', () => {
    const map = generateUrbanMap(46, 'medium');
    const river = map.urban?.river;
    expect(river).toBeDefined();
    const north = Math.min(...river!.sections.map(section => section.north));
    const south = Math.max(...river!.sections.map(section => section.south));
    for (const outer of [-1, 1]) {
      const roads = map.roads.filter(road => road.id?.startsWith('urban-street-z-') && road.points.every(point => outer < 0
        ? point.z < north - 0.15 * map.height : point.z > south + 0.15 * map.height));
      expect(roads.length).toBeGreaterThanOrEqual(2);
      expect(roads.every(({ points }) => points.every(point => point.z === points[0]!.z))).toBe(true);
    }
  });

  it.each(['small', 'medium'] as const)('gives %s neighborhoods different blocks and a less regular street network', size => {
    const map = generateUrbanMap(46, size);
    const { blocks } = map.urban!;
    expect(new Set(blocks.map(block => block.neighborhood))).toEqual(new Set(['old-town', 'commercial', 'garden', 'industrial']));
    expect(blocks.every(({ outline }) => outline && outline.length >= 4)).toBe(true);
    expect(map.roads.filter(({ points }) => {
      const start = points[0]!;
      const end = points.at(-1)!;
      const span = Math.hypot(end.x - start.x, end.z - start.z);
      return points.some(point => Math.abs((end.x - start.x) * (point.z - start.z) - (end.z - start.z) * (point.x - start.x)) / span > 3);
    }).length).toBeGreaterThanOrEqual(3);
    expect(map.intersections.some(node => node.type === 'T')).toBe(true);
    for (const node of map.intersections) {
      for (const roadId of node.roadIds) {
        expect(map.roads.find(road => road.id === roadId)?.points.some(point => point.x === node.x && point.z === node.z)).toBe(true);
      }
    }
    expect(map.buildings.every(building => blocks.some(block => block.id === building.urbanBlockId))).toBe(true);
  });

  it.each(['small', 'medium'] as const)('builds inhabited blocks, civic spaces, and streets on a %s map', size => {
    const map = new MapGenerator(46, size, 'cities').generate();
    const { blocks } = map.urban!;
    expect(blocks.filter(block => block.kind === 'park' || block.kind === 'plaza').length).toBeGreaterThan(3);
    expect(map.buildings.length).toBeGreaterThan(size === 'small' ? 80 : 550);
    expect(map.buildings.some(building => building.category === 'residential')).toBe(true);
    expect(map.buildings.some(building => building.category === 'commercial')).toBe(true);
    expect(map.intersections.length).toBeGreaterThan(8);
    expect(new Set(map.roads.map(road => road.type))).toEqual(new Set(['town', 'highway']));
    expect(map.maxElevation - map.baseElevation).toBeLessThan(12);

    for (const building of map.buildings) {
      const angle = building.rotation ?? 0;
      const frontX = building.x + Math.sin(angle) * building.depth / 2;
      const frontZ = building.z + Math.cos(angle) * building.depth / 2;
      const hasFrontage = map.roads.some(road => road.points.slice(1).some((end, i) => {
        const start = road.points[i]!;
        const dx = end.x - start.x;
        const dz = end.z - start.z;
        const t = Math.max(0, Math.min(1, ((frontX - start.x) * dx + (frontZ - start.z) * dz) / (dx * dx + dz * dz)));
        const x = start.x + t * dx - frontX;
        const z = start.z + t * dz - frontZ;
        const distance = Math.hypot(x, z);
        if (distance < road.width / 2 - 0.35 || distance > road.width / 2 + 11) {
          return false;
        }
        return (x * Math.sin(angle) + z * Math.cos(angle)) / distance > 0.82;
      }));
      expect(hasFrontage, `the front of ${building.subtype} on ${building.urbanBlockId} faces a street`).toBe(true);
    }
  });

  it('uses the same layout when Urban is selected by seed', () => {
    const automatic = new MapGenerator(9990, 'small').generate();
    expect(automatic).toEqual(new MapGenerator(9990, 'small', 'cities').generate());
  });

  it.each(['small', 'medium'] as const)('leaves avenues and scoring objectives accessible to both teams on a %s map', size => {
    const map = generateUrbanMap(7, size);
    const nav = getGroundNavigation(map);
    const center = map.captureZones.find(zone => zone.name === 'Central Square')!;
    expect(center.pointsPerTick).toBeGreaterThan(0);
    expect(map.roads.every(({ points }) => points.slice(1).every((point, i) => nav.canMoveDirectly(points[i]!, point)))).toBe(true);
    for (const team of ['player', 'enemy'] as const) {
      const from = map.resupplyPoints.find(point => point.team === team)!;
      const deployment = map.deploymentZones.find(zone => zone.team === team)!;
      expect(from.x).toBeGreaterThanOrEqual(deployment.minX);
      expect(from.x).toBeLessThanOrEqual(deployment.maxX);
      expect(from.z).toBeGreaterThanOrEqual(deployment.minZ);
      expect(from.z).toBeLessThanOrEqual(deployment.maxZ);
      expect(nav.findPath(new Vector3(from.x, 0, from.z), new Vector3(center.x, 0, center.z))).not.toBeNull();
    }
  });

  it('uses the seed for lot variation and keeps large Urban maps bounded', () => {
    const map = generateUrbanMap(46, 'large');
    expect(map.buildings.length).toBeLessThan(3500);
    expect(map.buildings.length).toBeGreaterThan(1400);
    expect(map.buildings).toEqual(generateUrbanMap(46, 'large').buildings);
    expect(map.buildings).not.toEqual(generateUrbanMap(47, 'large').buildings);
  });

  it.each([['large', 12], ['medium', 146]] as const)('keeps %s downtown parcels valid when nearby streets snap to the terrain cells', (size, seed) => {
    const map = generateUrbanMap(seed, size);
    for (const block of map.urban!.blocks) {
      const outline = block.outline!;
      const twiceArea = outline.reduce((sum, point, i) => {
        const next = outline[(i + 1) % outline.length]!;
        return sum + point.x * next.z - next.x * point.z;
      }, 0);
      expect(twiceArea, `${block.id} has a counter-clockwise outline`).toBeGreaterThan(0);
      expect(outline.every(point => Math.abs(point.x) <= map.width / 2 + 0.01
        && Math.abs(point.z) <= map.height / 2 + 0.01), `${block.id} is inside the map`).toBe(true);
    }
  });

  it('can give a single ground order from either deployment to any Medium scoring square', () => {
    const map = generateUrbanMap(46, 'medium');
    const nav = getGroundNavigation(map);
    for (const entry of map.resupplyPoints.filter(point => point.id.endsWith('_avenue'))) {
      const from = new Vector3(entry.x, 0, entry.z);
      for (const square of map.captureZones) {
        const to = new Vector3(square.x, 0, square.z);
        const path = nav.findPath(from, to);
        expect(path, `${entry.team} to ${square.name}`).not.toBeNull();
        expect(path!.at(-1)).toEqual(to);
        expect(path!.every((point, i) => nav.canMoveDirectly(path![i - 1] ?? from, point))).toBe(true);
      }
    }
  });
});
