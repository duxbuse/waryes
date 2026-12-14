import type { UrbanBuildingForm } from '@shared/maps/urban/urbanCityProfiles';
import type { Building } from '../../../data/types';
import type { Point3 } from './urbanGeometry';

export type PaintFace = (points: readonly Point3[], tint: number) => void;

interface BuildingPaint {
  wall: number;
  roof: number;
  casing: number;
  fascia: number;
}

export function drawBuildingBox(face: PaintFace, minX: number, minZ: number, maxX: number, maxZ: number,
  from: number, to: number, walls: number, top: number): void {
  face([[minX, from, maxZ], [maxX, from, maxZ], [maxX, to, maxZ], [minX, to, maxZ]], walls);
  face([[maxX, from, maxZ], [maxX, from, minZ], [maxX, to, minZ], [maxX, to, maxZ]], walls);
  face([[maxX, from, minZ], [minX, from, minZ], [minX, to, minZ], [maxX, to, minZ]], walls);
  face([[minX, from, minZ], [minX, from, maxZ], [minX, to, maxZ], [minX, to, minZ]], walls);
  face([[minX, to, maxZ], [maxX, to, maxZ], [maxX, to, minZ], [minX, to, minZ]], top);
}

function rectangle(width: number, depth: number, height: number): [Point3, Point3, Point3, Point3] {
  return [[-width, height, depth], [width, height, depth], [width, height, -depth], [-width, height, -depth]];
}

function skin(face: PaintFace, bottom: readonly Point3[], top: readonly Point3[], tint: number): void {
  for (let i = 0; i < bottom.length; i++) {
    const next = (i + 1) % bottom.length;
    face([bottom[i]!, bottom[next]!, top[next]!, top[i]!], tint);
  }
}

export function paintUrbanRoof(face: PaintFace, building: Building, paint: BuildingPaint,
  form: UrbanBuildingForm, detailed: boolean): void {
  const w = building.width / 2;
  const d = building.depth / 2;
  const y = building.height;
  const pitch = form.roofPitch ?? 1;
  const rise = Math.min(3, Math.min(w, d) * 0.44) * pitch;
  const { wall, roof, casing } = paint;

  switch (form.roof) {
    case 'terrace': {
      const top = rectangle(w, d, y + 0.60 * pitch);
      skin(face, rectangle(w, d, y), top, wall);
      if (detailed) {
        const inside = rectangle(w - 0.23, d - 0.23, y + 0.60 * pitch);
        skin(face, top, inside, casing);
        skin(face, inside, rectangle(w - 0.23, d - 0.23, y), wall);
        drawBuildingBox(face, -w * 0.24, -d * 0.67, w * 0.18, -d * 0.22, y, y + 0.72, wall, roof);
      }
      break;
    }
    case 'gable': {
      const front: Point3 = [0, y + rise, d + 0.20];
      const back: Point3 = [0, y + rise, -d - 0.20];
      const [a, b, c, e] = rectangle(w + 0.20, d + 0.20, y);
      face([b, c, back, front], roof);
      face([e, a, front, back], roof);
      face([[-w, y, d], [w, y, d], [0, y + rise, d]], wall);
      face([[w, y, -d], [-w, y, -d], [0, y + rise, -d]], wall);
      break;
    }
    case 'hip': {
      const [a, b, c, e] = rectangle(w + 0.24, d + 0.24, y);
      const x = Math.max(0.24, w - Math.min(w, d) * 0.68);
      const left: Point3 = [-x, y + rise, 0];
      const right: Point3 = [x, y + rise, 0];
      face([a, b, right, left], roof);
      face([b, c, right], roof);
      face([c, e, left, right], roof);
      face([e, a, left], roof);
      break;
    }
    case 'eaves': {
      const outer = rectangle(w + 0.38, d + 0.42, y + 0.15);
      const shoulder = rectangle(w + 0.21, d * 0.58, y + rise * 0.35);
      if (detailed) skin(face, rectangle(w + 0.38, d + 0.42, y + 0.02), outer, casing);
      skin(face, outer, shoulder, roof);
      const left: Point3 = [-w, y + rise, 0];
      const right: Point3 = [w, y + rise, 0];
      face([shoulder[0], shoulder[1], right, left], roof);
      face([shoulder[1], shoulder[2], right], wall);
      face([shoulder[2], shoulder[3], left, right], roof);
      face([shoulder[3], shoulder[0], left], wall);
      if (detailed) drawBuildingBox(face, -w, -0.15, w, 0.15, y + rise - 0.06, y + rise + 0.16, casing, roof);
      break;
    }
    case 'mansard': {
      const bottom = rectangle(w + 0.12, d + 0.12, y + 0.16);
      const shoulder = rectangle(w * 0.79, d * 0.77, y + rise * 0.82);
      const top = rectangle(w * 0.62, d * 0.60, y + rise);
      if (detailed) skin(face, rectangle(w + 0.12, d + 0.12, y), bottom, casing);
      skin(face, bottom, shoulder, roof);
      skin(face, shoulder, top, roof);
      face(top, roof);
      if (detailed) {
        for (const x of [-w * 0.48, w * 0.48]) {
          const z = d * 0.89;
          drawBuildingBox(face, x - 0.37, z - 0.59, x + 0.37, z + 0.10, y + 0.22,
            y + rise * 0.62, casing, casing);
          face([[x - 0.25, y + 0.37, z + 0.11], [x + 0.25, y + 0.37, z + 0.11],
            [x + 0.25, y + rise * 0.51, z + 0.11], [x - 0.25, y + rise * 0.51, z + 0.11]], 0x435457);
        }
      }
      break;
    }
    case 'setback': {
      const first = y + rise * 0.80;
      const crown = first + rise * 0.63;
      drawBuildingBox(face, -w * 0.84, -d * 0.85, w * 0.84, d * 0.85, y, first, wall, roof);
      drawBuildingBox(face, -w * 0.62, -d * 0.60, w * 0.62, d * 0.60, first, crown, casing, roof);
      if (detailed) {
        for (const x of [-w * 0.50, 0, w * 0.50]) {
          face([[x - 0.31, y + 0.33, d * 0.85 + 0.014], [x + 0.31, y + 0.33, d * 0.85 + 0.014],
            [x + 0.31, first - 0.19, d * 0.85 + 0.014], [x - 0.31, first - 0.19, d * 0.85 + 0.014]], 0x50626d);
        }
      }
      break;
    }
  }
}

const windows: Record<UrbanBuildingForm['frontage'], { spacing: number; width: number; top: number }> = {
  arcade: { spacing: 3.3, width: 0.33, top: 0.77 },
  balcony: { spacing: 3.7, width: 0.31, top: 0.83 },
  screen: { spacing: 2.7, width: 0.31, top: 0.73 },
  timber: { spacing: 2.5, width: 0.35, top: 0.72 },
  brick: { spacing: 2.8, width: 0.22, top: 0.79 },
  glass: { spacing: 2.4, width: 0.41, top: 0.91 },
  bands: { spacing: 3.3, width: 0.40, top: 0.76 },
  stone: { spacing: 3.6, width: 0.24, top: 0.83 },
  stoop: { spacing: 2.7, width: 0.25, top: 0.78 },
};

const glazing = [0x282428, 0x364046, 0x463532, 0x202127];

/** Sparse banks of firelight, fixed to the building even as its level of detail changes. */
export function windowTint(building: Building, side: number, story: number, bay: number): number {
  const pane = Math.abs(Math.round(building.x * 7 + building.z * 11) + side * 13 + story * 31 + bay * 5);
  return pane % 9 === 0 ? 0xff963e : glazing[pane % glazing.length]!;
}

export function paintUrbanFacade(face: PaintFace, building: Building, paint: BuildingPaint,
  form: UrbanBuildingForm, side: number): void {
  const w = building.width / 2;
  const d = building.depth / 2;
  const corners = [[-w, d], [w, d], [w, -d], [-w, -d]] as const;
  const [ax, az] = corners[side]!;
  const [bx, bz] = corners[(side + 1) % corners.length]!;
  const span = Math.hypot(bx - ax, bz - az);
  const dx = (bx - ax) / span;
  const dz = (bz - az) / span;
  const at = (run: number, y: number, out: number): Point3 => [ax + dx * run - dz * out, y, az + dz * run + dx * out];
  const panel = (from: number, to: number, bottom: number, top: number, tint: number, out = 0.052) => {
    face([at(from, bottom, out), at(to, bottom, out), at(to, top, out), at(from, top, out)], tint);
  };
  const band = (from: number, to: number, bottom: number, top: number, depth: number, tint: number) => {
    panel(from, to, bottom, top, tint, depth);
    face([at(from, top, depth), at(to, top, depth), at(to, top, 0), at(from, top, 0)], tint);
    face([at(from, bottom, 0), at(from, bottom, depth), at(from, top, depth), at(from, top, 0)], tint);
    face([at(to, bottom, depth), at(to, bottom, 0), at(to, top, 0), at(to, top, depth)], tint);
  };
  const arch = (center: number, radius: number, bottom: number, spring: number, tint: number, out: number) => {
    panel(center - radius, center + radius, bottom, spring, tint, out);
    const start = at(center, spring, out);
    for (let piece = 0; piece < 6; piece++) {
      const a = piece * Math.PI / 6;
      const b = (piece + 1) * Math.PI / 6;
      face([start, at(center + Math.cos(a) * radius, spring + Math.sin(a) * radius, out),
        at(center + Math.cos(b) * radius, spring + Math.sin(b) * radius, out)], tint);
    }
  };

  const street = side === 0;
  const stories = Math.max(1, Math.min(building.floors ?? Math.round(building.height / 3.2), form.floors?.[1] ?? 10));
  const floor = building.height / stories;
  const { frontage } = form;
  const { casing } = paint;
  const window = windows[frontage];
  const bays = Math.max(2, Math.min(9, Math.round(span / window.spacing)));
  const bay = span / bays;
  const doorBay = Math.floor((bays - 1) / 2);
  panel(0, span, 0, Math.min(0.49, floor * 0.20), 0x827769, 0.022);
  if ((side === 1 || side === 3) && building.subtype === 'row_house') return;

  for (let story = 0; story < stories; story++) {
    const level = story * floor;
    const ground = story === 0;
    const sill = level + floor * (frontage === 'glass' ? 0.13 : 0.25);
    const top = level + floor * window.top;
    for (let i = 0; i < bays; i++) {
      const center = bay * (i + 0.5);
      const shade = windowTint(building, side, story, i);
      const half = window.width * bay;
      const left = center - half;
      const right = center + half;
      if (frontage === 'arcade' && street && ground) {
        const radius = Math.min(half, floor * 0.28);
        const spring = floor * 0.48;
        arch(center, radius + 0.11, 0.025, spring, casing, 0.060);
        arch(center, radius, 0.045, spring, i === doorBay ? 0x463a32 : shade, 0.075);
      } else if (ground && street && i === doorBay && frontage !== 'glass') {
        const threshold = frontage === 'stoop' ? 0.68 : 0;
        panel(left - 0.12, right + 0.12, threshold, floor * 0.78, casing, 0.062);
        panel(left + 0.03, right - 0.03, threshold, floor * 0.73, 0x494138, 0.077);
      } else {
        const retail = street && ground && building.category === 'commercial';
        const bottom = retail ? 0.25 : sill;
        panel(left - 0.08, right + 0.08, bottom - 0.06, top + 0.06, casing);
        panel(left, right, bottom, top, shade, 0.069);
        if (street && frontage === 'screen') {
          for (const split of [-0.45, 0.16]) {
            const rib = center + half * split;
            panel(rib - 0.035, rib + 0.035, bottom, top, casing, 0.083);
          }
        }
      }
    }

    if (!street) continue;
    if (frontage === 'balcony' && !ground) {
      const height = level + floor * 0.17;
      const start = span * 0.15;
      const end = span * 0.85;
      band(start, end, height - 0.16, height, 0.77, casing);
      panel(start, end, height + 0.08, height + 0.20, casing, 0.77);
      panel(start, end, height + 0.57, height + 0.66, casing, 0.77);
      for (let i = 0; i <= bays; i++) {
        const rail = start + (end - start) * i / bays;
        panel(rail - 0.035, rail + 0.035, height + 0.08, height + 0.65, casing, 0.77);
      }
    } else if (frontage === 'bands' || frontage === 'glass' || frontage === 'timber' ||
      (frontage === 'brick' || frontage === 'stone') && (ground || story === stories - 1)) {
      const cornice = level + floor * (frontage === 'glass' ? 0.96 : 0.88);
      band(0.09, span - 0.09, cornice - 0.10, cornice + 0.02, frontage === 'bands' ? 0.34 : 0.15, casing);
    }
  }

  if (!street) return;
  if (frontage === 'stoop') {
    const width = Math.min(bay * 0.45, 0.85);
    const center = bay * (doorBay + 0.5);
    for (let step = 0; step < 3; step++) {
      band(center - width, center + width, step * 0.22, (step + 1) * 0.22, 1.03 - step * 0.28, casing);
    }
  }
  if (frontage === 'timber' || frontage === 'stone' || frontage === 'brick') {
    for (let i = 1; i < bays; i++) {
      const pier = i * bay;
      const half = frontage === 'timber' ? 0.087 : 0.14;
      band(pier - half, pier + half, 0.33, building.height - 0.32, 0.12, casing);
    }
  }
  if (building.category === 'commercial' && frontage !== 'glass' && frontage !== 'arcade') {
    panel(0.23, span - 0.23, floor * 0.84, floor * 0.94, paint.fascia, 0.16);
  }
}
