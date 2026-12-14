import { sampleUrbanRiver } from '@shared/maps/urban/urbanRiver';
import type { UrbanCityProfile } from '@shared/maps/urban/urbanCityProfiles';
import type { Building, GameMap, Road, TerrainCell, UrbanBlock, UrbanRiver } from '../../../data/types';
import type { UrbanPoint } from './urbanStreetShape';

type Warp = (point: UrbanPoint) => UrbanPoint;

function smoothstep(value: number): number {
  const t = Math.max(0, Math.min(1, value));
  return t * t * (3 - 2 * t);
}

export function inlandUrbanStreets(width: number, height: number, city: UrbanCityProfile, phase: number,
  northStreet: number, southStreet: number): Warp | undefined {
  const terrainDividesSurvey = city.terrain === 'basin' || city.terrain === 'hills';
  if (city.layout === 'grid' && !terrainDividesSurvey) return undefined;
  return ({ x, z }) => {
    const u = x / width;
    const v = z / height;
    // The opposing staging wards retain their surveyed blocks beyond the first and last streets.
    if (z <= northStreet || z >= southStreet) return { x, z };
    const envelope = (1 - 4 * u * u) * Math.sin(Math.PI * (z - northStreet) / (southStreet - northStreet)) ** 2;
    let shiftX = 0;
    let shiftZ = 0;
    if (city.layout === 'avenues') {
      shiftX = width * v * 0.23;
      shiftZ = -height * u * 0.10;
    } else if (city.layout === 'organic') {
      const contour = Math.cos((v + 0.12) * Math.PI * 1.9 + phase * 0.2);
      shiftX = width * contour * 0.051;
      shiftZ = height * Math.sin(u * 5) * 0.028;
    }
    if (terrainDividesSurvey) {
      const rim = Math.hypot(u * 1.06, v * 0.96);
      const ridge = u + 0.17 + 0.044 * Math.cos(phase);
      // The slopes above the basin floor, or wards on opposite sides of the main ridge, use different bearings.
      const turn = city.terrain === 'basin' ? 0.25 * smoothstep((rim - 0.17) / 0.21)
        : 0.18 * Math.tanh((ridge - 0.19 * (v + 0.1)) * 8);
      shiftX -= width * v * turn;
      shiftZ += height * u * turn * 0.62;
    }
    return { x: x + shiftX * envelope, z: z + shiftZ * envelope };
  };
}

function urbanRelief(x: number, z: number, relief: number, phase: number, city?: UrbanCityProfile): number {
  const gentleGrade = 0.28 * (x + z);
  const contour = Math.sin(x * 2.4 + z * 2.8 + phase) * 0.28;
  const base = 3 + relief * (0.48 + gentleGrade + contour);
  if (!city) return base;
  if (city.terrain === 'basin') {
    const edge = Math.hypot(x * 1.06, z * 0.96);
    return base + relief * 3.5 * smoothstep((edge - 0.16) / 0.39);
  }
  const ridgeX = x + 0.17 + 0.044 * Math.cos(phase);
  const ridgeZ = z + 0.1 - 0.19 * ridgeX;
  const ridge = Math.exp(-((ridgeX * 4.2) ** 2 + (ridgeZ * 2.4) ** 2));
  if (city.terrain === 'hills') {
    const easternRise = Math.exp(-(((x - 0.27) * 5.5) ** 2 + ((z - 0.18) * 4.1) ** 2));
    return base + relief * (2.5 * ridge + 1.8 * easternRise);
  }
  const inlandHeight = Math.max(0, (city.relief ?? 1) - 0.86);
  return base + relief * inlandHeight * 3.3 * ridge;
}

function inOutline(point: UrbanPoint, outline: readonly UrbanPoint[]): boolean {
  let inside = false;
  for (let i = 0, j = outline.length - 1; i < outline.length; j = i++) {
    const a = outline[i]!;
    const b = outline[j]!;
    if ((a.z > point.z) !== (b.z > point.z) && point.x < (b.x - a.x) * (point.z - a.z) / (b.z - a.z) + a.x) {
      inside = !inside;
    }
  }
  return inside;
}

function footprint(building: Building) {
  const angle = building.rotation ?? 0;
  const sx = Math.cos(angle);
  const sz = -Math.sin(angle);
  const halfW = building.width / 2;
  const halfD = building.depth / 2;
  return {
    building, sx, sz, halfW, halfD,
    halfX: Math.abs(sx) * halfW + Math.abs(sz) * halfD,
    halfZ: Math.abs(sz) * halfW + Math.abs(sx) * halfD,
  };
}

type Footprint = ReturnType<typeof footprint>;

function overlaps(a: Footprint, b: Footprint): boolean {
  const dx = b.building.x - a.building.x;
  const dz = b.building.z - a.building.z;
  if (Math.abs(dx) >= a.halfX + b.halfX + 0.3 || Math.abs(dz) >= a.halfZ + b.halfZ + 0.3) return false;
  for (const [x, z] of [[a.sx, a.sz], [-a.sz, a.sx], [b.sx, b.sz], [-b.sz, b.sx]] as const) {
    const radius = (shape: Footprint) => shape.halfW * Math.abs(x * shape.sx + z * shape.sz)
      + shape.halfD * Math.abs(z * shape.sx - x * shape.sz);
    if (Math.abs(dx * x + dz * z) >= radius(a) + radius(b) + 0.3) return false;
  }
  return true;
}

export function shapeUrbanBuildings(lots: Building[], blocks: UrbanBlock[], warp: Warp): Building[] {
  const outlines = new Map(blocks.map(block => [block.id, block.outline!]));
  const placed = new Map<string, Footprint[]>();
  const buildings: Building[] = [];
  for (const lot of lots) {
    const id = lot.urbanBlockId!;
    const outline = outlines.get(id)!;
    const angle = lot.rotation ?? 0;
    const front = { x: lot.x + Math.sin(angle) * lot.depth / 2, z: lot.z + Math.cos(angle) * lot.depth / 2 };
    const sx = Math.cos(angle);
    const sz = -Math.sin(angle);
    const left = warp({ x: front.x - sx * 2, z: front.z - sz * 2 });
    const right = warp({ x: front.x + sx * 2, z: front.z + sz * 2 });
    const position = warp(front);
    const rotation = Math.atan2(left.z - right.z, right.x - left.x);
    const building = {
      ...lot, rotation,
      x: position.x - Math.sin(rotation) * lot.depth / 2,
      z: position.z - Math.cos(rotation) * lot.depth / 2,
    };
    const shape = footprint(building);
    const corners = [-1, 1].flatMap(side => [-1, 1].map(face => ({
      x: building.x + side * shape.sx * (shape.halfW + 0.4) - face * shape.sz * (shape.halfD + 0.4),
      z: building.z + side * shape.sz * (shape.halfW + 0.4) + face * shape.sx * (shape.halfD + 0.4),
    })));
    if (corners.some(corner => !inOutline(corner, outline))) continue;
    const neighbors = placed.get(id) ?? [];
    if (neighbors.some(other => overlaps(shape, other))) continue;
    neighbors.push(shape);
    placed.set(id, neighbors);
    buildings.push(building);
  }
  return buildings;
}

export function urbanTerrain(width: number, height: number, cellSize: number, relief: number, phase: number,
  roads: Road[], blocks: UrbanBlock[], buildings: Building[], river?: UrbanRiver,
  city?: UrbanCityProfile): Pick<GameMap, 'terrain' | 'baseElevation' | 'maxElevation'> {
  const columns = Math.ceil(width / cellSize);
  const rows = Math.ceil(height / cellSize);
  const halfW = width / 2;
  const halfH = height / 2;
  const levelQuay = Math.max(20, cellSize * 2.5);
  const valleyWidth = Math.max(25, cellSize * 3, height * 0.067);
  const riverBanks = river && Array.from({ length: columns }, (_, column) => sampleUrbanRiver(river, column * cellSize - halfW)!);
  const riverCellCenters = river && Array.from({ length: columns }, (_, column) => sampleUrbanRiver(river, (column + 0.5) * cellSize - halfW)!);
  let baseElevation = Infinity;
  let maxElevation = -Infinity;
  const terrain = Array.from({ length: rows }, (_, row) => Array.from({ length: columns }, (_, column): TerrainCell => {
    const x = column * cellSize - halfW;
    const z = row * cellSize - halfH;
    const originalElevation = urbanRelief(x / width, z / height, relief, phase, city);
    let elevation = originalElevation;
    let type: TerrainCell['type'] = 'field';
    if (river && riverBanks && riverCellCenters) {
      const { north, south } = riverBanks[column]!;
      const bankDistance = river.kind === 'coast' ? z - south : Math.max(north - z, z - south);
      const grade = smoothstep((bankDistance - levelQuay) / valleyWidth);
      elevation = bankDistance <= 0
        ? river.stage - 0.75 - 1.55 * Math.min(1, -bankDistance / Math.max(6, cellSize))
        : (river.stage + 1.2) * (1 - grade) + originalElevation * grade;
      const cellBanks = riverCellCenters[column]!;
      const centerZ = z + cellSize / 2;
      if (centerZ >= cellBanks.north && centerZ <= cellBanks.south) type = river.kind === 'coast' ? 'water' : 'river';
    }
    baseElevation = Math.min(baseElevation, elevation);
    maxElevation = Math.max(maxElevation, elevation);
    return { elevation, type, cover: 'none' };
  }));

  function fill(minX: number, maxX: number, minZ: number, maxZ: number, stamp: (x: number, z: number, cell: TerrainCell, row: number, col: number) => void) {
    const firstColumn = Math.max(0, Math.ceil((minX + halfW) / cellSize - 0.5));
    const lastColumn = Math.min(columns - 1, Math.floor((maxX + halfW) / cellSize - 0.5));
    const firstRow = Math.max(0, Math.ceil((minZ + halfH) / cellSize - 0.5));
    const lastRow = Math.min(rows - 1, Math.floor((maxZ + halfH) / cellSize - 0.5));
    for (let row = firstRow; row <= lastRow; row++) for (let col = firstColumn; col <= lastColumn; col++) {
      const cell = terrain[row]![col]!;
      if (cell.type !== 'river' && cell.type !== 'water') stamp((col + 0.5) * cellSize - halfW, (row + 0.5) * cellSize - halfH, cell, row, col);
    }
  }

  for (const block of blocks) {
    if (block.kind !== 'park') continue;
    fill(block.minX, block.maxX, block.minZ, block.maxZ, (x, z, cell, row, col) => {
      if (Math.cos(col * 0.61) + Math.sin(row * 0.49) >= 0.55 || !inOutline({ x, z }, block.outline!)) return;
      cell.type = 'forest';
      cell.cover = 'light';
    });
  }

  for (const road of roads) {
    const radius = road.width / 2 + Math.max(0, cellSize - 8) * 0.4;
    for (let i = 1; i < road.points.length; i++) {
      const a = road.points[i - 1]!;
      const b = road.points[i]!;
      const dx = b.x - a.x;
      const dz = b.z - a.z;
      const length = dx * dx + dz * dz || 1;
      fill(Math.min(a.x, b.x) - radius, Math.max(a.x, b.x) + radius, Math.min(a.z, b.z) - radius,
        Math.max(a.z, b.z) + radius, (x, z, cell) => {
          const t = Math.max(0, Math.min(1, ((x - a.x) * dx + (z - a.z) * dz) / length));
          if ((x - a.x - dx * t) ** 2 + (z - a.z - dz * t) ** 2 > radius * radius) return;
          cell.type = 'road';
          cell.cover = 'none';
        });
    }
  }

  for (const building of buildings) {
    const { sx, sz, halfX, halfZ, halfW, halfD } = footprint(building);
    fill(building.x - halfX, building.x + halfX, building.z - halfZ, building.z + halfZ, (x, z, cell) => {
      const dx = x - building.x;
      const dz = z - building.z;
      if (Math.abs(dx * sx + dz * sz) > halfW || Math.abs(dz * sx - dx * sz) > halfD) return;
      cell.type = 'building';
      cell.cover = 'full';
    });
  }
  return { terrain, baseElevation, maxElevation };
}
