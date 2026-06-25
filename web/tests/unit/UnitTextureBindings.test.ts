import * as THREE from 'three';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { TacticalIconRenderer } from '../../src/game/rendering/TacticalIconRenderer';
import { TEXTURE_MANIFEST_FIXTURE } from '../../src/game/textures/textureManifest';
import {
  getUnitCategoryTextureId,
  resolveUnitTextureBinding,
} from '../../src/game/textures/unitTextureBindings';
import type { Game } from '../../src/core/Game';

function createCanvasContextStub() {
  return {
    beginPath: vi.fn(),
    arc: vi.fn(),
    fill: vi.fn(),
    stroke: vi.fn(),
    fillRect: vi.fn(),
    strokeRect: vi.fn(),
    moveTo: vi.fn(),
    lineTo: vi.fn(),
    closePath: vi.fn(),
    measureText: vi.fn(() => ({ width: 0 })),
    clearRect: vi.fn(),
  } as const;
}

beforeAll(() => {
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => createCanvasContextStub() as never);
});

afterAll(() => {
  vi.restoreAllMocks();
});

describe('unit texture bindings', () => {
  it('maps unit categories to stable logical texture ids and resolves them through the manifest', () => {
    expect(getUnitCategoryTextureId('INF')).toBe('unit.infantry.albedo');
    expect(getUnitCategoryTextureId('TNK')).toBe('unit.tank.albedo');

    const binding = resolveUnitTextureBinding(
      TEXTURE_MANIFEST_FIXTURE,
      { category: 'TNK', unitDataId: 'tank-hunter' },
      'high'
    );

    expect(binding.status).toBe('resolved');
    expect(binding.bindingSource).toBe('category');
    expect(binding.logicalTextureId).toBe('unit.tank.albedo');
    expect(binding.resolvedTier).toBe('high');
    expect(binding.entry?.url).toBe('/assets/textures/high/units/tank-albedo.webp');
  });

  it('falls back conservatively for unknown unit categories', () => {
    const binding = resolveUnitTextureBinding(
      TEXTURE_MANIFEST_FIXTURE,
      { category: 'UNKNOWN-CATEGORY', unitDataId: 'mystery-unit' },
      'medium'
    );

    expect(binding.status).toBe('resolved');
    expect(binding.bindingSource).toBe('fallback');
    expect(binding.logicalTextureId).toBe('unit.infantry.albedo');
    expect(binding.entry?.url).toBe('/assets/textures/medium/units/infantry-albedo.webp');
  });

  it('prefers an exact-unit override over the category binding when one is supplied', () => {
    const binding = resolveUnitTextureBinding(
      TEXTURE_MANIFEST_FIXTURE,
      { category: 'INF', unitDataId: 'elite-rifle-squad' },
      'low',
      {
        exactUnitTextureIds: {
          'elite-rifle-squad': 'unit.commander.albedo',
        },
      }
    );

    expect(binding.bindingSource).toBe('exact-unit');
    expect(binding.logicalTextureId).toBe('unit.commander.albedo');
    expect(binding.status).toBe('missing');
    expect(binding.entry).toBeUndefined();
  });

  it('attaches unit texture binding metadata to tactical unit sprites', () => {
    const loadSpy = vi.spyOn(THREE.TextureLoader.prototype, 'load').mockImplementation((url, onLoad) => {
      const texture = new THREE.Texture();
      texture.userData['sourceUrl'] = url;
      onLoad?.(texture);
      return texture;
    });

    const scene = new THREE.Scene();
    const renderer = new TacticalIconRenderer({} as Game, scene);
    const unit = {
      id: 'unit-1',
      category: 'INF',
      team: 'player',
      ownerId: 'player',
      mesh: new THREE.Group(),
      unitDataId: 'rifle-squad',
    } as never;

    renderer.initialize();
    renderer.registerUnit(unit);

    const sprite = scene.children.find((child) => child instanceof THREE.Sprite) as THREE.Sprite | undefined;
    expect(sprite).toBeDefined();
    expect(sprite?.userData['textureBinding']).toMatchObject({
      bindingSource: 'category',
      logicalTextureId: 'unit.infantry.albedo',
      status: 'resolved',
    });
    expect((sprite?.material as THREE.SpriteMaterial | undefined)?.map?.userData['sourceUrl']).toBe(
      '/assets/textures/low/units/infantry-albedo.webp'
    );
    expect((sprite?.material as THREE.SpriteMaterial | undefined)?.color.getHexString()).toBe('4aff4a');

    renderer.dispose();
    loadSpy.mockRestore();
  });
});
