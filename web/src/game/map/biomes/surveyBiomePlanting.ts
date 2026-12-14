import type { GameMap } from '../../../data/types';
import { landscapeNoise, landscapeRandom } from '../countryside/landscape';
import type { DecorationRule } from './detailProfile';

export interface BiomePlant {
  x: number;
  z: number;
  elevation: number;
  radius: number;
  height: number;
  yaw: number;
  color: number;
}

export interface BiomePlantingChunk {
  rule: DecorationRule;
  plants: BiomePlant[];
}

type Point = { x: number; z: number };
type Blocker = (x: number, z: number, radius: number) => boolean;
type RouteSegment = { start: Point; end: Point; halfWidth: number };
type ClearanceBucket = { roads: RouteSegment[]; blockers: Blocker[] };

const CHUNK_SIZE = { small: 64, medium: 160, large: 400 };
const CANDIDATES_PER_RULE = 300_000;
const PLANTS_PER_RULE_CHUNK = 224;
const CLEARANCE_CELL = 64;
const ROAD_BUFFER = 1.5;
const ROAD_VERGE = 13;

function segmentDistanceSquared(x: number, z: number, start: Point, end: Point) {
  const dx = end.x - start.x;
  const dz = end.z - start.z;
  const projection = ((x - start.x) * dx + (z - start.z) * dz) / (dx * dx + dz * dz || 1);
  const progress = Math.max(0, Math.min(1, projection));
  return (x - start.x - dx * progress) ** 2 + (z - start.z - dz * progress) ** 2;
}

export function createClearanceGrid(map: GameMap, maxRadius: number) {
  const buckets = new Map<number, ClearanceBucket>();
  const west = -map.width / 2;
  const north = -map.height / 2;
  const columns = Math.ceil(map.width / CLEARANCE_CELL);
  const rows = Math.ceil(map.height / CLEARANCE_CELL);
  const columnAt = (x: number) => Math.floor((x - west) / CLEARANCE_CELL);
  const rowAt = (z: number) => Math.floor((z - north) / CLEARANCE_CELL);

  function register(left: number, top: number, right: number, bottom: number, add: (bucket: ClearanceBucket) => void) {
    const firstColumn = Math.max(0, columnAt(left));
    const lastColumn = Math.min(columns - 1, columnAt(right));
    const firstRow = Math.max(0, rowAt(top));
    const lastRow = Math.min(rows - 1, rowAt(bottom));
    for (let row = firstRow; row <= lastRow; row++) {
      for (let column = firstColumn; column <= lastColumn; column++) {
        const key = row * columns + column;
        let bucket = buckets.get(key);
        if (!bucket) {
          bucket = { roads: [], blockers: [] };
          buckets.set(key, bucket);
        }
        add(bucket);
      }
    }
  }

  function registerRoute(points: readonly Point[], halfWidth: number, road: boolean) {
    for (let i = 1; i < points.length; i++) {
      const start = points[i - 1]!;
      const end = points[i]!;
      const reach = halfWidth + Math.max(maxRadius + ROAD_BUFFER, road ? ROAD_VERGE : 0);
      const blocker: Blocker = (x, z, radius) => segmentDistanceSquared(x, z, start, end) < (halfWidth + radius + ROAD_BUFFER) ** 2;
      const segment = { start, end, halfWidth };
      register(Math.min(start.x, end.x) - reach, Math.min(start.z, end.z) - reach,
        Math.max(start.x, end.x) + reach, Math.max(start.z, end.z) + reach,
        bucket => road ? bucket.roads.push(segment) : bucket.blockers.push(blocker));
    }
  }

  function registerCircle(point: Point, size: number) {
    const extent = size + maxRadius;
    const blocker: Blocker = (x, z, radius) => (x - point.x) ** 2 + (z - point.z) ** 2 < (size + radius) ** 2;
    register(point.x - extent, point.z - extent, point.x + extent, point.z + extent,
      bucket => bucket.blockers.push(blocker));
  }

  function registerFootprint(point: Point, length: number, width: number, angle: number) {
    const halfLength = length / 2 + ROAD_BUFFER;
    const halfWidth = width / 2 + ROAD_BUFFER;
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const reachX = Math.abs(cos) * halfLength + Math.abs(sin) * halfWidth + maxRadius;
    const reachZ = Math.abs(sin) * halfLength + Math.abs(cos) * halfWidth + maxRadius;
    const blocker: Blocker = (x, z, radius) => {
      const dx = x - point.x;
      const dz = z - point.z;
      const outsideX = Math.max(0, Math.abs(dx * cos + dz * sin) - halfLength);
      const outsideZ = Math.max(0, Math.abs(dz * cos - dx * sin) - halfWidth);
      return outsideX * outsideX + outsideZ * outsideZ < radius * radius;
    };
    register(point.x - reachX, point.z - reachZ, point.x + reachX, point.z + reachZ,
      bucket => bucket.blockers.push(blocker));
  }

  function registerShore(points: readonly Point[]) {
    let left = Infinity;
    let top = Infinity;
    let right = -Infinity;
    let bottom = -Infinity;
    for (const point of points) {
      left = Math.min(left, point.x);
      top = Math.min(top, point.z);
      right = Math.max(right, point.x);
      bottom = Math.max(bottom, point.z);
    }
    const reach = maxRadius + ROAD_BUFFER;
    const blocker: Blocker = (x, z, radius) => {
      const margin = radius + ROAD_BUFFER;
      if (x < left - margin || x > right + margin || z < top - margin || z > bottom + margin) return false;
      let inside = false;
      for (let i = 0; i < points.length; i++) {
        const a = points[i]!;
        const b = points[(i + 1) % points.length]!;
        if (segmentDistanceSquared(x, z, a, b) < margin * margin) return true;
        if ((a.z > z) !== (b.z > z) && x < a.x + (b.x - a.x) * (z - a.z) / (b.z - a.z)) inside = !inside;
      }
      return inside;
    };
    register(left - reach, top - reach, right + reach, bottom + reach, bucket => bucket.blockers.push(blocker));
  }

  for (const road of map.roads) registerRoute(road.points, road.width / 2, true);
  for (const { x, z, length, width, angle } of map.bridges) registerFootprint({ x, z }, length, width, angle);
  // Building rotation is about Three.js's Y axis, clockwise from world +X toward -Z.
  for (const building of map.buildings) registerFootprint(building, building.width, building.depth, -(building.rotation ?? 0));
  for (const water of map.waterBodies) {
    if (water.type === 'river') registerRoute(water.points, water.width / 2, false);
    else if (water.points.length >= 3) registerShore(water.points);
  }
  const roadWidths = new Map(map.roads.map(road => [road.id, road.width]));
  for (const intersection of map.intersections) {
    const widths = intersection.roadIds.map(id => roadWidths.get(id) ?? 8).sort((a, b) => b - a);
    const first = widths[0] ?? 8;
    const second = widths[1] ?? first;
    registerCircle(intersection, ((first + second) / 4 + 2.5) * Math.SQRT2);
  }
  for (const entry of map.entryPoints) registerCircle(entry, 8);
  for (const supply of map.resupplyPoints) registerCircle(supply, supply.radius + 2);
  for (const zone of map.captureZones) {
    if (zone.objectiveType) registerCircle({ x: zone.objectiveX ?? zone.x, z: zone.objectiveZ ?? zone.z }, 8);
  }

  return (x: number, z: number, radius: number, needsVerge: boolean) => {
    const bucket = buckets.get(rowAt(z) * columns + columnAt(x));
    if (!bucket) return !needsVerge;
    let onVerge = false;
    for (const { start, end, halfWidth } of bucket.roads) {
      const distance = segmentDistanceSquared(x, z, start, end);
      if (distance < (halfWidth + radius + ROAD_BUFFER) ** 2) return false;
      if (distance <= (halfWidth + ROAD_VERGE) ** 2) onVerge = true;
    }
    return (!needsVerge || onVerge) && !bucket.blockers.some(blocked => blocked(x, z, radius));
  };
}

function forestEdgeDistance(map: GameMap, column: number, row: number, localX: number, localZ: number, forest: boolean) {
  const changesAt = (c: number, r: number) => {
    const cell = map.terrain[r]?.[c];
    return cell !== undefined && (cell.type === 'forest') !== forest;
  };
  return Math.min(
    changesAt(column - 1, row) ? localX : Infinity,
    changesAt(column + 1, row) ? map.cellSize - localX : Infinity,
    changesAt(column, row - 1) ? localZ : Infinity,
    changesAt(column, row + 1) ? map.cellSize - localZ : Infinity,
  );
}

function isSloped(map: GameMap, column: number, row: number, elevation: number) {
  const west = map.terrain[row]?.[column - 1]?.elevation ?? elevation;
  const east = map.terrain[row]?.[column + 1]?.elevation ?? elevation;
  const north = map.terrain[row - 1]?.[column]?.elevation ?? elevation;
  const south = map.terrain[row + 1]?.[column]?.elevation ?? elevation;
  return (east - west) ** 2 + (south - north) ** 2 >= (2 * map.cellSize * 0.19) ** 2;
}

export function surveyBiomePlanting(
  map: GameMap,
  rules: readonly DecorationRule[],
  groundAt: (x: number, z: number) => number,
): BiomePlantingChunk[] {
  if (!rules.length || !map.terrain.length) return [];
  const { width, height, cellSize, seed } = map;
  const chunkSize = CHUNK_SIZE[map.size];
  const chunkColumns = Math.ceil(width / chunkSize);
  const edgeWidth = Math.min(15, cellSize);
  const relief = Math.max(1, map.maxElevation - map.baseElevation);
  const minimumSpacing = Math.sqrt(width * height / CANDIDATES_PER_RULE);
  const isClear = createClearanceGrid(map, Math.max(...rules.map(rule => rule.radius[1])));
  const chunks: BiomePlantingChunk[] = [];

  for (const [index, rule] of rules.entries()) {
    const { zone } = rule;
    const ruleSeed = seed ^ Math.imul(index + 1, 0x27d4eb2d);
    const spacing = Math.max(rule.spacing, minimumSpacing);
    const columns = Math.ceil(width / spacing);
    const rows = Math.ceil(height / spacing);
    const placements = new Map<number, { plants: BiomePlant[]; accepted: number }>();
    for (let row = 0; row < rows; row++) {
      const startZ = row * spacing;
      const sampleDepth = Math.min(spacing, height - startZ);
      for (let column = 0; column < columns; column++) {
        const startX = column * spacing;
        const sampleWidth = Math.min(spacing, width - startX);
        const coverage = sampleWidth * sampleDepth / (spacing * spacing);
        const acceptance = landscapeRandom(ruleSeed, column, row);
        if (acceptance > rule.density * 1.3 * coverage) continue;
        const x = startX + (0.12 + landscapeRandom(ruleSeed ^ 0x91f739, column, row) * 0.76) * sampleWidth;
        const z = startZ + (0.12 + landscapeRandom(ruleSeed ^ 0x38dc15, column, row) * 0.76) * sampleDepth;
        const cellColumn = Math.floor(x / cellSize);
        const cellRow = Math.floor(z / cellSize);
        const cell = map.terrain[cellRow]?.[cellColumn];
        if (!cell || cell.type === 'water' || cell.type === 'river' || cell.type === 'building') continue;

        const forest = cell.type === 'forest';
        const open = cell.type === 'field' || cell.type === 'hill';
        if (zone === 'forest' && !forest || zone === 'open' && !open) continue;
        if (zone === 'slope' && (!open && !forest || !isSloped(map, cellColumn, cellRow, cell.elevation))) continue;
        let forestMaturity = 1;
        if (zone === 'forest' || zone === 'forest-edge') {
          if (!forest && !open) continue;
          const edgeDistance = forestEdgeDistance(map, cellColumn, cellRow, x % cellSize, z % cellSize, forest);
          if (zone === 'forest-edge' && edgeDistance >= edgeWidth) continue;
          if (zone === 'forest') forestMaturity = Math.min(1, edgeDistance / edgeWidth);
        }

        const worldX = x - width / 2;
        const worldZ = z - height / 2;
        const patch = landscapeNoise(ruleSeed ^ 0xba8797, worldX, worldZ, Math.max(16, rule.spacing * 4));
        const density = rule.density * (forest ? 0.85 + 0.3 * patch : 0.42 + 0.88 * patch);
        if (acceptance > density * coverage * (0.65 + 0.35 * forestMaturity)) continue;
        const radius = rule.radius[0] + (rule.radius[1] - rule.radius[0]) * landscapeRandom(ruleSeed ^ 0x14726b, column, row);
        if (x < radius || z < radius || x + radius > width || z + radius > height) continue;
        if (!isClear(worldX, worldZ, radius, zone === 'roadside')) continue;
        const elevation = groundAt(worldX, worldZ);
        if (rule.maxElevation !== undefined && (elevation - map.baseElevation) / relief > rule.maxElevation) continue;

        const key = Math.floor(z / chunkSize) * chunkColumns + Math.floor(x / chunkSize);
        let placement = placements.get(key);
        if (!placement) {
          placement = { plants: [], accepted: 0 };
          placements.set(key, placement);
        }
        const candidate = placement.accepted++;
        // Sample the full chunk when it exceeds the cap, so forest does not stop at a scan row.
        const slot = candidate < PLANTS_PER_RULE_CHUNK ? candidate
          : Math.floor(landscapeRandom(ruleSeed ^ 0x493fac, column, row) * (candidate + 1));
        if (slot >= PLANTS_PER_RULE_CHUNK) continue;
        const heightVariation = landscapeRandom(ruleSeed ^ 0xff18d, column, row) * (0.56 + 0.44 * forestMaturity);
        placement.plants[slot] = {
          x: worldX, z: worldZ, elevation, radius,
          height: rule.height[0] + (rule.height[1] - rule.height[0]) * heightVariation,
          yaw: landscapeRandom(ruleSeed ^ 0x12cc17, column, row) * Math.PI * 2,
          color: landscapeRandom(ruleSeed ^ 0x62a7e, column, row),
        };
      }
    }
    for (const { plants } of placements.values()) chunks.push({ rule, plants });
  }
  return chunks;
}
