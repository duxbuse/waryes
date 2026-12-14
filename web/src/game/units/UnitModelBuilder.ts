import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

type Point = readonly [x: number, y: number, z: number];
type FootprintPoint = readonly [x: number, z: number];
type Joint = readonly [y: number, z: number];

export interface Mount {
  start: number;
  end: number;
  pivot: Point;
  tip: Point;
  member: number;
  slot: number;
  kind: 'turret' | 'hand' | 'crew' | 'fixed';
}

/** Vertex boundaries and rest positions in the plane of the stride. */
export interface Leg {
  footEnd: number;
  shinEnd: number;
  end: number;
  ankle: Joint;
  knee: Joint;
  hip: Joint;
}

// Baked into the vertex colours once. Team paint is applied per instance.
const PALETTES = {
  sdf: {
    chassis: 0x343537, armor: 0x919986, trim: 0x4c5051, metal: 0xc7b89f, glass: 0x34454b,
    light: 0xffd189, team: 0xffffff, cargo: 0x986a46, power: 0xff9739, edge: 0xc6bea8, cloth: 0x696a52,
  },
  vanguard: {
    chassis: 0x302c31, armor: 0x484154, trim: 0x892b32, metal: 0xada5a4, glass: 0x4b2425,
    light: 0xffbc73, team: 0xffffff, cargo: 0x814537, power: 0xff491d, edge: 0xe5aa57, cloth: 0xe4d2aa,
  },
} as const;

export type UnitModelFaction = keyof typeof PALETTES;
export type UnitModelPaint = keyof (typeof PALETTES)['sdf'] | number;

export interface FormationMember {
  x: number;
  z: number;
  start: number;
  end: number;
  waist?: { split: number; height: number };
}

export class UnitModelBuilder {
  private readonly parts: THREE.BufferGeometry[] = [];
  readonly members: FormationMember[] = [];
  readonly legs: Leg[] = [];
  readonly mounts: Mount[] = [];
  private readonly palette: (typeof PALETTES)[UnitModelFaction];
  private readonly edge: THREE.Color;

  constructor(readonly faction: UnitModelFaction, readonly survivors = Infinity) {
    this.palette = PALETTES[faction];
    this.edge = new THREE.Color(this.palette.edge);
  }

  /** Swept, four-sided crest shared by Vanguard armour and hulls. */
  fin(w: number, h: number, d: number, x: number, y: number, z: number, paint: UnitModelPaint): void {
    const part = new THREE.ConeGeometry(1, 1, 4).translate(0, 0.5, 0);
    part.applyMatrix4(new THREE.Matrix4().makeShear(0, 0, 0, -0.9, 0, 0));
    this.add(part.scale(w / 2, h, d / 2).translate(x, y, z), paint);
  }

  box(w: number, h: number, d: number, x: number, y: number, z: number, paint: UnitModelPaint): void {
    this.add(new THREE.BoxGeometry(w, h, d).translate(x, y, z), paint);
  }

  tabard(w: number, h: number, x: number, y: number, z: number): void {
    const cloth = new THREE.BoxGeometry(w, h, 0.05, 2);
    const p = cloth.getAttribute('position');
    for (let i = 0; i < p.count; i++) {
      if (p.getY(i) < 0 && p.getX(i) !== 0) p.setY(i, -h * 0.27);
      if (p.getX(i) === 0) p.setZ(i, p.getZ(i) + w * 0.16);
    }
    cloth.computeVertexNormals();
    this.add(cloth.translate(x, y, z), 'cloth');
  }

  hull(w: number, h: number, d: number, x: number, y: number, z: number, paint: UnitModelPaint): void {
    // Enamel plates already have an inset border in the material.
    const bevel = paint === 'team' ? 0 : Math.min(w, h, d) * 0.22;
    const halfWidth = w / 2 - bevel;
    const halfDepth = d / 2 - bevel;
    const corner = Math.min(halfWidth, halfDepth) * 0.34;
    const profile = this.createFootprint([
      [-halfWidth + corner, -halfDepth], [halfWidth - corner, -halfDepth],
      [halfWidth, -halfDepth + corner], [halfWidth, halfDepth - corner],
      [halfWidth - corner, halfDepth], [-halfWidth + corner, halfDepth],
      [-halfWidth, halfDepth - corner], [-halfWidth, -halfDepth + corner],
    ]);
    const geometry = new THREE.ExtrudeGeometry(profile, {
      depth: h - bevel * 2,
      bevelEnabled: bevel > 0,
      bevelThickness: bevel,
      bevelSize: bevel,
      bevelSegments: 1,
      steps: 1,
    });
    this.add(geometry.rotateX(Math.PI / 2).translate(x, y + h / 2 - bevel, z), paint);
  }

  slab(points: readonly FootprintPoint[], thickness: number, y: number, paint: UnitModelPaint, rake = 0): void {
    const geometry = new THREE.ExtrudeGeometry(this.createFootprint(points), {
      depth: thickness, bevelEnabled: false, steps: 1,
    });
    geometry.rotateX(Math.PI / 2);
    if (rake) geometry.applyMatrix4(new THREE.Matrix4().makeShear(0, 0, 0, -rake / thickness, 0, 0));
    this.add(geometry.translate(0, y + thickness / 2, 0), paint, false);
  }

  cylinder(
    radiusTop: number, radiusBottom: number, height: number,
    x: number, y: number, z: number, paint: UnitModelPaint, segments = 8,
  ): void {
    this.add(new THREE.CylinderGeometry(radiusTop, radiusBottom, height, segments).translate(x, y, z), paint);
  }

  beam(from: Point, to: Point, radius: number, paint: UnitModelPaint, segments = 8, radiusEnd = radius): void {
    const start = new THREE.Vector3(...from);
    const end = new THREE.Vector3(...to);
    const axis = end.clone().sub(start);
    const geometry = new THREE.CylinderGeometry(radiusEnd, radius, axis.length(), segments);
    const orientation = new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), axis.normalize());
    const center = start.lerp(end, 0.5);
    geometry.applyQuaternion(orientation).translate(center.x, center.y, center.z);
    this.add(geometry, paint);
  }

  sphere(rx: number, ry: number, rz: number, x: number, y: number, z: number, paint: UnitModelPaint): void {
    this.add(new THREE.SphereGeometry(1, 8, 5).scale(rx, ry, rz).translate(x, y, z), paint);
  }

  get vertexCount(): number {
    return this.parts.reduce((sum, part) => sum + part.getAttribute('position').count, 0);
  }

  finishLeg(footEnd: number, shinEnd: number, ankle: Joint, knee: Joint, hip: Joint): void {
    this.legs.push({ footEnd, shinEnd, end: this.vertexCount, ankle, knee, hip });
  }

  mount(start: number, pivot: Point, tip: Point, slot = 0, kind: Mount['kind'] = 'turret'): void {
    this.mounts.push({ start, end: this.vertexCount, pivot, tip, slot, kind, member: this.members.length });
  }

  // Keep the merged mesh in one draw call while tracking the individual figures.
  finishMember(x: number, z: number, waist?: FormationMember['waist']): void {
    this.members.push({ x, z, start: this.members.at(-1)?.end ?? 0, end: this.vertexCount, ...(waist && { waist }) });
  }

  formation(scale: Point, ...positions: FootprintPoint[]): void {
    if (this.faction !== 'sdf') return; // The fallback chassis are shared across factions.
    // Keep survivors in their own slots so they don't drive into the wreck.
    positions = positions.slice(0, this.survivors);
    const vehicle = this.build().scale(...scale);
    const legs = this.legs.splice(0);
    const mounts = this.mounts.splice(0);
    positions.forEach(([x, z], i) => {
      const base = this.vertexCount;
      const place = ([a, b, c]: Point): Point => [a * scale[0] + x, b * scale[1], c * scale[2] + z];
      for (const m of mounts) {
        this.mounts.push({ ...m, start: base + m.start, end: base + m.end,
          pivot: place(m.pivot), tip: place(m.tip), member: i });
      }
      const joint = ([y, forward]: Joint): Joint => [y * scale[1], z + forward * scale[2]];
      for (const leg of legs) {
        this.legs.push({ footEnd: base + leg.footEnd, shinEnd: base + leg.shinEnd, end: base + leg.end,
          ankle: joint(leg.ankle), knee: joint(leg.knee), hip: joint(leg.hip) });
      }
      const copy = i === positions.length - 1 ? vehicle : vehicle.clone();
      this.parts.push(copy.translate(x, 0, z));
      this.finishMember(x, z);
    });
  }

  pair(scale: Point, x: number, z: number): void {
    this.formation(scale, [-x, z], [x, -z]);
  }

  /** Two Vanguard soldiers ride in file. The rear door clears their crests and pauldrons. */
  troopBay(rear: number, front: number, nose: number): void {
    const depth = front - rear;
    const middle = (front + rear) / 2;
    this.slab([
      [-1.28, rear], [1.28, rear], [1.38, rear + 0.34], [1.38, front - 0.47],
      [0.9, front], [-0.9, front], [-1.38, front - 0.47], [-1.38, rear + 0.34],
    ], 2.86, 1.8, 'armor');
    this.hull(2.67, 0.36, depth, 0, 3.2, middle, 'trim');
    this.hull(1.72, 0.15, depth * 0.77, 0, 3.4, middle, 'armor');
    this.hull(1.05, 0.08, 0.82, 0, 3.49, middle - 0.4, 'team');
    const rake = nose - front;
    this.slab([
      [-1.24, front - 1.16], [1.24, front - 1.16], [1.21, front - 0.56],
      [0.57, front + 0.05], [0, front + 0.28], [-0.57, front + 0.05], [-1.21, front - 0.56],
    ], 2.09, 2.08, 'armor', rake);
    this.slab([
      [-0.9, front - 0.28], [0.9, front - 0.28], [0.9, front + 0.06], [0.49, front + 0.54],
      [-0.49, front + 0.54], [-0.9, front + 0.06],
    ], 0.87, 2.46, 'glass', rake * 0.42);
    this.box(0.97, 0.073, 0.12, 0, 2.07, front + 0.53 + rake * 0.42, 'power');
    this.box(2.26, 2.69, 0.12, 0, 1.81, rear - 0.04, 'chassis');
    this.box(2.44, 0.13, 0.33, 0, 0.4, rear - 0.08, 'metal');
    for (const side of [-1, 1]) {
      this.beam([side * 0.98, 3.08, front - 0.18], [side * 0.43, 1.19, nose + 0.06], 0.078, 'edge', 4, 0.03);
      this.box(1.06, 2.49, 0.08, side * 0.56, 1.8, rear - 0.12, 'trim');
      this.box(0.08, 2.36, 0.07, side * 0.15, 1.8, rear - 0.18, 'edge');
      this.box(0.085, 0.58, 0.1, side * 1.21, 2.68, rear - 0.04, 'power');
    }
    this.hull(0.7, 0.78, 0.12, 0, 1.93, rear - 0.23, 'team');
  }

  add(source: THREE.BufferGeometry, paint: UnitModelPaint, highlightEdges = true): void {
    const geometry = source.index ? source.toNonIndexed() : source;
    if (geometry !== source) source.dispose();
    geometry.clearGroups();
    const positions = geometry.getAttribute('position');
    const normals = geometry.getAttribute('normal');
    const count = positions.count;
    const tint = new THREE.Color(typeof paint === 'number' ? paint : this.palette[paint]);
    const colors = new Float32Array(count * 3);
    const paintWeights = new Float32Array(count * 2);
    const plated = paint === 'armor' || paint === 'trim' || paint === 'chassis';
    // The second paint channel is signed: positive for patina, negative for light.
    const weight = plated ? 0.8 : paint === 'light' || paint === 'power' ? -1 : 0;
    const shade = new THREE.Color();
    geometry.computeBoundingBox();
    const bounds = geometry.boundingBox!;
    const span = bounds.getSize(new THREE.Vector3());
    const uv = geometry.getAttribute('uv');
    // Project the crest across the broad face, including raised and vertical plates.
    const thin = Math.min(span.x, span.y, span.z);
    for (let index = 0; index < count; index++) {
      const height = (positions.getY(index) - bounds.min.y) / span.y;
      const up = normals.getY(index);
      shade.copy(tint);
      if (paint === 'team') {
        const x = (positions.getX(index) - bounds.min.x) / span.x;
        const z = (positions.getZ(index) - bounds.min.z) / span.z;
        uv.setXY(index, thin === span.x ? z : x, thin === span.y ? z : height);
        paintWeights[index * 2] = 1;
      } else if (plated || paint === 'glass' || paint === 'metal') {
        // Soot in the lower recesses and exposed metal on the upper chamfers.
        shade.multiplyScalar(0.46 + height * 0.68);
        if (highlightEdges && up > 0.35 && up < 0.95) shade.lerp(this.edge, paint === 'chassis' ? 0.18 : 0.64);
        if (paint === 'glass' && up > 0.95) shade.lerp(this.edge, 0.18);
      }
      shade.toArray(colors, index * 3);
      paintWeights[index * 2 + 1] = weight;
    }
    geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    geometry.setAttribute('unitPaint', new THREE.BufferAttribute(paintWeights, 2));
    this.parts.push(geometry);
  }

  build(): THREE.BufferGeometry {
    const geometry = mergeGeometries(this.parts);
    for (const part of this.parts) part.dispose();
    this.parts.length = 0;
    if (!geometry) throw new Error('Unit model needs compatible geometry parts');
    return geometry;
  }

  private createFootprint(points: readonly FootprintPoint[]): THREE.Shape {
    return new THREE.Shape(points.map(([x, z]) => new THREE.Vector2(x, z)));
  }
}
