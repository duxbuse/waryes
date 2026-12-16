import * as THREE from 'three';
import type { Unit } from '../units/Unit';
import type { Game } from '../../core/Game';

type PathMesh = THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;

interface Segment {
  unit: Unit;
  start: THREE.Vector3;
  target: THREE.Vector3;
  ribbon: PathMesh;
  marker?: PathMesh;
  age: number;
}

const colors: Record<string, number> = {
  move: 0x00ff00,
  attack: 0xff8800,
  attackMove: 0xff8800,
  hunt: 0xff0000,
  reverse: 0x00aaff,
  fast: 0x00ff88,
  fastMove: 0x00ff88,
  unload: 0xffff00,
  garrison: 0xaa00ff,
  mount: 0xffaa00,
};
const dashed = new Set(['attack', 'attackMove', 'hunt']);
const fadeSeconds = 8;

/** Each route leg owns one terrain-following mesh, regardless of the number of dashes. */
export class PathRenderer {
  private readonly paths = new Map<string, Segment[]>();
  private readonly preOrders = new Map<string, Segment[]>();

  constructor(
    private readonly scene: THREE.Scene,
    private readonly game: Game,
  ) {}

  private ribbon(
    start: THREE.Vector3,
    end: THREE.Vector3,
    color: number,
    isDashed: boolean,
    planned: boolean,
  ): PathMesh {
    const dx = end.x - start.x;
    const dz = end.z - start.z;
    const distance = Math.hypot(dx, dz);
    const halfWidth = planned ? 0.125 : 0.15;
    const px = (-dz * halfWidth) / (distance || 1);
    const pz = (dx * halfWidth) / (distance || 1);
    // Limit the cost of long orders per unit, retaining close-range detail.
    const spacing = Math.max(planned ? 3 : isDashed ? 2.25 : 2, distance / 2048);
    const length = isDashed ? (spacing * 2) / 3 : spacing;
    const count = Math.max(1, Math.ceil(distance / spacing));
    const vertices = new Float32Array(count * 12);
    const indices = new Uint16Array(count * 6);
    const pair = (offset: number, along: number) => {
      const t = Math.min(1, along / (distance || 1));
      const x = start.x + dx * t,
        z = start.z + dz * t;
      const y = this.game.getElevationAt(x, z) + (planned ? 0.7 : 0.5);
      vertices[offset] = x - px;
      vertices[offset + 1] = y;
      vertices[offset + 2] = z - pz;
      vertices[offset + 3] = x + px;
      vertices[offset + 4] = y;
      vertices[offset + 5] = z + pz;
    };
    for (let i = 0; i < count; i++) {
      pair(i * 12, i * spacing);
      pair(i * 12 + 6, i * spacing + length);
      const v = i * 4;
      indices.set([v, v + 1, v + 2, v + 1, v + 3, v + 2], i * 6);
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.BufferAttribute(vertices, 3));
    geometry.setIndex(new THREE.BufferAttribute(indices, 1));
    const material = new THREE.MeshBasicMaterial({
      color,
      transparent: true,
      opacity: planned ? 0.6 : 0.8,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    material.forceSinglePass = true;
    const ribbon = new THREE.Mesh(geometry, material);
    ribbon.renderOrder = planned ? 99 : 100;
    return ribbon;
  }

  private addSegment(
    unit: Unit,
    start: THREE.Vector3,
    target: THREE.Vector3,
    type: string,
    mark: boolean,
    planned = false,
  ): void {
    const color = colors[type] ?? 0x00ff00;
    const ribbon = this.ribbon(start, target, color, planned || dashed.has(type), planned);
    const segment: Segment = { unit, start: start.clone(), target: target.clone(), ribbon, age: 0 };
    this.scene.add(ribbon);
    if (mark) {
      const marker = new THREE.Mesh(
        new THREE.SphereGeometry(0.4, 8, 6),
        new THREE.MeshBasicMaterial({ color, transparent: true, opacity: 0.7 }),
      );
      marker.position.set(target.x, this.game.getElevationAt(target.x, target.z) + 0.5, target.z);
      this.scene.add(marker);
      segment.marker = marker;
    }
    const routes = planned ? this.preOrders : this.paths;
    const route = routes.get(unit.id) ?? [];
    route.push(segment);
    routes.set(unit.id, route);
  }

  updatePathQueue(unit: Unit, commands: Array<{ type: string; target?: THREE.Vector3 }>, append = false): void {
    if (!append) this.clearPath(unit.id);
    if (unit.ownerId !== 'player') return;
    const route = this.paths.get(unit.id);
    if (route) for (const segment of route) segment.age = 0;
    let start = route?.at(-1)?.target ?? unit.position;
    for (const { type, target } of commands) {
      if (!target) continue;
      this.addSegment(unit, start, target, type, true);
      start = target;
    }
  }

  showPreOrderPath(unit: Unit, start: THREE.Vector3, target: THREE.Vector3, commandType = 'move'): void {
    if (unit.ownerId === 'player') this.addSegment(unit, start, target, commandType, true, true);
  }

  private remove({ ribbon, marker }: Segment): void {
    this.scene.remove(ribbon);
    ribbon.geometry.dispose();
    ribbon.material.dispose();
    if (marker) {
      this.scene.remove(marker);
      marker.geometry.dispose();
      marker.material.dispose();
    }
  }

  clearPreOrderPaths(id: string): void {
    this.preOrders.get(id)?.forEach((segment) => this.remove(segment));
    this.preOrders.delete(id);
  }

  clearAllPreOrderPaths(): void {
    for (const id of this.preOrders.keys()) this.clearPreOrderPaths(id);
  }

  clearPath(id: string): void {
    this.paths.get(id)?.forEach((segment) => this.remove(segment));
    this.paths.delete(id);
  }

  update(dt = 1 / 60): void {
    for (const [id, route] of this.paths) {
      const first = route[0]!;
      if (first.age + dt >= fadeSeconds) {
        this.clearPath(id);
        continue;
      }
      for (const segment of route) {
        segment.age += dt;
        const fade = 1 - segment.age / fadeSeconds;
        segment.ribbon.material.opacity = 0.8 * fade;
        if (segment.marker) segment.marker.material.opacity = 0.7 * fade;
      }
      const { unit, start, target, ribbon } = first;
      const p = unit.position;
      if ((p.x - target.x) ** 2 + (p.z - target.z) ** 2 < 4) {
        this.remove(route.shift()!);
        if (!route.length) this.paths.delete(id);
        continue;
      }
      // Clip completed quads using an index offset. No vertex buffer uploads while moving.
      const dx = target.x - start.x,
        dz = target.z - start.z;
      const fraction = THREE.MathUtils.clamp(
        ((p.x - start.x) * dx + (p.z - start.z) * dz) / (dx * dx + dz * dz || 1),
        0,
        1,
      );
      const indices = ribbon.geometry.index!.count;
      const offset = Math.floor((fraction * indices) / 6) * 6;
      ribbon.geometry.setDrawRange(offset, indices - offset);
    }
  }

  clearAll(): void {
    for (const id of this.paths.keys()) this.clearPath(id);
    this.clearAllPreOrderPaths();
  }

  dispose(): void {
    this.clearAll();
  }
}
