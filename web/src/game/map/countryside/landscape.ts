import { Color, DataTexture, LinearFilter, LinearMipmapLinearFilter, MathUtils, RepeatWrapping, SRGBColorSpace, type Vector3 } from 'three';
import type { GameMap, RiverCrossSection } from '../../../data/types';
import { SURFACE_TEXTURE_TILE_SIZE } from '../surfaceUvs';
import { COUNTRYSIDE_TEXTURE_SIZES } from './textureSizes';
import type { Countryside } from './types';

export function landscapeRandom(seed: number, x: number, z: number): number {
  let hash = seed ^ Math.imul(x, 0x9e3779b1) ^ Math.imul(z, 0x85ebca77);
  hash = Math.imul(hash ^ hash >>> 16, 0x7feb352d);
  hash = Math.imul(hash ^ hash >>> 15, 0x846ca68b);
  return ((hash ^ hash >>> 16) >>> 0) / 0x100000000;
}

export function landscapeNoise(seed: number, x: number, z: number, spacing: number, period?: number): number {
  const column = Math.floor(x / spacing);
  const row = Math.floor(z / spacing);
  const fx = MathUtils.smoothstep(x / spacing - column, 0, 1);
  const fz = MathUtils.smoothstep(z / spacing - row, 0, 1);
  const left = period ? MathUtils.euclideanModulo(column, period) : column;
  const top = period ? MathUtils.euclideanModulo(row, period) : row;
  const nextColumn = period ? (left + 1) % period : left + 1;
  const nextRow = period ? (top + 1) % period : top + 1;
  const north = MathUtils.lerp(landscapeRandom(seed, left, top), landscapeRandom(seed, nextColumn, top), fx);
  const south = MathUtils.lerp(landscapeRandom(seed, left, nextRow), landscapeRandom(seed, nextColumn, nextRow), fx);
  return MathUtils.lerp(north, south, fz);
}

export function createCountrysideGroundTexture(seed: number, size: number): DataTexture {
  const referenceSize = COUNTRYSIDE_TEXTURE_SIZES.high.ground;
  const step = referenceSize / size;
  const fineDetail = step === 1;
  const pixels = new Uint8Array(size * size * 4);
  for (let z = 0; z < size; z++) {
    for (let x = 0; x < size; x++) {
      // Sample the same damp patches and clumps per world tile in both resolutions.
      const sampleX = (x + 0.5) * step - 0.5;
      const sampleZ = (z + 0.5) * step - 0.5;
      const damp = landscapeNoise(seed ^ 0xb18bf, sampleX, sampleZ, 64, referenceSize / 64);
      const tufts = landscapeNoise(seed ^ 0x61782, sampleX + 24 * (damp - 0.5), sampleZ, 16, referenceSize / 16);
      const smallLeaves = fineDetail ? landscapeNoise(seed ^ 0x17d02, sampleX, sampleZ, 4, referenceSize / 4) : 0.5;
      const soil = 1 - MathUtils.smoothstep(0.30 * damp + 0.70 * tufts, 0.32, 0.49);
      const grain = fineDetail ? landscapeRandom(seed ^ 0x4bac7, x, z) : 0.5;
      const shade = 207 + 29 * smallLeaves + 12 * grain - 40 * soil;
      const offset = (z * size + x) * 4;
      pixels[offset] = Math.round(shade + 7 * soil);
      pixels[offset + 1] = Math.round(shade - 5 * soil);
      pixels[offset + 2] = Math.round(shade - 8);
      pixels[offset + 3] = 255;
    }
  }
  const texture = new DataTexture(pixels, size, size);
  texture.name = 'countryside-ground-detail';
  texture.colorSpace = SRGBColorSpace;
  texture.wrapS = texture.wrapT = RepeatWrapping;
  texture.repeat.setScalar(SURFACE_TEXTURE_TILE_SIZE / 36);
  texture.magFilter = LinearFilter;
  texture.minFilter = LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.anisotropy = 8;
  texture.needsUpdate = true;
  return texture;
}

export function terrainGridNormal(map: GameMap, column: number, row: number, normal: Vector3): Vector3 {
  const { terrain, cellSize } = map;
  const x = Math.min(column, terrain[0]!.length - 1);
  const z = Math.min(row, terrain.length - 1);
  const left = Math.max(0, x - 1);
  const right = Math.min(terrain[0]!.length - 1, x + 1);
  const top = Math.max(0, z - 1);
  const bottom = Math.min(terrain.length - 1, z + 1);
  const dx = (terrain[z]![right]!.elevation - terrain[z]![left]!.elevation) / (Math.max(1, right - left) * cellSize);
  const dz = (terrain[bottom]![x]!.elevation - terrain[top]![x]!.elevation) / (Math.max(1, bottom - top) * cellSize);
  return normal.set(-dx, 1, -dz).normalize();
}

export function riverSectionAt(river: readonly RiverCrossSection[], z: number): RiverCrossSection | undefined {
  const first = river[0];
  const last = river.at(-1);
  if (!first || !last || z < first.z || z > last.z) return undefined;
  let low = 0;
  let high = river.length - 1;
  while (high - low > 1) {
    const mid = Math.floor((low + high) / 2);
    if (river[mid]!.z < z) low = mid;
    else high = mid;
  }
  const a = river[low]!;
  const b = river[high]!;
  const fraction = b.z === a.z ? 0 : (z - a.z) / (b.z - a.z);
  return { z, west: MathUtils.lerp(a.west, b.west, fraction), east: MathUtils.lerp(a.east, b.east, fraction),
    stage: MathUtils.lerp(a.stage, b.stage, fraction) };
}

const meadow = new Color(0x84964f);
const dryGrass = new Color(0x9b985e);
const wetGrass = new Color(0x6d8a55);
const woodland = new Color(0x50633b);
const leafLitter = new Color(0x6c5c45);
const alluvium = new Color(0x80755b);
const rock = new Color(0x746b59);

export function createCountrysideGroundPalette(map: GameMap, { river }: Countryside) {
  const { seed, width, height, cellSize, terrain } = map;
  const columns = terrain[0]?.length ?? 0;
  const rows = terrain.length;
  const lastColumn = columns - 1;
  const lastRow = rows - 1;

  function forestWeight(column: number, row: number) {
    const cell = terrain[MathUtils.clamp(row, 0, lastRow)]?.[MathUtils.clamp(column, 0, lastColumn)];
    if (cell?.type !== 'forest') return 0;
    return cell.cover === 'heavy' ? 1 : 0.65;
  }

  return (color: Color, x: number, z: number, elevation: number, normal: Vector3) => {
    const district = landscapeNoise(seed ^ 0xe31be1, x, z, 730);
    const tussocks = landscapeNoise(seed ^ 0xdd71f, x, z, 120);
    const dry = MathUtils.smoothstep(district * 0.73 + tussocks * 0.27, 0.23, 0.78);
    color.copy(meadow).lerp(dryGrass, dry);

    const section = riverSectionAt(river, z);
    if (section) {
      const bankDistance = Math.max(section.west - x, x - section.east);
      const floodplain = (1 - MathUtils.smoothstep(bankDistance, 22, 125 + district * 220))
        * (1 - MathUtils.smoothstep(elevation - section.stage, 4, 24));
      const exposedBank = 1 - MathUtils.smoothstep(bankDistance, 4, 38);
      color.lerp(wetGrass, floodplain * (0.73 + tussocks * 0.25)).lerp(alluvium, exposedBank * 0.85);
    }

    // Terrain cells describe ground cover at their centers. Average the four that share this vertex.
    const column = Math.round((x + width / 2) / cellSize);
    const row = Math.round((z + height / 2) / cellSize);
    const canopy = (forestWeight(column - 1, row - 1) + forestWeight(column, row - 1)
      + forestWeight(column - 1, row) + forestWeight(column, row)) / 4;
    color.lerp(woodland, MathUtils.smoothstep(canopy, 0, 0.9));
    const litter = MathUtils.smoothstep(canopy, 0.43, 1) * (0.35 + 0.55 * (1 - tussocks));
    color.lerp(leafLitter, litter);
    color.lerp(rock, (1 - MathUtils.smoothstep(normal.y, 0.82, 0.995)) * (0.5 + tussocks * 0.5));
    // Low oblique hillshade makes aspect readable even at the strategic camera height.
    const aspect = MathUtils.clamp(1 + (-0.79 * normal.x + 0.29 * normal.z) * 2.9, 0.54, 1.45);
    return color.multiplyScalar(aspect * (0.91 + tussocks * 0.17));
  };
}
