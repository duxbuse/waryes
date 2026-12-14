import type { Intersection, Road, RoadType } from '../../data/types';

type Point = Road['points'][number];
export interface Junction extends Point {
  roads: Set<Road>;
  type: RoadType;
  radius: number;
}

const priority = { dirt: 0, town: 1, bridge: 2, highway: 3, interstate: 4 };

/** Older layouts can cross in the middle of two long spans without a tagged junction. */
export function findRoadJunctions(
  roads: Road[], declared: Intersection[], separated: (road: Road, x: number, z: number) => boolean,
): Junction[] {
  const junctions: Junction[] = [];
  function add(x: number, z: number, connected: Road[]) {
    if (connected.length < 2 || connected.every(road => road.type === 'dirt')) return;
    let junction = junctions.find(j => Math.abs(j.x - x) < 1 && Math.abs(j.z - z) < 1);
    if (!junction) {
      junction = { x, z, radius: 0, type: 'dirt', roads: new Set() };
      junctions.push(junction);
    }
    for (const road of connected) {
      junction.roads.add(road);
      junction.radius = Math.max(junction.radius, road.width / 2 + 1.3);
      if (priority[road.type] > priority[junction.type]) junction.type = road.type;
    }
  }

  const byId = new Map(roads.map(road => [road.id, road]));
  for (const { x, z, roadIds } of declared) {
    const connected = roadIds.map(id => byId.get(id)).filter((road): road is Road =>
      !!road && !separated(road, x, z));
    add(x, z, connected);
  }

  // Sweep along X and discard spans that cannot overlap before testing crossings.
  const spans = roads.flatMap(road => road.points.slice(1).map((b, i) => {
    const a = road.points[i]!;
    return {
      road, a, dx: b.x - a.x, dz: b.z - a.z,
      minX: Math.min(a.x, b.x), maxX: Math.max(a.x, b.x),
      minZ: Math.min(a.z, b.z), maxZ: Math.max(a.z, b.z),
    };
  })).sort((a, b) => a.minX - b.minX);
  for (const [index, p] of spans.entries()) {
    for (let j = index + 1; j < spans.length; j++) {
      const q = spans[j]!;
      if (q.minX > p.maxX) break;
      if (q.road === p.road || q.maxZ < p.minZ || q.minZ > p.maxZ) continue;
      const cross = p.dx * q.dz - p.dz * q.dx;
      if (Math.abs(cross) < 1e-6) continue;
      const dx = q.a.x - p.a.x;
      const dz = q.a.z - p.a.z;
      const t = (dx * q.dz - dz * q.dx) / cross;
      const u = (dx * p.dz - dz * p.dx) / cross;
      if (t < 0 || t > 1 || u < 0 || u > 1) continue;
      const x = p.a.x + t * p.dx;
      const z = p.a.z + t * p.dz;
      if (!separated(p.road, x, z) && !separated(q.road, x, z)) add(x, z, [p.road, q.road]);
    }
  }
  return junctions;
}

/** Clip painted lines analytically, preserving approach markings even on two-point roads. */
export function markingRuns(road: Road, junctions: Junction[]): Point[][] {
  const exclusions = junctions.filter(j => j.roads.has(road));
  if (!exclusions.length) return [road.points];
  const runs: Point[][] = [];
  let current: Point[] = [];
  for (let i = 1; i < road.points.length; i++) {
    const a = road.points[i - 1]!;
    const b = road.points[i]!;
    const dx = b.x - a.x;
    const dz = b.z - a.z;
    const length = Math.hypot(dx, dz);
    if (length < 1e-6) continue;
    const holes: { from: number; to: number }[] = [];
    for (const junction of exclusions) {
      const x = junction.x - a.x;
      const z = junction.z - a.z;
      const along = (dx * x + dz * z) / length;
      const across = (dx * z - dz * x) / length;
      const radius = junction.radius + 1.5;
      if (Math.abs(across) >= radius) continue;
      const half = Math.sqrt(radius * radius - across * across);
      if (along + half <= 0 || along - half >= length) continue;
      holes.push({ from: along - half, to: along + half });
    }
    let start = 0;
    const at = (d: number) => ({ x: a.x + dx * d / length, z: a.z + dz * d / length });
    function append(end: number) {
      if (end - start < 1e-6) return;
      if (!current.length) {
        current.push(at(start));
        runs.push(current);
      }
      current.push(at(end));
    }
    for (const hole of holes.sort((p, q) => p.from - q.from)) {
      append(hole.from);
      current = [];
      start = Math.max(start, hole.to);
    }
    append(length);
  }
  return runs;
}
