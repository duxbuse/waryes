import type { GameMap, CountrysidePoint } from '../../../data/types';
import { landscapeNoise, landscapeRandom, riverSectionAt } from './landscape';
import type { Countryside, TerrainSampler } from './types';

export interface LandscapePlant extends CountrysidePoint {
  elevation: number;
  radius: number;
  height: number;
  yaw: number;
  color: number;
}

export interface FallenTimber {
  start: CountrysidePoint;
  end: CountrysidePoint;
  startY: number;
  endY: number;
  radius: number;
  color: number;
}

export interface ForestFloor {
  ferns: LandscapePlant[];
  saplings: LandscapePlant[];
  deadwood: FallenTimber[];
}

interface ClearanceBounds {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

function indexClearanceBounds<T>(entries: readonly T[], boundsFor: (entry: T) => ClearanceBounds) {
  const tileSize = 120;
  const tile = (coordinate: number) => Math.floor(coordinate / tileSize);
  const tiles = new Map<string, T[]>();

  for (const entry of entries) {
    const { left, right, top, bottom } = boundsFor(entry);
    const lastColumn = tile(right);
    const lastRow = tile(bottom);
    for (let row = tile(top); row <= lastRow; row++) {
      for (let column = tile(left); column <= lastColumn; column++) {
        const key = `${column},${row}`;
        const bucket = tiles.get(key);
        if (bucket) bucket.push(entry);
        else tiles.set(key, [entry]);
      }
    }
  }

  return (x: number, z: number, margin: number, overlaps: (entry: T) => boolean) => {
    const firstColumn = tile(x - margin);
    const lastColumn = tile(x + margin);
    const lastRow = tile(z + margin);
    for (let row = tile(z - margin); row <= lastRow; row++) {
      for (let column = firstColumn; column <= lastColumn; column++) {
        if (tiles.get(`${column},${row}`)?.some(overlaps)) return true;
      }
    }
    return false;
  };
}

function distanceToSegmentSquared(x: number, z: number, a: CountrysidePoint, b: CountrysidePoint) {
  const dx = b.x - a.x;
  const dz = b.z - a.z;
  const progress = ((x - a.x) * dx + (z - a.z) * dz) / (dx * dx + dz * dz || 1);
  const t = Math.max(0, Math.min(1, progress));
  return (x - a.x - t * dx) ** 2 + (z - a.z - t * dz) ** 2;
}

function createBankClearance(map: GameMap, { paddocks }: Countryside) {
  const routes = [
    ...map.roads,
    ...map.bridges.map(({ x, z, angle, length, width }) => {
      const dx = Math.cos(angle) * length / 2;
      const dz = Math.sin(angle) * length / 2;
      return { width, points: [{ x: x - dx, z: z - dz }, { x: x + dx, z: z + dz }] };
    }),
  ];
  const segments = routes.flatMap(({ width, points }) => points.slice(1).map((end, index) => {
    const start = points[index]!;
    return { start, end, width, left: Math.min(start.x, end.x), right: Math.max(start.x, end.x),
      top: Math.min(start.z, end.z), bottom: Math.max(start.z, end.z) };
  }));
  const parcels = paddocks.map(({ points }) => ({ points,
    left: Math.min(...points.map(p => p.x)), right: Math.max(...points.map(p => p.x)),
    top: Math.min(...points.map(p => p.z)), bottom: Math.max(...points.map(p => p.z)),
  }));
  const buildings = map.buildings.map(({ x, z, width, depth }) => ({ x, z, radius: Math.hypot(width, depth) / 2 }));

  // Index the obstacle footprint. Each query adds its own radius and planting buffer.
  const overlapsRoad = indexClearanceBounds(segments, ({ left, right, top, bottom, width }) => ({
    left: left - width / 2, right: right + width / 2, top: top - width / 2, bottom: bottom + width / 2,
  }));
  const overlapsBuilding = indexClearanceBounds(buildings, ({ x, z, radius }) => ({
    left: x - radius, right: x + radius, top: z - radius, bottom: z + radius,
  }));
  const overlapsParcel = indexClearanceBounds(parcels, parcel => parcel);

  return (x: number, z: number, radius: number) => {
    if (Math.abs(x) + radius >= map.width / 2 || Math.abs(z) + radius >= map.height / 2) return false;
    const margin = radius + 5;
    if (overlapsRoad(x, z, margin, ({ start, end, width, left, right, top, bottom }) => {
      const reach = margin + width / 2;
      return x > left - reach && x < right + reach && z > top - reach && z < bottom + reach
        && distanceToSegmentSquared(x, z, start, end) < reach ** 2;
    })) return false;
    if (overlapsBuilding(x, z, margin, building =>
      Math.hypot(x - building.x, z - building.z) < margin + building.radius)) return false;
    return !overlapsParcel(x, z, margin, ({ points, left, right, top, bottom }) => {
      if (x < left - margin || x > right + margin || z < top - margin || z > bottom + margin) return false;
      let inside = false;
      for (const [index, a] of points.entries()) {
        const b = points[(index + 1) % points.length]!;
        if (distanceToSegmentSquared(x, z, a, b) < margin ** 2) return true;
        if ((a.z > z) !== (b.z > z) && x < a.x + (b.x - a.x) * (z - a.z) / (b.z - a.z)) inside = !inside;
      }
      return inside;
    });
  };
}

function surveyForestFloor(
  floor: ForestFloor,
  center: CountrysidePoint,
  cellSize: number,
  dense: boolean,
  seed: number,
  random: (salt: number) => number,
  hasClearance: (x: number, z: number, radius: number) => boolean,
  river: Countryside['river'],
  groundAt: TerrainSampler,
) {
  function dry(point: CountrysidePoint, radius: number) {
    const section = riverSectionAt(river, point.z);
    return !section || Math.max(section.west - point.x, point.x - section.east) > radius + 1;
  }

  const scatter = Math.min(1, cellSize / 40);
  const x = center.x + (random(3001) - 0.5) * 13 * scatter;
  const z = center.z + (random(3019) - 0.5) * 13 * scatter;
  const patch = landscapeNoise(seed ^ 0x131e875, x, z, 83);
  const shelter = landscapeNoise(seed ^ 0x7a9c531, x, z, 190);

  // Light reaches the ground at woodland edges and in gaps between mature crowns.
  if (patch * 0.68 + shelter * 0.32 > (dense ? 0.49 : 0.39) && hasClearance(x, z, 12 * scatter)) {
    const clusters = 4 + Math.floor(patch * 6);
    for (let i = 0; i < clusters; i++) {
      const angle = i * 2.39996 + random(3037) * Math.PI * 2;
      const distance = Math.sqrt((i + random(3041 + i)) / clusters) * 8.6 * scatter;
      const point = { x: x + Math.cos(angle) * distance, z: z + Math.sin(angle) * distance };
      const radius = (1.02 + 1.82 * random(3053 + i)) * scatter;
      if (!dry(point, radius)) continue;
      floor.ferns.push({ ...point, elevation: groundAt(point.x, point.z), radius,
        height: (0.47 + 0.91 * random(3083 + i)) * scatter, yaw: angle, color: random(3109 + i) });
    }
  }

  if (random(3163) < (dense ? 0.18 : 0.52) && shelter > 0.33) {
    const point = { x: center.x + (random(3181) - 0.5) * 27 * scatter,
      z: center.z + (random(3203) - 0.5) * 27 * scatter };
    const radius = (1.00 + 1.43 * random(3209)) * scatter;
    if (dry(point, radius) && hasClearance(point.x, point.z, radius)) {
      floor.saplings.push({ ...point, elevation: groundAt(point.x, point.z), radius,
        height: (2 + 3.6 * random(3221)) * scatter, yaw: random(3251) * Math.PI * 2, color: random(3257) });
    }
  }

  if (random(3301) < (dense ? 0.20 : 0.075)) {
    const yaw = random(3313) * Math.PI * 2;
    const length = (3.7 + 6.9 * random(3329)) * scatter;
    const dx = Math.cos(yaw) * length / 2;
    const dz = Math.sin(yaw) * length / 2;
    const start = { x: x - dx, z: z - dz };
    const end = { x: x + dx, z: z + dz };
    const radius = (0.22 + 0.28 * random(3343)) * scatter;
    if (dry(start, radius) && dry(end, radius) && hasClearance(x, z, length / 2 + radius)) {
      const startY = groundAt(start.x, start.z) + radius * 0.78;
      const endY = groundAt(end.x, end.z) + radius * 0.63;
      // Avoid bridging a hollow or disappearing into a small ridge.
      if (Math.abs((startY + endY) / 2 - groundAt(x, z)) <= radius * 1.6) {
        floor.deadwood.push({ start, end, startY, endY, radius, color: random(3359) });
      }
    }
  }
}

export function surveyLandscapePlanting(map: GameMap, countryside: Countryside, groundAt: TerrainSampler) {
  const { seed, cellSize, width, height } = map;
  const trees: LandscapePlant[] = [];
  const reeds: LandscapePlant[] = [];
  const shrubs: LandscapePlant[] = [];
  const floor: ForestFloor = { ferns: [], saplings: [], deadwood: [] };
  const hasClearance = createBankClearance(map, countryside);

  for (const [row, cells] of map.terrain.entries()) {
    for (const [column, cell] of cells.entries()) {
      if (cell.type !== 'forest') continue;
      const random = (salt: number) => landscapeRandom(seed ^ salt, column, row);
      const centerX = (column + 0.5) * cellSize - width / 2;
      const centerZ = (row + 0.5) * cellSize - height / 2;
      const stand = landscapeNoise(seed ^ 0x9db987, centerX, centerZ, 125);
      const dense = cell.cover === 'heavy';
      surveyForestFloor(floor, { x: centerX, z: centerZ }, cellSize, dense, seed, random, hasClearance, countryside.river, groundAt);
      const divisions = dense ? 3 : 2;
      const spacing = cellSize / divisions;
      const density = dense ? 0.52 + stand * 0.27 : 0.13 + stand * 0.36;
      for (let i = 0; i < divisions * divisions; i++) {
        const salt = i * 197;
        if (random(37 + salt) > density) continue;
        const x = centerX - cellSize / 2 + spacing * (i % divisions + 0.13 + 0.74 * random(67 + salt));
        const z = centerZ - cellSize / 2 + spacing * (Math.floor(i / divisions) + 0.13 + 0.74 * random(83 + salt));
        const treeHeight = (dense ? 8.4 : 6.5) + 9.0 * random(101 + salt);
        const radius = treeHeight * (0.25 + random(109 + salt) * 0.21);
        const bank = riverSectionAt(countryside.river, z);
        if (bank && Math.max(bank.west - x, x - bank.east) < radius + 1) continue;
        if (!hasClearance(x, z, radius)) continue;
        trees.push({ x, z, radius, elevation: groundAt(x, z), height: treeHeight,
          yaw: random(59 + salt) * Math.PI * 2, color: 0.6 * stand + 0.4 * random(131 + salt) });
      }
    }
  }

  const { river } = countryside;
  const first = river[0];
  const last = river.at(-1);
  if (!first || !last) return { trees, reeds, shrubs, floor };

  // Reedbeds hug the water. Shrubs occupy higher ground in broken groups with open gaps between them.
  for (let station = 0; first.z + 7 * station < last.z; station++) {
    for (const side of [-1, 1]) {
      const random = (salt: number) => landscapeRandom(seed ^ salt, side, station);
      const z = first.z + 7 * (station + random(211));
      const bank = riverSectionAt(river, z);
      if (!bank) continue;
      const edge = side < 0 ? bank.west : bank.east;
      const reach = landscapeNoise(seed ^ 0xde9b89, edge, z, 150);
      if (reach < 0.30) continue;

      const x = edge + side * (4 + 9 * random(223));
      const elevation = groundAt(x, z);
      const radius = 1.6 + 1.7 * random(229);
      if (elevation > bank.stage - 2 && elevation < bank.stage + 5 && hasClearance(x, z, radius)) {
        reeds.push({ x, z, radius, elevation, height: 0.9 + 1.5 * random(233),
          yaw: random(239) * Math.PI * 2, color: random(241) });
      }

      if (reach < 0.47 || random(251) > 0.65) continue;
      const scrubX = edge + side * (13 + 35 * random(257));
      const scrubElevation = groundAt(scrubX, z);
      const scrubRadius = 2.3 + 3.4 * random(263);
      if (scrubElevation >= bank.stage - 0.5 && scrubElevation < bank.stage + 13 && hasClearance(scrubX, z, scrubRadius)) {
        shrubs.push({ x: scrubX, z, radius: scrubRadius, elevation: scrubElevation, height: 2.6 + 3.3 * random(269),
          yaw: random(271) * Math.PI * 2, color: reach });
      }
    }
  }
  return { trees, reeds, shrubs, floor };
}
