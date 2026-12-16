import { Vector3 } from 'three';
import type { GameMap, Road } from '../data/types';
import type { GroundPoint } from './GroundNavigation';
import { getTravelElevation } from './BridgeTravelElevation';

type DirectCheck = (from: GroundPoint, to: GroundPoint) => boolean;
type Node = { point: GroundPoint; edges: Edge[] };
type Edge = { a: Node; b: Node; length: number; checkedRevision?: number };
type Street = { edges: Edge[]; minX: number; maxX: number; minZ: number; maxZ: number };
type Attachment = { edge: Edge; point: GroundPoint; offset: number };

const joinTolerance = 1e-6;
const maxApproachChecks = 12;
const maxAttachments = 4;
const maxVisitedNodes = 2048;

const distance = (a: GroundPoint, b: GroundPoint) => Math.hypot(a.x - b.x, a.z - b.z);

function projection(point: GroundPoint, a: GroundPoint, b: GroundPoint) {
  const dx = b.x - a.x;
  const dz = b.z - a.z;
  const t = ((point.x - a.x) * dx + (point.z - a.z) * dz) / (dx * dx + dz * dz || 1);
  const along = Math.max(0, Math.min(1, t));
  return { along, point: { x: a.x + dx * along, z: a.z + dz * along } };
}

function findJunctions(map: GameMap): Map<Road, GroundPoint[]> {
  const junctions = new Map(map.roads.map(road => [road, [] as GroundPoint[]]));
  const roadsById = new Map(map.roads.map(road => [road.id, road]));
  for (const junction of map.intersections) {
    for (const id of junction.roadIds) {
      const road = roadsById.get(id);
      if (road) junctions.get(road)!.push(junction);
    }
  }

  // Earlier straight-road layouts can infer their intersections from the centerlines.
  if (map.intersections.length === 0) {
    const axisStreets = (axis: 'x' | 'z') => map.roads.filter(({ points }) => points.length > 1
      && points.every(point => point[axis] === points[0]![axis]));
    const horizontalStreets = axisStreets('z');
    for (const vertical of axisStreets('x')) {
      for (const horizontal of horizontalStreets) {
        const point = { x: vertical.points[0]!.x, z: horizontal.points[0]!.z };
        const onStreet = (road: Road) => road.points.slice(1).some((end, i) =>
          distance(point, projection(point, road.points[i]!, end).point) <= joinTolerance);
        if (!onStreet(vertical) || !onStreet(horizontal)) continue;
        junctions.get(vertical)!.push(point);
        junctions.get(horizontal)!.push(point);
      }
    }
  }
  return junctions;
}

function streetNetwork(map: GameMap): Street[] {
  const nodes = new Map<string, Node>();
  const streets: Street[] = [];
  const nodeAt = (point: GroundPoint) => {
    const key = `${Math.round(point.x / joinTolerance)},${Math.round(point.z / joinTolerance)}`;
    let node = nodes.get(key);
    if (!node) {
      node = { point, edges: [] };
      nodes.set(key, node);
    }
    return node;
  };

  for (const [road, junctions] of findJunctions(map)) {
    const edges: Edge[] = [];
    let minX = Infinity, minZ = Infinity, maxX = -Infinity, maxZ = -Infinity;
    for (let i = 1; i < road.points.length; i++) {
      const start = road.points[i - 1]!;
      const end = road.points[i]!;
      if (distance(start, end) <= joinTolerance) continue;
      const stops = junctions.map(junction => ({ junction, ...projection(junction, start, end) }))
        .filter(stop => stop.along > 0 && stop.along < 1 && distance(stop.point, stop.junction) <= joinTolerance)
        .sort((a, b) => a.along - b.along);
      let a = nodeAt(start);
      for (const point of [...stops.map(({ junction }) => junction), end]) {
        const b = nodeAt(point);
        if (a !== b) {
          const edge = { a, b, length: distance(a.point, b.point) };
          a.edges.push(edge);
          b.edges.push(edge);
          edges.push(edge);
          minX = Math.min(minX, a.point.x, b.point.x);
          minZ = Math.min(minZ, a.point.z, b.point.z);
          maxX = Math.max(maxX, a.point.x, b.point.x);
          maxZ = Math.max(maxZ, a.point.z, b.point.z);
        }
        a = b;
      }
    }
    if (edges.length) streets.push({ edges, minX, minZ, maxX, maxZ });
  }
  return streets;
}

function nearestAttachments(streets: Street[], from: GroundPoint, accessible: (point: GroundPoint) => boolean): Attachment[] {
  const candidates: Attachment[] = [];
  for (const street of streets) {
    // Once the shortlist fills, a street outside this square cannot improve it.
    const limit = (candidates[maxApproachChecks - 1]?.offset ?? Infinity) + joinTolerance;
    if (from.x < street.minX - limit || from.x > street.maxX + limit ||
        from.z < street.minZ - limit || from.z > street.maxZ + limit) continue;
    let nearest: Attachment | undefined;
    for (const edge of street.edges) {
      const { point } = projection(from, edge.a.point, edge.b.point);
      const offset = distance(from, point);
      if (offset < (nearest?.offset ?? Infinity)) nearest = { edge, point, offset };
    }
    if (!nearest) continue;
    // Strict comparison preserves the original map order for equidistant roads.
    let index = candidates.length;
    while (index && nearest.offset < candidates[index - 1]!.offset) index--;
    if (index < maxApproachChecks) {
      candidates.splice(index, 0, nearest);
      if (candidates.length > maxApproachChecks) candidates.pop();
    }
  }

  const result: Attachment[] = [];
  for (const candidate of candidates) {
    if (accessible(candidate.point)) result.push(candidate);
    if (result.length === maxAttachments) break;
  }
  return result;
}

function followStreet(from: Node, edge: Edge, connections: Map<Node, Edge[]>, edgeClear: (edge: Edge) => boolean) {
  const bends: GroundPoint[] = [];
  let next = edge.a === from ? edge.b : edge.a;
  let length = edge.length;
  // Intermediate samples preserve the road's curve, but only junctions and attachments offer turns.
  while (next !== from && next.edges.length === 2 && !connections.has(next)) {
    const continuation = next.edges[0] === edge ? next.edges[1]! : next.edges[0]!;
    if (!edgeClear(continuation)) return null;
    bends.push(next.point);
    length += continuation.length;
    next = continuation.a === next ? continuation.b : continuation.a;
    edge = continuation;
  }
  return { next, length, bends };
}

function findRoute(start: Node, finish: Node, connections: Map<Node, Edge[]>, edgeClear: (edge: Edge) => boolean): GroundPoint[] | null {
  const pending = new Map([[start, distance(start.point, finish.point)]]);
  const costs = new Map([[start, 0]]);
  const previous = new Map<Node, { node: Node; bends: GroundPoint[] }>();

  for (let visited = 0; pending.size > 0 && visited < maxVisitedNodes; visited++) {
    let node = start;
    let closest = Infinity;
    for (const [candidate, score] of pending) {
      if (score >= closest) continue;
      node = candidate;
      closest = score;
    }
    pending.delete(node);
    if (node === finish) {
      const points = [finish.point];
      for (let current = finish; current !== start;) {
        const step = previous.get(current)!;
        for (let i = step.bends.length - 1; i >= 0; i--) points.push(step.bends[i]!);
        points.push(step.node.point);
        current = step.node;
      }
      return points.reverse();
    }

    const cost = costs.get(node)!;
    for (const edge of [...node.edges.filter(edgeClear), ...(connections.get(node) ?? [])]) {
      const street = followStreet(node, edge, connections, edgeClear);
      if (!street) continue;
      const { next, length, bends } = street;
      const traveled = cost + length;
      if (traveled >= (costs.get(next) ?? Infinity)) continue;
      costs.set(next, traveled);
      previous.set(next, { node, bends });
      pending.set(next, traveled + distance(next.point, finish.point));
    }
  }
  return null;
}

export function createUrbanStreetRouter(map: GameMap, clear: DirectCheck, obstacleRevision = () => 0): (from: Vector3, to: Vector3) => Vector3[] | null {
  const streets = streetNetwork(map);
  const edgeClear = (edge: Edge) => {
    // Removing a building can open a blocked edge. Clear edges stay clear.
    if (edge.checkedRevision === Infinity) return true;
    const revision = obstacleRevision();
    if (edge.checkedRevision === revision) return false;
    const accessible = clear(edge.a.point, edge.b.point);
    edge.checkedRevision = accessible ? Infinity : revision;
    return accessible;
  };

  return (from, to) => {
    const start: Node = { point: from, edges: [] };
    const finish: Node = { point: to, edges: [] };
    const entries = nearestAttachments(streets, from, point => clear(from, point));
    const exits = nearestAttachments(streets, to, point => clear(point, to));
    if (entries.length === 0 || exits.length === 0) return null;

    const connections = new Map<Node, Edge[]>();
    const link = (a: Node, b: Node) => {
      const edge = { a, b, length: distance(a.point, b.point) };
      for (const node of [a, b]) {
        const existing = connections.get(node);
        if (existing) existing.push(edge);
        else connections.set(node, [edge]);
      }
    };
    const attach = (endpoint: Node, { edge, point }: Attachment) => {
      const node: Node = { point, edges: [] };
      link(endpoint, node);
      for (const end of [edge.a, edge.b]) {
        if (edgeClear(edge) || clear(point, end.point)) link(node, end);
      }
      return { node, edge };
    };
    const first = entries.map(entry => attach(start, entry));
    const last = exits.map(exit => attach(finish, exit));
    for (const entry of first) for (const exit of last) {
      if (entry.edge === exit.edge && clear(entry.node.point, exit.node.point)) link(entry.node, exit.node);
    }

    const route = findRoute(start, finish, connections, edgeClear);
    if (!route) return null;
    const points = route.slice(1, -1).filter((point, i) => distance(point, route[i]!) > joinTolerance);
    if (points.at(-1) && distance(points.at(-1)!, to) <= joinTolerance) points.pop();
    return [...points.map(({ x, z }) => new Vector3(x, getTravelElevation(map, x, z), z)), to.clone()];
  };
}
