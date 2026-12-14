import * as THREE from 'three';

export interface SurfacePoint {
  x: number;
  z: number;
}

interface Vertex extends SurfacePoint {
  a: number;
  b: number;
  index?: number;
}

const epsilon = 1e-8;

type Project<T> = (point: SurfacePoint, opening: T, edge: number) => number;

function split<T>(polygon: Vertex[], opening: T, edge: number, project: Project<T>): [Vertex[], Vertex[]] {
  const inside: Vertex[] = [];
  const outside: Vertex[] = [];
  let previous = polygon[polygon.length - 1]!;
  let previousDistance = project(previous, opening, edge);
  for (const current of polygon) {
    const distance = project(current, opening, edge);
    if ((distance < 0) !== (previousDistance < 0)) {
      const factor = previousDistance / (previousDistance - distance);
      const mix = (a: number, b: number) => a + factor * (b - a);
      const crossing = { x: mix(previous.x, current.x), z: mix(previous.z, current.z),
        a: mix(previous.a, current.a), b: mix(previous.b, current.b) };
      inside.push(crossing);
      outside.push(crossing);
    }
    (distance < 0 ? outside : inside).push(current);
    previous = current;
    previousDistance = distance;
  }
  return [inside, outside];
}

function subtractOpening<T>(polygon: Vertex[], shape: T, project: Project<T>): Vertex[][] | undefined {
  for (let edge = 0; edge < 4; edge++) {
    if (polygon.every(vertex => project(vertex, shape, edge) <= epsilon)) return undefined;
  }

  // Partition by the four half-planes of the opening. Keep the pieces on the outside.
  const outside: Vertex[][] = [];
  let opening = polygon;
  for (let edge = 0; edge < 4; edge++) {
    const [inside, remaining] = split(opening, shape, edge, project);
    if (inside.length < 3) return undefined;
    if (remaining.length >= 3) outside.push(remaining);
    opening = inside;
  }
  return outside;
}

export function cutSurfaceOpenings<T>(geometry: THREE.BufferGeometry,
  candidates: (minX: number, minZ: number, maxX: number, maxZ: number) => readonly T[], project: Project<T>,
  offsetX = 0, offsetZ = 0): void {
  const { index } = geometry;
  const position = geometry.getAttribute('position');
  const attributes = Object.entries(geometry.attributes).map(([name, attribute]) => ({
    name, attribute, appended: [] as number[],
  }));
  const indices = [];
  let changed = false;
  let vertexCount = position.count;

  for (let i = 0, count = index?.count ?? position.count; i < count; i += 3) {
    const ia = index ? index.getX(i) : i;
    const ib = index ? index.getX(i + 1) : i + 1;
    const ic = index ? index.getX(i + 2) : i + 2;
    const ax = position.getX(ia) + offsetX;
    const az = position.getZ(ia) + offsetZ;
    const bx = position.getX(ib) + offsetX;
    const bz = position.getZ(ib) + offsetZ;
    const cx = position.getX(ic) + offsetX;
    const cz = position.getZ(ic) + offsetZ;
    const openings = candidates(Math.min(ax, bx, cx), Math.min(az, bz, cz), Math.max(ax, bx, cx), Math.max(az, bz, cz));
    if (!openings.length) {
      indices.push(ia, ib, ic);
      continue;
    }

    const triangle: Vertex[] = [{ x: ax, z: az, a: 1, b: 0, index: ia },
      { x: bx, z: bz, a: 0, b: 1, index: ib }, { x: cx, z: cz, a: 0, b: 0, index: ic }];
    let polygons = [triangle];
    for (const opening of openings) {
      polygons = polygons.flatMap(polygon => subtractOpening(polygon, opening, project) ?? [polygon]);
    }
    if (polygons.length === 1 && polygons[0] === triangle) {
      indices.push(ia, ib, ic);
      continue;
    }
    changed = true;
    const add = (vertex: Vertex) => {
      if (vertex.index !== undefined) return vertex.index;
      const { a, b } = vertex;
      const c = 1 - a - b;
      for (const { attribute, appended } of attributes) {
        for (let component = 0; component < attribute.itemSize; component++) {
          appended.push(a * attribute.getComponent(ia, component) + b * attribute.getComponent(ib, component)
            + c * attribute.getComponent(ic, component));
        }
      }
      vertex.index = vertexCount++;
      return vertex.index;
    };
    for (const polygon of polygons) {
      const first = polygon[0]!;
      for (let j = 1; j + 1 < polygon.length; j++) {
        const second = polygon[j]!;
        const third = polygon[j + 1]!;
        // Vertex weights preserve the original triangle's area even on a vertical face.
        if (Math.abs((second.a - first.a) * (third.b - first.b) - (third.a - first.a) * (second.b - first.b)) > epsilon) {
          indices.push(add(first), add(second), add(third));
        }
      }
    }
  }
  if (!changed) return;

  for (const { name, attribute, appended } of attributes) {
    const array = new Float32Array(vertexCount * attribute.itemSize);
    if (attribute instanceof THREE.BufferAttribute && attribute.array instanceof Float32Array && !attribute.normalized) {
      array.set(attribute.array);
    } else {
      for (let i = 0; i < attribute.count; i++) {
        for (let component = 0; component < attribute.itemSize; component++) {
          array[i * attribute.itemSize + component] = attribute.getComponent(i, component);
        }
      }
    }
    array.set(appended, attribute.count * attribute.itemSize);
    geometry.setAttribute(name, new THREE.BufferAttribute(array, attribute.itemSize));
  }
  geometry.setIndex(indices);
}
