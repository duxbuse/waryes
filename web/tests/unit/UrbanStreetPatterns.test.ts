import { describe, expect, it } from 'vitest';
import { getUrbanCityProfile, type UrbanBuildingForm, type UrbanCityProfile, type UrbanStreetPattern } from '@shared/maps/urban/urbanCityProfiles';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { generateUrbanMap } from '@shared/maps/generation/generateUrbanMap';
import type { UrbanPoint } from '../../src/game/map/urban/urbanStreetShape';

function city(streets: UrbanStreetPattern): UrbanCityProfile {
  return {
    id: 'sandstone', name: 'Sandstone', country: 'Test', sourceRank: 1, populationThousands: 1,
    geography: 'Test district', terrain: 'basin', layout: 'grid', streets,
  };
}

function crossesItself(outline: readonly UrbanPoint[]): boolean {
  const side = (a: UrbanPoint, b: UrbanPoint, p: UrbanPoint) => (b.x - a.x) * (p.z - a.z) - (b.z - a.z) * (p.x - a.x);
  const opposite = (a: number, b: number) => Math.min(a,b) < -1e-7 && Math.max(a,b) > 1e-7;
  return outline.some((a, i) => {
    const b = outline[(i + 1) % outline.length]!;
    return outline.slice(i + 2).some((c, j) => {
      const d = outline[(i + j + 3) % outline.length]!;
      return opposite(side(a, b, c), side(a, b, d)) && opposite(side(c, d, a), side(c, d, b));
    });
  });
}

describe('Patterned urban street surveys', () => {
  it.each(['melbourne', 'shanghai', 'new-delhi'])('gives the banks of %s independent street surveys', id => {
    const map = generateUrbanMap(46, 'medium', getUrbanCityProfile(id));
    const quay = (bank: string) => new Map(map.intersections.flatMap(junction => {
      const match = junction.id.match(/^urban-crossing-(\d+)-\d+$/);
      return match && junction.roadIds.includes(`urban-${bank}-quay`) ? [[match[1], junction] as const] : [];
    }));
    const north = quay('north');
    const south = quay('south');
    const offset = [...north].filter(([column, a]) => {
      const b = south.get(column);
      return b && Math.abs(a.x - b.x) > 18;
    });
    expect(offset.length).toBeGreaterThanOrEqual(3);

    const heading = (node: (typeof map.intersections)[number], inland: -1 | 1) => {
      const street = map.roads.find(road => road.id?.startsWith('urban-street-x-') && node.roadIds.includes(road.id))!;
      const quayIndex = street.points.findIndex(point => point.x === node.x && point.z === node.z);
      const next = street.points[quayIndex + inland]!;
      return Math.atan2(inland * (next.x - node.x), inland * (next.z - node.z));
    };
    const differentBearings = offset.filter(([column, a]) => {
      const b = south.get(column)!;
      return Math.abs(heading(a, -1) - heading(b, 1)) > Math.PI / 30;
    });
    expect(differentBearings.length).toBeGreaterThanOrEqual(2);

    for (const bridge of map.bridges) {
      const road = map.roads.find(road => road.id === bridge.roadId)!;
      const quayNodes = map.intersections.filter(junction => junction.roadIds.includes(road.id!)
        && junction.roadIds.some(id => id.endsWith('-quay')));
      expect(quayNodes).toHaveLength(2);
      expect(quayNodes.every(node => Math.abs(node.x - bridge.x) < 0.001)).toBe(true);
      const deck = road.points.filter(point => Math.abs(point.z - bridge.z) <= bridge.length / 2 + 0.001);
      expect(deck.length).toBeGreaterThanOrEqual(2);
      expect(deck.every(point => Math.abs(point.x - bridge.x) < 0.001)).toBe(true);
    }
  });

  it('builds longer rectangular blocks when one direction uses fewer streets', () => {
    const squared = generateUrbanMap(46, 'medium', city({ pattern: 'grid', blocks: [1, 1] }));
    const elongated = generateUrbanMap(46, 'medium', city({ pattern: 'grid', blocks: [0.79, 1.36] }));
    const countLines = (map: typeof squared, axis: 'x' | 'z') => new Set(map.roads.flatMap(road => {
      const id = road.id?.match(new RegExp(`^urban-street-${axis}-(\\d+)`));
      return id ? [id[1]] : [];
    })).size;
    expect(countLines(elongated, 'x')).toBeLessThan(countLines(squared, 'x'));
    expect(countLines(elongated, 'z')).toBeGreaterThan(countLines(squared, 'z'));
  });

  it('selects district building heights without changing the same seed footprints', () => {
    const profile = city({ pattern: 'grid', blocks: [1, 1] });
    const form = { roof: 'terrace', frontage: 'stone', masonry: 0x928170, roofing: 0x554433 } as const;
    const architecture = {
      street: { ...form, floors: [2, 2] }, center: { ...form, floors: [7, 7] },
    } satisfies { street: UrbanBuildingForm; center: UrbanBuildingForm };
    const original = generateUrbanMap(46, 'medium', profile);
    const revised = generateUrbanMap(46, 'medium', { ...profile, architecture });
    const footprint = ({ x, z, width, depth, rotation }: typeof original.buildings[number]) => ({ x, z, width, depth, rotation });
    expect(revised.buildings.map(footprint)).toEqual(original.buildings.map(footprint));
    const neighborhoods = new Map(revised.urban!.blocks.map(block => [block.id, block.neighborhood]));
    const isCenter = (building: typeof revised.buildings[number]) =>
      neighborhoods.get(building.urbanBlockId!) === 'commercial' || building.subtype === 'office_building';
    expect(revised.buildings.some(isCenter)).toBe(true);
    for (const [i, building] of revised.buildings.entries()) {
      if (building.category === 'industrial') {
        expect(building).toEqual(original.buildings[i]);
      } else {
        const floors = isCenter(building) ? 7 : 2;
        expect(building.floors).toBe(floors);
        expect(building.height).toBeCloseTo(floors * 3.05 + 0.55);
        expect(building.garrisonCapacity).toBe(Math.min(20, floors * 3));
      }
    }
  });

  it.each([
    ['lanes', 'lane'], ['diagonal', 'diagonal'], ['radial', 'spoke'],
  ] as const)('connects %s to the surrounding street graph and divides lots along them', (pattern, street) => {
    const map = generateUrbanMap(46, 'medium', city({ pattern, blocks: [1, 1], center: [0, -0.18] }));
    const roads = map.roads.filter(road => road.id?.startsWith(`urban-${street}-`));
    expect(roads.length).toBeGreaterThanOrEqual(2);

    const nav = getGroundNavigation(map);
    for (const road of roads) {
      const start = road.points[0]!;
      const end = road.points.at(-1)!;
      expect(nav.canMoveDirectly(start, end)).toBe(true);
      for (const point of [start, end]) {
        expect(map.intersections.some(node => node.x === point.x && node.z === point.z
          && node.roadIds.includes(road.id!) && node.roadIds.length >= 2)).toBe(true);
      }
    }
    expect(map.urban?.blocks.some(block => block.id.endsWith('-b'))).toBe(true);
  });

  it.each([
    ['dhaka', 'small', 7], ['bangkok', 'medium', 9990], ['ho-chi-minh-city', 'medium', 7],
  ] as const)('leaves usable land between dense %s streets and the river', (name, size, seed) => {
    const map = generateUrbanMap(seed, size, getUrbanCityProfile(name)!);
    for (const block of map.urban!.blocks) {
      const outline = block.outline!;
      const signedArea = outline.reduce((sum, point, index) => {
        const next = outline[(index + 1) % outline.length]!;
        return sum + point.x * next.z - next.x * point.z;
      }, 0) / 2;
      expect(signedArea, block.id).toBeGreaterThan(0);
    }
  });

  it.each(['dhaka', 'moscow', 'new-delhi'])('makes simple parcel boundaries where %s streets turn', id => {
    const map = generateUrbanMap(46, 'medium', getUrbanCityProfile(id)!);
    const crossed = map.urban!.blocks.filter(block => crossesItself(block.outline!)).map(block => block.id);
    expect(crossed).toEqual([]);
  });

  it('fits a connected lane among the short blocks on a small Bangkok map', () => {
    const map = generateUrbanMap(9990, 'small', getUrbanCityProfile('bangkok')!);
    expect(map.roads.some(road => road.id?.startsWith('urban-lane-'))).toBe(true);
  });
});
