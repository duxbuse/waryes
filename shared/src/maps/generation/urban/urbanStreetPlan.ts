import type { Intersection, Road, UrbanBlock } from '../../../data/types';
import type { DeterministicRNG } from '../../../utils/DeterministicRNG';
import { sampleUrbanRiver } from '@shared/maps/urban/urbanRiver';
import type { UrbanStreetPattern } from '@shared/maps/urban/urbanCityProfiles';
import { urbanBridgeSpan, type planUrbanRiver } from './urbanRiverPlan';
import { trimParcelLoops, urbanStreetEdges, type UrbanPoint } from './urbanStreetShape';

export type UrbanAxis = 'x' | 'z';
export type UrbanStreet = { at: number; road: Road & { id: string } };
export type UrbanParcel = { column: number; row: number; lastColumn: number; lastRow: number; block: UrbanBlock };
type Warp = (point: UrbanPoint) => UrbanPoint;
type RiverPlan = ReturnType<typeof planUrbanRiver>;
type Section = { road: Road & { id: string }; first: number; last: number };
type ShapedStreet = { marks: number[]; left: UrbanPoint[]; right: UrbanPoint[]; sections: Section[] };

function removeLocalLinks(rows: UrbanParcel[][], xStreets: UrbanStreet[], zStreets: UrbanStreet[],
  riverPlan: RiverPlan | undefined, random: DeterministicRNG, share: number | undefined) {
  const cutsX = xStreets.map(() => new Set<number>());
  const cutsZ = zStreets.map(() => new Set<number>());
  const absorbed = new Set<UrbanParcel>();
  const joined = new Set<UrbanParcel>();
  const candidates: { a: UrbanParcel; b: UrbanParcel; cut: Set<number>; slot: number; priority: number }[] = [];

  function propose(a: UrbanParcel, b: UrbanParcel, street: UrbanStreet, cut: Set<number>, slot: number): void {
    if (street.road.type === 'highway' || a.block.kind === 'plaza' || b.block.kind === 'plaza') return;
    const sameDistrict = a.block.neighborhood === b.block.neighborhood;
    const residentialStreet = a.block.neighborhood === 'garden' || a.block.neighborhood === 'old-town';
    const priority = Number(sameDistrict) + Number(residentialStreet) * 0.35 + random.next();
    candidates.push({ a, b, cut, slot, priority });
  }

  for (const [row, parcels] of rows.entries()) {
    for (const [column, parcel] of parcels.entries()) {
      if (column < xStreets.length) {
        const street = xStreets[column]!;
        const bridgeApproach = riverPlan && (row === riverPlan.row || row === riverPlan.row + 1) && riverPlan.bridges.has(street);
        if (!bridgeApproach) propose(parcel, parcels[column + 1]!, street, cutsX[column]!, row);
      }
      if (row < zStreets.length) propose(parcel, rows[row + 1]![column]!, zStreets[row]!, cutsZ[row]!, column);
    }
  }

  const wanted = Math.min(share === undefined ? 23 : 36, Math.max(1, Math.floor(rows.length * rows[0]!.length * (share ?? 0.10))));
  for (const { a, b, cut, slot } of candidates.sort((a, b) => b.priority - a.priority)) {
    if (absorbed.size >= wanted) break;
    if (joined.has(a) || joined.has(b) || cut.has(slot - 1) || cut.has(slot + 1)) continue;
    joined.add(a).add(b);
    absorbed.add(b);
    cut.add(slot);
    a.lastColumn = b.column;
    a.lastRow = b.row;
    a.block.maxX = b.block.maxX;
    a.block.maxZ = b.block.maxZ;
    if (b.block.kind === 'park' && a.block.neighborhood === 'garden') a.block.kind = 'park';
  }

  return { cutsX, cutsZ, parcels: rows.flat().filter(parcel => !absorbed.has(parcel)) };
}

function shapeStreet(street: UrbanStreet, axis: UrbanAxis, stops: number[], cut: Set<number>, warp: Warp,
  sampleLength: number): ShapedStreet {
  const points: UrbanPoint[] = [];
  const marks: number[] = [];
  const worldPoint = (station: number) => warp(axis === 'x' ? { x: street.at, z: station } : { x: station, z: street.at });
  for (const [i, start] of stops.entries()) {
    marks.push(points.length);
    points.push(worldPoint(start));
    const end = stops[i + 1];
    if (end === undefined) continue;
    const samples = Math.max(2, Math.ceil((end - start) / sampleLength));
    for (let j = 1; j < samples; j++) points.push(worldPoint(start + (end - start) * j / samples));
  }

  const sections: Section[] = [];
  let first = 0;
  for (let last = 0; last < stops.length; last++) {
    if (last !== stops.length - 1 && !cut.has(last)) continue;
    if (last > first) {
      const id = cut.size ? `${street.road.id}-link-${sections.length + 1}` : street.road.id;
      sections.push({ first, last, road: { ...street.road, id, points: points.slice(marks[first]!, marks[last]! + 1) } });
    }
    first = last + 1;
  }
  return { marks, sections, ...urbanStreetEdges(points, street.road.width) };
}

function intersectCorner(last: UrbanPoint[], next: UrbanPoint[]): UrbanPoint {
  const start = last.at(-2)!;
  const end = last.at(-1)!;
  const pivot = next[0]!;
  const far = next[1]!;
  const dx = end.x - start.x;
  const dz = end.z - start.z;
  const ex = far.x - pivot.x;
  const ez = far.z - pivot.z;
  const cross = dx * ez - dz * ex;
  if (Math.abs(cross) < 0.001) return end;
  const t = ((pivot.x - start.x) * ez - (pivot.z - start.z) * ex) / cross;
  return { x: start.x + dx * t, z: start.z + dz * t };
}

function shapedBlock(parcel: UrbanParcel, xRoads: ShapedStreet[], zRoads: ShapedStreet[],
  boundaryWarp?: Warp, sampleLength = 19, trimLoops = false): UrbanBlock {
  const { column, lastColumn, row, lastRow, block } = parcel;
  const trace = (road: ShapedStreet | undefined, side: 'left' | 'right', from: number, to: number, edge: [UrbanPoint, UrbanPoint]) => {
    if (road) return road[side].slice(road.marks[from]!, road.marks[to]! + 1);
    if (!boundaryWarp) return edge;
    const [a, b] = edge;
    const samples = Math.max(2, Math.ceil(Math.hypot(b.x - a.x, b.z - a.z) / sampleLength));
    return Array.from({ length: samples + 1 }, (_, i) => boundaryWarp({
      x: a.x + (b.x - a.x) * i / samples,
      z: a.z + (b.z - a.z) * i / samples,
    }));
  };
  const west = xRoads[column - 1];
  const east = xRoads[lastColumn];
  const north = zRoads[row - 1];
  const south = zRoads[lastRow];
  const nw = { x: block.minX, z: block.minZ };
  const ne = { x: block.maxX, z: block.minZ };
  const se = { x: block.maxX, z: block.maxZ };
  const sw = { x: block.minX, z: block.maxZ };
  const paths = [
    trace(north, 'left', column, lastColumn + 1, [nw, ne]),
    trace(east, 'left', row, lastRow + 1, [ne, se]),
    trace(south, 'right', column, lastColumn + 1, [sw, se]).reverse(),
    trace(west, 'right', row, lastRow + 1, [nw, sw]).reverse(),
  ];
  const curb = paths.flatMap((path, index) => [intersectCorner(paths[(index + 3) % 4]!, path), ...path.slice(1, -1)]);
  const outline = trimLoops ? trimParcelLoops(curb) : curb;
  const xs = outline.map(point => point.x);
  const zs = outline.map(point => point.z);
  return { ...block, outline, minX: Math.min(...xs), maxX: Math.max(...xs), minZ: Math.min(...zs), maxZ: Math.max(...zs) };
}

export function shapeUrbanPlan(width: number, height: number, cellSize: number, rows: UrbanParcel[][], xStreets: UrbanStreet[],
  zStreets: UrbanStreet[], riverPlan: RiverPlan | undefined, random: DeterministicRNG, dryWarp?: Warp, profile?: UrbanStreetPattern) {
  const { row: riverRow, river, quays } = riverPlan ?? { row: zStreets.length, river: undefined, quays: [] };
  const warp = riverPlan?.warp ?? dryWarp ?? (point => point);
  const { cutsX, cutsZ, parcels } = removeLocalLinks(rows, xStreets, zStreets, riverPlan, random, profile?.links);
  const zRoutes = [...zStreets.slice(0, riverRow), ...quays, ...zStreets.slice(riverRow + 1)];
  const routeRow = (row: number) => row <= riverRow ? row : row + 1;
  const xStops = [-width / 2, ...xStreets.map(street => street.at), width / 2];
  const zStops = [-height / 2, ...zRoutes.map(street => street.at), height / 2];
  const sampleLength = width > 1200 ? 94 : 19;
  const xRoads = xStreets.map((street, i) => {
    const cuts = new Set([...cutsX[i]!].map(routeRow));
    if (riverPlan && !riverPlan.bridges.has(street)) cuts.add(riverRow + 1);
    return shapeStreet(street, 'x', zStops, cuts, warp, sampleLength);
  });
  const quayStations = new Set(quays);
  const zRoads = zRoutes.map((street, i) => quayStations.has(street)
    ? shapeStreet(street, 'z', xStops, new Set<number>(), warp, Math.max(6, cellSize / 2))
    : shapeStreet(street, 'z', xStops, cutsZ[i > riverRow ? i - 1 : i]!, warp, sampleLength));
  const roads = [...xRoads, ...zRoads].flatMap(street => street.sections.map(section => section.road));
  const intersections: Intersection[] = [];
  for (const [column, xRoad] of xRoads.entries()) {
    for (const [row, zRoad] of zRoads.entries()) {
      const xSection = xRoad.sections.find(section => row + 1 >= section.first && row + 1 <= section.last);
      const zSection = zRoad.sections.find(section => column + 1 >= section.first && column + 1 <= section.last);
      if (!xSection || !zSection) continue;
      const xEnd = row + 1 === xSection.first || row + 1 === xSection.last;
      const zEnd = column + 1 === zSection.first || column + 1 === zSection.last;
      intersections.push({
        id: `urban-crossing-${column}-${row}`, type: xEnd && zEnd ? 'merge' : xEnd || zEnd ? 'T' : 'cross',
        ...warp({ x: xStreets[column]!.at, z: zRoutes[row]!.at }), roadIds: [xSection.road.id, zSection.road.id],
      });
    }
  }
  const bridges = Array.from(riverPlan?.bridges ?? [], street => {
    const { north, south } = sampleUrbanRiver(river!, street.at)!;
    const bridge = urbanBridgeSpan(street, (south - north) / 2, (north + south) / 2, cellSize);
    const section = xRoads[xStreets.indexOf(street)]!.sections.find(({ first, last }) => first <= riverRow + 1 && last >= riverRow + 2)!;
    bridge.roadId = section.road.id;
    for (const edge of [-1, 1]) {
      const z = bridge.z + edge * bridge.length / 2;
      const after = section.road.points.findIndex(point => point.z >= z);
      if (section.road.points[after]?.z !== z) section.road.points.splice(after === -1 ? section.road.points.length : after, 0, { x: bridge.x, z });
    }
    return bridge;
  });
  const blocks = parcels.map(parcel => shapedBlock({ ...parcel, row: routeRow(parcel.row), lastRow: routeRow(parcel.lastRow) },
    xRoads, zRoads, dryWarp, Math.max(6, cellSize / 2), profile !== undefined || riverPlan !== undefined));
  return { warp, roads, intersections, parcels, blocks, bridges };
}
