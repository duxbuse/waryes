import { isWideMap, mapProfile } from '@shared/data/mapSizes';
import { sceneryScale } from '../sceneryScale';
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
const ROAD_BUFFER = 1.5;
const ROAD_VERGE = 13;
const TILE_SIZE = 128;
const TILE_RADIUS = 2;
const SAMPLES_PER_SIDE = 10;
export const LOCAL_PLANT_CAPACITY = ((2 * TILE_RADIUS + 1) * SAMPLES_PER_SIDE) ** 2;
type Tile = { column: number; row: number; stride: number; clear: ReturnType<typeof createClearanceGrid> };

export function isTree(form: DecorationRule['form']) {
  return form === 'broadleaf' || form === 'conifer' || form === 'palm';
}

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
  const cell = 64 * sceneryScale(map);
  const columns = Math.ceil(map.width / cell);
  const rows = Math.ceil(map.height / cell);
  const columnAt = (x: number) => Math.floor((x - west) / cell);
  const rowAt = (z: number) => Math.floor((z - north) / cell);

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

// A single coarse terrain cell can contain a whole village. Follow the actual
// street tangents, leaving irregular breaks between hedges and groups of trees.
function streetMargins(map: GameMap, rule: DecorationRule, tile: Tile | undefined,
  plant: (x: number, z: number, radius: number) => void) {
  const tree = isTree(rule.form);
  const size = tile ? TILE_SIZE * tile.stride : map.width;
  const left = (tile?.column ?? 0) * size - map.width / 2;
  const top = (tile?.row ?? 0) * size - map.height / 2;
  const spacing = tree ? 10 : rule.radius[1] * 1.25;
  for (const town of map.settlements) {
    const reach = town.radius + 28;
    if (town.position.x + reach < left || town.position.x - reach >= left + size ||
        town.position.z + reach < top || town.position.z - reach >= top + size) continue;
    for (const { points, width } of town.streets) {
      for (let i = 1; i < points.length; i++) {
        const a = points[i-1]!, b = points[i]!;
        const dx = b.x - a.x, dz = b.z - a.z, length = Math.hypot(dx, dz);
        const seed = map.seed ^ Math.imul(a.x, 7919) ^ Math.imul(b.z, 104729);
        const side = landscapeRandom(seed, i, 0) < 0.5 ? -1 : 1;
        if (landscapeRandom(seed, i, tree ? 1 : 2) > (tree ? 0.72 : 0.36)) continue;
        for (let d = spacing / 2; d < length; d += spacing) {
          const variation = landscapeRandom(seed, i, d);
          const radius = rule.radius[0] + (rule.radius[1]-rule.radius[0]) * variation;
          const offset = (tree ? side : -side) * (width/2 + rule.radius[1] + 2 + variation * (tree ? 12 : 0.7));
          const x = a.x + (d*dx - offset*dz) / length;
          const z = a.z + (d*dz + offset*dx) / length;
          if (x < left || x >= left + size || z < top || z >= top + size) continue;
          const cell = map.terrain[Math.floor((z+map.height/2)/map.cellSize)]?.[Math.floor((x+map.width/2)/map.cellSize)];
          if (cell && cell.type !== 'water' && cell.type !== 'river' && cell.type !== 'building') plant(x, z, radius);
        }
      }
    }
  }
}

export function surveyBiomePlanting(
  map: GameMap,
  rules: readonly DecorationRule[],
  groundAt: (x: number, z: number) => number,
  tile?: Tile,
): BiomePlantingChunk[] {
  if (!rules.length || !map.terrain.length) return [];
  const { width, height, cellSize, seed } = map;
  // Keep the 10 km board's budget of at most 25 × 25 batches per rule.
  const chunkSize = CHUNK_SIZE[mapProfile(map.size)] * sceneryScale(map);
  const chunkColumns = Math.ceil(width / chunkSize);
  const edgeWidth = Math.min(15, cellSize);
  const relief = Math.max(1, map.maxElevation - map.baseElevation);
  const minimumSpacing = Math.sqrt(width * height / CANDIDATES_PER_RULE);
  const isClear = tile?.clear ?? createClearanceGrid(map, Math.max(...rules.map(rule => rule.radius[1])));
  const stride = tile?.stride ?? 1;
  const chunks: BiomePlantingChunk[] = [];
  const gardens = isWideMap(map.size) && !map.urban && !map.countryside && stride <= 2;
  const streetTree = rules.find(r => isTree(r.form) && r.zone === 'forest-edge') ?? rules.find(r => isTree(r.form));
  const hedge = rules.find(r => r.form === 'shrub' && r.zone === 'roadside') ?? rules.find(r => r.form === 'shrub');

  for (const [index, rule] of rules.entries()) {
    const { zone } = rule;
    const ruleSeed = seed ^ Math.imul(index + 1, 0x27d4eb2d);
    if (stride >= 4 && !isTree(rule.form)) continue;
    // Use a world-aligned lattice. Zooming out samples a subset of the same plants.
    const samples = Math.max(1, Math.min(SAMPLES_PER_SIDE, Math.floor(TILE_SIZE / rule.spacing)));
    const spacing = tile ? TILE_SIZE / samples : Math.max(rule.spacing, minimumSpacing);
    const firstColumn = tile ? tile.column * samples * stride : 0;
    const firstRow = tile ? tile.row * samples * stride : 0;
    const columns = Math.min(Math.ceil(width / spacing), tile ? firstColumn + samples * stride : Infinity);
    const rows = Math.min(Math.ceil(height / spacing), tile ? firstRow + samples * stride : Infinity);
    const placements = new Map<number, { plants: BiomePlant[]; accepted: number }>();
    const capacity = tile ? SAMPLES_PER_SIDE ** 2 : PLANTS_PER_RULE_CHUNK;
    function plant(worldX: number, worldZ: number, radius: number, column: number, row: number, maturity: number) {
      const x = worldX + width / 2, z = worldZ + height / 2;
      if (x < radius || z < radius || x + radius > width || z + radius > height) return;
      if (!isClear(worldX, worldZ, radius, zone === 'roadside')) return;
      const elevation = groundAt(worldX, worldZ);
      if (rule.maxElevation !== undefined && (elevation - map.baseElevation) / relief > rule.maxElevation) return;

      const key = tile ? 0 : Math.floor(z / chunkSize) * chunkColumns + Math.floor(x / chunkSize);
      let placement = placements.get(key);
      if (!placement) {
        placement = { plants: [], accepted: 0 };
        placements.set(key, placement);
      }
      const candidate = placement.accepted++;
      // Sample the whole chunk when above budget, including its street margins.
      const slot = candidate < capacity ? candidate
        : Math.floor(landscapeRandom(ruleSeed ^ 0x493fac, column, row) * (candidate + 1));
      if (slot >= capacity) return;
      const heightVariation = landscapeRandom(ruleSeed ^ 0xff18d, column, row) * (0.56 + 0.44 * maturity);
      placement.plants[slot] = {
        x: worldX, z: worldZ, elevation, radius,
        height: rule.height[0] + (rule.height[1] - rule.height[0]) * heightVariation,
        yaw: landscapeRandom(ruleSeed ^ 0x12cc17, column, row) * Math.PI * 2,
        color: landscapeRandom(ruleSeed ^ 0x62a7e, column, row),
      };
    }
    for (let row = firstRow; row < rows; row += stride) {
      const startZ = row * spacing;
      const sampleDepth = Math.min(spacing, height - startZ);
      for (let column = firstColumn; column < columns; column += stride) {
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
        // A coarse road cell spans hundreds of metres. The clearance grid checks the actual pavement.
        const open = cell.type === 'field' || cell.type === 'hill' || (tile && cell.type === 'road');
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
        if (tile && zone === 'open' && rule.form === 'rock' && patch < 0.66) continue;
        const density = rule.density * (forest ? 0.85 + 0.3 * patch : 0.42 + 0.88 * patch);
        if (acceptance > density * coverage * (0.65 + 0.35 * forestMaturity)) continue;
        const radius = rule.radius[0] + (rule.radius[1] - rule.radius[0]) * landscapeRandom(ruleSeed ^ 0x14726b, column, row);
        plant(worldX, worldZ, radius, column, row, forestMaturity);
      }
    }
    if (gardens && (rule === streetTree || rule === hedge)) {
      streetMargins(map, rule, tile, (x, z, radius) => plant(x, z, radius, Math.floor(x), Math.floor(z), 1));
    }
    for (const { plants } of placements.values()) chunks.push({ rule, plants });
  }
  return chunks;
}

/** Keep just the five-by-five window under the tactical camera. Panning reuses overlapping tiles. */
export function localPlanting(map: GameMap, rules: readonly DecorationRule[], groundAt: (x: number, z: number) => number) {
  const clear = createClearanceGrid(map, Math.max(...rules.map(rule => rule.radius[1])));
  let tiles = new Map<number, BiomePlantingChunk[]>();
  let lastColumn = NaN, lastRow = NaN, lastStride = 0;
  return (focus: Point, height: number) => {
    const stride = 2 ** Math.max(0, Math.ceil(Math.log2(Math.max(1, height) / 215)));
    const size = TILE_SIZE * stride;
    const columns = Math.ceil(map.width / size);
    const rows = Math.ceil(map.height / size);
    const cx = Math.floor((focus.x + map.width / 2) / size);
    const cz = Math.floor((focus.z + map.height / 2) / size);
    if (lastColumn === cx && lastRow === cz && lastStride === stride) return;
    if (lastStride !== stride) tiles.clear();
    lastColumn = cx;
    lastRow = cz;
    lastStride = stride;
    const next = new Map<number, BiomePlantingChunk[]>();
    const detail = new Map<DecorationRule, BiomePlant[]>();
    const silhouettes = new Map<DecorationRule, BiomePlant[]>();
    for (let row = Math.max(0, cz - TILE_RADIUS); row <= Math.min(rows - 1, cz + TILE_RADIUS); row++) {
      for (let column = Math.max(0, cx - TILE_RADIUS); column <= Math.min(columns - 1, cx + TILE_RADIUS); column++) {
        const key = row * columns + column;
        const chunks = tiles.get(key) ?? surveyBiomePlanting(map, rules, groundAt, { column, row, stride, clear });
        next.set(key, chunks);
        const outer = Math.abs(row - cz) === TILE_RADIUS || Math.abs(column - cx) === TILE_RADIUS;
        for (const chunk of chunks) {
          if (outer && chunk.rule.form === 'fern') continue;
          const plants = (outer || stride >= 4) && isTree(chunk.rule.form) ? silhouettes : detail;
          const batch = plants.get(chunk.rule);
          if (batch) batch.push(...chunk.plants);
          else plants.set(chunk.rule, [...chunk.plants]);
        }
      }
    }
    tiles = next;
    return { detail, silhouettes };
  };
}
