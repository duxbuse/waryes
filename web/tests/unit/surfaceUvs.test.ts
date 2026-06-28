import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { appendMultiRowStripUvs, appendWorldSpaceUvs, SURFACE_TEXTURE_TILE_SIZE } from '../../src/game/map/surfaceUvs';

describe('surfaceUvs', () => {
  it('generates strip UVs for paired road vertices', () => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute(
      'position',
      new THREE.Float32BufferAttribute(
        [
          0, 0, 0,
          0, 0, 4,
          8, 0, 0,
          8, 0, 4,
        ],
        3
      )
    );

    appendMultiRowStripUvs(geometry, 2);

    const uv = geometry.getAttribute('uv') as THREE.BufferAttribute;
    expect(uv.count).toBe(4);
    expect(uv.getX(0)).toBe(0);
    expect(uv.getY(0)).toBe(0);
    expect(uv.getY(1)).toBe(1);
    expect(uv.getX(2)).toBeCloseTo(8 / SURFACE_TEXTURE_TILE_SIZE);
  });

  it('generates world-space UVs with chunk offsets', () => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute(
      'position',
      new THREE.Float32BufferAttribute(
        [
          -4, 0, -4,
          4, 0, 4,
        ],
        3
      )
    );

    appendWorldSpaceUvs(geometry, SURFACE_TEXTURE_TILE_SIZE, 16, 32);

    const uv = geometry.getAttribute('uv') as THREE.BufferAttribute;
    expect(uv.getX(0)).toBeCloseTo(12 / SURFACE_TEXTURE_TILE_SIZE);
    expect(uv.getY(0)).toBeCloseTo(28 / SURFACE_TEXTURE_TILE_SIZE);
    expect(uv.getX(1)).toBeCloseTo(20 / SURFACE_TEXTURE_TILE_SIZE);
    expect(uv.getY(1)).toBeCloseTo(36 / SURFACE_TEXTURE_TILE_SIZE);
  });
});
