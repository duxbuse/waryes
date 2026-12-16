import { sceneryScale } from '../sceneryScale';
import { isWideMap } from '@shared/data/mapSizes';
import * as THREE from 'three';
import { getUrbanCityProfile } from '@shared/maps/urban/urbanCityProfiles';
import { MELBOURNE_STREETSCAPE } from '@shared/maps/urban/urbanStreetscapes';
import { getBridgeTravelProfiles, getTravelElevation, urbanRampLength } from '@shared/simulation/BridgeTravelElevation';
import type { GameMap, Intersection, Road, UrbanBlock } from '../../../data/types';
import type { TextureTier } from '../../textures/textureManifest';
import { landscapeRandom } from '../countryside/landscape';
import { createCanopyDetail, createCrownGeometry } from '../countryside/renderLandscapePlanting';
import type { SurfaceResources, TerrainSampler } from '../countryside/types';
import { createUrbanTexture, insetUrbanPolygon, polygonContains, polygonSignedArea,
  type Point3, UrbanGeometry, UrbanOverviewLOD } from './urbanGeometry';
import { plazaBeds, projectJunction, streetPoint, streetSections, type StreetSection } from './urbanStreetGeometry';
import { blendUrbanCityColor, getUrbanCityAppearance, type UrbanCityAppearance } from './urbanCityAppearance';
import { mountUrbanSurfaceBatches, type UrbanSurfaceChunk } from './urbanSurfaceBatches';

type Point = { x: number; z: number };
type Rect = Pick<UrbanBlock, 'minX' | 'minZ' | 'maxX' | 'maxZ'>;
type Surface = 'asphalt' | 'sidewalk' | 'setts' | 'curb' | 'interior' | 'lawn' | 'crosswalk' | 'lane-marking';
type Sample = (x: number, z: number, y: number) => Point3;
type Batch = (surface: Surface, x: number, z: number) => UrbanGeometry;
type AddRectangle = (surface: Surface, rect: Rect, y: number, color: number) => void;

const CURB_HEIGHT = 0.15;
const WALKWAY_WIDTH = 2.70;
const ROAD_HEIGHT = 0.034;

const blockColors: Record<UrbanBlock['kind'], number> = {
  mixed: 0xb0a498, residential: 0x859463, industrial: 0x88847a, park: 0x7c9360, plaza: 0xb4a890,
};

const largeSurfaceBatch: Record<Surface, Surface> = {
  asphalt: 'asphalt', lawn: 'asphalt', sidewalk: 'sidewalk', setts: 'sidewalk', curb: 'sidewalk', interior: 'sidewalk',
  crosswalk: 'crosswalk', 'lane-marking': 'crosswalk',
};

interface StreetSpan {
  part: StreetSection;
  from: number;
  to: number;
}

function visibleSpans(parts: readonly StreetSection[], deck: readonly [number, number] | undefined): StreetSpan[] {
  return parts.flatMap(part => {
    if (!deck || part.end <= deck[0] || part.start >= deck[1]) return [{ part, from: part.start, to: part.end }];
    const spans: StreetSpan[] = [];
    if (part.start < deck[0]) spans.push({ part, from: part.start, to: deck[0] });
    if (part.end > deck[1]) spans.push({ part, from: deck[1], to: part.end });
    return spans;
  });
}

function addStreets(map: GameMap, sample: Sample, batch: Batch): void {
  const byRoad = new Map<string, Intersection[]>();
  const roads = new Map<string, { road: Road; parts: StreetSection[] }>();
  for (const road of map.roads) {
    if (road.id && road.type !== 'bridge') roads.set(road.id, { road, parts: streetSections(road) });
  }
  for (const intersection of map.intersections) {
    for (const id of intersection.roadIds) {
      const intersections = byRoad.get(id) ?? [];
      intersections.push(intersection);
      byRoad.set(id, intersections);
    }
  }
  const large = isWideMap(map.size);
  const scale = sceneryScale(map);
  const bridges = new Map(map.urban?.river ? getBridgeTravelProfiles(map).map(bridge => [bridge.roadId, bridge]) : []);
  for (const road of map.roads) {
    if (road.type === 'bridge' || road.width <= 0) continue;
    const parts = roads.get(road.id ?? '')?.parts ?? streetSections(road);
    const length = parts.at(-1)?.end ?? 0;
    const half = road.width / 2;
    const lanes = Math.max(1, Math.ceil(road.width / (large ? 8 : 4)));
    const step = large ? 24 * scale : 6;
    const tint = road.type === 'dirt' ? 0x756e61 : road.width < 7 ? 0x676460 : 0x62666a;
    const bridge = road.id ? bridges.get(road.id) : undefined;
    const first = bridge && projectJunction(bridge.ends[0], parts)?.station;
    const last = bridge && projectJunction(bridge.ends[1], parts)?.station;
    const deck = first !== undefined && last !== undefined
      ? [Math.min(first, last), Math.max(first, last)] as const : undefined;
    const spans = visibleSpans(parts, deck);

    function strip(kind: Surface, part: StreetSection, from: number, to: number, left: number, right: number,
      elevation: number, color: number) {
      const position = (station: number, across: number) => {
        const point = streetPoint(part, station, (across + half) / road.width);
        if (bridge && deck) {
          const distance = Math.min(Math.abs(station - deck[0]), Math.abs(station - deck[1]));
          if (distance < urbanRampLength) {
            const y = distance < 1e-6
              ? bridge.ends[station === first ? 0 : 1].height
              : getTravelElevation(map, point.x, point.z);
            const clearance = (elevation - ROAD_HEIGHT) + ROAD_HEIGHT * Math.min(1, distance / 6);
            return [point.x, y + clearance, point.z] as Point3;
          }
        }
        return sample(point.x, point.z, elevation);
      };
      const center = streetPoint(part, (from + to) / 2, 0.5);
      batch(kind, center.x, center.z).face([
        position(from, right), position(to, right), position(to, left), position(from, left),
      ], color);
    }

    function paint(kind: Surface, from: number, to: number, left: number, right: number, color: number) {
      for (const span of spans) {
        if (span.from >= to) break;
        if (span.to <= from) continue;
        strip(kind, span.part, Math.max(from, span.from), Math.min(to, span.to), left, right, ROAD_HEIGHT + 0.010, color);
      }
    }

    for (const span of spans) {
      for (let from = span.from; from < span.to; from += step) {
        const to = Math.min(span.to, from + step);
        for (let lane = 0; lane < lanes; lane++) {
          strip('asphalt', span.part, from, to, -half + road.width * lane / lanes, -half + road.width * (lane + 1) / lanes,
            ROAD_HEIGHT, tint);
        }
      }
    }

    const projected = (byRoad.get(road.id ?? '') ?? []).flatMap(junction => {
      const current = projectJunction(junction, parts);
      if (!current) return [];
      const otherRoads = junction.roadIds.filter(id => id !== road.id).flatMap(id => {
        const other = roads.get(id);
        const crossing = other && projectJunction(junction, other.parts);
        if (!other || !crossing) return [];
        const { dx, dz } = current.part;
        const sin = Math.abs(dx * crossing.part.dz - dz * crossing.part.dx);
        const cos = Math.abs(dx * crossing.part.dx + dz * crossing.part.dz);
        if (sin < 0.23) return [];
        const across = (other.road.width / 2 + half * cos) / sin;
        return [{ across: Math.min(20, across), width: other.road.width }];
      });
      if (!otherRoads.length) return [];
      const across = Math.max(...otherRoads.map(other => other.across));
      return [{ station: current.station, across, crossing: Math.max(...otherRoads.map(other => other.width)) >= 6 }];
    });

    if (road.width >= 6 && road.type !== 'dirt') {
      for (const { station, across, crossing } of projected) {
        if (!crossing) continue;
        for (const side of [-1, 1]) {
          const center = station + side * (across + 1.8);
          if (center < 1.4 || center > length - 1.4) continue;
          if (projected.some(other => other.station !== station && Math.abs(center - other.station) < other.across + 1.4)) continue;
          for (let stripe = -half + 0.64; stripe < half - 0.5; stripe += 1.04) {
            paint('crosswalk', center - 1.26, center + 1.26, stripe - 0.25, stripe + 0.25, 0xd6d0bd);
          }
        }
      }
    }
    if (road.type === 'town' || road.type === 'dirt') continue;
    for (let from = 3; from < length - 2; from += 11 * scale) {
      const to = Math.min(length, from + 3.4);
      if (projected.some(({ station, across }) => from < station + across + 4.8 && to > station - across - 4.8)) continue;
      paint('lane-marking', from, to, -0.078, 0.078, 0xc8c5b6);
    }
  }
}

function lerpPoint(a: Point, b: Point, t: number): Point {
  return { x: THREE.MathUtils.lerp(a.x, b.x, t), z: THREE.MathUtils.lerp(a.z, b.z, t) };
}

function drapePolygon(points: readonly Point[], surface: Surface, sample: Sample, batch: Batch,
  y: number, tint: number, step: number): void {
  const shape = points.map(({ x, z }) => new THREE.Vector2(x, z));
  const triangles = THREE.ShapeUtils.triangulateShape(shape, []).map(([a, b, c]) => [points[a!]!, points[b!]!, points[c!]!] as const);
  for (let i = 0; i < triangles.length; i++) {
    const triangle = triangles[i]!;
    const [a, b, c] = triangle;
    const ab = Math.hypot(b.x - a.x, b.z - a.z);
    const bc = Math.hypot(c.x - b.x, c.z - b.z);
    const ca = Math.hypot(a.x - c.x, a.z - c.z);
    const longest = Math.max(ab, bc, ca);
    if (longest > step) {
      const edge = longest === ab ? 0 : longest === bc ? 1 : 2;
      const first = triangle[edge]!;
      const last = triangle[(edge + 1) % 3]!;
      const peak = triangle[(edge + 2) % 3]!;
      const middle = lerpPoint(first, last, 0.5);
      triangles.push([first, middle, peak], [middle, last, peak]);
      continue;
    }
    const side = (b.x - a.x) * (c.z - a.z) - (b.z - a.z) * (c.x - a.x);
    if (Math.abs(side) < 0.001) continue;
    const clockwise = side < 0 ? [a, b, c] : [a, c, b];
    batch(surface, (a.x + b.x + c.x) / 3, (a.z + b.z + c.z) / 3).face(clockwise.map(p => sample(p.x, p.z, y)), tint);
  }
}

function parkPaths(block: UrbanBlock, inside: Point[]): Point[][] {
  const center = { x: (block.minX + block.maxX) / 2, z: (block.minZ + block.maxZ) / 2 };
  if (!polygonContains(inside, center)) return [];
  const first = inside[0]!;
  const next = inside[1]!;
  const length = Math.hypot(next.x - first.x, next.z - first.z);
  if (length < 0.1) return [];
  const tangent = { x: (next.x - first.x) / length, z: (next.z - first.z) / length };
  const normal = { x: -tangent.z, z: tangent.x };
  return [tangent, normal].flatMap(({ x, z }) => {
    const width = 1.20;
    // Use the closest point on each side reached by the full path width.
    const endpoint = (direction: number) => {
      let distance = 1;
      const limit = Math.hypot(block.maxX - block.minX, block.maxZ - block.minZ);
      while (distance < limit && [-width, width].every(offset => polygonContains(inside, {
        x: center.x + x * direction * distance - z * offset,
        z: center.z + z * direction * distance + x * offset,
      }))) distance++;
      return distance - 1;
    };
    const start = endpoint(-1);
    const end = endpoint(1);
    if (start < 2 || end < 2) return [];
    const point = (along: number, across: number) => ({
      x: center.x + x * along - z * across, z: center.z + z * along + x * across,
    });
    return [[point(-start, -width), point(end, -width), point(end, width), point(-start, width)]];
  });
}

const neighborhoodSurfaces = {
  'old-town': { walkway: 2.35, walk: 0xbba493, curb: 0xa69a8e, ground: 0xa89a8b },
  commercial: { walkway: 3.35, walk: 0xc8c3b4, curb: 0xa9a59a, ground: 0xadaba0 },
  garden: { walkway: 3.10, walk: 0xbeb8a5, curb: 0xa5a08e, ground: 0x87966b },
  industrial: { walkway: 1.85, walk: 0xa7a192, curb: 0x938d82, ground: 0x858078 },
};

function addOutlinedBlock(block: UrbanBlock, curbStep: number, floorStep: number, rectangle: AddRectangle,
  sample: Sample, batch: Batch, appearance: UrbanCityAppearance | undefined): void {
  const outline = block.outline!;
  const outer = polygonSignedArea(outline) < 0 ? outline : [...outline].reverse();
  const { kind } = block;
  const neighborhood = block.neighborhood ?? 'commercial';
  const style = neighborhoodSurfaces[neighborhood];
  const width = Math.min(style.walkway, (block.maxX - block.minX) / 3, (block.maxZ - block.minZ) / 3);
  const inner = insetUrbanPolygon(outer, width);
  const paved = neighborhood === 'old-town' ? 'setts' : 'sidewalk';
  const planted = kind === 'park' || kind === 'residential' && neighborhood !== 'old-town';
  const verge = neighborhood === 'garden' && kind !== 'plaza' ? insetUrbanPolygon(outer, width * 0.42) : outer;

  function ring(outside: readonly Point[], inside: readonly Point[], surface: Surface, color: number) {
    for (const [i, a] of outside.entries()) {
      const j = (i + 1) % outside.length;
      const b = outside[j]!;
      const c = inside[j]!;
      const d = inside[i]!;
      const pieces = Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.z - a.z) / curbStep));
      for (let part = 0; part < pieces; part++) {
        const start = part / pieces;
        const end = (part + 1) / pieces;
        const points = [lerpPoint(a, b, start), lerpPoint(a, b, end), lerpPoint(d, c, end), lerpPoint(d, c, start)];
        if (polygonSignedArea(points) >= -0.001) continue;
        const midpoint = lerpPoint(points[0]!, points[2]!, 0.5);
        batch(surface, midpoint.x, midpoint.z).face(points.map(point => sample(point.x, point.z, CURB_HEIGHT)), color);
      }
    }
  }

  if (verge !== outer) ring(outer, verge, 'lawn', blendUrbanCityColor(0x83945e, appearance?.grass));
  ring(verge, inner, paved, style.walk);
  for (const [i, a] of outer.entries()) {
    const b = outer[(i + 1) % outer.length]!;
    const pieces = Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.z - a.z) / curbStep));
    for (let part = 0; part < pieces; part++) {
      const first = lerpPoint(a, b, part / pieces);
      const second = lerpPoint(a, b, (part + 1) / pieces);
      batch('curb', (first.x + second.x) / 2, (first.z + second.z) / 2).face([
        sample(first.x, first.z, ROAD_HEIGHT * 0.60), sample(second.x, second.z, ROAD_HEIGHT * 0.60),
        sample(second.x, second.z, CURB_HEIGHT), sample(first.x, first.z, CURB_HEIGHT),
      ], style.curb);
    }
  }

  const floor = planted ? 'lawn' : neighborhood === 'industrial' ? 'asphalt' : paved;
  if (kind === 'plaza') {
    const center = insetUrbanPolygon(inner, 1.65);
    ring(inner, center, paved, blendUrbanCityColor(style.ground, appearance?.courtyard));
    drapePolygon(center, paved, sample, batch, CURB_HEIGHT,
      blendUrbanCityColor(neighborhood === 'old-town' ? 0xbdb0a0 : 0xbdbab0, appearance?.courtyard), floorStep);
    for (const { x, z } of plazaBeds(block)) {
      rectangle('interior', { minX: x - 2.4, maxX: x + 2.4, minZ: z - 1.6, maxZ: z + 1.6 }, CURB_HEIGHT + 0.075, 0x9e9689);
      rectangle('lawn', { minX: x - 2.15, maxX: x + 2.15, minZ: z - 1.35, maxZ: z + 1.35 }, CURB_HEIGHT + 0.10, 0x83885d);
    }
  } else {
    const fill = planted ? blendUrbanCityColor(blockColors[kind], appearance?.grass)
      : blendUrbanCityColor(style.ground, appearance?.courtyard, 0.45);
    drapePolygon(inner, floor, sample, batch, CURB_HEIGHT, fill, floorStep);
  }
  if (kind === 'park') {
    for (const path of parkPaths(block, inner)) {
      drapePolygon(path, paved, sample, batch, CURB_HEIGHT + 0.080, 0xbcbcaa, floorStep);
    }
  }
}

function addBlock(block: UrbanBlock, curbStep: number, floorStep: number, rectangle: AddRectangle,
  sample: Sample, geometry: Batch, appearance: UrbanCityAppearance | undefined): void {
  if (block.outline && block.outline.length >= 3) {
    addOutlinedBlock(block, curbStep, floorStep, rectangle, sample, geometry, appearance);
    return;
  }
  const { minX, minZ, maxX, maxZ, kind } = block;
  const walk = Math.min(WALKWAY_WIDTH, (maxX - minX) / 3, (maxZ - minZ) / 3);
  if (walk <= 0) return;
  const inside = { minX: minX + walk, minZ: minZ + walk, maxX: maxX - walk, maxZ: maxZ - walk };
  const bars = [
    { minX, minZ, maxX, maxZ: inside.minZ },
    { minX, minZ: inside.maxZ, maxX, maxZ },
    { minX, minZ: inside.minZ, maxX: inside.minX, maxZ: inside.maxZ },
    { minX: inside.maxX, minZ: inside.minZ, maxX, maxZ: inside.maxZ },
  ];
  for (const strip of bars) rectangle('sidewalk', strip, CURB_HEIGHT, 0xc0b9aa);

  const corners = [{x: minX, z: maxZ}, {x: maxX, z: maxZ}, {x: maxX, z: minZ}, {x: minX, z: minZ}];
  corners.forEach((a, i) => {
    const b = corners[(i + 1) % corners.length]!;
    const pieces = Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.z - a.z) / curbStep));
    for (let j = 0; j < pieces; j++) {
      const x0 = THREE.MathUtils.lerp(a.x, b.x, j / pieces);
      const z0 = THREE.MathUtils.lerp(a.z, b.z, j / pieces);
      const x1 = THREE.MathUtils.lerp(a.x, b.x, (j + 1) / pieces);
      const z1 = THREE.MathUtils.lerp(a.z, b.z, (j + 1) / pieces);
      geometry('curb', (x0 + x1) / 2, (z0 + z1) / 2).face([
        sample(x0, z0, ROAD_HEIGHT * 0.60), sample(x1, z1, ROAD_HEIGHT * 0.60),
        sample(x1, z1, CURB_HEIGHT), sample(x0, z0, CURB_HEIGHT),
      ], 0xa7a094);
    }
  });

  const planted = kind === 'park' || kind === 'residential';
  const tone = blendUrbanCityColor(blockColors[kind], planted ? appearance?.grass : appearance?.courtyard);
  rectangle(planted ? 'lawn' : 'interior', inside, CURB_HEIGHT, tone);
  if (kind === 'plaza') {
    const border = Math.min(5.3, walk + 2.1);
    rectangle('interior', { minX: minX + border, minZ: minZ + border, maxX: maxX - border, maxZ: maxZ - border },
      CURB_HEIGHT + 0.035, 0xbcb2a3);
    for (const { x, z } of plazaBeds(block)) {
      rectangle('interior', { minX: x - 2.4, maxX: x + 2.4, minZ: z - 1.6, maxZ: z + 1.6 }, CURB_HEIGHT + 0.08, 0x9e9689);
      rectangle('lawn', { minX: x - 2.15, maxX: x + 2.15, minZ: z - 1.35, maxZ: z + 1.35 }, CURB_HEIGHT + 0.10, 0x83885d);
    }
  }
  if (kind === 'park') {
    const x = (minX + maxX) / 2;
    const z = (minZ + maxZ) / 2;
    const width = Math.min(1.45, walk * 0.60);
    rectangle('sidewalk', { minX: x - width, maxX: x + width, minZ: inside.minZ, maxZ: inside.maxZ }, CURB_HEIGHT + 0.042, 0xbcbcaa);
    rectangle('sidewalk', { minZ: z - width, maxZ: z + width, minX: inside.minX, maxX: inside.maxX }, CURB_HEIGHT + 0.042, 0xbcbcaa);
    rectangle('interior', { minX: x - 3.6, maxX: x + 3.6, minZ: z - 3.6, maxZ: z + 3.6 }, CURB_HEIGHT + 0.059, 0x9c9b89);
  }
}

interface Tree extends Point { height: number; radius: number; color: number; }

interface OverviewTreeTile {
  center: Point;
  detail: THREE.Group;
  crowns: THREE.InstancedMesh[];
}

function palmCrown(detailed: boolean): THREE.BufferGeometry {
  const geometry = new UrbanGeometry();
  const fronds = detailed ? 10 : 7;
  const sections = detailed ? 5 : 3;
  for (let i = 0; i < fronds; i++) {
    const angle = i * 2.39996;
    const dx = Math.cos(angle);
    const dz = Math.sin(angle);
    const reach = 0.78 + (i % 3) * 0.12;
    const lift = 0.11 + (i % 3) * 0.042;
    const point = (along: number, side: number): Point3 => {
      const spread = (0.14 + (i % 2) * 0.03) * Math.sin(Math.PI * along) * side;
      const height = 0.76 + Math.sin(along * Math.PI) * lift - along ** 2 * (0.09 + (i % 2) * 0.07);
      return [dx * along * reach - dz * spread, height - Math.abs(spread) * 0.18, dz * along * reach + dx * spread];
    };
    for (let j = 0; j < sections; j++) {
      const from = j / sections;
      const to = (j + 1) / sections;
      geometry.face([point(from, 0), point(to, 0), point(to, -1), point(from, -1)], 0xbbc5ab);
      geometry.face([point(from, 1), point(to, 1), point(to, 0), point(from, 0)], 0x96ac8a);
    }
  }
  return geometry.build();
}

function overviewTreeGeometry(palm: boolean): THREE.BufferGeometry {
  const geometry = new UrbanGeometry();
  const crownBase = palm ? 0.76 : 0.65;
  if (palm) {
    for (let i = 0; i < 7; i++) {
      const angle = i * 2.39996;
      const dx = Math.cos(angle);
      const dz = Math.sin(angle);
      const reach = 0.78 + (i % 3) * 0.12;
      const spread = 0.14 + (i % 2) * 0.03;
      const lift = 0.82 + (i % 3) * 0.042;
      geometry.face([
        [0, crownBase, 0],
        [dx * reach * 0.55 - dz * spread, lift, dz * reach * 0.55 + dx * spread],
        [dx * reach, 0.67 - (i % 2) * 0.07, dz * reach],
        [dx * reach * 0.55 + dz * spread, lift, dz * reach * 0.55 - dx * spread],
      ], i % 2 ? 0xa9b99a : 0xc1cbb1);
    }
  } else {
    const edge = (angle: number): Point3 => [Math.cos(angle) * 0.94, 0.68, Math.sin(angle) * 0.83];
    for (let i = 0; i < 10; i++) {
      const a = edge(i * Math.PI / 5);
      const b = edge((i + 1) * Math.PI / 5);
      geometry.face([[0, 0.98, 0], b, a], 0xc0caa9);
      geometry.face([[0, 0.37, 0], a, b], 0x98a483);
    }
  }
  // A crossed stem connects the crown to the terrain in oblique views.
  const stem = 0.062;
  geometry.face([[-stem, 0, 0], [stem, 0, 0], [stem, crownBase, 0], [-stem, crownBase, 0]], 0xaf9b81);
  geometry.face([[0, 0, stem], [0, 0, -stem], [0, crownBase, -stem], [0, crownBase, stem]], 0x9c826d);
  return geometry.build();
}

function mountOverviewTreeTiles(group: THREE.Group, tiles: Iterable<OverviewTreeTile>, groundAt: TerrainSampler,
  palm: boolean, resources: SurfaceResources): void {
  const geometry = overviewTreeGeometry(palm);
  const material = new THREE.MeshLambertMaterial({ vertexColors: true, side: THREE.DoubleSide });
  resources.materials.add(material);
  for (const { center, detail, crowns } of tiles) {
    const count = crowns.reduce((total, chunk) => total + chunk.count, 0);
    const overview = new THREE.InstancedMesh(geometry, material, count);
    const colors = new Float32Array(count * 3);
    let offset = 0;
    for (const chunk of crowns) {
      overview.instanceMatrix.array.set(chunk.instanceMatrix.array, offset * 16);
      colors.set(chunk.instanceColor!.array, offset * 3);
      offset += chunk.count;
    }
    overview.instanceColor = new THREE.InstancedBufferAttribute(colors, 3);
    overview.name = 'urban-overview-trees';
    overview.raycast = () => {};
    const lod = new UrbanOverviewLOD();
    lod.position.set(center.x, groundAt(center.x, center.z), center.z);
    // Both levels contain world-space placements.
    detail.position.copy(lod.position).negate();
    overview.position.copy(detail.position);
    lod.addLevel(detail, 0);
    lod.addLevel(overview, 2000, 0.10);
    overview.visible = false;
    group.add(lod);
  }
}

function addStreetTrees(group: THREE.Group, map: GameMap, blocks: UrbanBlock[], groundAt: TerrainSampler,
  tier: TextureTier, resources: SurfaceResources, rectangle: AddRectangle, appearance: UrbanCityAppearance | undefined): void {
  const treeChunks = new Map<string, Tree[]>();
  const large = isWideMap(map.size);
  const scale = sceneryScale(map);
  const cell = large ? 470 * scale : 140;
  const city = map.urban?.cityId;
  const style = (city && getUrbanCityProfile(city)?.streetscape) || MELBOURNE_STREETSCAPE;
  const palm = style.trees === 'palm';
  const columnar = style.trees === 'columnar';
  const sparse = style.trees === 'sparse';
  const treeColor = style.treeColor ?? appearance?.trees;
  const lightLeaves = blendUrbanCityColor(0x7c9455, treeColor, 0.67);
  const darkLeaves = blendUrbanCityColor(0x5c7849, treeColor, 0.48);
  const heightScale = palm ? 1.23 : columnar ? 1.14 : sparse ? 0.82 : 1;
  const spread = palm ? 1.16 : columnar ? 0.69 : sparse ? 0.85 : 1;
  const tree = (x: number, z: number, park: boolean) => {
    const random = landscapeRandom(map.seed, Math.round(x * 4), Math.round(z * 4));
    const key = `${Math.floor(x / cell)},${Math.floor(z / cell)}`;
    const list = treeChunks.get(key) ?? [];
    list.push({ x, z, height: ((park ? 7.4 : 4.8) + random * 2.1) * heightScale,
      radius: ((park ? 2.5 : 1.45) + random * 0.70) * spread, color: random > 0.52 ? lightLeaves : darkLeaves });
    treeChunks.set(key, list);
    if (!park) rectangle('interior', { minX: x - 0.55, maxX: x + 0.55, minZ: z - 0.55, maxZ: z + 0.55 }, CURB_HEIGHT + 0.025, 0x817568);
  };

  blocks.forEach((block, blockIndex) => {
    const { minX, minZ, maxX, maxZ, kind, outline, neighborhood } = block;
    if (outline && outline.length >= 3 && kind !== 'plaza') {
      const clockwise = polygonSignedArea(outline) < 0 ? outline : [...outline].reverse();
      if (kind === 'park') {
        const clearing = insetUrbanPolygon(clockwise, 4.7);
        const paths = parkPaths(block, insetUrbanPolygon(clockwise, 3.1));
        const spacing = large ? 34 * scale : 15;
        for (let x = minX + 8; x < maxX - 6; x += spacing) {
          for (let z = minZ + 8; z < maxZ - 6; z += spacing) {
            const point = { x: x + 4 * landscapeRandom(map.seed, x | 0, z | 0), z: z + 4 * landscapeRandom(map.seed ^ 161, x | 0, z | 0) };
            if (polygonContains(clearing, point) && paths.every(path => !polygonContains(path, point))) tree(point.x, point.z, true);
          }
        }
      } else if (neighborhood === 'garden' || neighborhood === 'commercial'
        || (neighborhood === 'old-town' && blockIndex % 3 !== 2)) {
        const spacing = large ? (sparse ? 54 : 38) * scale
          : neighborhood === 'garden' ? (sparse ? 22 : 15.5)
            : neighborhood === 'old-town' ? (sparse ? 29 : 22) : (sparse ? 27 : 19.5);
        let planting = spacing * 0.55;
        for (const [i, a] of clockwise.entries()) {
          const b = clockwise[(i + 1) % clockwise.length]!;
          const length = Math.hypot(b.x - a.x, b.z - a.z);
          if (length < 0.01) continue;
          while (planting < length) {
            const point = lerpPoint(a, b, planting / length);
            point.x += (b.z - a.z) * 1.12 / length;
            point.z -= (b.x - a.x) * 1.12 / length;
            if (planting > 1.8 && planting < length - 1.8 && polygonContains(clockwise, point) &&
                Math.abs(point.x) < map.width / 2 - 3 && Math.abs(point.z) < map.height / 2 - 3) tree(point.x, point.z, false);
            planting += spacing;
          }
          planting -= length;
        }
      }
      return;
    }
    if (kind === 'park') {
      const middleX = (minX + maxX) / 2;
      const middleZ = (minZ + maxZ) / 2;
      const spacing = large ? 34 * scale : 15;
      for (let x = minX + 8; x < maxX - 6; x += spacing) {
        for (let z = minZ + 8; z < maxZ - 6; z += spacing) {
          if (Math.abs(x - middleX) > 4.6 && Math.abs(z - middleZ) > 4.6) tree(x, z, true);
        }
      }
    } else if (kind === 'plaza') {
      for (const { x, z } of plazaBeds(block)) tree(x, z, true);
    } else if ((kind === 'mixed' || kind === 'residential') && blockIndex % 3 !== 1) {
      const north = blockIndex % 2 === 0;
      const span = north ? maxX - minX : maxZ - minZ;
      for (let offset = 11; offset < span - 9; offset += large ? 30 * scale : 20) {
        tree(north ? minX + offset : minX + 1.06, north ? minZ + 1.06 : minZ + offset, false);
      }
    }
  });

  if (!treeChunks.size) return;
  const high = tier === 'high';
  const simpleFoliage = palm ? palmCrown(false) : createCrownGeometry(true);
  const foliage = high ? (palm ? palmCrown(true) : createCrownGeometry()) : simpleFoliage;
  const leaf = createCanopyDetail(map.seed, tier === 'high' ? 256 : 64);
  const leaves = new THREE.MeshStandardMaterial({
    color: 0xc19c77, vertexColors: true, map: leaf, roughness: 0.90, side: palm ? THREE.DoubleSide : THREE.FrontSide,
  });
  const trunk = new THREE.CylinderGeometry(palm ? 0.105 : 0.085, palm ? 0.139 : 0.16, 1, high ? 6 : 5).translate(0, 0.5, 0);
  const bark = new THREE.MeshStandardMaterial({ color: palm ? 0x8e7d67 : 0x807166, roughness: 0.94 });
  resources.textures.add(leaf);
  resources.materials.add(leaves);
  resources.materials.add(bark);
  const pose = new THREE.Object3D();
  const color = new THREE.Color();
  const overviewTiles = new Map<string, OverviewTreeTile>();
  const tileSize = cell * 3;
  for (const trees of treeChunks.values()) {
    const crowns = new THREE.InstancedMesh(foliage, leaves, trees.length);
    const stems = new THREE.InstancedMesh(trunk, bark, trees.length);
    trees.forEach((t, i) => {
      pose.position.set(t.x, groundAt(t.x, t.z) + CURB_HEIGHT, t.z);
      pose.scale.set(t.radius, t.height, t.radius);
      pose.rotation.y = t.x * 0.19;
      pose.updateMatrix();
      crowns.setMatrixAt(i, pose.matrix);
      crowns.setColorAt(i, color.setHex(t.color));
      pose.scale.set(1, t.height * (palm ? 0.76 : 0.65), 1);
      pose.updateMatrix();
      stems.setMatrixAt(i, pose.matrix);
    });
    crowns.name = 'urban-tree-crowns';
    stems.name = 'urban-tree-trunks';
    for (const mesh of [crowns, stems]) {
      mesh.castShadow = high || mesh === crowns;
      mesh.receiveShadow = true;
      mesh.raycast = () => {};
    }
    const first = trees[0]!;
    let parent = group;
    if (large) {
      const column = Math.floor(first.x / tileSize);
      const row = Math.floor(first.z / tileSize);
      const key = `${column},${row}`;
      let tile = overviewTiles.get(key);
      if (!tile) {
        tile = { center: { x: (column + 0.5) * tileSize, z: (row + 0.5) * tileSize },
          detail: new THREE.Group(), crowns: [] };
        overviewTiles.set(key, tile);
      }
      tile.crowns.push(crowns);
      parent = tile.detail;
    }
    parent.add(stems);
    if (high) {
      const distant = new THREE.InstancedMesh(simpleFoliage, leaves, trees.length);
      distant.name = 'urban-distant-tree-crowns';
      distant.instanceMatrix = crowns.instanceMatrix;
      distant.instanceColor = crowns.instanceColor;
      distant.castShadow = true;
      distant.receiveShadow = true;
      distant.raycast = () => {};

      const lod = new THREE.LOD();
      lod.position.set((Math.floor(first.x / cell) + 0.5) * cell, groundAt(first.x, first.z),
        (Math.floor(first.z / cell) + 0.5) * cell);
      // The instance matrices already use map coordinates. Anchor the distance check to the chunk.
      crowns.position.copy(lod.position).negate();
      distant.position.copy(crowns.position);
      lod.addLevel(crowns, 0);
      lod.addLevel(distant, large ? 410 * scale : 210, 0.10);
      distant.visible = false;
      parent.add(lod);
    } else parent.add(crowns);
  }
  if (overviewTiles.size) mountOverviewTreeTiles(group, overviewTiles.values(), groundAt, palm, resources);
}

export function renderUrbanSurfaces(parent: THREE.Group, map: GameMap, groundAt: TerrainSampler,
  tier: TextureTier, resources: SurfaceResources, applyZoneTint: (material: THREE.MeshStandardMaterial) => void): void {
  const blocks = map.urban?.blocks ?? [];
  const group = new THREE.Group();
  group.name = 'urban-streets';
  const large = isWideMap(map.size);
  const scale = sceneryScale(map);
  const chunk = large ? 480 * scale : 120;
  const batches = new Map<Surface, Map<string, UrbanSurfaceChunk>>();
  const geometry = (surface: Surface, x: number, z: number) => {
    const bucket = large ? largeSurfaceBatch[surface] : surface;
    let chunks = batches.get(bucket);
    if (!chunks) { chunks = new Map(); batches.set(bucket, chunks); }
    const column = Math.floor((x + map.width / 2) / chunk);
    const row = Math.floor((z + map.height / 2) / chunk);
    const key = `${column},${row}`;
    let batch = chunks.get(key);
    if (!batch) {
      batch = { column, row, geometry: new UrbanGeometry() };
      chunks.set(key, batch);
    }
    return batch.geometry;
  };
  const sample = (x: number, z: number, y: number): Point3 => [x, groundAt(x, z) + y, z];
  const rectangle: AddRectangle = (surface, { minX, minZ, maxX, maxZ }, y, color) => {
    const step = large ? 36 * scale : 6;
    for (let z = minZ; z < maxZ; z += step) {
      const z1 = Math.min(z + step, maxZ);
      for (let x = minX; x < maxX; x += step) {
        const x1 = Math.min(x + step, maxX);
        geometry(surface, (x + x1) / 2, (z + z1) / 2).face([
          sample(x, z1, y), sample(x1, z1, y), sample(x1, z, y), sample(x, z, y),
        ], color);
      }
    }
  };
  addStreets(map, sample, geometry);
  const appearance = getUrbanCityAppearance(map.urban?.cityId);
  for (const block of blocks) addBlock(block, large ? 28 * scale : 6, large ? 120 * scale : 16, rectangle, sample, geometry, appearance);
  addStreetTrees(group, map, blocks, groundAt, tier, resources, rectangle, appearance);
  const asphalt = createUrbanTexture(map.seed, tier, 'asphalt');
  const concrete = createUrbanTexture(map.seed, tier, 'concrete');
  resources.textures.add(asphalt);
  resources.textures.add(concrete);
  const setts = batches.has('setts') ? createUrbanTexture(map.seed, tier, 'setts') : undefined;
  if (setts) resources.textures.add(setts);
  for (const [name, meshes] of batches) {
    const texture = name === 'setts' ? setts! : name === 'sidewalk' || name === 'interior' || name === 'curb' ? concrete : asphalt;
    const painted = name === 'lane-marking' || name === 'crosswalk';
    const material = new THREE.MeshStandardMaterial({ map: painted ? null : texture, vertexColors: true, roughness: 0.95,
      color: painted ? 0xd8bd95 : name === 'lawn' ? 0xc19469 : 0xc1b2a6,
      polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -1 });
    applyZoneTint(material);
    resources.materials.add(material);
    mountUrbanSurfaceBatches(group, meshes.values(), material, `urban-${name}`, !painted, large);
  }
  parent.add(group);
}
