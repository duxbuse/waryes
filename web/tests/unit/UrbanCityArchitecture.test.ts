import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { WORLD_URBAN_CITIES, type UrbanCityId } from '@shared/maps/urban/urbanCityProfiles';
import type { Building, GameMap, UrbanNeighborhood } from '../../src/data/types';
import type { SurfaceResources } from '../../src/game/map/countryside/types';
import { renderUrbanBuildings } from '../../src/game/map/urban/renderUrbanBuildings';

const house: Building = {
  x: 0, z: 0, width: 12, depth: 14, height: 9, floors: 3,
  type: 'house', subtype: 'townhouse', category: 'residential', garrisonCapacity: 9, urbanBlockId: 'district',
};

const office: Building = {
  ...house, height: 21, floors: 7, type: 'shop', subtype: 'office_building', category: 'commercial',
};

function inspect(cityId: UrbanCityId, neighborhood: UrbanNeighborhood, tier: 'high' | 'low' = 'high') {
  const building = neighborhood === 'commercial' ? office : house;
  const group = new THREE.Group();
  const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
  const map = {
    seed: 46, size: 'medium', width: 1000, height: 1000, buildings: [building],
    urban: { cityId, blocks: [{ id: 'district', neighborhood, kind: 'mixed', minX: -30, minZ: -20, maxX: 25, maxZ: 30 }] },
  } satisfies Pick<GameMap, 'seed' | 'size' | 'width' | 'height' | 'buildings' | 'urban'>;
  renderUrbanBuildings(group, map as GameMap, () => 0, tier, resources);
  const detail = group.getObjectByName('urban-building') as THREE.Mesh;
  const overview = group.getObjectByName('urban-building-overview') as THREE.Mesh;
  expect(detail.parent!.userData['building']).toBe(building);
  const positions = Array.from(detail.geometry.getAttribute('position').array);
  const colors = Array.from(detail.geometry.getAttribute('color').array);
  const overviewPositions = Array.from(overview.geometry.getAttribute('position').array);
  detail.geometry.dispose();
  overview.geometry.dispose();
  resources.materials.forEach(material => material.dispose());
  resources.textures.forEach(texture => texture.dispose());
  return { positions, colors, overviewPositions };
}

describe('Named Urban architecture', () => {
  it('draws projecting eaves in Tokyo and a lower roof terrace in Cairo', () => {
    const tokyo = inspect('tokyo', 'old-town');
    const cairo = inspect('cairo', 'old-town');
    const roofMax = (positions: number[]) => Math.max(...positions.filter((_, index) => index % 3 === 1));
    expect(roofMax(tokyo.positions)).toBeGreaterThan(house.height + 1.5);
    expect(roofMax(cairo.positions)).toBeLessThan(house.height + 1.5);
    expect(tokyo.positions.some((x, index) => index % 3 === 0 &&
      Math.abs(x) > house.width / 2 + 0.12 && tokyo.positions[index + 1]! >= house.height)).toBe(true);
    expect(tokyo.overviewPositions).not.toEqual(cairo.overviewPositions);
  });

  it('keeps the New York stoop and stepped towers at both quality tiers', () => {
    const street = inspect('new-york-city', 'old-town');
    expect(street.positions.some((z, index) => index % 3 === 2 &&
      z > house.depth / 2 + 0.75 && street.positions[index - 1]! > 0.03 && street.positions[index - 1]! < 0.7)).toBe(true);
    expect(inspect('new-york-city', 'old-town', 'low')).toEqual(street);
    const center = inspect('new-york-city', 'commercial');
    expect(Math.max(...center.overviewPositions.filter((_, index) => index % 3 === 1))).toBeGreaterThan(office.height + 2);
    expect(inspect('new-york-city', 'commercial', 'low')).toEqual(center);
  });

  it('gives every named preset its own combined street and central building geometry', () => {
    const profiles = WORLD_URBAN_CITIES.map(({ id }) =>
      JSON.stringify([inspect(id, 'old-town').positions, inspect(id, 'commercial').positions]));
    expect(new Set(profiles).size).toBe(WORLD_URBAN_CITIES.length);
  });
});
