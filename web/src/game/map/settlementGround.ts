import * as THREE from 'three';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import type { Building, GameMap } from '../../data/types';
import { fitPaddockTriangles } from './countryside/paddockDrape';
import type { SurfaceResources } from './countryside/types';

// Wide rural maps have no dynamic shadow map. Drape one batch of worn yards
// and contact shadows over the same terrain triangles as the buildings.
export function addSettlementGround(parent: THREE.Group, map: GameMap, resources: SurfaceResources, noise: string) {
  const grid = { x: -map.width / 2, z: -map.height / 2, stepX: map.cellSize, stepZ: map.cellSize };
  const positions: number[] = [], uvs: number[] = [], profiles: number[] = [];
  const spans = new Map<Building, [number, number]>();
  for (const building of map.buildings) {
    const { x, z, rotation = 0, width, depth, height } = building;
    const c = Math.cos(rotation), s = Math.sin(rotation);
    const corner = (dx: number, dz: number) => ({ x: x + c * dx + s * dz, z: z - s * dx + c * dz });
    const a = corner(-width, -depth), b = corner(width, -depth);
    const d = corner(-width, depth), e = corner(width, depth);
    // Project the warm key light into the footprint's local coordinates.
    const reach = Math.min(0.8 * height, 0.43 * Math.min(width, depth));
    const sunX = reach * (c + 0.37 * s) * 2 / width;
    const sunZ = reach * (s - 0.37 * c) * 2 / depth;
    const start = profiles.length / 3;
    for (const triangle of fitPaddockTriangles([[a, d, b], [b, d, e]], grid)) {
      for (const p of triangle) {
        positions.push(p.x, getTerrainElevation(map, p.x, p.z) + 0.08, p.z);
        uvs.push(2 * ((p.x - x) * c - (p.z - z) * s) / width, 2 * ((p.x - x) * s + (p.z - z) * c) / depth);
        profiles.push(sunX, sunZ, 1);
      }
    }
    spans.set(building, [start, profiles.length / 3]);
  }

  const geometry = new THREE.BufferGeometry();
  const profile = new THREE.Float32BufferAttribute(profiles, 3);
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
  geometry.setAttribute('shadowProfile', profile);
  const material = new THREE.ShaderMaterial({
    transparent: true, depthWrite: false,
    vertexShader: `
      attribute vec3 shadowProfile;
      varying vec3 profile;
      varying vec2 footprint, ground;
      void main() {
        footprint = uv;
        profile = shadowProfile;
        ground = position.xz;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
      }
    `,
    fragmentShader: `
      varying vec3 profile;
      varying vec2 footprint, ground;
      ${noise}
      float square(vec2 p) { return max(abs(p.x), abs(p.y)); }
      void main() {
        float dust = 0.65 * valueNoise(ground * 0.48) + 0.35 * valueNoise(ground * 2.5);
        float wall = square(footprint);
        float yard = 1.0 - smoothstep(1.04, 1.72, wall + (dust - 0.5) * 0.6);
        float contact = 1.0 - smoothstep(0.91, 1.34, wall);
        float shade = min(square(footprint - profile.xy), square(footprint - 0.5 * profile.xy));
        float shadow = profile.z * max(contact, 0.74 * (1.0 - smoothstep(0.82, 1.12, shade)));
        vec3 dirt = vec3(0.53, 0.42, 0.30) * (0.4 + dust);
        gl_FragColor = vec4(mix(dirt, vec3(0.029, 0.024, 0.025), min(1.0, shadow * 1.35)), 0.32 * yard + 0.62 * shadow);
      }
    `,
  });
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = 'settlement-ground';
  mesh.raycast = () => {};
  resources.materials.add(material);
  parent.add(mesh);
  return (building: Building) => {
    const span = spans.get(building);
    if (!span) return;
    for (let i = span[0]; i < span[1]; i++) profile.setZ(i, 0);
    profile.needsUpdate = true;
  };
}
