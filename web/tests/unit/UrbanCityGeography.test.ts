import { isUrbanRiverPoint } from '@shared/maps/urban/urbanRiver';
import { getUrbanCityProfile, WORLD_URBAN_CITIES } from '@shared/maps/urban/urbanCityProfiles';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { Vector3 } from 'three';
import { describe, expect, it } from 'vitest';
import { generateUrbanMap } from '@shared/maps/generation/generateUrbanMap';

const preset = {
  id: 'fixture',
  name: 'Fixture',
  country: 'Fixture',
  geography: 'Fixture',
  sourceRank: 1,
  populationThousands: 1,
  layout: 'grid',
} as const;

describe('Urban city geography', () => {
  it('keeps both teams and the street network on dry land along an open coast', () => {
    const map = generateUrbanMap(46, 'medium', { ...preset, terrain: 'coast' });
    expect(map.urban?.cityId).toBe(preset.id);
    const coast = map.urban!.river!;
    expect(coast.kind).toBe('coast');
    expect(coast.sections.every(point => point.north === -map.height / 2)).toBe(true);
    expect(coast.sections.some(point => point.south > -map.height * 0.39)).toBe(true);
    expect(map.bridges).toHaveLength(0);
    expect(map.roads.flatMap(road => road.points).every(point => !isUrbanRiverPoint(coast, point.x, point.z))).toBe(true);
    expect(map.buildings.every(point => !isUrbanRiverPoint(coast, point.x, point.z))).toBe(true);
    const nav = getGroundNavigation(map);
    for (const zone of map.deploymentZones) {
      expect(nav.contains({ x: (zone.minX + zone.maxX) / 2, z: (zone.minZ + zone.maxZ) / 2 })).toBe(true);
    }
    const target = map.captureZones[0]!;
    for (const start of map.resupplyPoints.filter(point => point.id.endsWith('_avenue'))) {
      expect(nav.findPath(new Vector3(start.x, 0, start.z), new Vector3(target.x, 0, target.z))).not.toBeNull();
    }
  });

  it('opens an inland basin with higher terrain around its urban floor', () => {
    const map = generateUrbanMap(46, 'medium', { ...preset, terrain: 'basin' });
    expect(map.urban?.river).toBeUndefined();
    expect(map.waterBodies).toHaveLength(0);
    expect(map.bridges).toHaveLength(0);
    const mid = Math.floor(map.terrain.length / 2);
    expect(map.terrain[0]![mid]!.elevation - map.terrain[mid]![mid]!.elevation).toBeGreaterThan(10);
    expect(map.terrain[mid]![0]!.elevation - map.terrain[mid]![mid]!.elevation).toBeGreaterThan(10);
  });

  it.each(['coast', 'basin', 'hills'] as const)('varies the bearing of gridded streets around %s terrain', terrain => {
    const map = generateUrbanMap(46, 'medium', { ...preset, terrain });
    const distortedStreets = map.roads.filter(road => road.id?.startsWith('urban-street-x-')
      && Math.max(...road.points.map(point => point.x)) - Math.min(...road.points.map(point => point.x)) >= 5);
    expect(distortedStreets.length).toBeGreaterThanOrEqual(3);
  });

  it('angles avenues inland while retaining the same coastal boundary', () => {
    const coastGrid = generateUrbanMap(46, 'medium', { ...preset, terrain: 'coast', bend: 0.65 });
    const coastAvenues = generateUrbanMap(46, 'medium', { ...preset, terrain: 'coast', bend: 0.65, layout: 'avenues' });
    expect(coastAvenues.urban?.river?.sections).toEqual(coastGrid.urban?.river?.sections);
    expect(coastAvenues.roads.some(road => road.id?.startsWith('urban-street-x-')
      && new Set(road.points.map(point => point.x)).size > 2)).toBe(true);
  });

  it.each([
    ['buenos-aires', 'large', 1],
    ['istanbul', 'medium', 46],
  ] as const)('keeps %s coastal staging blocks and their supplies on dry land', (id, size, seed) => {
    const map = generateUrbanMap(seed, size, getUrbanCityProfile(id)!);
    for (const zone of map.deploymentZones) {
      expect(zone.maxX).toBeGreaterThan(zone.minX);
      expect(zone.maxZ).toBeGreaterThan(zone.minZ);
      for (const point of map.resupplyPoints.filter(point => point.team === zone.team)) {
        expect(point.x).toBeGreaterThanOrEqual(zone.minX);
        expect(point.x).toBeLessThanOrEqual(zone.maxX);
        expect(point.z).toBeGreaterThanOrEqual(zone.minZ);
        expect(point.z).toBeLessThanOrEqual(zone.maxZ);
      }
      for (const x of [zone.minX, zone.maxX]) for (const z of [zone.minZ, zone.maxZ]) {
        expect(isUrbanRiverPoint(map.urban!.river!, x, z)).toBe(false);
      }
    }
  });

  it('changes river geometry between a gridded floodplain and an organic river city', () => {
    const grid = generateUrbanMap(46, 'medium', { ...preset, terrain: 'river', layout: 'grid' });
    const winding = generateUrbanMap(46, 'medium', { ...preset, terrain: 'river', layout: 'organic' });
    expect(grid.urban?.river?.sections).not.toEqual(winding.urban?.river?.sections);
    expect(grid.roads).not.toEqual(winding.roads);
    expect(grid.bridges).toHaveLength(3);
    expect(winding.bridges).toHaveLength(3);
  });

  it.each(WORLD_URBAN_CITIES)('connects both $name deployments to every objective', city => {
    const map = generateUrbanMap(46, 'medium', city);
    const nav = getGroundNavigation(map);
    expect(map.urban?.cityId).toBe(city.id);
    expect(map.settlements[0]?.name).toBe(city.name);
    expect(map.buildings.length).toBeGreaterThan(600);
    const wet = city.terrain === 'coast' || city.terrain === 'river';
    expect(Boolean(map.urban?.river)).toBe(wet);
    expect(map.bridges).toHaveLength(city.terrain === 'river' ? 3 : 0);
    for (const entry of map.resupplyPoints.filter(point => point.id.endsWith('_avenue'))) {
      const from = new Vector3(entry.x, 0, entry.z);
      for (const zone of map.captureZones) {
        const to = new Vector3(zone.x, 0, zone.z);
        expect(nav.findPath(from, to), `${city.name} ${entry.team} to ${zone.name}`).not.toBeNull();
      }
    }
  });
});
