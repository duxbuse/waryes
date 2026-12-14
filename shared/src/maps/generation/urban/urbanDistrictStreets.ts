import type { UrbanStreetPattern } from '@shared/maps/urban/urbanCityProfiles';
import type { Building, Intersection, Road, UrbanBlock } from '../../../data/types';
import type { UrbanParcel } from './urbanStreetPlan';
import type { UrbanPoint } from './urbanStreetShape';

type DistrictSurvey = {
  roads: Road[];
  intersections: Intersection[];
  parcels: UrbanParcel[];
  blocks: UrbanBlock[];
};

type Connection = { point: UrbanPoint; junction: Intersection }
  | { point: UrbanPoint; road: Road; segment: number };

type BlockCut = { front: UrbanBlock; back: UrbanBlock; distance: (point: UrbanPoint) => number; halfWidth: number };

function blockSide(block: UrbanBlock, id: string, distance: (point: UrbanPoint) => number): UrbanBlock | undefined {
  const outline = block.outline!;
  const side: UrbanPoint[] = [];
  let cuts = 0;
  let previous = outline.at(-1)!;
  let previousDistance = distance(previous);
  for (const point of outline) {
    const signed = distance(point);
    if ((signed >= 0) !== (previousDistance >= 0)) {
      const t = previousDistance / (previousDistance - signed);
      side.push({ x: previous.x + (point.x - previous.x) * t, z: previous.z + (point.z - previous.z) * t });
      cuts++;
    }
    if (signed >= 0) side.push(point);
    previous = point;
    previousDistance = signed;
  }
  if (cuts !== 2 || side.length < 3) return undefined;

  const area = side.reduce((sum, point, index) => {
    const next = side[(index + 1) % side.length]!;
    return sum + point.x * next.z - next.x * point.z;
  }, 0) / 2;
  const xs = side.map(point => point.x);
  const zs = side.map(point => point.z);
  const minX = Math.min(...xs), maxX = Math.max(...xs);
  const minZ = Math.min(...zs), maxZ = Math.max(...zs);
  if (area < 90 || Math.min(maxX - minX, maxZ - minZ) < 10) return undefined;
  return { ...block, id, outline: side, minX, maxX, minZ, maxZ };
}

function splitBlock(block: UrbanBlock, start: UrbanPoint, end: UrbanPoint, width: number): BlockCut | undefined {
  const dx = end.x - start.x, dz = end.z - start.z;
  const length = Math.hypot(dx, dz);
  if (length < 17) return undefined;
  const distance = (point: UrbanPoint) => ((point.z - start.z) * dx - (point.x - start.x) * dz) / length;
  const halfWidth = width / 2;
  const front = blockSide(block, block.id, point => distance(point) - halfWidth);
  const back = blockSide(block, `${block.id}-b`, point => -distance(point) - halfWidth);
  return front && back ? { front, back, distance, halfWidth } : undefined;
}

function streetConnection(a: Intersection, b: Intersection, roads: Map<string, Road>, fraction: number): Connection | undefined {
  const id = a.roadIds.find(candidate => b.roadIds.includes(candidate) && roads.has(candidate));
  if (!id) return undefined;
  const road = roads.get(id)!;
  const index = (point: UrbanPoint) => road.points.findIndex(other => point.x === other.x && point.z === other.z);
  const first = index(a), last = index(b);
  if (Math.min(first, last) < 0 || first === last) return undefined;
  const start = Math.min(first, last), end = Math.max(first, last);
  const distances = road.points.slice(start + 1, end + 1).map((point, i) => {
    const previous = road.points[start + i]!;
    return Math.hypot(point.x - previous.x, point.z - previous.z);
  });
  let remaining = distances.reduce((sum, length) => sum + length, 0) * (first < last ? fraction : 1 - fraction);
  for (const [segment, length] of distances.entries()) {
    if (remaining < length - 0.001) {
      const segmentIndex = start + segment;
      const p = road.points[segmentIndex]!, q = road.points[segmentIndex + 1]!;
      if (remaining < 0.001) return { point: { x: p.x, z: p.z }, road, segment: segmentIndex };
      const t = remaining / length;
      return { point: { x: p.x + (q.x - p.x) * t, z: p.z + (q.z - p.z) * t }, road, segment: segmentIndex };
    }
    remaining -= length;
  }
  return undefined;
}

function connect(survey: DistrictSurvey, connection: Connection, street: Road & { id: string }, end: 'start' | 'end'): void {
  if ('junction' in connection) {
    connection.junction.roadIds.push(street.id);
    return;
  }
  const { point, road, segment } = connection;
  const previous = road.points[segment]!;
  if (previous.x !== point.x || previous.z !== point.z) road.points.splice(segment + 1, 0, point);
  survey.intersections.push({ ...point, id: `${street.id}-${end}`, type: 'T', roadIds: [road.id!, street.id] });
}

function clearBuilding(building: Building, cut: BlockCut): Building[] {
  const angle = building.rotation ?? 0;
  const right = { x: Math.cos(angle), z: -Math.sin(angle) };
  const forward = { x: Math.sin(angle), z: Math.cos(angle) };
  const center = cut.distance(building);
  const along = cut.distance({ x: building.x + right.x, z: building.z + right.z }) - center;
  const across = cut.distance({ x: building.x + forward.x, z: building.z + forward.z }) - center;
  const edge = Math.abs(along) * building.width / 2 + Math.abs(across) * building.depth / 2 + cut.halfWidth + 0.5;
  if (center >= edge) return [building];
  if (center <= -edge) return [{ ...building, urbanBlockId: cut.back.id }];
  return [];
}

/** Link the inherited survey and its smaller streets with the same nodes used for unit routing. */
export function addUrbanDistrictStreets(survey: DistrictSurvey, buildings: Building[], profile: UrbanStreetPattern | undefined,
  riverRow: number | undefined, width: number): Building[] {
  if (!profile) return buildings;
  const layout = profile.pattern;
  if (layout !== 'lanes' && layout !== 'diagonal' && layout !== 'radial') return buildings;

  const columns = Math.max(...survey.parcels.map(parcel => parcel.lastColumn)) + 1;
  const rows = Math.max(...survey.parcels.map(parcel => parcel.lastRow)) + 1;
  const [u, v] = profile.center ?? [0, 0];
  const focalColumn = Math.max(1, Math.min(columns - 1, Math.round((u + 0.5) * columns)));
  const focalRow = Math.max(1, Math.min(rows - 1, Math.round((v + 0.5) * rows)));
  const direction = (profile.skew ?? 0) < 0 ? -1 : 1;
  const roads = new Map(survey.roads.map(road => [road.id!, road]));
  const junctions = new Map(survey.intersections.map(junction => [junction.id, junction]));
  const blockCuts = new Map<string, BlockCut>();
  const budget = width <= 300 ? 2 : width <= 1200 ? (layout === 'lanes' ? 10 : 8) : 15;
  const kind = layout === 'lanes' ? 'lane' : layout === 'radial' ? 'spoke' : 'diagonal';
  const parcelCenter = (parcel: UrbanParcel) => ({ x: parcel.column + 0.5 - focalColumn, z: parcel.row + 0.5 - focalRow });
  function priority(parcel: UrbanParcel): number {
    const { x, z } = parcelCenter(parcel);
    const distance = Math.hypot(x, z);
    if (layout === 'lanes') return distance + (parcel.block.neighborhood === 'old-town' ? -0.9 : 0);
    const alignment = layout === 'radial' ? Math.abs(Math.abs(x) - Math.abs(z)) : Math.abs(x - direction * z);
    return alignment * 3 + distance * 0.3;
  }

  const candidates = survey.parcels.filter(({ column, row, lastColumn, lastRow, block }) =>
    column > 0 && lastColumn < columns - 1 && row > 0 && lastRow < rows - 1 && column === lastColumn && row === lastRow
    && (riverRow === undefined || (row !== riverRow && row !== riverRow + 1)) && block.kind !== 'plaza' && block.kind !== 'park');
  for (const parcel of candidates.sort((a, b) => priority(a) - priority(b))) {
    if (blockCuts.size >= budget) break;
    const { column, row } = parcel;
    const line = riverRow !== undefined && row > riverRow ? row + 1 : row;
    const getJunction = (x: number, z: number) => junctions.get(`urban-crossing-${x}-${z}`);
    const nw = getJunction(column - 1, line - 1), ne = getJunction(column, line - 1);
    const sw = getJunction(column - 1, line), se = getJunction(column, line);
    if (!nw || !ne || !sw || !se) continue;

    const direct = (junction: Intersection): Connection => ({ point: { x: junction.x, z: junction.z }, junction });
    const block = survey.blocks.find(candidate => candidate.id === parcel.block.id)!;
    const streetWidth = layout === 'lanes' ? 5.4 : layout === 'radial' ? 11.2 : 9.6;
    const stagger = 0.37 + ((row + 2 * column) % 3) * 0.13;
    const laneEnds = (alongX: boolean) => alongX
      ? [streetConnection(nw, sw, roads, stagger), streetConnection(ne, se, roads, stagger)] as const
      : [streetConnection(nw, ne, roads, stagger), streetConnection(sw, se, roads, stagger)] as const;
    const alongX = (row + column) % 3 === 0;
    let start: Connection | undefined;
    let end: Connection | undefined;
    if (layout === 'lanes') {
      [start, end] = laneEnds(alongX);
    } else {
      const { x, z } = parcelCenter(parcel);
      const descends = layout === 'radial' ? x * z >= 0 : direction > 0;
      start = direct(descends ? nw : sw);
      end = direct(descends ? se : ne);
    }
    let cut = start && end && splitBlock(block, start.point, end.point, streetWidth);
    if (!cut && layout === 'lanes' && width <= 300) {
      // Small surveys may only have room for a lane in the other direction.
      [start, end] = laneEnds(!alongX);
      cut = start && end && splitBlock(block, start.point, end.point, streetWidth);
    }
    if (!start || !end || !cut) continue;
    const street = {
      id: `urban-${kind}-${column}-${row}`, points: [start.point, end.point], width: streetWidth,
      type: layout === 'radial' ? 'highway' : 'town',
    } satisfies Road;
    blockCuts.set(block.id, cut);
    connect(survey, start, street, 'start');
    connect(survey, end, street, 'end');
    survey.roads.push(street);
  }

  survey.blocks = survey.blocks.flatMap(block => {
    const cut = blockCuts.get(block.id);
    return cut ? [cut.front, cut.back] : [block];
  });
  return buildings.flatMap(building => {
    const cut = blockCuts.get(building.urbanBlockId!);
    return cut ? clearBuilding(building, cut) : [building];
  });
}
