import * as THREE from 'three';
import type { GameMap } from '../../data/types';
import { BIOME_DETAIL } from './biomes/profiles';
import { landscapeNoise } from './countryside/landscape';

/**
 * A world-anchored, non-interactive extension of the biome outside the play area.
 * The fog pass writes these display colors directly, so nothing beyond the
 * boundary needs to be generated as gameplay terrain or participate in picking.
 */
export function landscapeBackdrop({ biome, seed }: Pick<GameMap, 'biome' | 'seed'>): THREE.DataTexture {
  const { surface } = BIOME_DETAIL[biome];
  const dark = new THREE.Color(surface.forest).lerp(new THREE.Color(0x342927), 0.88).convertLinearToSRGB();
  const light = new THREE.Color(surface.light).lerp(new THREE.Color(0x966844), 0.79).convertLinearToSRGB();
  const tint = new THREE.Color();
  const size = 128;
  const pixels = new Uint8Array(size * size * 4);
  for (let z = 0; z < size; z++) {
    for (let x = 0; x < size; x++) {
      const relief = landscapeNoise(seed, x, z, 32, 4);
      const cover = landscapeNoise(seed ^ 0xfa11, x, z, 8, 16);
      const grass = landscapeNoise(seed ^ 0x7891, x, z, 2, 64);
      const tone = THREE.MathUtils.smoothstep(relief * 0.55 + cover * 0.35 + grass * 0.1, 0.23, 0.78);
      tint.copy(dark).lerp(light, tone * 0.81).multiplyScalar(0.35 + 0.19 * grass);
      const offset = (z * size + x) * 4;
      pixels[offset] = tint.r * 255;
      pixels[offset + 1] = tint.g * 255;
      pixels[offset + 2] = tint.b * 255;
      pixels[offset + 3] = 255;
    }
  }
  const texture = new THREE.DataTexture(pixels, size, size);
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.generateMipmaps = true;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.magFilter = THREE.LinearFilter;
  texture.needsUpdate = true;
  return texture;
}
