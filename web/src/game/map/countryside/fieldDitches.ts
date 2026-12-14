import * as THREE from 'three';
import { mergeVertices } from 'three/addons/utils/BufferGeometryUtils.js';
import type { GameMap } from '../../../data/types';
import { landscapeNoise, landscapeRandom, riverSectionAt } from './landscape';
import { fitPaddockTriangles, type TerrainGrid, type Triangle } from './paddockDrape';
import type { Countryside, SurfaceResources, TerrainSampler, WorldPoint } from './types';

export interface FieldDitch {
  start: WorldPoint;
  end: WorldPoint;
  dx: number;
  dz: number;
  length: number;
  halfWidth: number;
  depth: number;
  moisture: number;
}

const empty: FieldDitch[] = [];

export class FieldDitchPlan {
  private readonly areas = new Map<string, FieldDitch[]>();

  constructor(readonly runs: readonly FieldDitch[], private readonly cellSize: number) {
    for (const ditch of runs) {
      const { start, end, halfWidth } = ditch;
      for (let z = this.cell(Math.min(start.z, end.z) - halfWidth); z <= this.cell(Math.max(start.z, end.z) + halfWidth); z++) {
        for (let x = this.cell(Math.min(start.x, end.x) - halfWidth); x <= this.cell(Math.max(start.x, end.x) + halfWidth); x++) {
          const key = `${x},${z}`;
          const bucket = this.areas.get(key);
          if (bucket) bucket.push(ditch);
          else this.areas.set(key, [ditch]);
        }
      }
    }
  }

  private cell(coordinate: number) {
    return Math.floor(coordinate / this.cellSize);
  }

  candidates(minX: number, minZ: number, maxX: number, maxZ: number): FieldDitch[] {
    const left = this.cell(minX);
    const top = this.cell(minZ);
    const right = this.cell(Math.max(minX, maxX - 1e-7));
    const bottom = this.cell(Math.max(minZ, maxZ - 1e-7));
    if (left === right && top === bottom) return this.areas.get(`${left},${top}`) ?? empty;
    const result = new Set<FieldDitch>();
    for (let z = top; z <= bottom; z++) {
      for (let x = left; x <= right; x++) {
        for (const ditch of this.areas.get(`${x},${z}`) ?? empty) result.add(ditch);
      }
    }
    return [...result];
  }

  contains(x: number, z: number, margin = 0): boolean {
    return this.candidates(x - margin, z - margin, x + margin, z + margin).some(ditch => {
      const rx = x - ditch.start.x;
      const rz = z - ditch.start.z;
      const along = rx * ditch.dx + rz * ditch.dz;
      return along >= -margin && along <= ditch.length + margin
        && Math.abs(rx * ditch.dz - rz * ditch.dx) <= ditch.halfWidth + margin;
    });
  }
}

type SurveyMap = Pick<GameMap, 'seed' | 'width' | 'height' | 'cellSize' | 'buildings' | 'roads'>;

function makeClearance(map: SurveyMap, countryside: Countryside) {
  const lanes = [...map.roads, ...countryside.farmAccess.tracks].flatMap(({ points, width }) =>
    points.slice(1).map((end, index) => {
      const start = points[index]!;
      const dx = end.x - start.x;
      const dz = end.z - start.z;
      const reach = width / 2 + 8.5;
      return { start, dx, dz, reach, lengthSquared: dx * dx + dz * dz,
        left: Math.min(start.x, end.x) - reach, right: Math.max(start.x, end.x) + reach,
        top: Math.min(start.z, end.z) - reach, bottom: Math.max(start.z, end.z) + reach };
    }));
  const gates = countryside.farmAccess.gates;
  return ({ x, z }: WorldPoint) => {
    if (Math.abs(x) > map.width / 2 - 5 || Math.abs(z) > map.height / 2 - 5) return false;
    if (gates.some(({ point }) => (x - point.x) ** 2 + (z - point.z) ** 2 < 14 ** 2)) return false;
    if (map.buildings.some(building => (x - building.x) ** 2 + (z - building.z) ** 2
      < (Math.hypot(building.width, building.depth) / 2 + 11) ** 2)) return false;
    if (lanes.some(lane => {
      if (x < lane.left || x > lane.right || z < lane.top || z > lane.bottom) return false;
      const rx = x - lane.start.x;
      const rz = z - lane.start.z;
      const t = THREE.MathUtils.clamp((rx * lane.dx + rz * lane.dz) / (lane.lengthSquared || 1), 0, 1);
      return (rx - lane.dx * t) ** 2 + (rz - lane.dz * t) ** 2 < lane.reach ** 2;
    })) return false;
    const channel = riverSectionAt(countryside.river, z);
    return !channel || Math.max(channel.west - x, x - channel.east) > 13;
  };
}

export function planFieldDitches(map: SurveyMap, countryside: Countryside, groundAt: TerrainSampler): FieldDitchPlan {
  const runs: FieldDitch[] = [];
  const clear = makeClearance(map, countryside);
  for (const fence of countryside.fences) {
    const dx = fence.end.x - fence.start.x;
    const dz = fence.end.z - fence.start.z;
    const length = Math.hypot(dx, dz);
    if (length < 44) continue;
    const alongX = dx / length;
    const alongZ = dz / length;
    const middle = { x: fence.start.x + dx / 2, z: fence.start.z + dz / 2 };
    const channel = riverSectionAt(countryside.river, middle.z);
    const bankDistance = channel ? Math.max(channel.west - middle.x, middle.x - channel.east) : Infinity;
    const elevation = groundAt(middle.x, middle.z);
    const wetland = channel && elevation - channel.stage < 26 && bankDistance < 1450;
    const noise = landscapeNoise(map.seed ^ 0xf830d8, middle.x, middle.z, 230);
    const variation = landscapeRandom(map.seed ^ 0x6a18d5, Math.round(middle.x), Math.round(middle.z));
    const grade = Math.abs(groundAt(fence.end.x, fence.end.z) - groundAt(fence.start.x, fence.start.z)) / length;
    if (grade > 0.095 || 0.60 * noise + 0.40 * variation < (wetland ? 0.49 : 0.61)) continue;

    const leftGround = groundAt(middle.x - alongZ * 9, middle.z + alongX * 9);
    const rightGround = groundAt(middle.x + alongZ * 9, middle.z - alongX * 9);
    const offset = leftGround <= rightGround ? 2.7 : -2.7;
    const pointAt = (along: number): WorldPoint => ({ x: fence.start.x + alongX * along - alongZ * offset,
      z: fence.start.z + alongZ * along + alongX * offset });
    const setback = 7;
    const samples = Math.ceil((length - 2 * setback) / 6);
    let first: number | undefined;
    for (let i = 0; i <= samples; i++) {
      const distance = THREE.MathUtils.lerp(setback, length - setback, i / samples);
      const isClear = clear(pointAt(distance));
      if (isClear) {
        first ??= distance;
        if (i < samples) continue;
      }
      const last = isClear ? distance : distance - (length - 2 * setback) / samples;
      if (first !== undefined && last - first >= 28) {
        runs.push({ start: pointAt(first), end: pointAt(last), dx: alongX, dz: alongZ, length: last - first,
          halfWidth: 1.25 + variation * 0.30, depth: 0.58 + variation * 0.29, moisture: wetland ? 0.6 + noise * 0.4 : noise * 0.66 });
      }
      first = undefined;
    }
  }
  return new FieldDitchPlan(runs, map.cellSize);
}

function makeDitchMaterial() {
  const material = new THREE.MeshStandardMaterial({ roughness: 1 });
  material.name = 'Turf banks and silt';
  material.onBeforeCompile = shader => {
    const varyings = /* glsl */ `varying vec3 vDitchProfile; varying vec2 vDitchGround;`;
    shader.vertexShader = shader.vertexShader.replace('#include <common>', /* glsl */ `
      #include <common>
      attribute vec3 ditchProfile;
      ${varyings}
    `).replace('#include <begin_vertex>', /* glsl */ `
      #include <begin_vertex>
      vDitchProfile = ditchProfile;
      vDitchGround = position.xz;
    `);
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', /* glsl */ `
      #include <common>
      ${varyings}

      float ditchHash(vec2 point) {
        vec3 hash = fract(point.xyx * 0.1031);
        hash += dot(hash, hash.yzx + 33.33);
        return fract((hash.x + hash.y) * hash.z);
      }

      float ditchGrain(vec2 point) {
        vec2 tile = floor(point);
        vec2 f = fract(point);
        vec2 blend = f * f * (3.0 - 2.0 * f);
        float field = mix(mix(ditchHash(tile), ditchHash(tile + vec2(1.0, 0.0)), blend.x),
          mix(ditchHash(tile + vec2(0.0, 1.0)), ditchHash(tile + 1.0), blend.x), blend.y);
        float pixel = max(length(dFdx(point)), length(dFdy(point)));
        return mix(field, 0.5, smoothstep(0.28, 1.0, pixel));
      }
    `).replace('#include <color_fragment>', /* glsl */ `
      #include <color_fragment>
      float patchTone = ditchGrain(vDitchGround * 1.8);
      float clods = ditchGrain(vDitchGround * 7.3 + 14.0);
      float grains = ditchGrain(vDitchGround * 23.0 - 17.0);
      float crossSection = abs(vDitchProfile.x);
      float slope = smoothstep(0.19, 0.70, crossSection + (patchTone - 0.5) * 0.23);
      float wetness = 1.0 - slope;
      wetness *= smoothstep(0.28, 0.58, patchTone * 0.45 + vDitchProfile.z * 0.55);

      vec3 silt = mix(vec3(0.166, 0.113, 0.071), vec3(0.069, 0.065, 0.050), wetness);
      vec3 clay = mix(vec3(0.153, 0.116, 0.070), vec3(0.280, 0.177, 0.091), clods);
      vec3 turf = mix(vec3(0.130, 0.140, 0.062), vec3(0.223, 0.242, 0.096), clods);
      float edge = smoothstep(0.59, 1.0, crossSection + (patchTone - 0.5) * 0.36 + (clods - 0.5) * 0.15);
      edge = mix(1.0, edge, vDitchProfile.y);
      diffuseColor.rgb *= mix(mix(silt, clay, slope), turf, edge) * (0.72 + patchTone * 0.34 + clods * 0.24 + grains * 0.21);
    `).replace('#include <roughnessmap_fragment>', /* glsl */ `
      #include <roughnessmap_fragment>
      roughnessFactor = mix(roughnessFactor, 0.72, wetness * vDitchProfile.y * (0.72 + 0.28 * patchTone));
    `);
  };
  return material;
}

export function renderFieldDitches(group: THREE.Group, plan: FieldDitchPlan, grid: TerrainGrid,
  groundAt: TerrainSampler, resources: SurfaceResources): void {
  if (!plan.runs.length) return;
  const material = makeDitchMaterial();
  resources.materials.add(material);
  const chunks = new Map<string, { positions: number[]; profiles: number[] }>();
  const breaks = [-1, -0.77, -0.25, 0.25, 0.77, 1];
  const depthAt = [0, 0.32, 1, 1, 0.32, 0];

  for (const ditch of plan.runs) {
    const { start, length, dx, dz, halfWidth, depth, moisture } = ditch;
    const key = `${Math.floor(start.x / 720)},${Math.floor(start.z / 720)}`;
    let chunk = chunks.get(key);
    if (!chunk) chunks.set(key, chunk = { positions: [], profiles: [] });
    const pointAt = (along: number, across: number): WorldPoint => ({ x: start.x + dx * along - dz * across,
      z: start.z + dz * along + dx * across });
    const fadeLength = Math.min(7, length / 3);
    const mainLength = length - 2 * fadeLength;
    const steps = Math.ceil(mainLength / 8);
    const stations = [0, fadeLength * 0.25, fadeLength * 0.5, fadeLength * 0.75,
      ...Array.from({ length: steps + 1 }, (_, i) => fadeLength + i / steps * mainLength),
      length - fadeLength * 0.75, length - fadeLength * 0.5, length - fadeLength * 0.25, length];
    const profiles = stations.map(along => {
      const { x, z } = pointAt(along, 0);
      const shift = 0.22 * (landscapeNoise(127, x, z, 11) - 0.5);
      const pinch = 0.33 * (landscapeNoise(431, x, z, 18) - 0.5);
      return breaks.map(across => across + (1 - Math.abs(across)) * (shift + across * pinch));
    });

    for (let section = 1; section < stations.length; section++) {
      const startAlong = stations[section - 1]!;
      const endAlong = stations[section]!;
      const startProfile = profiles[section - 1]!;
      const endProfile = profiles[section]!;
      for (let band = 1; band < breaks.length; band++) {
        const a = pointAt(startAlong, startProfile[band - 1]! * halfWidth);
        const b = pointAt(endAlong, endProfile[band - 1]! * halfWidth);
        const c = pointAt(endAlong, endProfile[band]! * halfWidth);
        const d = pointAt(startAlong, startProfile[band]! * halfWidth);
        const bands: Triangle[] = [[a, d, b], [d, c, b]];
        for (const triangle of fitPaddockTriangles(bands, grid)) {
          for (const { x, z } of triangle) {
            const along = (x - start.x) * dx + (z - start.z) * dz;
            const across = (-(x - start.x) * dz + (z - start.z) * dx) / halfWidth;
            const sectionFraction = THREE.MathUtils.clamp((along - startAlong) / (endAlong - startAlong), 0, 1);
            const left = THREE.MathUtils.lerp(startProfile[band - 1]!, endProfile[band - 1]!, sectionFraction);
            const right = THREE.MathUtils.lerp(startProfile[band]!, endProfile[band]!, sectionFraction);
            const t = THREE.MathUtils.clamp((across - left) / (right - left), 0, 1);
            const fade = THREE.MathUtils.smoothstep(Math.min(along, length - along), 0, fadeLength);
            const cut = THREE.MathUtils.lerp(depthAt[band - 1]!, depthAt[band]!, t) * fade;
            const rim = (1 - fade + Math.max(0, (Math.abs(across) - 0.88) / 0.12) * fade) * 0.046;
            chunk.positions.push(x, groundAt(x, z) - depth * cut + rim, z);
            chunk.profiles.push(across, fade, moisture);
          }
        }
      }
    }
  }

  for (const { positions, profiles } of chunks.values()) {
    const surface = new THREE.BufferGeometry();
    surface.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
    surface.setAttribute('ditchProfile', new THREE.Float32BufferAttribute(profiles, 3));
    const geometry = mergeVertices(surface, 0.0002);
    surface.dispose();
    geometry.computeVertexNormals();
    const mesh = new THREE.Mesh(geometry, material);
    mesh.name = 'countryside-field-ditches';
    mesh.receiveShadow = true;
    mesh.castShadow = true;
    group.add(mesh);
  }
}
