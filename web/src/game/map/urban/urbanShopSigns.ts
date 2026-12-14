import * as THREE from 'three';
import type { UrbanShopSigns } from '@shared/maps/urban/urbanStreetscapes';
import type { Building } from '../../../data/types';
import type { TextureTier } from '../../textures/textureManifest';
import { landscapeRandom } from '../countryside/landscape';
import type { SurfaceResources } from '../countryside/types';
import { drawBuildingBox } from './urbanBuildingForms';
import type { Point3, UrbanGeometry } from './urbanGeometry';

type TexturePoint = readonly [u: number, v: number];
type TextureRect = readonly [TexturePoint, TexturePoint, TexturePoint, TexturePoint];
type AtlasSlot = readonly [left: number, top: number, right: number, bottom: number];

const labelSlot: AtlasSlot = [0.04, 0.07, 0.96, 0.57];
const badgeSlot: AtlasSlot = [0.37, 0.64, 0.63, 0.95];
const edgeSlot: AtlasSlot = [0.07, 0.80, 0.12, 0.90];
const defaultLabels = ['MARKET', 'CAFÉ', 'BAKERY'] as const;
const shopUses = ['shop', 'inn', 'market_hall', 'department_store'];

function shopIcon(context: CanvasRenderingContext2D, index: number, x: number, y: number, radius: number): void {
  const r = radius;
  context.lineWidth = Math.max(1, r * 0.16);
  if (index === 0) {
    context.beginPath();
    context.moveTo(x - r, y - r * 0.30);
    context.lineTo(x - r * 0.65, y + r * 0.63);
    context.lineTo(x + r * 0.65, y + r * 0.63);
    context.lineTo(x + r, y - r * 0.30);
    context.closePath();
    context.stroke();
    context.beginPath();
    context.moveTo(x - r * 0.45, y - r * 0.30);
    context.lineTo(x, y - r * 0.82);
    context.lineTo(x + r * 0.45, y - r * 0.30);
    context.stroke();
  } else if (index === 1) {
    context.strokeRect(x - r * 0.78, y - r * 0.40, r * 1.33, r * 0.90);
    context.beginPath();
    context.arc(x + r * 0.60, y, r * 0.31, -Math.PI / 2, Math.PI / 2);
    context.moveTo(x - r, y + r * 0.77);
    context.lineTo(x + r * 0.76, y + r * 0.77);
    context.stroke();
  } else {
    context.beginPath();
    context.arc(x, y, r * 0.77, 0, Math.PI * 2);
    context.moveTo(x - r * 0.40, y + r * 0.19);
    context.lineTo(x, y - r * 0.22);
    context.lineTo(x + r * 0.40, y + r * 0.19);
    context.stroke();
  }
}

function hasLocalGlyphs(context: CanvasRenderingContext2D, label: string): boolean {
  const missing = context.measureText('\u{10FFFF}');
  if (!Number.isFinite(missing.actualBoundingBoxAscent)) return true;
  return [...label].every(character => {
    if (!/[^\u0000-\u024F]/u.test(character) || !/\p{Letter}/u.test(character)) return true;
    const measured = context.measureText(character);
    return measured.width !== missing.width || measured.actualBoundingBoxAscent !== missing.actualBoundingBoxAscent
      || measured.actualBoundingBoxDescent !== missing.actualBoundingBoxDescent
      || measured.actualBoundingBoxLeft !== missing.actualBoundingBoxLeft
      || measured.actualBoundingBoxRight !== missing.actualBoundingBoxRight;
  });
}

function drawAtlasTile(context: CanvasRenderingContext2D, theme: UrbanShopSigns, index: number, width: number, height: number): void {
  const background = theme.backgrounds[index]!;
  const [r, g, b] = [background >> 16, (background >> 8) & 255, background & 255];
  const ink = (r * 0.2126 + g * 0.7152 + b * 0.0722) > 140 ? '#222a2c' : '#fff1d4';
  const plaque = theme.style === 'painted' ? 'Georgia, serif' : 'system-ui, sans-serif';
  const font = (size: number) => `700 ${size}px ${plaque}`;
  const letterSize = height * 0.32;
  context.font = font(letterSize);
  const local = theme.labels[index]!;
  const label = hasLocalGlyphs(context, local) ? local : theme.fallback?.[index] ?? defaultLabels[index]!;
  const rtl = /\p{Script=Arabic}/u.test(label);

  context.fillStyle = `#${background.toString(16).padStart(6, '0')}`;
  context.fillRect(0, 0, width, height);
  context.fillStyle = ink;
  context.strokeStyle = ink;
  context.lineWidth = Math.max(1, height * (theme.style === 'lightbox' ? 0.031 : 0.011));
  context.strokeRect(width * 0.051, height * 0.092, width * 0.898, height * 0.456);
  context.strokeRect(width * 0.379, height * 0.657, width * 0.242, height * 0.275);
  shopIcon(context, index, width * (rtl ? 0.86 : 0.14), height * 0.32, height * 0.11);
  shopIcon(context, index, width * 0.50, height * 0.795, height * 0.095);
  const measured = context.measureText(label).width;
  context.font = font(letterSize * Math.min(1, width * 0.66 / Math.max(1, measured)));
  context.direction = rtl ? 'rtl' : 'ltr';
  context.textAlign = 'center';
  context.textBaseline = 'middle';
  context.fillText(label, width * (rtl ? 0.43 : 0.57), height * 0.33);
}

function atlasRect(index: number, [left, top, right, bottom]: AtlasSlot): TextureRect {
  const x = index % 2;
  const y = Math.floor(index / 2);
  const u0 = (x + left) / 2, u1 = (x + right) / 2;
  const v0 = 1 - (y + bottom) / 2, v1 = 1 - (y + top) / 2;
  return [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
}

export function isUrbanStorefront(building: Building): boolean {
  return building.type === 'shop' && building.width >= 2.2 && building.height >= 2.8
    && (building.category === 'commercial' || building.category === undefined)
    && (building.subtype === undefined || shopUses.includes(building.subtype));
}

export function createUrbanShopSigns(theme: UrbanShopSigns, tier: TextureTier, resources: SurfaceResources) {
  if (typeof document === 'undefined') return undefined;
  const canvas = document.createElement('canvas');
  const width = tier === 'high' ? 256 : 128;
  const height = width / 2;
  canvas.width = width * 2;
  canvas.height = height * 2;
  const context = canvas.getContext('2d');
  if (!context) return undefined;
  for (let index = 0; index < theme.labels.length; index++) {
    context.save();
    context.translate(index % 2 * width, Math.floor(index / 2) * height);
    drawAtlasTile(context, theme, index, width, height);
    context.restore();
  }

  const map = new THREE.CanvasTexture(canvas);
  map.name = 'urban-shop-sign-atlas';
  map.colorSpace = THREE.SRGBColorSpace;
  map.anisotropy = tier === 'high' ? 4 : 2;
  const material = new THREE.MeshLambertMaterial({ map, vertexColors: true, fog: true });
  material.name = 'urban-shop-sign-material';
  if (theme.style === 'lightbox') {
    material.emissive.setHex(0xffffff);
    material.emissiveMap = map;
    material.emissiveIntensity = 0.24;
  }
  resources.textures.add(map);
  resources.materials.add(material);
  const storefrontRows = new Map<string, { x: number; z: number; label: number }>();

  function paint(geometry: UrbanGeometry, building: Building, origin: THREE.Vector3, seed: number): void {
    const random = landscapeRandom(seed ^ 0x61f4, Math.round(building.x * 5), Math.round(building.z * 5));
    const yaw = building.rotation ?? 0;
    let label = building.subtype === 'inn' ? 1 : Math.floor(random * theme.labels.length);
    if (building.urbanBlockId) {
      const facing = THREE.MathUtils.euclideanModulo(Math.round(yaw / (Math.PI / 2)), 4);
      const row = `${building.urbanBlockId}:${facing}`;
      const neighbor = storefrontRows.get(row);
      if (neighbor?.label === label && Math.hypot(neighbor.x - building.x, neighbor.z - building.z) < 16) {
        label = (label + (random < 0.5 ? 1 : 2)) % theme.labels.length;
      }
      storefrontRows.set(row, { x: building.x, z: building.z, label });
    }
    const cos = Math.cos(yaw), sin = Math.sin(yaw);
    const transform = ([x, y, z]: Point3): Point3 =>
      [origin.x + x * cos + z * sin, origin.y + y, origin.z - x * sin + z * cos];
    const face = (points: readonly Point3[], slot: AtlasSlot, tint = 0xffffff) =>
      geometry.face(points.map(transform), tint, atlasRect(label, slot));

    const floor = building.height / Math.max(1, building.floors ?? Math.round(building.height / 3.1));
    const highBoard = theme.style === 'lightbox' || theme.style === 'blade';
    const boardHeight = THREE.MathUtils.clamp(floor * (highBoard ? 0.27 : 0.23), 0.57, 0.93);
    const halfWidth = Math.min(building.width * 0.43, boardHeight * 2.6, theme.style === 'painted' ? 2.5 : 2.1);
    const y0 = Math.max(1.95, floor * 0.77);
    const y1 = Math.min(y0 + boardHeight, building.height - 0.10);
    const wall = building.depth / 2;
    const backing = wall + (theme.style === 'painted' ? 0.153 : 0.025);
    const front = wall + (theme.style === 'painted' ? 0.178 : 0.284);
    const tilt = theme.style === 'painted' ? 0 : 0.09;
    const a = [-halfWidth, y0, front] as const, b = [halfWidth, y0, front] as const;
    const c = [halfWidth, y1, front - tilt] as const, d = [-halfWidth, y1, front - tilt] as const;
    face([a, b, c, d], labelSlot);
    face([d, c, [halfWidth, y1, backing], [-halfWidth, y1, backing]], edgeSlot, 0xb2b2b2);
    face([[halfWidth, y0, backing], [halfWidth, y1, backing], c, b], edgeSlot, 0x929292);
    face([[-halfWidth, y0, backing], a, d, [-halfWidth, y1, backing]], edgeSlot, 0x929292);
    face([[-halfWidth, y0, backing], [halfWidth, y0, backing], b, a], edgeSlot, 0x747474);

    if (theme.style === 'blade' && building.width >= 3.6) {
      const x = (random < 0.5 ? -1 : 1) * (building.width / 2 - 0.40);
      const z0 = front + 0.08;
      const z1 = z0 + 0.54;
      const lower = y1 - 0.19;
      const upper = lower + 0.67;
      face([[x - 0.04, lower, z0], [x - 0.04, lower, z1], [x - 0.04, upper, z1], [x - 0.04, upper, z0]], badgeSlot);
      face([[x + 0.04, lower, z1], [x + 0.04, lower, z0], [x + 0.04, upper, z0], [x + 0.04, upper, z1]], badgeSlot);
      face([[x - 0.04, upper, z0], [x - 0.04, upper, z1], [x + 0.04, upper, z1], [x + 0.04, upper, z0]], edgeSlot);
      face([[x - 0.04, lower, z1], [x + 0.04, lower, z1], [x + 0.04, upper, z1], [x - 0.04, upper, z1]], edgeSlot);
      const arm = (points: readonly Point3[], tint: number) => face(points, edgeSlot, tint);
      for (const y of [lower + 0.06, upper - 0.12]) {
        drawBuildingBox(arm, x - 0.032, backing, x + 0.032, z0 + 0.027, y, y + 0.065, 0x747474, 0x939393);
      }
    }
  }

  function mount(group: THREE.Group, geometry: UrbanGeometry): THREE.Mesh | undefined {
    if (geometry.empty) return;
    const mesh = new THREE.Mesh(geometry.build(), material);
    mesh.name = 'urban-shop-signs';
    mesh.receiveShadow = true;
    mesh.raycast = () => {};
    group.add(mesh);
    return mesh;
  }

  return { paint, mount };
}
