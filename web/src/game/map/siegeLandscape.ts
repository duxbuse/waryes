import * as THREE from 'three';
import type { GameMap } from '../../data/types';
import { createClearanceGrid } from './biomes/surveyBiomePlanting';
import { sampleBiomeMeshElevation } from './biomes/biomeGround';
import { landscapeNoise, landscapeRandom } from './countryside/landscape';
import { addRuins } from './ruins';
import type { SurfaceResources } from './countryside/types';

interface Scar {
  x: number;
  z: number;
  radius: number;
  hot: boolean;
}

/** Scars are scenery only. Leave all deployment, objective, road and river surfaces clear. */
function oldImpacts(map: GameMap, clear: ReturnType<typeof createClearanceGrid>): Scar[] {
  const scars: Scar[] = [];
  const target = Math.min(76, Math.round(map.width * map.height / 2600));
  const fires = Math.min(8, Math.round(target / 6));
  const sample = (i: number, stream: number) => landscapeRandom(map.seed ^ 0x51ee, i, stream);
  for (let i = 0; i < target * 22 && scars.length < target; i++) {
    const hot = scars.length < fires;
    const radius = hot ? 5 + sample(i, 1) * 3 : 2 + sample(i, 1) * 5;
    const x = (sample(i, 2) - 0.5) * (map.width - 2 * radius);
    const z = (sample(i, 3) - 0.5) * (map.height - 2 * radius);
    const row = Math.floor((z + map.height / 2) / map.cellSize);
    const col = Math.floor((x + map.width / 2) / map.cellSize);
    const type = map.terrain[row]?.[col]?.type;
    if ((type !== 'hill' && type !== 'field') || !clear(x, z, radius * 0.8, false)) continue;
    if (map.captureZones.some(zone =>
      Math.abs(x - zone.x) < zone.width / 2 + radius && Math.abs(z - zone.z) < zone.height / 2 + radius)) continue;
    if (map.deploymentZones.some(zone =>
      x >= zone.minX - radius && x <= zone.maxX + radius && z >= zone.minZ - radius && z <= zone.maxZ + radius)) continue;
    if (scars.some(s => Math.hypot(s.x - x, s.z - z) < (hot ? 58 : (radius + s.radius) * 1.1))) continue;
    scars.push({ x, z, radius, hot });
  }
  return scars;
}

/** One map-sized mask. R is tileable dust, G is signed relief, B is residual heat, A is grit.
 * Bake decal edges once so the cost per terrain pixel doesn't depend on the number of scars. */
function weatheringMask(map: GameMap, scars: Scar[]): THREE.DataTexture {
  const size = scars.length ? 512 : 128;
  const pixels = new Uint8Array(size * size * 4);
  for (let row = 0; row < size; row++) {
    for (let col = 0; col < size; col++) {
      const offset = (row * size + col) * 4;
      const coarse = landscapeNoise(map.seed, col, row, 16, size / 16);
      const fine = landscapeNoise(map.seed ^ 0xf032, col, row, 4, size / 4);
      const grit = landscapeRandom(map.seed, col, row);
      pixels[offset] = 140 * coarse + 78 * fine + 36 * grit;
      pixels[offset + 1] = 128;
      pixels[offset + 3] = 255 * grit;
    }
  }
  for (const scar of scars) {
    const cx = (scar.x / map.width + 0.5) * size;
    const cz = (scar.z / map.height + 0.5) * size;
    const rx = scar.radius / map.width * size;
    const rz = scar.radius / map.height * size;
    const edge = 1.6;
    for (let row = Math.max(0, Math.floor(cz - rz * edge)); row < Math.min(size, cz + rz * edge); row++) {
      for (let col = Math.max(0, Math.floor(cx - rx * edge)); col < Math.min(size, cx + rx * edge); col++) {
        const offset = (row * size + col) * 4;
        const dx = (col + 0.5 - cx) / rx;
        const dz = (row + 0.5 - cz) / rz;
        const grit = pixels[offset + 3]! / 255;
        const r = Math.hypot(dx, dz) * (0.96 + 0.12 * grit) + (pixels[offset]! / 255 - 0.5) * 0.33;
        const pit = 1 - THREE.MathUtils.smoothstep(r, 0.23, 0.6);
        const rim = Math.max(0, 1 - Math.abs(r - 0.69) / 0.16);
        const dark = 1 - THREE.MathUtils.smoothstep(r, 0.57, 1.31);
        const relief = rim * (0.66 - dx * 0.5 + dz * 0.25) - dark * 0.41 - pit * 0.52;
        pixels[offset + 1] = THREE.MathUtils.clamp(pixels[offset + 1]! + 128 * relief, 0, 255);
        if (scar.hot) pixels[offset + 2] = 255 * Math.max(0, 1 - r / 1.45) ** 2;
      }
    }
  }
  const texture = new THREE.DataTexture(pixels, size, size);
  texture.name = 'siege-weathering';
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.generateMipmaps = true;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.magFilter = THREE.LinearFilter;
  texture.needsUpdate = true;
  return texture;
}

// Linear pigments under the amber directional light. Keep frost, marsh and red earth distinct.
const dustColor: Record<GameMap['biome'], THREE.Vector3> = {
  tundra: new THREE.Vector3(0.48, 0.92, 1.76),
  mountains: new THREE.Vector3(0.62, 0.73, 0.99),
  rainforest: new THREE.Vector3(0.64, 0.84, 0.55),
  mesa: new THREE.Vector3(1.15, 0.55, 0.36),
  plains: new THREE.Vector3(1.04, 0.75, 0.59),
  cities: new THREE.Vector3(0.77, 0.67, 0.68),
};

function burnSurface(material: THREE.MeshStandardMaterial, mask: THREE.DataTexture, map: GameMap) {
  const prepare = material.onBeforeCompile;
  material.onBeforeCompile = (shader, renderer) => {
    prepare.call(material, shader, renderer);
    shader.uniforms['soot'] = { value: mask };
    shader.uniforms['dustColor'] = { value: dustColor[map.biome] };
    shader.uniforms['landSize'] = { value: new THREE.Vector2(map.width, map.height) };
    shader.fragmentShader = 'uniform sampler2D soot;\nuniform vec3 dustColor;\nuniform vec2 landSize;\n' + shader.fragmentShader.replace(
      '#include <color_fragment>', `#include <color_fragment>
        vec2 coord = vZoneWorldPos.xz;
        vec4 impact = texture2D(soot, coord / landSize + 0.5);
        vec4 dust = texture2D(soot, coord / 87.0);
        float luma = dot(diffuseColor.rgb, vec3(0.25, 0.65, 0.10));
        // Dust catches the low sun on raised ground. Preserve snow and local biome variation.
        vec3 clay = dustColor * luma;
        float sootShade = smoothstep(0.25, 0.74, impact.r * 0.6 + dust.r * 0.4);
        diffuseColor.rgb = mix(diffuseColor.rgb, clay, 0.69);
        diffuseColor.rgb *= (0.40 + 1.18 * sootShade + (dust.a - 0.5) * 0.42);
        // Breaks in the smoke expose long strips of ochre sunlight across the mud.
        vec2 wind = vec2(dot(coord, vec2(0.39, 0.92)), dot(coord, vec2(0.92, -0.39)));
        float sun = smoothstep(0.31, 0.74, texture2D(soot, wind / vec2(524.0, 2740.0)).r);
        diffuseColor.rgb *= 0.76 + vec3(0.97, 0.77, 0.51) * sun;
        diffuseColor.rgb *= max(0.13, impact.g * 2.0);
        diffuseColor.rgb += vec3(0.44, 0.31, 0.19) * max(0.0, impact.g - 0.52);
        totalEmissiveRadiance += vec3(1.20, 0.15, 0.006) * impact.b * (0.65 + 0.7 * dust.a);
      `);
  };
}

/** Animated curls of smoke and low embers rise from the hottest craters. One draw, no particles on the CPU. */
function showFires(map: GameMap, mask: THREE.DataTexture, hot: Scar[], time: { value: number }) {
  const material = new THREE.ShaderMaterial({
    uniforms: { time, soot: { value: mask } },
    transparent: true,
    depthWrite: false,
    vertexShader: `
      varying vec2 vUv;
      varying float seed;
      void main() {
        vUv = uv;
        seed = instanceMatrix[3].x * 0.7;
        vec4 center = modelViewMatrix * instanceMatrix[3];
        float size = length(instanceMatrix[0].xyz);
        center.xy += vec2(position.x * 8.4, (position.y + 0.40) * 8.4) * size;
        gl_Position = projectionMatrix * center;
      }`,
    fragmentShader: `
      varying vec2 vUv;
      varying float seed;
      uniform sampler2D soot;
      uniform float time;
      void main() {
        float t = time + seed;
        float y = vUv.y - 0.10;
        float drift = y * (0.36 + 0.09 * sin(t * 0.56 - y * 8.0));
        vec2 p = vec2(vUv.x - 0.5 - drift, y);
        float mist = texture2D(soot, p * 0.32 + vec2(seed, -t * 0.018)).r;
        vec4 sootTile = texture2D(soot, p * 0.79 + vec2(0.0, -t * 0.067));
        float smoke = smoothstep(0.17, 0.70, mist * 0.72 + sootTile.r * 0.28);
        float column = 1.0 - smoothstep(0.0, 0.11 + 0.40 * max(y, 0.0), abs(p.x + 0.085 * (mist - 0.5)));
        float opacity = (0.19 + 0.88 * smoke) * column * smoothstep(0.0, 0.06, y) *
          (1.0 - smoothstep(0.26, 0.88, y)) * smoothstep(0.0, 0.10, 1.0 - vUv.x);
        float heat = max(0.0, 1.0 - length(p * vec2(5.5, 4.8)));
        float bloom = heat * heat;
        float flame = texture2D(soot, p * vec2(2.8, 1.1) - vec2(0.0, t * 0.22)).r;
        float glow = smoothstep(0.44, 0.9, heat + (flame - 0.5) * 1.1 + (mist - 0.5) * 0.4) * smoothstep(0.0, 0.08, heat);
        vec3 ash = mix(vec3(0.38, 0.31, 0.24), vec3(0.009, 0.007, 0.006), smoke);
        vec3 fire = vec3(1.0, 0.15 + glow * glow * 0.71, glow * glow * 0.24);
        gl_FragColor = vec4(mix(ash, fire, min(1.0, bloom * 3.0 + glow)), max(opacity, min(1.0, bloom + glow)));
      }`,
  });
  const fires = new THREE.InstancedMesh(new THREE.PlaneGeometry(1, 1), material, hot.length);
  fires.name = 'burning-ground';
  fires.raycast = () => {};
  fires.renderOrder = 8;
  const matrix = new THREE.Matrix4();
  hot.forEach(({ x, z, radius }, index) => {
    matrix.makeScale(radius, radius, radius);
    matrix.setPosition(x, sampleBiomeMeshElevation(map, x, z) + radius * 0.31, z);
    fires.setMatrixAt(index, matrix);
  });
  fires.computeBoundingSphere();
  fires.boundingSphere!.radius += 70;
  return fires;
}

export function weatherLandscape(
  parent: THREE.Group, map: GameMap, material: THREE.MeshStandardMaterial, resources: SurfaceResources,
  time: { value: number }, roads: THREE.MeshStandardMaterial[],
) {
  const clear = !map.urban && !map.countryside && map.terrain.length && map.width <= 2000
    ? createClearanceGrid(map, 8) : undefined;
  const scars = clear ? oldImpacts(map, clear) : [];
  const mask = weatheringMask(map, scars);
  resources.textures.add(mask);
  burnSurface(material, mask, map);
  for (const road of roads) {
    // Read untransformed strip UVs for shoulder wear. Planar intersection UVs are out of range.
    road.onBeforeCompile = shader => {
      shader.uniforms['soot'] = { value: mask };
      shader.vertexShader = 'varying vec2 roadUv;\n' + shader.vertexShader.replace(
        '#include <uv_vertex>', '#include <uv_vertex>\nroadUv = uv;');
      shader.fragmentShader = 'uniform sampler2D soot;\nvarying vec2 roadUv;\n' + shader.fragmentShader.replace(
        '#include <color_fragment>', `#include <color_fragment>
          vec4 grime = texture2D(soot, roadUv * vec2(0.14, 0.23));
          float edge = min(roadUv.y, 1.0 - roadUv.y);
          float rim = step(0.0, edge) * (1.0 - smoothstep(0.0, 0.105, edge));
          diffuseColor.rgb *= vec3(0.91, 0.92, 0.97) * (0.32 + grime.r * 0.91 + 0.17 * grime.a);
          diffuseColor.rgb += vec3(0.29, 0.21, 0.13) * rim * (grime.r * 0.44 + grime.a * 0.56);
        `);
    };
    road.needsUpdate = true;
  }
  const hot = scars.filter(scar => scar.hot);
  if (clear && scars.length) {
    const sites = scars.filter(({ radius, hot }) => hot || radius > 5.6).slice(0, 12);
    addRuins(parent, map, sites, resources, clear);
  }
  if (hot.length) {
    const fires = showFires(map, mask, hot, time);
    resources.materials.add(fires.material);
    parent.add(fires);
  }
}
