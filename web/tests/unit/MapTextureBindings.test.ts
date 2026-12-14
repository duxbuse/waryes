import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { MapRenderer } from '../../src/game/map/MapRenderer';
import {
  getBiomeSurfaceTextureId,
  getBuildingRoofTextureId,
  getBuildingWallTextureId,
  getBridgeSurfaceTextureId,
  getRoadSurfaceTextureId,
  resolveMapTextureBinding,
} from '../../src/game/textures/mapTextureBindings';
import { TEXTURE_MANIFEST_FIXTURE } from '../../src/game/textures/textureManifest';
import { flatRenderMap } from './flatRenderMap';

function createMap() {
  const map = flatRenderMap('plains');
  map.terrain[0]![1]!.type = 'road';
  map.terrain[1]![0]!.type = 'river';
  map.terrain[1]![1]!.type = 'building';
  map.roads.push({ id: 'road-1', type: 'town', width: 6, points: [{ x: -8, z: 0 }, { x: 8, z: 0 }] });
  map.buildings.push({
    type: 'house', category: 'residential', x: 4, z: 4, width: 6, depth: 6,
    height: 5, rotation: 0, floors: 1, garrisonCapacity: 1,
  });
  map.bridges.push({ id: 'bridge-1', x: -4, z: -4, length: 10, width: 4, elevation: 1, angle: 0 });
  return map;
}

const surfaces = {
  'terrain.grass.albedo': 'terrain/grass-albedo',
  'surface.road.albedo': 'surfaces/road-albedo',
  'surface.bridge.albedo': 'surfaces/bridge-albedo',
  'building.wall.albedo': 'buildings/wall-albedo',
  'building.roof.albedo': 'buildings/roof-albedo',
};

describe('map texture bindings', () => {
  it('maps map surfaces to stable logical texture ids and resolves them through the manifest', () => {
    expect(getBiomeSurfaceTextureId('plains')).toBe('terrain.grass.albedo');
    expect(getRoadSurfaceTextureId('highway')).toBe('surface.road.albedo');
    expect(getBridgeSurfaceTextureId()).toBe('surface.bridge.albedo');
    expect(getBuildingWallTextureId({ type: 'house', category: 'residential' } as never)).toBe('building.wall.albedo');
    expect(getBuildingRoofTextureId({ type: 'house', category: 'residential' } as never)).toBe('building.roof.albedo');

    const binding = resolveMapTextureBinding(TEXTURE_MANIFEST_FIXTURE, 'surface.road.albedo', 'high');

    expect(binding.status).toBe('resolved');
    expect(binding.logicalTextureId).toBe('surface.road.albedo');
    expect(binding.resolvedTier).toBe('high');
    expect(binding.entry?.url).toBe('/assets/textures/high/surfaces/road-albedo.webp');
  });

  it('loads manifest texture urls into renderer material maps for terrain, road, bridge, and building surfaces', () => {
    const loadSpy = vi.spyOn(THREE.TextureLoader.prototype, 'load').mockImplementation((url, onLoad) => {
      const texture = new THREE.Texture();
      texture.userData['sourceUrl'] = url;
      onLoad?.(texture);
      return texture;
    });

    const renderer = new MapRenderer(new THREE.Scene(), 'plains');
    try {
      renderer.render(createMap());
      const maps = new Map<string, Set<string>>();
      renderer.getMapGroup().traverse(object => {
        const binding = object.userData.textureBinding;
        if (!(object instanceof THREE.Mesh) || binding?.status !== 'resolved') return;
        const material = Array.isArray(object.material) ? object.material[0] : object.material;
        const urls = maps.get(binding.logicalTextureId) ?? new Set<string>();
        urls.add(material.map?.userData.sourceUrl);
        maps.set(binding.logicalTextureId, urls);
      });

      for (const [id, path] of Object.entries(surfaces)) {
        const url = `/assets/textures/low/${path}.webp`;
        expect(maps.get(id), id).toContain(url);
        expect(loadSpy.mock.calls.map(([requested]) => requested)).toContain(url);
      }
    } finally {
      renderer.dispose();
      loadSpy.mockRestore();
    }
  });
});
