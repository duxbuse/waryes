import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { getUrbanCityProfile, WORLD_URBAN_CITIES } from '@shared/maps/urban/urbanCityProfiles';
import type { Building, GameMap } from '../../src/data/types';
import type { SurfaceResources } from '../../src/game/map/countryside/types';
import { renderUrbanBuildings } from '../../src/game/map/urban/renderUrbanBuildings';
import { createUrbanShopSigns } from '../../src/game/map/urban/urbanShopSigns';

const shop: Building = {
  x: 0, z: 0, width: 8, depth: 12, height: 9, floors: 3, rotation: Math.PI / 2,
  type: 'shop', category: 'commercial', subtype: 'shop', garrisonCapacity: 8,
};
const office: Building = { ...shop, x: 23, z: 23, subtype: 'office_building' };
const house: Building = { ...shop, x: 45, z: 45, type: 'house', category: 'residential', subtype: 'townhouse' };

function render(buildings: Building[], tier: 'high' | 'low' = 'high') {
  const group = new THREE.Group();
  const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
  const map = {
    seed: 46, size: 'medium', width: 1000, height: 1000, buildings, urban: { blocks: [] },
  } as unknown as GameMap;
  renderUrbanBuildings(group, map, () => 4, tier, resources);
  group.updateMatrixWorld(true);
  return { group, resources };
}

describe('Urban storefront signs', () => {
  it('hangs a sign only on the street-facing side of retail buildings', () => {
    const { group } = render([shop, office, house]);
    const signs = group.getObjectsByProperty('name', 'urban-shop-signs') as THREE.Mesh[];
    expect(signs).toHaveLength(1);

    const box = new THREE.Box3().setFromObject(signs[0]!);
    expect(box.min.x).toBeGreaterThan(shop.depth / 2);
    expect(box.max.x).toBeLessThan(shop.depth / 2 + 1);
    expect(box.min.z).toBeGreaterThan(-shop.width / 2);
    expect(box.max.z).toBeLessThan(shop.width / 2);
    expect(box.min.y).toBeGreaterThan(6);
    expect(box.max.y).toBeLessThan(8);
    expect(new THREE.Raycaster(new THREE.Vector3(10, 7, 0), new THREE.Vector3(-1, 0, 0))
      .intersectObject(signs[0]!)).toHaveLength(0);
  });

  it('shares one texture and material across blocks and hides signs beyond the facade LOD', () => {
    const { group, resources } = render([shop, { ...shop, x: 210 }]);
    const signs = group.getObjectsByProperty('name', 'urban-shop-signs') as THREE.Mesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>[];
    expect(signs).toHaveLength(2);
    expect(signs[0]!.material).toBe(signs[1]!.material);
    expect(resources.materials.has(signs[0]!.material)).toBe(true);
    expect(resources.textures.has(signs[0]!.material.map!)).toBe(true);

    const lod = signs[0]!.parent!.parent as THREE.LOD;
    expect(lod).toBeInstanceOf(THREE.LOD);
    const camera = new THREE.PerspectiveCamera();
    camera.position.set(0, 1200, 0);
    camera.updateMatrixWorld(true);
    lod.update(camera);
    expect(signs[0]!.parent!.visible).toBe(false);
  });

  it('keeps board placement deterministic across texture tiers with a smaller Low atlas', () => {
    const high = render([shop], 'high').group.getObjectByName('urban-shop-signs') as THREE.Mesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>;
    const low = render([shop], 'low').group.getObjectByName('urban-shop-signs') as typeof high;
    expect(low).toBeDefined();
    expect(high.material.map?.image.width).toBeGreaterThan(low.material.map?.image.width);
    expect(high.geometry.getAttribute('position').array).toEqual(low.geometry.getAttribute('position').array);
  });

  it('varies the labels of adjacent storefronts sharing a frontage', () => {
    const inn: Building = { ...shop, subtype: 'inn', urbanBlockId: 'retail' };
    const { group } = render([inn, { ...inn, z: 9 }]);
    const sign = group.getObjectByName('urban-shop-signs') as THREE.Mesh;
    const uv = sign.geometry.getAttribute('uv');
    const nextBoard = uv.count / 2;
    expect([uv.getX(nextBoard), uv.getY(nextBoard)]).not.toEqual([uv.getX(0), uv.getY(0)]);
  });

  it('does not allocate an atlas on a map without storefronts', () => {
    const context = vi.spyOn(HTMLCanvasElement.prototype, 'getContext');
    try {
      const { group, resources } = render([house, office]);
      expect(group.getObjectByName('urban-shop-signs')).toBeUndefined();
      expect(resources.textures.size).toBe(1);
      expect(context).not.toHaveBeenCalled();
    } finally {
      context.mockRestore();
    }
  });

  it('paints each city’s labels in its own script and shapes Arabic signs right to left', () => {
    const getContext = HTMLCanvasElement.prototype.getContext;
    const labels: { text: string; direction: CanvasDirection }[] = [];
    const get = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement) {
      const context = getContext.call(this, '2d') as CanvasRenderingContext2D;
      context.fillText = text => { labels.push({ text, direction: context.direction }); };
      return context;
    } as typeof getContext);
    try {
      for (const profile of WORLD_URBAN_CITIES) {
        const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
        createUrbanShopSigns(profile.shopSigns, 'high', resources);
        expect([...resources.textures]).toHaveLength(1);
      }
      expect(labels.map(entry => entry.text)).toEqual(WORLD_URBAN_CITIES.flatMap(city => city.shopSigns.labels));
      expect(labels.find(entry => entry.text === 'بقالة')?.direction).toBe('rtl');
      expect(labels.find(entry => entry.text === '八百屋')?.direction).toBe('ltr');
    } finally {
      get.mockRestore();
    }
  });

  it('falls back to the local romanization when a required native character is unavailable', () => {
    const getContext = HTMLCanvasElement.prototype.getContext;
    const labels: string[] = [];
    const missingGlyph = { width: 9, actualBoundingBoxAscent: 5, actualBoundingBoxDescent: 1,
      actualBoundingBoxLeft: 0, actualBoundingBoxRight: 8 };
    const get = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement) {
      const context = getContext.call(this, '2d') as CanvasRenderingContext2D;
      context.fillText = text => { labels.push(text); };
      context.measureText = text => (/[^\u0020-\u007E]/u.test(text) ? missingGlyph : { ...missingGlyph, width: 12 }) as TextMetrics;
      return context;
    } as typeof getContext);
    try {
      createUrbanShopSigns(getUrbanCityProfile('tokyo')!.shopSigns!, 'low', { materials: new Set(), textures: new Set() });
      expect(labels).toEqual(['YAOYA', 'KISSA', 'PANYA']);
    } finally {
      get.mockRestore();
    }
  });
});
