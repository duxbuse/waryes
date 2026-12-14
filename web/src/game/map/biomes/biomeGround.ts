import {
  Color, DataTexture, LinearFilter, LinearMipmapLinearFilter, MathUtils, RepeatWrapping,
  type MeshStandardMaterial, type Vector3,
} from 'three';
import type { GameMap } from '../../../data/types';
import type { TextureTier } from '../../textures/textureManifest';
import { landscapeNoise, landscapeRandom } from '../countryside/landscape';
import { SURFACE_TEXTURE_TILE_SIZE } from '../surfaceUvs';
import type { BiomeDetailProfile } from './detailProfile';

type Surface = BiomeDetailProfile['surface'];

export function sampleBiomeMeshElevation(map: GameMap, x: number, z: number): number {
  const gridX = (x + map.width / 2) / map.cellSize;
  const gridZ = (z + map.height / 2) / map.cellSize;
  const column = Math.floor(gridX);
  const row = Math.floor(gridZ);
  const top = map.terrain[row];
  const northWest = top?.[column]?.elevation;
  if (northWest === undefined) return 0;
  const bottom = map.terrain[row + 1] ?? top;
  const northEast = top?.[column + 1]?.elevation ?? northWest;
  const southWest = bottom?.[column]?.elevation ?? northWest;
  const southEast = bottom?.[column + 1]?.elevation ?? southWest;
  const fx = gridX - column;
  const fz = gridZ - row;

  // PlaneGeometry splits its cell from northeast to southwest.
  return fx + fz <= 1
    ? northWest + (northEast - northWest) * fx + (southWest - northWest) * fz
    : southEast + (southWest - southEast) * (1 - fx) + (northEast - southEast) * (1 - fz);
}

export function createBiomeGroundPalette(map: GameMap, surface: Surface) {
  const base = new Color(surface.base);
  const dark = new Color(surface.dark);
  const light = new Color(surface.light);
  const forest = new Color(surface.forest);
  const rock = new Color(surface.rock);
  const bed = rock.clone();
  const snow = surface.snow && new Color(surface.snow.color);
  const urban = surface.grain === 'paving';
  const districtSize = MathUtils.clamp(map.width / 7, 46, 620);
  const patchSize = Math.max(12, map.cellSize * 2.3);
  const relief = Math.max(1, map.maxElevation - map.baseElevation);

  function groundCover(column: number, row: number): number {
    const cells = map.terrain[MathUtils.clamp(row, 0, map.terrain.length - 1)];
    const cell = cells?.[MathUtils.clamp(column, 0, cells.length - 1)];
    if (cell?.type === 'forest') return cell.cover === 'heavy' ? 1 : 0.78;
    if (urban && cell?.type === 'field') return 0.27;
    return 0;
  }

  return (color: Color, x: number, z: number, elevation: number, normal: Vector3) => {
    const district = landscapeNoise(map.seed ^ 0x89ce, x, z, districtSize);
    const patch = landscapeNoise(map.seed ^ 0xd356, x, z, patchSize);
    const tone = district * 0.54 + patch * 0.46;
    color.copy(base).lerp(dark, 0.82 * (1 - MathUtils.smoothstep(tone, 0.15, 0.53)));
    color.lerp(light, 0.72 * MathUtils.smoothstep(tone, 0.51, 0.88));

    // Cover describes an area, so interpolate across cell centers to soften square edges.
    const column = (x + map.width / 2) / map.cellSize - 0.5;
    const row = (z + map.height / 2) / map.cellSize - 0.5;
    const left = Math.floor(column);
    const top = Math.floor(row);
    const north = MathUtils.lerp(groundCover(left, top), groundCover(left + 1, top), column - left);
    const south = MathUtils.lerp(groundCover(left, top + 1), groundCover(left + 1, top + 1), column - left);
    const canopy = MathUtils.lerp(north, south, row - top);
    color.lerp(forest, Math.min(1, canopy * (0.92 + patch * 0.19)));

    const exposure = 1 - MathUtils.smoothstep(normal.y, 0.73, 0.974);
    if (surface.grain === 'striated') {
      const bands = elevation / Math.max(5, relief / 19) + patch * 0.30;
      const bedTone = (Math.sin(bands * Math.PI * 2) + 1) / 2;
      bed.copy(rock).lerp(light, MathUtils.smoothstep(bedTone, 0.26, 0.82) * 0.70);
    }
    color.lerp(bed, exposure * (0.71 + patch * 0.27));

    if (snow && surface.snow) {
      const height = (elevation - map.baseElevation) / relief;
      const snowCover = MathUtils.smoothstep(height + (district - patch) * 0.12,
        surface.snow.start, surface.snow.end);
      color.lerp(snow, snowCover * (1 - exposure * 0.68));
      if (surface.grain === 'frost') {
        color.lerp(snow, MathUtils.smoothstep(patch, 0.69, 0.94) * (1 - exposure) * 0.30);
      }
    }

    // A consistent aspect tint keeps gentle relief visible in the strategy camera.
    const aspect = MathUtils.clamp(1 + (-0.77 * normal.x + 0.30 * normal.z) * 1.65, 0.72, 1.22);
    return color.multiplyScalar(aspect);
  };
}

export function createBiomeGroundNormal(seed: number, grain: Surface['grain'], tier: TextureTier): DataTexture {
  const referenceSize = 256;
  const size = tier === 'high' ? referenceSize : 64;
  const step = referenceSize / size;
  const heights = new Float32Array(size * size);
  const gravel = grain === 'grit' || grain === 'paving' ? 0.74 : 0.38;
  for (let z = 0; z < size; z++) {
    for (let x = 0; x < size; x++) {
      const u = (x + 0.5) * step;
      const v = (z + 0.5) * step;
      const patches = landscapeNoise(seed ^ 0xb063, u, v, 32, 8);
      const grains = landscapeNoise(seed ^ 0xd17a, u, v, 8, 32);
      const detail = tier === 'high' ? 0.13 * landscapeRandom(seed ^ 0x19ac, x, z) : 0;
      const grooves = grain === 'frost' ? Math.abs(patches - 0.5) * 1.25 : patches * 0.45;
      heights[z * size + x] = grooves + grains * gravel + detail;
    }
  }

  const pixels = new Uint8Array(size * size * 4);
  for (let z = 0; z < size; z++) {
    for (let x = 0; x < size; x++) {
      const dx = (heights[z * size + (x + size - 1) % size]! - heights[z * size + (x + 1) % size]!) / step;
      const dz = (heights[((z + size - 1) % size) * size + x]! - heights[((z + 1) % size) * size + x]!) / step;
      const up = 0.38;
      const length = Math.hypot(dx, dz, up);
      const offset = (z * size + x) * 4;
      pixels[offset] = Math.round(127.5 * (1 + dx / length));
      pixels[offset + 1] = Math.round(127.5 * (1 + dz / length));
      pixels[offset + 2] = Math.round(127.5 * (1 + up / length));
      pixels[offset + 3] = 255;
    }
  }

  const texture = new DataTexture(pixels, size, size);
  texture.name = `biome-${grain}-normal`;
  texture.wrapS = texture.wrapT = RepeatWrapping;
  texture.repeat.setScalar(SURFACE_TEXTURE_TILE_SIZE / 16);
  texture.magFilter = LinearFilter;
  texture.minFilter = LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.anisotropy = 4;
  texture.needsUpdate = true;
  return texture;
}

export function applyBiomeGroundGrain(material: MeshStandardMaterial): void {
  const applyZoneShader = material.onBeforeCompile;
  material.onBeforeCompile = (shader, renderer) => {
    applyZoneShader.call(material, shader, renderer);
    // The texture pack supplies surface grain. The vertex palette supplies local soil color.
    shader.fragmentShader = shader.fragmentShader.replace('#include <map_fragment>', `
      #ifdef USE_MAP
        vec3 tile = texture2D(map, vMapUv).rgb;
        float grain = dot(tile, vec3(0.2126, 0.7152, 0.0722));
        diffuseColor.rgb *= 0.87 + 0.32 * grain;
      #endif`);
  };
}
