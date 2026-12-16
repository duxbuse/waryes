import * as THREE from 'three';
import type { GameMap } from '../../data/types';
import type { TerrainZoneShader } from './TerrainZoneShader';
import { landscapeNoise, landscapeRandom } from './countryside/landscape';
import type { SurfaceResources } from './countryside/types';

// One texel per terrain sample. The four channels carry elevation, hillshade,
// woodland cover and local steepness, independent of the board's physical size.
function bakeRelief({ terrain, baseElevation, maxElevation }: GameMap): THREE.DataTexture {
  const rows = terrain.length;
  const columns = terrain[0]!.length;
  const pixels = new Uint8ClampedArray(rows * columns * 4);
  const range = Math.max(1, maxElevation - baseElevation);
  const height = (x: number, z: number) =>
    (terrain[THREE.MathUtils.clamp(z, 0, rows - 1)]![THREE.MathUtils.clamp(x, 0, columns - 1)]!.elevation - baseElevation) / range;
  for (let z = 0; z < rows; z++) {
    for (let x = 0; x < columns; x++) {
      const h = height(x, z);
      const dx = (height(x + 1, z) - height(x - 1, z)) * 9;
      const dz = (height(x, z + 1) - height(x, z - 1)) * 9;
      const normalY = 1 / Math.sqrt(1 + dx * dx + dz * dz);
      // Raking light from the northwest. Sample the horizon at four scales for lee shadows.
      let horizon = 0;
      for (let d = 2; d <= 16; d *= 2) {
        horizon = Math.max(horizon, (height(x - d, z - d / 2) - h) / d);
      }
      const sun = (0.42 + 0.8 * dx + 0.42 * dz) * normalY;
      const offset = (z * columns + x) * 4;
      pixels[offset] = h * 255;
      pixels[offset + 1] = 91 + 162 * sun - 56 * THREE.MathUtils.smoothstep(horizon, 0.009, 0.07);
      pixels[offset + 2] = terrain[z]![x]!.type === 'forest' ? 255 : 0;
      pixels[offset + 3] = 255 * Math.min(1, (1 - normalY) * 3.5);
    }
  }
  const texture = new THREE.DataTexture(new Uint8Array(pixels.buffer), columns, rows);
  texture.magFilter = texture.minFilter = THREE.LinearFilter;
  texture.needsUpdate = true;
  return texture;
}

// Tileable smoke, tree crowns and furrowed parcels. Mipmaps keep the grain stable in motion.
function groundGrain(seed: number): THREE.DataTexture {
  const size = 256;
  const data = new Uint8ClampedArray(size * size * 4);
  for (let z = 0; z < size; z++) {
    for (let x = 0; x < size; x++) {
      const broad = landscapeNoise(seed, x, z, 32, 8);
      const fine = landscapeNoise(seed ^ 0x479, x, z, 8, 32);
      const crown = landscapeNoise(seed ^ 0xf8c, x, z, 3.2, 80);
      const grain = landscapeRandom(seed, x, z);
      const row = Math.floor(z / 16);
      const col = Math.floor((x + 22 * landscapeRandom(seed, row, 8)) % size / 32);
      const parcel = landscapeRandom(seed ^ 0x65a, col, row);
      const grass = landscapeNoise(seed ^ 0x7dc, x, z, 16, 16);
      const offset = (z * size + x) * 4;
      data[offset] = 142 * broad + 75 * fine + 38 * grain;
      data[offset + 1] = 161 * crown + 94 * grain;
      data[offset + 2] = 164 * grass + 44 * parcel + 47 * grain;
      data[offset + 3] = (parcel > 0.5 ? x : z) % 4 === 0 ? 72 : 210;
    }
  }
  const texture = new THREE.DataTexture(new Uint8Array(data.buffer), size, size);
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.magFilter = THREE.LinearFilter;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.needsUpdate = true;
  return texture;
}

// Display-space pigments, before the shroud and team overlays.
const pigments = {
  plains:     [0xad965c, 0x354335, 0xdab879],
  mountains:  [0x958864, 0x293833, 0xe2dbbf],
  mesa:       [0xba7748, 0x5f5338, 0xe8ba7d],
  rainforest: [0x989151, 0x243c32, 0xcab083],
  tundra:     [0x9ca5a1, 0x394d50, 0xf2eada],
  cities:     [0x938778, 0x424e40, 0xe7ca98],
} as const;

export function strategicTerrain(map: GameMap, zones: TerrainZoneShader, resources: SurfaceResources): THREE.MeshBasicMaterial {
  const relief = bakeRelief(map);
  const grain = groundGrain(map.seed);
  const ground = new THREE.MeshBasicMaterial({ map: relief, fog: false, toneMapped: false });
  resources.textures.add(relief).add(grain);
  resources.materials.add(ground);
  zones.applyToMaterial(ground);
  const prepare = ground.onBeforeCompile;
  ground.onBeforeCompile = (shader, renderer) => {
    prepare.call(ground, shader, renderer);
    const [field, forest, rock] = pigments[map.biome].map(color => new THREE.Color(color).convertLinearToSRGB());
    shader.uniforms['terrainSize'] = { value: new THREE.Vector2(map.width, map.height) };
    shader.uniforms['groundGrain'] = { value: grain };
    shader.uniforms['fieldInk'] = { value: field };
    shader.uniforms['forestInk'] = { value: forest };
    shader.uniforms['rockInk'] = { value: rock };
    shader.fragmentShader = `
      uniform vec2 terrainSize;
      uniform sampler2D groundGrain;
      uniform vec3 fieldInk, forestInk, rockInk;
    ` + shader.fragmentShader.replace('#include <map_fragment>', '').replace('#include <colorspace_fragment>', `
      vec2 chart = vZoneWorldPos.xz / terrainSize + 0.5;
      vec4 weather = texture2D(groundGrain, chart * 3.4);
      vec2 acres = mat2(0.93, -0.37, 0.37, 0.93) * chart * 11.0;
      vec4 soil = texture2D(groundGrain, acres + (weather.rg - 0.5) * 0.038);
      vec4 detail = texture2D(groundGrain, chart * 31.0);
      vec4 terrain = texture2D(map, chart + (soil.rg - 0.5) * 0.004 + (detail.rg - 0.5) * 0.0015);
      float fleck = soil.g * 0.6 + detail.g * 0.4;
      float woods = smoothstep(0.26, 0.72, terrain.b + (fleck - 0.5) * 0.68);
      float stone = smoothstep(0.45, 0.88, terrain.r + terrain.a * 0.35 + (soil.r - 0.5) * 0.42);
      vec3 parcels = fieldInk * (0.62 + 0.26 * soil.b + 0.06 * soil.a + 0.25 * soil.r + 0.19 * detail.r + 0.08 * weather.g);
      vec3 canopy = forestInk * (0.46 + 1.32 * fleck + 0.32 * soil.r);
      vec3 pigment = mix(parcels, canopy, woods);
      float crags = abs(2.0 * soil.g - 1.0);
      pigment = mix(pigment, rockInk * (0.56 + 0.30 * fleck + 0.30 * crags + 0.16 * detail.r), stone);
      vec3 shade = vec3(0.071, 0.092, 0.110);
      vec3 sun = pigment * (0.64 + weather.r * 0.47 + soil.r * 0.27);
      vec3 land = mix(shade, sun, 0.09 + terrain.g * 1.38);
      land += vec3(0.27, 0.19, 0.095) * smoothstep(0.72, 1.0, terrain.g) * (0.3 + fleck);
      gl_FragColor.rgb = land;
    `);
  };
  return ground;
}
