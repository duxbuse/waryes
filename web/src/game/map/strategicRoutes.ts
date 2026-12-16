import * as THREE from 'three';
import type { Bridge, GameMap } from '../../data/types';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';

// Project collinear ribbons to a constant screen width. One draw covers both the
// road network and its crossings, even when a bridge is narrower than a pixel.
export function strategicRoutes(map: GameMap, deck: (bridge: Bridge) => readonly [number, number]) {
  const positions: number[] = [], directions: number[] = [], edges: number[] = [], indices: number[] = [];
  function span(x: number, y: number, z: number, x2: number, y2: number, z2: number, weight: number) {
    const first = positions.length / 3;
    positions.push(x, y, z, x, y, z, x2, y2, z2, x2, y2, z2);
    for (let i = 0; i < 4; i++) directions.push(x2 - x, y2 - y, z2 - z, weight);
    edges.push(-1, 0, 1, 0, -1, 1, 1, 1);
    indices.push(first, first + 1, first + 2, first + 2, first + 1, first + 3);
  }
  for (const { type, points } of map.roads) {
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1]!, b = points[i]!;
      span(a.x, getTerrainElevation(map, a.x, a.z), a.z, b.x, getTerrainElevation(map, b.x, b.z), b.z,
        type === 'highway' || type === 'interstate' ? 1 : 0);
    }
  }
  for (const bridge of map.bridges) {
    const { x, z, angle, length } = bridge;
    const dx = Math.cos(angle) * length / 2;
    const dz = Math.sin(angle) * length / 2;
    const [start, end] = deck(bridge);
    span(x - dx, start, z - dz, x + dx, end, z + dz, 2);
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('tangentWeight', new THREE.Float32BufferAttribute(directions, 4));
  geometry.setAttribute('uv', new THREE.Float32BufferAttribute(edges, 2));
  geometry.setIndex(indices);
  const viewport = new THREE.Vector2();
  const material = new THREE.ShaderMaterial({
    transparent: true, depthTest: false, depthWrite: false, side: THREE.DoubleSide,
    uniforms: { viewport: { value: viewport } },
    vertexShader: `
      uniform vec2 viewport;
      attribute vec4 tangentWeight;
      varying vec3 marking;
      void main() {
        vec4 clip = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        vec4 tangent = projectionMatrix * modelViewMatrix * vec4(tangentWeight.xyz, 0.0);
        vec2 projected = (tangent.xy * clip.w - clip.xy * tangent.w) * viewport;
        vec2 direction = projected / max(0.0001, length(projected));
        vec2 normal = vec2(-direction.y, direction.x);
        float weight = tangentWeight.w;
        float width = weight > 1.5 ? 5.4 : 2.6 + weight * 0.9;
        clip.xy += (normal * uv.x * width + direction * (uv.y * 2.0 - 1.0) * 1.25) * clip.w / viewport;
        marking = vec3(uv, weight);
        gl_Position = clip;
      }
    `,
    fragmentShader: `
      varying vec3 marking;
      void main() {
        float edge = abs(marking.x);
        float tip = min(marking.y, 1.0 - marking.y);
        bool bridge = marking.z > 1.5;
        float line = 1.0 - smoothstep(0.30, 0.84, edge);
        if (bridge && tip < 0.09) line = 1.0;
        vec3 ink = bridge ? vec3(1.0, 0.80, 0.43) : vec3(0.90, 0.81, 0.64);
        float opacity = (0.78 + marking.z * 0.11) * (1.0 - smoothstep(0.76, 1.0, edge));
        gl_FragColor = vec4(mix(vec3(0.095, 0.073, 0.05), ink, line), opacity);
      }
    `,
  });
  material.forceSinglePass = true;
  const routes = new THREE.Mesh(geometry, material);
  routes.name = 'overview-roads';
  routes.renderOrder = 6;
  routes.raycast = () => {};
  routes.onBeforeRender = renderer => { renderer.getDrawingBufferSize(viewport); };
  routes.visible = false;
  return routes;
}
