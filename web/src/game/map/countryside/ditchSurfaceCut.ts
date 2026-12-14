import type * as THREE from 'three';
import { cutSurfaceOpenings, type SurfacePoint } from '../cutSurfaceOpenings';
import type { FieldDitch, FieldDitchPlan } from './fieldDitches';

function project(vertex: SurfacePoint, ditch: FieldDitch, edge: number) {
  const dx = vertex.x - ditch.start.x;
  const dz = vertex.z - ditch.start.z;
  switch (edge) {
    case 0: return dx * ditch.dx + dz * ditch.dz;
    case 1: return ditch.length - dx * ditch.dx - dz * ditch.dz;
    case 2: return ditch.halfWidth - dx * ditch.dz + dz * ditch.dx;
    default: return ditch.halfWidth + dx * ditch.dz - dz * ditch.dx;
  }
}

export function cutDitches(geometry: THREE.BufferGeometry, plan: FieldDitchPlan, offsetX = 0, offsetZ = 0): void {
  if (!plan.runs.length) return;
  cutSurfaceOpenings(geometry, plan.candidates.bind(plan), project, offsetX, offsetZ);
}
