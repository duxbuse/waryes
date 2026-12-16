type Point = { x: number; z: number };

export const MAX_STRIP_STEP = 10;

function perpendicular(a: Point, b: Point): Point {
  const dx = b.x - a.x;
  const dz = b.z - a.z;
  const length = Math.sqrt(dx * dx + dz * dz);
  return length < 0.001 ? { x: 1, z: 0 } : { x: -dz / length, z: dx / length };
}

/** Average the adjacent segment normals, using the incoming edge at a reversal. */
export function stripNormal(points: Point[], i: number): Point {
  const p = points[i]!;
  if (i === 0) return perpendicular(p, points[1]!);
  const a = perpendicular(points[i - 1]!, p);
  if (i === points.length - 1) return a;
  const b = perpendicular(p, points[i + 1]!);
  const x = (a.x + b.x) / 2;
  const z = (a.z + b.z) / 2;
  const length = Math.sqrt(x * x + z * z);
  return length > 0.001 ? { x: x / length, z: z / length } : a;
}

/** Round turns above 15 degrees with quadratic arcs, then subdivide long edges. */
export function stripPath(points: Point[], width: number, kind: 'road' | 'river', maxStep = MAX_STRIP_STEP): Point[] {
  if (points.length < 2) return points;
  const rounded = [points[0]!];
  const maxAngle = Math.PI / 2;
  const radius = kind === 'road' ? Math.max(width * 3, 15) : Math.max(width * 2, 10);
  for (let i = 1; i < points.length - 1; i++) {
    const prev = points[i - 1]!;
    const p = points[i]!;
    const next = points[i + 1]!;
    const dx1 = p.x - prev.x;
    const dz1 = p.z - prev.z;
    const dx2 = next.x - p.x;
    const dz2 = next.z - p.z;
    const len1 = Math.sqrt(dx1 * dx1 + dz1 * dz1);
    const len2 = Math.sqrt(dx2 * dx2 + dz2 * dz2);
    const dot = len1 < 0.001 || len2 < 0.001 ? 1 : (dx1 * dx2 + dz1 * dz2) / (len1 * len2);
    const angle = Math.min(maxAngle, Math.acos(Math.max(-1, Math.min(1, dot))));
    if (angle <= Math.PI / 12) {
      rounded.push(p);
      continue;
    }

    const sharpness = angle / maxAngle;
    const arcRadius = radius * (1 + sharpness * (kind === 'road' ? 2 : 1));
    const dist = Math.min(arcRadius, len1 * 0.45, len2 * 0.45);
    const ax = dx1 / len1 * dist;
    const az = dz1 / len1 * dist;
    const bx = dx2 / len2 * dist;
    const bz = dz2 / len2 * dist;
    const start = { x: p.x - ax, z: p.z - az };
    const end = { x: p.x + bx, z: p.z + bz };
    const pullback = 0.3 + 0.4 * (1 - sharpness);
    const cx = p.x - ax * pullback + bx * pullback;
    const cz = p.z - az * pullback + bz * pullback;
    const steps = Math.max(5, Math.ceil(angle / (Math.PI / 16)));
    rounded.push(start);
    for (let j = 1; j < steps; j++) {
      const t = j / steps;
      const u = 1 - t;
      rounded.push({
        x: u * u * start.x + 2 * u * t * cx + t * t * end.x,
        z: u * u * start.z + 2 * u * t * cz + t * t * end.z,
      });
    }
    rounded.push(end);
  }
  rounded.push(points.at(-1)!);

  const dense: Point[] = [rounded[0]!];
  for (let i = 1; i < rounded.length; i++) {
    const a = rounded[i - 1]!;
    const b = rounded[i]!;
    const dx = b.x - a.x;
    const dz = b.z - a.z;
    const steps = Math.ceil(Math.sqrt(dx * dx + dz * dz) / maxStep);
    for (let j = 1; j < steps; j++) dense.push({ x: a.x + dx * (j / steps), z: a.z + dz * (j / steps) });
    dense.push(b);
  }
  return dense;
}
