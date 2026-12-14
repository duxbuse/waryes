import type { CountrysideRoad, WorldPoint } from './types';

export interface RoadPort {
  roadId: string;
  end: 'start' | 'end';
  distance: number;
  left: WorldPoint;
  right: WorldPoint;
}

interface ArmSegment {
  start: WorldPoint;
  dx: number;
  dz: number;
  from: number;
  to: number;
}

interface RoadArm {
  roadId: string;
  end: RoadPort['end'];
  type: CountrysideRoad['type'];
  width: number;
  angle: number;
  limit: number;
  segments: ArmSegment[];
}

interface RoadJunction {
  ports: RoadPort[];
  boundary: WorldPoint[];
}

const fullTurn = Math.PI * 2;
const clamp = (value: number, max: number) => Math.max(0, Math.min(value, max));
const cross = (ax: number, az: number, bx: number, bz: number) => ax * bz - az * bx;
const positiveAngle = (angle: number) => ((angle % fullTurn) + fullTurn) % fullTurn;
const signedAngle = (angle: number) => positiveAngle(angle + Math.PI) - Math.PI;
const bearing = (origin: WorldPoint, point: WorldPoint) => Math.atan2(point.z - origin.z, point.x - origin.x);
const distance = (a: WorldPoint, b: WorldPoint) => Math.hypot(a.x - b.x, a.z - b.z);

function describeArm(road: CountrysideRoad, end: RoadPort['end']): RoadArm | null {
  const points = end === 'start' ? road.points : [...road.points].reverse();
  const segments: ArmSegment[] = [];
  let length = 0;
  for (const [index, start] of points.slice(0, -1).entries()) {
    const next = points[index + 1]!;
    const run = distance(start, next);
    if (run < 1e-6) continue;
    const dx = (next.x - start.x) / run;
    const dz = (next.z - start.z) / run;
    segments.push({ start, dx, dz, from: length, to: length + run });
    length += run;
  }
  if (length < 1 || !(road.width > 0)) return null;
  const { dx, dz } = segments[0]!;
  const limit = Math.min(100, length * 0.44);
  return { roadId: road.id, end, type: road.type, width: road.width, angle: Math.atan2(dz, dx), limit, segments };
}

function samplePort(arm: RoadArm, trim: number, center: WorldPoint) {
  const segment = arm.segments.find(({ to }) => to >= trim) ?? arm.segments.at(-1)!;
  const along = trim - segment.from;
  const { dx, dz, start } = segment;
  const point = { x: start.x + dx * along, z: start.z + dz * along };
  const half = arm.width / 2;
  const left = { x: point.x + dz * half, z: point.z - dx * half };
  const right = { x: point.x - dz * half, z: point.z + dx * half };
  const angle = bearing(center, point);
  return {
    roadId: arm.roadId, end: arm.end, distance: trim, width: arm.width, dx, dz, left, right, angle,
    leftAngle: angle + signedAngle(bearing(center, left) - angle),
    rightAngle: angle + signedAngle(bearing(center, right) - angle),
  };
}

type SampledPort = ReturnType<typeof samplePort>;

function insideCorner(previous: SampledPort, next: SampledPort, origin: WorldPoint, gap: number) {
  const a = previous.right;
  const b = next.left;
  const divisor = cross(previous.dx, previous.dz, next.dx, next.dz);
  if (Math.abs(divisor) < 1e-4) return null;
  const dx = b.x - a.x;
  const dz = b.z - a.z;
  const t = cross(dx, dz, next.dx, next.dz) / divisor;
  const u = cross(dx, dz, previous.dx, previous.dz) / divisor;
  const allowance = 2 * Math.max(previous.width, next.width);
  if (t > 0 || u > 0 || t < -previous.distance - allowance || u < -next.distance - allowance) return null;
  const corner = { x: a.x + previous.dx * t, z: a.z + previous.dz * t };
  const angle = positiveAngle(bearing(origin, corner) - previous.rightAngle);
  if (angle <= 1e-6 || angle >= gap - 1e-6 || distance(corner, a) < 0.01 || distance(corner, b) < 0.01) return null;
  return corner;
}

function createBoundary(origin: WorldPoint, ports: SampledPort[]): WorldPoint[] | null {
  const boundary = [];
  for (const [index, port] of ports.entries()) {
    const next = ports[(index + 1) % ports.length]!;
    const gap = next.leftAngle + (index === ports.length - 1 ? fullTurn : 0) - port.rightAngle;
    if (port.leftAngle >= port.angle || port.rightAngle <= port.angle || gap <= 1e-5) return null;
    boundary.push(port.left, port.right);
    const corner = insideCorner(port, next, origin, gap);
    const cornerAngle = corner ? positiveAngle(bearing(origin, corner) - port.rightAngle) : 0;
    if (corner && Math.max(cornerAngle, gap - cornerAngle) < Math.PI) {
      boundary.push(corner);
    } else if (gap >= Math.PI) {
      // Round the outside of a strongly bent road when the side rays cannot meet near the join.
      const count = Math.ceil(gap / (0.65 * Math.PI));
      const radius = Math.min(port.width, next.width) / 2;
      for (let step = 1; step < count; step++) {
        const angle = port.rightAngle + gap * step / count;
        boundary.push({ x: origin.x + radius * Math.cos(angle), z: origin.z + radius * Math.sin(angle) });
      }
    }
  }
  return boundary;
}

function createJunction(origin: WorldPoint, arms: RoadArm[]): RoadJunction | null {
  arms.sort((a, b) => a.angle - b.angle);
  const trims = arms.map(arm => clamp(arm.width / 2 + 2, arm.limit));
  for (const [index, arm] of arms.entries()) {
    const nextIndex = (index + 1) % arms.length;
    const next = arms[nextIndex]!;
    const gap = next.angle + (nextIndex === 0 ? fullTurn : 0) - arm.angle;
    if (gap >= Math.PI) continue;
    // End both narrow branches beyond the intersection of their inner road edges.
    const setback = Math.max(arm.width, next.width) / 2 / Math.tan(gap / 2) + 2;
    trims[index] = clamp(Math.max(trims[index]!, setback), arm.limit);
    trims[nextIndex] = clamp(Math.max(trims[nextIndex]!, setback), next.limit);
  }

  for (let attempt = 0; attempt < 8; attempt++) {
    const ports = arms.map((arm, index) => samplePort(arm, trims[index]!, origin)).sort((a, b) => a.angle - b.angle);
    const boundary = createBoundary(origin, ports);
    if (boundary) {
      return { ports: ports.map(({ roadId, end, distance, left, right }) => ({ roadId, end, distance, left, right })), boundary };
    }
    for (const [index, arm] of arms.entries()) {
      trims[index] = clamp(trims[index]! * 1.2 + 1, arm.limit);
    }
  }
  return null;
}

function joinTrackEnds(origin: WorldPoint, [a, b]: [RoadArm, RoadArm]): RoadJunction | null {
  if (a.type !== 'farm-track' || b.type !== 'farm-track') return null;
  const turn = Math.abs(signedAngle(a.angle - b.angle));
  if (turn < Math.PI - Math.PI / 18) return null;
  const dx = a.segments[0]!.dx - b.segments[0]!.dx;
  const dz = a.segments[0]!.dz - b.segments[0]!.dz;
  const scale = Math.min(a.width, b.width) / (2 * Math.hypot(dx, dz));
  const left = { x: origin.x + dz * scale, z: origin.z - dx * scale };
  const right = { x: origin.x - dz * scale, z: origin.z + dx * scale };
  return {
    ports: [
      { roadId: a.roadId, end: a.end, distance: 0, left, right },
      { roadId: b.roadId, end: b.end, distance: 0, left: right, right: left },
    ],
    boundary: [],
  };
}

export function createRoadJunctions(roads: CountrysideRoad[]): RoadJunction[] {
  const nodes = new Map<string, { origin: WorldPoint; arms: RoadArm[] }>();
  for (const road of roads) {
    if (road.points.length < 2) continue;
    for (const [end, point] of [['start', road.points[0]!], ['end', road.points.at(-1)!]] as const) {
      const arm = describeArm(road, end);
      if (!arm) continue;
      const key = `${point.x},${point.z}`;
      if (!nodes.has(key)) nodes.set(key, { origin: point, arms: [] });
      nodes.get(key)!.arms.push(arm);
    }
  }

  const junctions = [];
  for (const { origin, arms } of nodes.values()) {
    if (arms.length < 2) continue;
    const welded = arms.length === 2 ? joinTrackEnds(origin, [arms[0]!, arms[1]!]) : null;
    const junction = welded ?? createJunction(origin, arms);
    if (junction) junctions.push(junction);
  }
  return junctions;
}
