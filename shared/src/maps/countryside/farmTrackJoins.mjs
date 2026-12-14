const joinTolerance = 1e-6;
const distance = (a, b) => Math.hypot(a.x - b.x, a.z - b.z);

function splitRoad(road, joins) {
  const parts = [];
  let points = [road.points[0]];
  const unused = new Set(joins);
  for (let i = 1; i < road.points.length; i++) {
    const a = road.points[i - 1];
    const b = road.points[i];
    const span = distance(a, b);
    if (span <= joinTolerance) continue;
    const dx = (b.x - a.x) / span;
    const dz = (b.z - a.z) / span;
    const cuts = [];
    for (const point of unused) {
      const x = point.x - a.x;
      const z = point.z - a.z;
      const along = x * dx + z * dz;
      if (along >= -joinTolerance && along <= span + joinTolerance
        && Math.abs(x * dz - z * dx) <= joinTolerance) cuts.push({ point, along });
    }
    for (const { point } of cuts.sort((left, right) => left.along - right.along)) {
      unused.delete(point);
      if (distance(points.at(-1), point) <= joinTolerance) points[points.length - 1] = point;
      else points.push(point);
      if (points.length >= 2) parts.push(points);
      points = [point];
    }
    if (distance(points.at(-1), b) > joinTolerance) points.push(b);
  }
  if (points.length >= 2) parts.push(points);
  if (unused.size) throw new Error(`Farm access does not meet road ${road.id}`);
  return parts.map((points, i) => ({ ...road, id: i ? `${road.id}-farm-link-${i}` : road.id, points }));
}

export function connectFarmTracks(roads, tracks, roadConnections) {
  const segments = roads.flatMap(road => {
    const joins = roadConnections.filter(({ roadId }) => roadId === road.id).map(({ point }) => point);
    return joins.length ? splitRoad(road, joins) : [road];
  });
  return [...segments, ...tracks.map(track => ({ ...track, type: 'dirt' }))];
}
