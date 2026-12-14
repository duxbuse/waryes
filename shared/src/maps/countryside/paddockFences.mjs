const seamTolerance = 1e-6;

export function createPaddockFences(fields, openings = []) {
  const vertices = [];
  const boundaries = [];
  for (const { points } of fields) {
    if (points.length < 3) continue;
    const corners = points.map(({ x, z }) => {
      const shared = vertices.find(({ point }) => Math.hypot(point.x - x, point.z - z) <= seamTolerance);
      if (shared) return shared;

      const corner = { id: vertices.length, point: { x, z } };
      vertices.push(corner);
      return corner;
    });
    for (let i = 0; i < corners.length; i++) {
      const start = corners[i];
      const end = corners[(i + 1) % corners.length];
      if (start !== end) boundaries.push({ start, end });
    }
  }

  const fences = new Map();
  for (const { start, end } of boundaries) {
    const dx = end.point.x - start.point.x;
    const dz = end.point.z - start.point.z;
    const length = Math.hypot(dx, dz);
    const headingX = dx / length;
    const headingZ = dz / length;
    const breaks = [{ distance: 0, vertex: start }, { distance: length, vertex: end }];

    // One paddock can divide a shared boundary into several shorter edges.
    for (const vertex of vertices) {
      const x = vertex.point.x - start.point.x;
      const z = vertex.point.z - start.point.z;
      const distance = x * headingX + z * headingZ;
      if (distance <= seamTolerance || distance >= length - seamTolerance) continue;
      if (Math.abs(x * headingZ - z * headingX) <= seamTolerance) breaks.push({ distance, vertex });
    }

    breaks.sort((a, b) => a.distance - b.distance);
    for (let i = 1; i < breaks.length; i++) {
      const a = breaks[i - 1].vertex;
      const b = breaks[i].vertex;
      const key = a.id < b.id ? `${a.id}:${b.id}` : `${b.id}:${a.id}`;
      if (!fences.has(key)) fences.set(key, { start: a.point, end: b.point });
    }
  }

  return [...fences.values()].flatMap(segment => cutOpenings(segment, openings));
}

function cutOpenings(segment, openings) {
  const { start, end } = segment;
  const length = Math.hypot(end.x - start.x, end.z - start.z);
  const dx = (end.x - start.x) / length;
  const dz = (end.z - start.z) / length;
  const along = point => (point.x - start.x) * dx + (point.z - start.z) * dz;
  const onSegment = point => Math.abs((point.x - start.x) * dz - (point.z - start.z) * dx) <= seamTolerance
    && along(point) >= -seamTolerance && along(point) <= length + seamTolerance;
  const gaps = openings.filter(gap => onSegment(gap.start) && onSegment(gap.end))
    .map(gap => [gap.start, gap.end].sort((a, b) => along(a) - along(b)))
    .sort(([a], [b]) => along(a) - along(b));

  const runs = [];
  let previous = start;
  for (const [before, after] of gaps) {
    if (along(before) > along(previous) + seamTolerance) runs.push({ start: previous, end: before });
    if (along(after) > along(previous)) previous = after;
  }
  if (along(previous) < length - seamTolerance) runs.push({ start: previous, end });
  return runs;
}
