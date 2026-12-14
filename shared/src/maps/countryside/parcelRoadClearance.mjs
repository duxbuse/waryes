const minimumAreaFraction = 0.38;
const extraClearance = 0.25;

function boundsOf(points) {
  const bounds = { west: Infinity, east: -Infinity, north: Infinity, south: -Infinity };
  for (const { x, y } of points) {
    bounds.west = Math.min(bounds.west, x);
    bounds.east = Math.max(bounds.east, x);
    bounds.north = Math.min(bounds.north, y);
    bounds.south = Math.max(bounds.south, y);
  }
  return bounds;
}

function* cellsCovering({ west, east, north, south }, cellSize) {
  for (let y = Math.floor(north / cellSize); y <= Math.floor(south / cellSize); y++) {
    for (let x = Math.floor(west / cellSize); x <= Math.floor(east / cellSize); x++) {
      yield `${x},${y}`;
    }
  }
}

function contains(points, point) {
  let inside = false;
  for (const [index, a] of points.entries()) {
    const b = points[(index + 1) % points.length];
    if ((a.y > point.y) !== (b.y > point.y)
      && point.x < a.x + (point.y - a.y) * (b.x - a.x) / (b.y - a.y)) inside = !inside;
  }
  return inside;
}

function squaredDistanceToSegment(point, a, b) {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const lengthSquared = dx * dx + dy * dy;
  const along = lengthSquared > 0
    ? Math.min(1, Math.max(0, ((point.x - a.x) * dx + (point.y - a.y) * dy) / lengthSquared)) : 0;
  return (point.x - a.x - dx * along) ** 2 + (point.y - a.y - dy * along) ** 2;
}

const turn = (a, b, c) => (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);

function touchesRoad(points, { a, b, halfWidth }) {
  if (contains(points, a) || contains(points, b)) return true;
  const limit = halfWidth * halfWidth;
  for (const [index, c] of points.entries()) {
    const d = points[(index + 1) % points.length];
    if (turn(a, b, c) * turn(a, b, d) < 0 && turn(c, d, a) * turn(c, d, b) < 0) return true;
    if (squaredDistanceToSegment(c, a, b) <= limit || squaredDistanceToSegment(d, a, b) <= limit
      || squaredDistanceToSegment(a, c, d) <= limit || squaredDistanceToSegment(b, c, d) <= limit) return true;
  }
  return false;
}

export function polygonArea(points) {
  let sum = 0;
  for (const [index, a] of points.entries()) {
    const b = points[(index + 1) % points.length];
    sum += a.x * b.y - b.x * a.y;
  }
  return Math.abs(sum) / 2;
}

export function clipToSide(points, line, normalX, normalY, clearance) {
  const offset = ({ x, y }) => (x - line.x) * normalX + (y - line.y) * normalY - clearance;
  const clipped = [];
  for (const [index, a] of points.entries()) {
    const b = points[(index + 1) % points.length];
    const da = offset(a);
    const db = offset(b);
    if (da >= 0) clipped.push(a);
    if ((da < 0 && db > 0) || (db < 0 && da > 0)) {
      const along = da / (da - db);
      clipped.push({ x: a.x + (b.x - a.x) * along, y: a.y + (b.y - a.y) * along });
    }
  }
  return clipped;
}

function largestRoadsidePiece(points, { a, b, halfWidth }, center) {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const length = Math.hypot(dx, dy);
  const clearance = halfWidth + extraClearance;
  const pieces = [];
  if (length > 0) {
    pieces.push(clipToSide(points, a, dy / length, -dx / length, clearance),
      clipToSide(points, a, -dy / length, dx / length, clearance));
  }

  // Where the verge ends, a tangent to its rounded cap preserves the parcel corner.
  const along = (center.x - a.x) * dx + (center.y - a.y) * dy;
  if (length === 0 || along <= 0 || along >= length * length) {
    const end = along <= 0 ? a : b;
    const rayX = center.x - end.x;
    const rayY = center.y - end.y;
    const rayLength = Math.hypot(rayX, rayY);
    if (rayLength > 0) pieces.push(clipToSide(points, end, rayX / rayLength, rayY / rayLength, clearance));
  }

  let largest = [];
  let bestArea = 0;
  for (const piece of pieces) {
    const area = polygonArea(piece);
    if (area > bestArea) {
      bestArea = area;
      largest = piece;
    }
  }
  return { points: largest, area: bestArea };
}

export function createFieldRoads(roads, size) {
  const local = size <= 20_000;
  const cellSize = local ? 400 : 2000;
  const verge = local ? 12 : 35;
  const index = new Map();

  for (const road of roads) {
    const halfWidth = (road.width ?? 0) / 2 + verge;
    const points = road.points.length === 1 ? [road.points[0], road.points[0]] : road.points;
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1];
      const b = points[i];
      const segment = {
        a, b, halfWidth, west: Math.min(a.x, b.x) - halfWidth, east: Math.max(a.x, b.x) + halfWidth,
        north: Math.min(a.y, b.y) - halfWidth, south: Math.max(a.y, b.y) + halfWidth,
      };
      for (const key of cellsCovering(segment, cellSize)) {
        if (!index.has(key)) index.set(key, []);
        index.get(key).push(segment);
      }
    }
  }

  function* blockingSegments(points) {
    const field = boundsOf(points);
    const seen = new Set();
    for (const key of cellsCovering(field, cellSize)) {
      for (const road of index.get(key) ?? []) {
        if (seen.has(road)) continue;
        seen.add(road);
        if (road.west <= field.east && road.east >= field.west && road.north <= field.south && road.south >= field.north
          && touchesRoad(points, road)) yield road;
      }
    }
  }

  const clear = points => points.length >= 3 && blockingSegments(points).next().done;
  const conflicts = points => [...blockingSegments(points)];

  function trim(original) {
    if (original.length < 3) return null;
    let points = original;
    const minimumArea = polygonArea(original) * minimumAreaFraction;
    while (true) {
      const roads = conflicts(points);
      if (roads.length === 0) return points;
      const center = points.reduce((sum, p) => ({
        x: sum.x + p.x / points.length, y: sum.y + p.y / points.length,
      }), { x: 0, y: 0 });
      let closest = roads[0];
      for (const road of roads.slice(1)) {
        if (squaredDistanceToSegment(center, road.a, road.b) < squaredDistanceToSegment(center, closest.a, closest.b)) {
          closest = road;
        }
      }
      const clipped = largestRoadsidePiece(points, closest, center);
      if (clipped.points.length < 3 || clipped.area < minimumArea) return null;
      points = clipped.points;
    }
  }

  return { clear, conflicts, trim };
}
