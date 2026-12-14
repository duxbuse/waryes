export interface UrbanPoint {
  x: number;
  z: number;
}

function crossing(a: UrbanPoint, b: UrbanPoint, c: UrbanPoint, d: UrbanPoint): UrbanPoint | undefined {
  const ax = b.x - a.x, az = b.z - a.z;
  const cx = d.x - c.x, cz = d.z - c.z;
  const determinant = ax * cz - az * cx;
  if (Math.abs(determinant) < 1e-8) return undefined;
  const dx = c.x - a.x, dz = c.z - a.z;
  const t = (dx * cz - dz * cx) / determinant;
  const u = (dx * az - dz * ax) / determinant;
  if (t <= 1e-10 || t >= 1 - 1e-10 || u <= 1e-10 || u >= 1 - 1e-10) return undefined;
  return { x: a.x + ax * t, z: a.z + az * t };
}

function areaMagnitude(points: readonly UrbanPoint[]): number {
  return Math.abs(points.reduce((twiceArea, point, index) => {
    const next = points[(index + 1) % points.length]!;
    return twiceArea + point.x * next.z - next.x * point.z;
  }, 0));
}

/** Tight turns can make an offset curb double back into the next span. Keep the main parcel at the crossing. */
export function trimParcelLoops(outline: UrbanPoint[]): UrbanPoint[] {
  let points = outline;
  while (points.length >= 4) {
    let replacement: UrbanPoint[] | undefined;
    for (let i = 0; i < points.length - 2 && !replacement; i++) {
      const a = points[i]!, b = points[i + 1]!;
      const last = i === 0 ? points.length - 2 : points.length - 1;
      for (let j = i + 2; j <= last; j++) {
        const cut = crossing(a, b, points[j]!, points[(j + 1) % points.length]!);
        if (!cut) continue;
        const first = [cut, ...points.slice(i + 1, j + 1)];
        const second = [cut, ...points.slice(j + 1), ...points.slice(0, i + 1)];
        replacement = areaMagnitude(first) > areaMagnitude(second) ? first : second;
        break;
      }
    }
    if (!replacement) return points;
    points = replacement;
  }
  return points;
}

function leftNormal(from: UrbanPoint, to: UrbanPoint): UrbanPoint {
  const dx = to.x - from.x;
  const dz = to.z - from.z;
  const length = Math.hypot(dx, dz) || 1;
  return { x: -dz / length, z: dx / length };
}

export function urbanStreetEdges(points: readonly UrbanPoint[], width: number): { left: UrbanPoint[]; right: UrbanPoint[] } {
  const left: UrbanPoint[] = [];
  const right: UrbanPoint[] = [];
  if (points.length < 2) return { left, right };

  const halfWidth = width / 2;
  for (const [index, point] of points.entries()) {
    const previous = points[index - 1];
    const next = points[index + 1];
    const before = previous ? leftNormal(previous, point) : leftNormal(point, next!);
    const after = next ? leftNormal(point, next) : before;
    const scale = halfWidth / Math.max(0.65, 1 + before.x * after.x + before.z * after.z);
    const dx = (before.x + after.x) * scale;
    const dz = (before.z + after.z) * scale;
    left.push({ x: point.x + dx, z: point.z + dz });
    right.push({ x: point.x - dx, z: point.z - dz });
  }
  return { left, right };
}
