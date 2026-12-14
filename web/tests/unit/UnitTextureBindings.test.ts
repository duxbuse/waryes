import { describe, expect, it } from 'vitest';
import { TEXTURE_MANIFEST_FIXTURE } from '../../src/game/textures/textureManifest';
import {
  getUnitCategoryTextureId,
  resolveUnitTextureBinding,
} from '../../src/game/textures/unitTextureBindings';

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
      'low'
    );

    expect(binding.status).toBe('resolved');
    expect(binding.bindingSource).toBe('fallback');
    expect(binding.logicalTextureId).toBe('unit.infantry.albedo');
    expect(binding.entry?.url).toBe('/assets/textures/low/units/infantry-albedo.webp');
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
});
