import { sceneryScale } from '../sceneryScale';
import { isWideMap } from '@shared/data/mapSizes';
import { isUrbanRiverPoint } from '@shared/maps/urban/urbanRiver';
import type { UrbanStreetscape } from '@shared/maps/urban/urbanStreetscapes';
import { urbanRampLength } from '@shared/simulation/BridgeTravelElevation';
import type { GameMap, Road } from '../../../data/types';
import { landscapeRandom } from '../countryside/landscape';
import type { TerrainSampler } from '../countryside/types';
import { projectJunction, streetPoint, streetSections, type StreetSection } from './urbanStreetGeometry';

type ParkingStyle = Pick<UrbanStreetscape, 'carStyle' | 'driveSide' | 'carColors' | 'parking'>;
type Point = Road['points'][number];

export interface ParkedCar extends Point {
  roadId: string;
  elevation: number;
  yaw: number;
  pitch: number;
  length: number;
  width: number;
  height: number;
  color: number;
  style: UrbanStreetscape['carStyle'];
}

const dimensions: Record<ParkedCar['style'], { length: number; width: number; height: number }> = {
  compact: { length: 3.76, width: 1.68, height: 1.44 },
  saloon: { length: 4.48, width: 1.78, height: 1.44 },
  utility: { length: 4.68, width: 1.88, height: 1.78 },
};
const neutralColors = [0xb6b8b6, 0x7d8590, 0x686867];
const curbGap = 0.24;
const clearTravelWidth = 5.6;
const lotCellSize = 34;
const parkingCellSize = 6;

function claimParkingSpace() {
  const cells = new Map<string, (Point & { radius: number })[]>();
  return (point: Point, length: number, width: number): boolean => {
    // A circumscribed footprint also covers near-parallel lanes at irregular junctions.
    const radius = Math.hypot(length, width) / 2 + 0.065;
    const column = Math.floor(point.x / parkingCellSize);
    const row = Math.floor(point.z / parkingCellSize);
    for (let z = row - 1; z <= row + 1; z++) for (let x = column - 1; x <= column + 1; x++) {
      if (cells.get(`${x},${z}`)?.some(car => (car.x - point.x) ** 2 + (car.z - point.z) ** 2 < (car.radius + radius) ** 2)) return false;
    }
    const key = `${column},${row}`;
    const existing = cells.get(key);
    const space = { ...point, radius };
    if (existing) existing.push(space);
    else cells.set(key, [space]);
    return true;
  };
}

function occupiedLots(buildings: readonly Point[]) {
  const lots = new Map<string, Point[]>();
  for (const building of buildings) {
    const key = `${Math.floor(building.x / lotCellSize)},${Math.floor(building.z / lotCellSize)}`;
    const group = lots.get(key);
    if (group) group.push(building);
    else lots.set(key, [building]);
  }
  return (point: Point) => {
    const column = Math.floor(point.x / lotCellSize);
    const row = Math.floor(point.z / lotCellSize);
    for (let z = row - 1; z <= row + 1; z++) for (let x = column - 1; x <= column + 1; x++) {
      if (lots.get(`${x},${z}`)?.some(lot => (lot.x - point.x) ** 2 + (lot.z - point.z) ** 2 < 31 ** 2)) return true;
    }
    return false;
  };
}

function sampleCurb(parts: readonly StreetSection[], station: number, across: number): Point | undefined {
  const part = parts.find(section => station >= section.start && station <= section.end);
  return part && streetPoint(part, station, across);
}

export function planUrbanParking(map: GameMap, style: ParkingStyle, groundAt: TerrainSampler): ParkedCar[] {
  const result: ParkedCar[] = [];
  const inhabited = occupiedLots(map.buildings);
  const claim = claimParkingSpace();
  const colorPalette = [...style.carColors, ...neutralColors];
  const roadLines = new Map(map.roads.filter(road => road.id).map(road => [road.id!, { road, parts: streetSections(road) }]));
  const river = map.urban?.river;
  const density = style.parking ?? 0.48;
  if (density <= 0) return result;

  for (const [roadId, { road, parts }] of roadLines) {
    if (road.type !== 'town' && road.type !== 'highway') continue;
    const length = parts.at(-1)?.end ?? 0;
    const startsOnRight = landscapeRandom(map.seed ^ 0xe3e9, Math.round(parts[0]?.a.x ?? 0), Math.round(parts[0]?.a.z ?? 0)) < 0.5;
    const reserved = map.intersections.flatMap(junction => {
      if (!junction.roadIds.includes(roadId)) return [];
      const current = projectJunction(junction, parts);
      if (!current) return [];
      let clearance = 3;
      for (const otherId of junction.roadIds) {
        if (otherId === roadId) continue;
        const other = roadLines.get(otherId);
        const crossing = other && projectJunction(junction, other.parts);
        if (!other || !crossing) continue;
        const { dx, dz } = current.part;
        const sine = Math.abs(dx * crossing.part.dz - dz * crossing.part.dx);
        const cosine = Math.abs(dx * crossing.part.dx + dz * crossing.part.dz);
        const projected = (other.road.width / 2 + road.width / 2 * cosine) / Math.max(sine, 0.3);
        clearance = Math.max(clearance, Math.min(20, projected));
      }
      return [{ station: current.station, clearance: clearance + 4.2 }];
    });
    const usual = dimensions[style.carStyle];
    if (road.width < clearTravelWidth + usual.width + curbGap) continue;
    const maximumSides = road.width >= clearTravelWidth + 2 * (usual.width + curbGap) ? 2 : 1;

    // Curb spaces are spaced on the full road, so small interpolation segments do not reset the parking rhythm.
    for (const side of (maximumSides === 2 ? [-1, 1] : [startsOnRight ? 1 : -1])) {
      const spacing = isWideMap(map.size) ? 16 * sceneryScale(map) : 9.2;
      for (let slot = side === 1 ? 10.5 : 12.5; slot < length - 8; slot += spacing) {
        const nominal = sampleCurb(parts, slot, 0.5);
        if (!nominal) continue;
        // Stagger neighbors within their own curb slots, keeping enough room between longer cars.
        const stagger = 1.9 * (landscapeRandom(map.seed ^ 0x1b74,
          Math.floor(nominal.x * 4), Math.floor(nominal.z * 4) + side) - 0.5);
        const station = slot + stagger;
        const origin = sampleCurb(parts, station, 0.5);
        if (!origin) continue;
        const random = landscapeRandom(map.seed ^ 0x2de2, Math.floor(origin.x * 4) + side, Math.floor(origin.z * 4));
        if (random >= density || !inhabited(origin)) continue;
        const carStyle = random < density * 0.19 ? 'compact' : style.carStyle;
        const car = dimensions[carStyle];
        if (reserved.some(slot => Math.abs(slot.station - station) < slot.clearance + car.length / 2)) continue;
        const curb = 0.5 + side * (0.5 - (car.width / 2 + curbGap) / road.width);
        const center = sampleCurb(parts, station, curb);
        const first = sampleCurb(parts, station - car.length / 2, curb);
        const last = sampleCurb(parts, station + car.length / 2, curb);
        if (!center || !first || !last) continue;
        if (Math.hypot(center.x - (first.x + last.x) / 2, center.z - (first.z + last.z) / 2) > 0.16) continue;
        const facesAlongRoad = side === (style.driveSide === 'right' ? 1 : -1);
        const [back, front] = facesAlongRoad ? [first, last] : [last, first];
        const yaw = Math.atan2(front.x - back.x, front.z - back.z);
        const dx = Math.sin(yaw);
        const dz = Math.cos(yaw);
        const corners = [first, last].flatMap(point => [-car.width / 2, car.width / 2].map(offset => ({
          x: point.x + dz * offset, z: point.z - dx * offset,
        })));
        if (corners.some(point => Math.abs(point.x) > map.width / 2 - 0.25
          || Math.abs(point.z) > map.height / 2 - 0.25 || (river && isUrbanRiverPoint(river, point.x, point.z)))) continue;
        if (map.bridges.some(bridge => {
          const bx = Math.cos(bridge.angle);
          const bz = Math.sin(bridge.angle);
          return corners.some(point => {
            const x = point.x - bridge.x;
            const z = point.z - bridge.z;
            return Math.abs(x * bx + z * bz) < bridge.length / 2 + urbanRampLength
              && Math.abs(z * bx - x * bz) < bridge.width / 2 + 0.65;
          });
        })) continue;
        const frontY = groundAt(front.x, front.z);
        const backY = groundAt(back.x, back.z);
        const elevation = groundAt(center.x, center.z);
        if (Math.abs(frontY - backY) > car.length * 0.16 || Math.abs((frontY + backY) / 2 - elevation) > 0.12) continue;
        if (!claim(center, car.length, car.width)) continue;
        const colorIndex = Math.floor(landscapeRandom(map.seed ^ 0xb901, Math.floor(center.x), Math.floor(center.z)) * colorPalette.length);
        result.push({
          ...center, ...car, roadId, style: carStyle, yaw, color: colorPalette[colorIndex]!,
          elevation: (frontY + backY) / 2 + 0.045,
          pitch: -Math.atan2(frontY - backY, car.length),
        });
      }
    }
  }
  return result;
}
