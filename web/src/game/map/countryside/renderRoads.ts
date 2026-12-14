import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { getBridgeTravelProfiles } from '@shared/simulation/BridgeTravelElevation';
import type { GameMap, RoadType } from '../../../data/types';
import { createRoadJunctions } from './roadJunctions';
import { createRoadStrip, roadClearance, type BridgeLanding, type RoadEndDetails } from './roadStrip';
import type { Countryside, CountrysideRoad, SurfaceResources, TerrainSampler, WorldPoint } from './types';

const { lerp, clamp } = THREE.MathUtils;

function surface(positions: number[], indices: number[], uvs?: number[]): THREE.BufferGeometry {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  if (uvs) geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return geometry;
}

function makeDirtTexture(wheelRuts: boolean): THREE.DataTexture {
  const size = 64;
  const pixels = new Uint8Array(size * size * 4);
  let random = 44;
  for (let i = 0; i < pixels.length; i += 4) {
    random = (Math.imul(random, 1664525) + 1013904223) >>> 0;
    if (wheelRuts) {
      const across = ((i / 4) % size + 0.5) / size;
      const distanceFromRut = Math.min(Math.abs(across - 0.26), Math.abs(across - 0.74));
      const worn = 1 - clamp((distanceFromRut - 0.075) / 0.09, 0, 1);
      const grain = (random >>> 28) - 8;
      pixels.set([lerp(126, 185, worn) + grain, lerp(119, 157, worn) + grain, lerp(76, 115, worn) + grain, 255], i);
    } else {
      const grain = 211 + (random >>> 27);
      pixels.set([grain, grain, grain, 255], i);
    }
  }
  const texture = new THREE.DataTexture(pixels, size, size);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.magFilter = THREE.LinearFilter;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.needsUpdate = true;
  return texture;
}

function addBatch(
  group: THREE.Group,
  name: string,
  geometries: THREE.BufferGeometry[],
  material: THREE.MeshStandardMaterial,
): THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial> | undefined {
  if (geometries.length === 0) return;
  const geometry = mergeGeometries(geometries, false);
  geometries.forEach(source => source.dispose());
  if (!geometry) return;
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = name;
  mesh.renderOrder = 5;
  mesh.receiveShadow = true;
  group.add(mesh);
  return mesh;
}

type BridgeProfiles = ReturnType<typeof getBridgeTravelProfiles>;

function renderBridgePiers(group: THREE.Group, profiles: BridgeProfiles, groundAt: TerrainSampler, material: THREE.Material): void {
  const geometries: THREE.BufferGeometry[] = [];
  for (const { ends: [west, east], width, angle } of profiles) {
    for (const fraction of [0.22, 0.43, 0.65, 0.83]) {
      const x = lerp(west.x, east.x, fraction);
      const z = lerp(west.z, east.z, fraction);
      const top = lerp(west.height, east.height, fraction) - 0.03;
      const bed = groundAt(x, z) - 0.25;
      if (top <= bed) continue;
      const pier = new THREE.BoxGeometry(3.2, top - bed, width * 0.68);
      pier.rotateY(-angle);
      pier.translate(x, (top + bed) / 2, z);
      geometries.push(pier);
    }
  }
  if (geometries.length === 0) return;
  const geometry = mergeGeometries(geometries, false);
  geometries.forEach(pier => pier.dispose());
  if (geometry) {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.name = 'countryside-bridge-piers';
    group.add(mesh);
  }
}

export function renderCountrysideRoads(
  mapGroup: THREE.Group,
  map: GameMap,
  countryside: Countryside,
  groundAt: TerrainSampler,
  nativeMaterials: Record<RoadType, THREE.MeshStandardMaterial>,
  bindTexture: (mesh: THREE.Mesh, type: RoadType) => void,
  resources: SurfaceResources,
): void {
  const trackIds = new Set(countryside.farmAccess.tracks.map(({ id }) => id));
  const roads = map.roads.map((road, i): CountrysideRoad => {
    const id = road.id ?? `road-${i}`;
    return { ...road, id, type: trackIds.has(id) ? 'farm-track' : road.type };
  });
  const profiles = getBridgeTravelProfiles(map);
  const landings: BridgeLanding[] = profiles.flatMap(({ dx, dz, width, ends }) => ends.map(end => ({ ...end, dx, dz, width })));
  const findLanding = (point: WorldPoint) => landings.find(landing => Math.hypot(point.x - landing.x, point.z - landing.z) < 1e-5);
  const junctions = createRoadJunctions(roads);
  const details = new Map<string, RoadEndDetails>();
  for (const { ports } of junctions) {
    for (const port of ports) {
      const ends = details.get(port.roadId) ?? {};
      if (port.end === 'start') ends.startPort = port;
      else ends.endPort = port;
      details.set(port.roadId, ends);
    }
  }

  const roadGroup = new THREE.Group();
  roadGroup.name = 'roads';
  mapGroup.add(roadGroup);

  const dirtTexture = makeDirtTexture(false);
  const trackTexture = makeDirtTexture(true);
  const dirt = new THREE.MeshStandardMaterial({
    color: 0xb69b75, map: dirtTexture, roughness: 0.98, side: THREE.DoubleSide,
    polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -1,
  });
  const farmTrack = dirt.clone();
  farmTrack.color.setHex(0xffffff);
  farmTrack.map = trackTexture;
  const shoulder = new THREE.MeshStandardMaterial({ color: 0x817054, roughness: 1, side: THREE.DoubleSide });
  const stone = new THREE.MeshStandardMaterial({ color: 0x918977, roughness: 0.9, side: THREE.DoubleSide });
  const asphaltJunction = new THREE.MeshStandardMaterial({ color: 0x525252, roughness: 0.85, side: THREE.DoubleSide });
  resources.materials.add(dirt).add(farmTrack).add(shoulder).add(stone).add(asphaltJunction);
  resources.textures.add(dirtTexture).add(trackTexture);

  const heights = new Map<WorldPoint, number>();
  const roadTypes = new Map(roads.map(({ id, type }) => [id, type]));
  const roadGeometry = new Map<CountrysideRoad['type'], THREE.BufferGeometry[]>();
  const shoulderGeometry: THREE.BufferGeometry[] = [];
  const abutmentGeometry: THREE.BufferGeometry[] = [];
  for (const road of roads) {
    if (road.points.length < 2) continue;
    const options = { ...details.get(road.id) };
    const startLanding = findLanding(road.points[0]!);
    const endLanding = findLanding(road.points.at(-1)!);
    if (startLanding) options.startLanding = startLanding;
    if (endLanding) options.endLanding = endLanding;
    const rows = createRoadStrip(road, groundAt, options);
    if (rows.length === 0) continue;
    if (options.startPort) {
      heights.set(options.startPort.left, rows[0]!.edges[0]!.y);
      heights.set(options.startPort.right, rows[0]!.edges[1]!.y);
    }
    if (options.endPort) {
      heights.set(options.endPort.left, rows.at(-1)!.edges[1]!.y);
      heights.set(options.endPort.right, rows.at(-1)!.edges[0]!.y);
    }

    const positions: number[] = [];
    const uvs: number[] = [];
    const indices: number[] = [];
    const shoulders: number[] = [];
    const shoulderIndices: number[] = [];
    for (const [i, row] of rows.entries()) {
      for (const { x, y, z } of row.edges) positions.push(x, y, z);
      for (const uv of row.uvs) uvs.push(...uv);
      const base = i * 2;
      if (i > 0) indices.push(base - 2, base - 1, base, base - 1, base + 1, base);

      const previous = rows[i - 1];
      if (!previous?.shoulders || !row.shoulders) continue;
      for (const side of [0, 1]) {
        const start = shoulders.length / 3;
        for (const { x, y, z } of [previous.edges[side]!, previous.shoulders[side]!, row.edges[side]!, row.shoulders[side]!]) {
          shoulders.push(x, y, z);
        }
        shoulderIndices.push(start, start + 1, start + 2, start + 1, start + 3, start + 2);
      }
    }

    const batch = roadGeometry.get(road.type) ?? [];
    batch.push(surface(positions, indices, uvs));
    roadGeometry.set(road.type, batch);
    if (shoulders.length > 0) shoulderGeometry.push(surface(shoulders, shoulderIndices));

    for (const landing of [startLanding ? rows[0] : null, endLanding ? rows.at(-1) : null]) {
      if (!landing?.shoulders) continue;
      const face = [...landing.edges, ...landing.shoulders].flatMap(({ x, y, z }) => [x, y, z]);
      abutmentGeometry.push(surface(face, [0, 1, 2, 1, 3, 2]));
    }
  }

  for (const [type, geometries] of roadGeometry) {
    if (type === 'farm-track') {
      addBatch(roadGroup, 'countryside-farm-tracks', geometries, farmTrack);
    } else if (type === 'dirt') {
      addBatch(roadGroup, 'countryside-road-dirt', geometries, dirt);
    } else {
      const mesh = addBatch(roadGroup, `countryside-road-${type}`, geometries, nativeMaterials[type]);
      if (mesh) {
        bindTexture(mesh, type);
        mesh.material.map?.repeat.set(1, 1);
        mesh.material.map?.offset.set(0, 0);
      }
    }
  }
  addBatch(roadGroup, 'countryside-graded-approaches', shoulderGeometry, shoulder);
  addBatch(roadGroup, 'countryside-bridge-abutments', abutmentGeometry, stone);
  renderBridgePiers(roadGroup, profiles, groundAt, stone);

  const junctionGroup = new THREE.Group();
  junctionGroup.name = 'countryside-road-junctions';
  const pavedJunctions: THREE.BufferGeometry[] = [];
  const dirtJunctions: THREE.BufferGeometry[] = [];
  for (const { boundary, ports } of junctions) {
    if (boundary.length === 0) continue;
    const positions: number[] = [];
    const uvs: number[] = [];
    for (const point of boundary) {
      const { x, z } = point;
      positions.push(x, heights.get(point) ?? groundAt(x, z) + roadClearance, z);
      uvs.push(x / 12, z / 12);
    }
    const shape = boundary.map(({ x, z }) => new THREE.Vector2(x, -z));
    const indices = THREE.ShapeUtils.triangulateShape(shape, []).flat();
    const paved = ports.some(port => {
      const type = roadTypes.get(port.roadId);
      return type !== 'dirt' && type !== 'farm-track';
    });
    (paved ? pavedJunctions : dirtJunctions).push(surface(positions, indices, uvs));
  }
  addBatch(junctionGroup, 'countryside-paved-junctions', pavedJunctions, asphaltJunction);
  addBatch(junctionGroup, 'countryside-dirt-junctions', dirtJunctions, dirt);
  mapGroup.add(junctionGroup);
}
