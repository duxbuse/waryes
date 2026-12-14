import { Color } from 'three';
import type { Building } from '../../../data/types';
import type { TextureTier } from '../../textures/textureManifest';
import { landscapeRandom } from '../countryside/landscape';
import type { PaintFace } from './urbanBuildingForms';
import type { Point3 } from './urbanGeometry';

/** A broken foundation, low wall remnants and fragments of the building's own masonry and roof. */
export function paintUrbanBuildingRubble(face: PaintFace, building: Building,
  style: { wall: number; roof: number }, seed: number, tier: TextureTier): void {
  const w = building.width / 2;
  const d = building.depth / 2;
  const rise = Math.min(2.15, building.height * 0.34, Math.min(w, d) * 0.68);
  const random = (n: number, offset: number) => landscapeRandom(seed ^ 0x476e7a ^ n,
    Math.round(building.x * 7) + offset, Math.round(building.z * 7) - offset);
  const masonry = new Color(style.wall).lerp(new Color(0x64564d), 0.37);
  const roofing = new Color(style.roof).lerp(new Color(0x645c55), 0.28);
  const rim: Point3[] = [[-w * 0.89, 0, d * 0.94], [w * 0.17, 0, d], [w * 0.96, 0, d * 0.86],
    [w, 0, -d * 0.19], [w * 0.86, 0, -d], [-w * 0.11, 0, -d * 0.86], [-w, 0, -d * 0.91], [-w * 0.86, 0, d * 0.13]];
  const center: Point3 = [w * 0.11, rise * 0.30, -d * 0.09];
  const tint = new Color();
  for (let i = 0; i < rim.length; i++) {
    face([rim[i]!, rim[(i + 1) % rim.length]!, center],
      tint.copy(masonry).multiplyScalar(0.63 + 0.22 * random(i, 2)).getHex());
  }

  // The largest fragments stay at the broken perimeter, with smaller masonry across the slab.
  const fragments = tier === 'high' ? 22 : 12;
  for (let i = 0; i < fragments; i++) {
    const wall = i < 4;
    const long = (i + Math.floor(random(0, 9) * 2)) % 2 === 0;
    const halfX = w * (wall && long ? 0.16 + random(i, 3) * 0.17 : 0.05 + random(i, 3) * 0.10);
    const halfZ = d * (wall && !long ? 0.16 + random(i, 4) * 0.17 : 0.05 + random(i, 4) * 0.10);
    const xRatio = wall && !long ? (i < 2 ? -0.91 : 0.89) : random(i, 5) * 1.7 - 0.85;
    const zRatio = wall && long ? (i < 2 ? -0.90 : 0.87) : random(i, 6) * 1.7 - 0.85;
    const x = (w - halfX) * xRatio;
    const z = (d - halfZ) * zRatio;
    const height = rise * (wall ? 0.69 + random(i, 7) * 0.31 : 0.25 + random(i, 7) * 0.35);
    const color = i % 3 === 2 && !wall ? roofing : masonry;
    const base: Point3[] = [[x - halfX, 0, z + halfZ * 0.64], [x + halfX * 0.92, 0, z + halfZ],
      [x + halfX, 0, z - halfZ * 0.78], [x - halfX * 0.74, 0, z - halfZ]];
    const top: Point3[] = base.map(([bx, , bz], corner) => [
      x + (bx - x) * (wall ? 0.86 : 0.48 + random(i, 11 + corner) * 0.28),
      height * (0.47 + random(i, 16 + corner) * 0.53), z + (bz - z) * (wall ? 0.86 : 0.67),
    ]);
    for (let corner = 0; corner < base.length; corner++) {
      const next = (corner + 1) % base.length;
      face([base[corner]!, base[next]!, top[next]!, top[corner]!],
        tint.copy(color).multiplyScalar(0.77 + random(i, 19 + corner) * 0.21).getHex());
    }
    face(top, tint.copy(color).multiplyScalar(0.94 + random(i, 24) * 0.22).getHex());
  }
}
