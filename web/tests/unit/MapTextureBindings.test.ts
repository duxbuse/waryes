import * as THREE from 'three';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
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
import type { GameMap } from '../../src/data/types';

function createCanvasContextStub() {
  return {
    createImageData: (width: number, height: number) => ({
      data: new Uint8ClampedArray(width * height * 4),
      width,
      height,
    }),
    putImageData: vi.fn(),
    clearRect: vi.fn(),
    strokeText: vi.fn(),
    fillText: vi.fn(),
    beginPath: vi.fn(),
    moveTo: vi.fn(),
    lineTo: vi.fn(),
    closePath: vi.fn(),
    stroke: vi.fn(),
    fill: vi.fn(),
    measureText: vi.fn(() => ({ width: 0 })),
    setTransform: vi.fn(),
  } as const;
}

function createMap(): GameMap {
  return {
    id: 'map-texture-bindings',
    seed: 42,
    size: 'small',
    biome: 'plains',
    width: 32,
    height: 32,
    cellSize: 16,
    terrain: [
      [
        { type: 'field', elevation: 0, cover: 'none' },
        { type: 'road', elevation: 0, cover: 'none' },
      ],
      [
        { type: 'river', elevation: 0, cover: 'none' },
        { type: 'building', elevation: 0, cover: 'none' },
      ],
    ],
    roads: [
      {
        id: 'road-1',
        type: 'town',
        width: 6,
        points: [
          { x: -8, z: 0 },
          { x: 8, z: 0 },
        ],
      },
    ],
    intersections: [],
    buildings: [
      {
        id: 'building-1',
        type: 'house',
        category: 'residential',
        x: 4,
        z: 4,
        width: 6,
        depth: 6,
        height: 5,
        rotation: 0,
        floors: 1,
      },
    ],
    settlements: [],
    captureZones: [],
    deploymentZones: [],
    entryPoints: [],
    resupplyPoints: [],
    waterBodies: [],
    bridges: [
      {
        id: 'bridge-1',
        x: -4,
        z: -4,
        length: 10,
        width: 4,
        elevation: 1,
        angle: 0,
      },
    ],
    terrainFeatures: [],
    baseElevation: 0,
    maxElevation: 0,
  } as GameMap;
}

function collectTextureBindings(root: THREE.Object3D): Array<{ logicalTextureId: string; status: string }> {
  const bindings: Array<{ logicalTextureId: string; status: string }> = [];

  root.traverse((object) => {
    const binding = object.userData['textureBinding'] as { logicalTextureId?: string; status?: string } | undefined;
    if (binding?.logicalTextureId && binding.status) {
      bindings.push({ logicalTextureId: binding.logicalTextureId, status: binding.status });
    }
  });

  return bindings;
}

function collectResolvedTextureMaps(root: THREE.Object3D): Array<{ logicalTextureId: string; sourceUrl?: string }> {
  const maps: Array<{ logicalTextureId: string; sourceUrl?: string }> = [];

  root.traverse((object) => {
    if (!(object instanceof THREE.Mesh)) {
      return;
    }

    const binding = object.userData['textureBinding'] as
      | { logicalTextureId?: string; status?: string; entry?: { url?: string } }
      | undefined;

    if (binding?.status !== 'resolved' || !binding.logicalTextureId) {
      return;
    }

    const material = Array.isArray(object.material) ? object.material[0] : object.material;
    const sourceUrl = material?.map?.userData?.['sourceUrl'] as string | undefined;

    if (sourceUrl) {
      maps.push({ logicalTextureId: binding.logicalTextureId, sourceUrl });
    }
  });

  return maps;
}

beforeAll(() => {
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => createCanvasContextStub() as never);
});

afterAll(() => {
  vi.restoreAllMocks();
});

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

    renderer.render(createMap());

    const bindings = collectTextureBindings(renderer.getMapGroup());
    const maps = collectResolvedTextureMaps(renderer.getMapGroup());

    expect(bindings).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ logicalTextureId: 'terrain.grass.albedo', status: 'resolved' }),
        expect.objectContaining({ logicalTextureId: 'surface.road.albedo', status: 'resolved' }),
        expect.objectContaining({ logicalTextureId: 'surface.bridge.albedo', status: 'resolved' }),
        expect.objectContaining({ logicalTextureId: 'building.wall.albedo', status: 'resolved' }),
        expect.objectContaining({ logicalTextureId: 'building.roof.albedo', status: 'resolved' }),
      ])
    );

    expect(maps).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          logicalTextureId: 'terrain.grass.albedo',
          sourceUrl: '/assets/textures/low/terrain/grass-albedo.webp',
        }),
        expect.objectContaining({
          logicalTextureId: 'surface.road.albedo',
          sourceUrl: '/assets/textures/low/surfaces/road-albedo.webp',
        }),
        expect.objectContaining({
          logicalTextureId: 'surface.bridge.albedo',
          sourceUrl: '/assets/textures/low/surfaces/bridge-albedo.webp',
        }),
        expect.objectContaining({
          logicalTextureId: 'building.wall.albedo',
          sourceUrl: '/assets/textures/low/buildings/wall-albedo.webp',
        }),
        expect.objectContaining({
          logicalTextureId: 'building.roof.albedo',
          sourceUrl: '/assets/textures/low/buildings/roof-albedo.webp',
        }),
      ])
    );

    expect(loadSpy.mock.calls.map(([url]) => url)).toEqual(
      expect.arrayContaining([
        '/assets/textures/low/terrain/grass-albedo.webp',
        '/assets/textures/low/surfaces/road-albedo.webp',
        '/assets/textures/low/surfaces/bridge-albedo.webp',
        '/assets/textures/low/buildings/wall-albedo.webp',
        '/assets/textures/low/buildings/roof-albedo.webp',
      ])
    );

    renderer.dispose();
    loadSpy.mockRestore();
  });
});
