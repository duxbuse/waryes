import { Vector3 } from 'three';
import type { GameMap } from '../data/types';
import { getBridgeTravelProfiles, getTravelElevation } from './BridgeTravelElevation';
import type { GroundNavigator, GroundPoint } from './GroundNavigation';

type Countryside = NonNullable<GameMap['countryside']>;
type DirectCheck = (a: GroundPoint, b: GroundPoint) => boolean;

interface RoadNode {
  point: GroundPoint;
  edges: RoadEdge[];
}

interface RoadEdge {
  a: RoadNode;
  b: RoadNode;
  length: number;
  field: number;
}

interface RoadAttachment {
  point: GroundPoint;
  edge: RoadEdge;
  distance: number;
}

const joinTolerance = 1e-6;
const minimumRoadTrip = 100;
const maximumRoadApproach = 160;
const waterCheckSpacing = 4;
const vehicleClearance = 1.5;

const distance = (a: GroundPoint, b: GroundPoint) => Math.hypot(b.x - a.x, b.z - a.z);
const mix = (a: GroundPoint, b: GroundPoint, t: number) => ({ x: a.x + (b.x - a.x) * t, z: a.z + (b.z - a.z) * t });

function project(point: GroundPoint, a: GroundPoint, b: GroundPoint): number {
  const x = b.x - a.x;
  const z = b.z - a.z;
  return Math.min(1, Math.max(0, ((point.x - a.x) * x + (point.z - a.z) * z) / (x * x + z * z || 1)));
}

function fieldAt(point: GroundPoint, paddocks: Countryside['paddocks']): number {
  return paddocks.findIndex(({ points }) => {
    let inside = false;
    for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
      const a = points[i]!;
      const b = points[j]!;
      if ((a.z > point.z) !== (b.z > point.z) && point.x < a.x + (b.x - a.x) * (point.z - a.z) / (b.z - a.z)) {
        inside = !inside;
      }
    }
    return inside;
  });
}

function createRoadNetwork(map: GameMap, countryside: Countryside): RoadEdge[] {
  const trackIds = new Set(countryside.farmAccess.tracks.map(({ id }) => id));
  const endpoints = map.roads.flatMap(({ points }) => [points[0], points.at(-1)]).filter(point => point !== undefined);
  const crossings = getBridgeTravelProfiles(map).map(bridge => ({
    id: bridge.id,
    points: bridge.ends.map(bank => endpoints.find(point => distance(point, bank) < joinTolerance) ?? bank),
  }));
  const nodes = new Map<string, RoadNode>();
  const edges: RoadEdge[] = [];
  const nodeAt = (point: GroundPoint): RoadNode => {
    const key = `${point.x.toFixed(6)},${point.z.toFixed(6)}`;
    const existing = nodes.get(key);
    if (existing) return existing;
    const node = { point, edges: [] };
    nodes.set(key, node);
    return node;
  };

  for (const { id, points } of [...map.roads, ...crossings]) {
    for (let i = 1; i < points.length; i++) {
      const a = nodeAt(points[i - 1]!);
      const b = nodeAt(points[i]!);
      const length = distance(a.point, b.point);
      if (length <= joinTolerance) continue;
      const field = id !== undefined && trackIds.has(id) ? fieldAt(mix(a.point, b.point, 0.5), countryside.paddocks) : -1;
      const edge = { a, b, length, field };
      a.edges.push(edge);
      b.edges.push(edge);
      edges.push(edge);
    }
  }
  return edges;
}

function nearestAttachment(point: GroundPoint, field: number, edges: RoadEdge[], clear: DirectCheck): RoadAttachment | undefined {
  const candidates: RoadAttachment[] = [];
  for (const edge of edges) {
    if (edge.field !== field) continue;
    const { a, b } = edge;
    const projected = mix(a.point, b.point, project(point, a.point, b.point));
    candidates.push({ point: projected, edge, distance: distance(point, projected) });
  }
  candidates.sort((a, b) => a.distance - b.distance);
  return candidates.find(candidate => clear(point, candidate.point));
}

function solveNetwork(from: RoadAttachment, to: RoadAttachment, edgeClear: (edge: RoadEdge) => boolean, legClear: DirectCheck): GroundPoint[] | null {
  const start: RoadNode = { point: from.point, edges: [] };
  const finish: RoadNode = { point: to.point, edges: [] };
  const connections = new Map<RoadNode, RoadEdge[]>();
  const link = (a: RoadNode, b: RoadNode) => {
    if (!legClear(a.point, b.point)) return;
    const edge = { a, b, length: distance(a.point, b.point), field: -1 };
    for (const node of [a, b]) {
      const links = connections.get(node);
      if (links) links.push(edge);
      else connections.set(node, [edge]);
    }
  };
  link(start, from.edge.a);
  link(start, from.edge.b);
  link(finish, to.edge.a);
  link(finish, to.edge.b);
  if (from.edge === to.edge) link(start, finish);

  const pending = new Map([[start, 0]]);
  const costs = new Map(pending);
  const previous = new Map<RoadNode, RoadNode>();
  while (pending.size) {
    const [node, cost] = [...pending].sort((a, b) => a[1] - b[1])[0]!;
    pending.delete(node);
    if (node === finish) {
      const points: GroundPoint[] = [];
      for (let current: RoadNode | undefined = node; current; current = previous.get(current)) points.push(current.point);
      return points.reverse();
    }
    for (const edge of [...node.edges.filter(edgeClear), ...(connections.get(node) ?? [])]) {
      const neighbor = edge.a === node ? edge.b : edge.a;
      const candidate = cost + edge.length;
      if (candidate >= (costs.get(neighbor) ?? Infinity)) continue;
      costs.set(neighbor, candidate);
      previous.set(neighbor, node);
      pending.set(neighbor, candidate);
    }
  }
  return null;
}

function createLandCheck(map: GameMap, river: Countryside['river']): (point: GroundPoint) => boolean {
  const bridges = getBridgeTravelProfiles(map);
  return ({ x, z }) => {
    if (river.length === 0) return true;

    let first = 0;
    let last = river.length - 1;
    while (first + 1 < last) {
      const middle = Math.floor((first + last) / 2);
      if (river[middle]!.z <= z) first = middle;
      else last = middle;
    }
    const before = river[first]!;
    const after = river[last]!;
    const fraction = Math.max(0, Math.min(1, (z - before.z) / (after.z - before.z || 1)));
    const west = before.west + (after.west - before.west) * fraction;
    const east = before.east + (after.east - before.east) * fraction;
    if (x <= west || x >= east) return true;

    return bridges.some(bridge => {
      const offsetX = x - bridge.x;
      const offsetZ = z - bridge.z;
      return Math.abs(offsetX * bridge.dx + offsetZ * bridge.dz) <= bridge.length / 2 + joinTolerance
        && Math.abs(offsetX * bridge.dz - offsetZ * bridge.dx) <= bridge.width / 2 - vehicleClearance;
    });
  };
}

export function createCountrysideNavigation(
  map: GameMap, countryside: Countryside, ground: GroundNavigator, obstacleRevision = () => 0,
): GroundNavigator {
  const { paddocks, river } = countryside;
  const edges = createRoadNetwork(map, countryside);
  const onLand = createLandCheck(map, river);
  const contains = (point: GroundPoint) => ground.contains(point) && onLand(point);
  const edgeResults = new WeakMap<RoadEdge, number>();
  const position = ({ x, z }: GroundPoint) => new Vector3(x, getTravelElevation(map, x, z), z);

  function acrossLand(a: GroundPoint, b: GroundPoint): boolean {
    const steps = Math.max(1, Math.ceil(distance(a, b) / waterCheckSpacing));
    for (let i = 0; i <= steps; i++) if (!onLand(mix(a, b, i / steps))) return false;
    return true;
  }

  function canMoveDirectly(a: GroundPoint, b: GroundPoint): boolean {
    return acrossLand(a, b) && ground.canMoveDirectly(a, b);
  }

  function edgeClear(edge: RoadEdge): boolean {
    const revision = obstacleRevision();
    const cached = edgeResults.get(edge);
    if (cached === Infinity) return true;
    if (cached === revision) return false;
    const clear = canMoveDirectly(edge.a.point, edge.b.point);
    edgeResults.set(edge, clear ? Infinity : revision);
    return clear;
  }

  function findPathTo(from: Vector3, to: Vector3, goalField: number): Vector3[] | null {
    const startField = fieldAt(from, paddocks);
    const outsideFields = startField < 0 && goalField < 0;
    let offRoadPath: Vector3[] | null | undefined;
    const findOffRoadPath = () => {
      if (!outsideFields) return null;
      if (offRoadPath === undefined) {
        const path = ground.findPath(from, to);
        offRoadPath = path?.every((point, i) => acrossLand(path[i - 1] ?? from, point)) ? path.map(position) : null;
      }
      return offRoadPath;
    };

    if (startField === goalField && startField >= 0 && canMoveDirectly(from, to)) return [position(to)];
    if (outsideFields && distance(from, to) < minimumRoadTrip) {
      const direct = findOffRoadPath();
      if (direct) return direct;
    }

    const start = nearestAttachment(from, startField, edges, canMoveDirectly);
    const goal = nearestAttachment(to, goalField, edges, canMoveDirectly);
    if (!start || !goal) return findOffRoadPath();
    if (outsideFields && Math.max(start.distance, goal.distance) > maximumRoadApproach) {
      const direct = findOffRoadPath();
      if (direct) return direct;
    }
    const route = solveNetwork(start, goal, edgeClear, canMoveDirectly);
    if (!route) return findOffRoadPath();
    const waypoints = route.filter((point, i) => distance(route[i - 1] ?? from, point) > joinTolerance).map(position);
    if (distance(waypoints.at(-1) ?? from, to) <= joinTolerance) waypoints.pop();
    return [...waypoints, position(to)];
  }

  function findNearbyPath(from: Vector3, to: Vector3, maxRadius: number, field: number): Vector3[] | null {
    const directions = Array.from({ length: 16 }, (_, i) => ({ x: Math.cos(i * Math.PI / 8), z: Math.sin(i * Math.PI / 8) }));
    const boundary = paddocks[field]?.points ?? [];
    for (let i = 0; i < boundary.length; i++) {
      const a = boundary[i]!;
      const b = boundary[(i + 1) % boundary.length]!;
      const closest = mix(a, b, project(to, a, b));
      const span = distance(to, closest);
      if (span > joinTolerance && span <= maxRadius) directions.push({ x: (to.x - closest.x) / span, z: (to.z - closest.z) / span });
    }

    const allowed = (point: GroundPoint) => contains(point) && (field < 0 || fieldAt(point, paddocks) === field);
    let previousRadius = 0;
    for (let radius = Math.min(0.5, maxRadius); radius > 0; radius = Math.min(radius < 5 ? radius + 0.5 : radius * 2, maxRadius)) {
      const candidates: { point: GroundPoint; distance: number }[] = [];
      for (const direction of directions) {
        const at = (span: number) => ({ x: to.x + direction.x * span, z: to.z + direction.z * span });
        const outer = at(radius);
        if (!allowed(outer)) continue;

        // Stay inside the requested field when moving a click clear of a fence.
        let near = previousRadius;
        let far = radius;
        if (!allowed(at(near))) {
          for (let step = 0; step < 7; step++) {
            const middle = (near + far) / 2;
            if (allowed(at(middle))) far = middle;
            else near = middle;
          }
          candidates.push({ point: at(far), distance: far });
        }
        candidates.push({ point: outer, distance: radius });
      }
      candidates.sort((a, b) => a.distance - b.distance);
      for (const { point } of candidates) {
        const candidate = position(point);
        const path = findPathTo(from, candidate, fieldAt(candidate, paddocks));
        if (path) return path;
      }
      if (radius === maxRadius) break;
      previousRadius = radius;
    }
    return null;
  }

  function findPath(from: Vector3, to: Vector3): Vector3[] | null {
    if (!contains(from)) return null;
    const field = fieldAt(to, paddocks);
    if (contains(to)) return findPathTo(from, to, field);
    return field < 0 ? null : findNearbyPath(from, to, 5, field);
  }

  function findNearestReachablePosition(from: Vector3, to: Vector3, maxRadius: number): Vector3 | null {
    if (!Number.isFinite(maxRadius) || maxRadius < 0 || !Number.isFinite(to.x) || !Number.isFinite(to.z) || !contains(from)) return null;
    const field = fieldAt(to, paddocks);
    if (contains(to) && findPathTo(from, to, field)) return position(to);
    return findNearbyPath(from, to, maxRadius, field)?.at(-1) ?? null;
  }

  return { contains, canMoveDirectly, findPath, findNearestReachablePosition };
}
