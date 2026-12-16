import { sceneryScale } from '../sceneryScale';
import { isWideMap } from '@shared/data/mapSizes';
import * as THREE from 'three';
import { getUrbanCityProfile, type UrbanBuildingForm, type UrbanCityProfile } from '@shared/maps/urban/urbanCityProfiles';
import { MELBOURNE_SHOP_SIGNS } from '@shared/maps/urban/urbanStreetscapes';
import type { Building, GameMap, UrbanNeighborhood } from '../../../data/types';
import type { TextureTier } from '../../textures/textureManifest';
import { landscapeRandom } from '../countryside/landscape';
import type { SurfaceResources, TerrainSampler } from '../countryside/types';
import { blendUrbanCityColor, getUrbanCityAppearance, type UrbanCityAppearance } from './urbanCityAppearance';
import { drawBuildingBox as box, paintUrbanFacade, paintUrbanRoof, windowTint, type PaintFace } from './urbanBuildingForms';
import { paintUrbanBuildingRubble } from './urbanBuildingRubble';
import { UrbanRubbleBatch } from './UrbanRubbleBatch';
import { createUrbanTexture, mergeUrbanGeometryViews, UrbanGeometry, UrbanOverviewLOD, type Point3 } from './urbanGeometry';
import { createUrbanShopSigns, isUrbanStorefront } from './urbanShopSigns';

const masonry = [0xc79376, 0xcdb39c, 0xb98470, 0xd4c7ad, 0xc0ae97, 0xbb9d91];
const flatRoofs = [0x696c71, 0x777773, 0x716863, 0x60676b];
const slateRoofs = [0x626970, 0x79534c, 0x58666b, 0x82706a];
const historicRoofs = [0x8a5541, 0x594d48, 0x775345, 0x915e4c];
const shopFascias = [0x635543, 0x397373, 0x925348, 0x637251, 0x706474];
const neighborhoodMasonry: Record<UrbanNeighborhood, readonly number[]> = {
  'old-town': [0xae7057, 0xd6be8f, 0xbb8d68, 0xa35944, 0xcdaf86],
  commercial: [0xaab1ad, 0x9c9a8e, 0xc4b9a5, 0x8d999e, 0xa08172],
  garden: [0xd8cdac, 0xa7afa0, 0xc8ac93, 0xb69a83, 0xb5bba3],
  industrial: [0xa28c76, 0x8e9d9e, 0x986d56, 0x9b9790],
};

interface BuildingStyle {
  wall: number;
  roof: number;
  casing: number;
  fascia: number;
  roofRise: number;
  neighborhood: UrbanNeighborhood | undefined;
  form: UrbanBuildingForm | undefined;
}

function buildingStyle(building: Building, seed: number, neighborhood: UrbanNeighborhood | undefined,
  appearance: UrbanCityAppearance | undefined, architecture: UrbanCityProfile['architecture']): BuildingStyle {
  const random = landscapeRandom(seed ^ 0x4ab74, Math.round(building.x * 4), Math.round(building.z * 4));
  const walls = neighborhood ? neighborhoodMasonry[neighborhood] : masonry;
  const index = Math.floor(random * walls.length);
  const pitched = neighborhood === 'old-town' || neighborhood === 'garden' || building.subtype === 'row_house'
    || building.subtype === 'townhouse' || building.subtype === 'detached_house';
  const roofs = neighborhood === 'old-town' ? historicRoofs : pitched ? slateRoofs : flatRoofs;
  const wall = building.category === 'civic' ? 0xd0c4ab : !neighborhood && building.category === 'industrial'
    ? (index % 2 ? 0xa69e8d : 0x9b8c82) : walls[index]!;
  const form = neighborhood === 'commercial' || building.subtype === 'office_building'
    ? architecture?.center : architecture?.street;
  const stone = blendUrbanCityColor(wall, form?.masonry ?? appearance?.masonry, form ? 0.76 : 0.60);
  const slate = blendUrbanCityColor(roofs[index % roofs.length]!, form?.roofing ?? appearance?.roof, form ? 0.70 : 0.48);
  return {
    wall: blendUrbanCityColor(stone, 0x403934, 0.61),
    roof: blendUrbanCityColor(slate, 0x24232a, 0.65),
    casing: blendUrbanCityColor(form?.trim ?? (index % 2 === 0 ? 0xd9c3a9 : 0xa98d78), 0x72583a, 0.56),
    fascia: shopFascias[index % shopFascias.length]!,
    roofRise: neighborhood === 'old-town' ? Math.min(4.4, building.depth * 0.30)
      : pitched ? Math.min(2.5, building.depth * 0.19) : 0,
    neighborhood, form,
  };
}

function industrialRoof(face: PaintFace, building: Building, style: BuildingStyle, detailed: boolean): void {
  const w = building.width / 2;
  const halfDepth = building.depth / 2;
  const y = building.height;
  const bays = building.depth >= 16 ? 3 : 2;
  const pitch = building.depth / bays;
  const high = y + Math.min(2.2, pitch * 0.30);
  for (let i = 0; i < bays; i++) {
    const front = halfDepth - i * pitch;
    const back = front - pitch;
    face([[-w, y, front], [w, y, front], [w, high, back], [-w, high, back]], style.roof);
    face([[w, y, back], [-w, y, back], [-w, high, back], [w, high, back]], 0x63757b);
    face([[-w, y, back], [-w, y, front], [-w, high, back]], style.wall);
    face([[w, y, front], [w, y, back], [w, high, back]], style.wall);
    if (detailed) {
      for (const offset of [-0.58, 0, 0.58]) {
        const x = w * offset;
        face([[x + 0.045, y, back - 0.018], [x - 0.045, y, back - 0.018],
          [x - 0.045, high, back - 0.018], [x + 0.045, high, back - 0.018]], 0xb2a999);
      }
    }
  }
}

function roof(face: PaintFace, building: Building, style: BuildingStyle, detailed: boolean): void {
  const w = building.width / 2;
  const d = building.depth / 2;
  const y = building.height;
  if (style.neighborhood === 'industrial' && building.category === 'industrial') {
    industrialRoof(face, building, style, detailed);
    return;
  }
  if (style.roofRise > 0) {
    const ridge = y + style.roofRise;
    face([[-w, y, d], [w, y, d], [w, ridge, 0], [-w, ridge, 0]], style.roof);
    face([[-w, ridge, 0], [w, ridge, 0], [w, y, -d], [-w, y, -d]], style.roof);
    face([[-w, y, -d], [-w, y, d], [-w, ridge, 0]], style.wall);
    face([[w, y, d], [w, y, -d], [w, ridge, 0]], style.wall);
    if (detailed) {
      const chimneyX = w * 0.64;
      box(face, -w, -0.12, w, 0.12, ridge - 0.07, ridge + 0.13, 0x513b32, 0xb58e56);
      box(face, chimneyX - 0.30, -0.30, chimneyX + 0.30, 0.30, ridge - 0.12, ridge + 0.68, style.wall, 0x695955);
      if (style.neighborhood === 'garden') {
        const dormerFloor = y + style.roofRise * 0.44;
        box(face, -w * 0.22, d * 0.39, w * 0.22, d * 0.65, dormerFloor, dormerFloor + 0.66, style.casing, style.roof);
      }
    }
    return;
  }
  face([[-w, y + 0.012, d], [w, y + 0.012, d], [w, y + 0.012, -d], [-w, y + 0.012, -d]], style.roof);
  if (!detailed) return;
  const rim = building.category === 'industrial' ? 0.25 : 0.32;
  const top = y + 0.50;
  box(face, -w, d - rim, w, d, y, top, style.wall, style.casing);
  box(face, -w, -d, w, -d + rim, y, top, style.wall, style.casing);
  box(face, -w, -d + rim, -w + rim, d - rim, y, top, style.wall, style.casing);
  box(face, w - rim, -d + rim, w, d - rim, y, top, style.wall, style.casing);
  const serviceX = Math.min(1.75, w * 0.30);
  const serviceZ = Math.min(2.2, d * 0.32);
  box(face, -serviceX, -serviceZ, serviceX, serviceZ, y, y + 0.80, 0x99938a, 0xa9a49b);
  if (building.category === 'industrial') {
    box(face, -w * 0.65, d * 0.26, w * 0.65, d * 0.38, y, y + 0.38, 0xa29b8d, 0x73858a);
    box(face, -w * 0.65, -d * 0.43, w * 0.65, -d * 0.31, y, y + 0.38, 0xa29b8d, 0x73858a);
  }
}

function drawFacade(face: PaintFace, building: Building, style: BuildingStyle, side: number): void {
  const w = building.width / 2;
  const d = building.depth / 2;
  const corners = [[-w, d], [w, d], [w, -d], [-w, -d]] as const;
  const a = corners[side]!;
  const b = corners[(side + 1) % corners.length]!;
  const span = Math.hypot(b[0] - a[0], b[1] - a[1]);
  const dx = (b[0] - a[0]) / span;
  const dz = (b[1] - a[1]) / span;
  const at = (run: number, y: number, out: number): Point3 => [a[0] + dx * run - dz * out, y, a[1] + dz * run + dx * out];
  const panel = (from: number, to: number, bottom: number, top: number, tint: number, out = 0.047) => {
    face([at(from, bottom, out), at(to, bottom, out), at(to, top, out), at(from, top, out)], tint);
  };
  const stories = Math.max(1, Math.min(building.floors ?? Math.round(building.height / 3.2), 9));
  const floorHeight = building.height / stories;
  const street = side === 0;
  const shallowSide = (side === 1 || side === 3) && building.subtype === 'row_house';
  // Keep blank party walls on attached rows and retain clear entrances on the street facade.
  panel(0, span, 0, Math.min(0.50, floorHeight * 0.18), 0x8a8176, 0.022);
  if (shallowSide) return;

  const industrial = building.category === 'industrial';
  const historic = style.neighborhood === 'old-town';
  const downtown = style.neighborhood === 'commercial';
  const retail = street && building.category === 'commercial';
  const bays = Math.max(2, Math.min(10, Math.round(span / (industrial ? 6.5 : retail ? 3.8 : 3.1))));
  const bay = span / bays;
  for (let story = 0; story < stories; story++) {
    const sill = story * floorHeight + floorHeight * (downtown ? 0.24 : 0.29);
    const top = sill + floorHeight * (historic ? 0.54 : 0.48);
    for (let i = 0; i < bays; i++) {
      const center = bay * (i + 0.5);
      const shade = windowTint(building, side, story, i);
      const ground = story === 0;
      const entrance = ground && street && i === Math.floor((bays - 1) / 2);
      if (industrial && ground && street) {
        panel(center - bay * 0.32, center + bay * 0.32, 0.06, Math.min(5.1, floorHeight * 0.74), 0x6d7472);
      } else if (retail && ground) {
        panel(center - bay * 0.47, center + bay * 0.47, 0.20, floorHeight * 0.84, 0x908575);
        panel(center - bay * 0.37, center + bay * 0.37, entrance ? 0.03 : 0.42, floorHeight * 0.69, shade, 0.065);
        if (!entrance) panel(center - 0.035, center + 0.035, 0.42, floorHeight * 0.69, 0xbbafa0, 0.079);
      } else if (entrance) {
        panel(center - bay * 0.25, center + bay * 0.25, 0, floorHeight * 0.76, style.casing);
        panel(center - bay * 0.18, center + bay * 0.18, 0, floorHeight * 0.70, 0x514239, 0.066);
      } else {
        const halfWindow = bay * (downtown ? 0.36 : historic ? 0.18 : 0.22);
        panel(center - halfWindow - 0.10, center + halfWindow + 0.10, sill - 0.095, top + 0.095, style.casing);
        if (historic) {
          const shoulder = top - (top - sill) * 0.26;
          panel(center - halfWindow, center + halfWindow, sill, shoulder, shade, 0.062);
          face([at(center - halfWindow, shoulder, 0.062), at(center + halfWindow, shoulder, 0.062),
            at(center, top, 0.062)], shade);
        } else panel(center - halfWindow, center + halfWindow, sill, top, shade, 0.062);
        if (street && historic) {
          panel(center - halfWindow - bay * 0.12, center - halfWindow - 0.065, sill, top, 0x5f6351, 0.075);
          panel(center + halfWindow + 0.065, center + halfWindow + bay * 0.12, sill, top, 0x5f6351, 0.075);
        }
      }
    }
  }
  if (retail) {
    const y = floorHeight * 0.84;
    panel(0.22, span - 0.22, y - 0.25, y + 0.13, style.fascia, 0.10);
    const strips = historic ? 7 : 1;
    const pitch = (span - 0.7) / strips;
    for (let i = 0; i < strips; i++) {
      const start = 0.35 + i * pitch;
      const end = start + pitch;
      face([at(start, y - 0.40, 0.88), at(end, y - 0.40, 0.88), at(end, y - 0.22, 0.09),
        at(start, y - 0.22, 0.09)], i % 2 ? 0xcbbe9f : style.fascia);
    }
  } else if (street && style.neighborhood === 'garden' && building.category === 'residential') {
    box(face, -0.98, d, 0.98, d + 0.64, -0.12, 0.18, 0x7e7c70, 0xb3ac98);
  } else if (street && style.neighborhood === 'industrial' && industrial && building.width > 10) {
    box(face, w - 2.05, d + 0.22, w - 0.45, d + 1.22, -0.08, 0.42, 0x856952, 0xa28868);
    box(face, w - 1.89, d + 0.31, w - 0.54, d + 1.13, 0.42, 0.93, 0x93785a, 0xb29a76);
  }
}

/** Rural houses retain their pickable wall box. Batch the entire frontage into the roof draw. */
export function settlementGable(building: Building): THREE.BufferGeometry {
  const geometry = new UrbanGeometry();
  const face: PaintFace = (points, tint) => geometry.face(points, tint);
  const style = buildingStyle(building, 0, 'old-town', undefined, undefined);
  style.roofRise = Math.min(style.roofRise, building.height * 0.52);
  roof(face, building, style, true);
  for (let side = 0; side < 4; side++) drawFacade(face, building, style, side);
  return geometry.build();
}

function drawBuilding(face: PaintFace, building: Building, style: BuildingStyle, detailed: boolean): void {
  box(face, -building.width / 2, -building.depth / 2, building.width / 2, building.depth / 2,
    -0.22, building.height, style.wall, style.roof);
  if (style.form && building.category !== 'industrial') {
    paintUrbanRoof(face, building, style, style.form, detailed);
    if (detailed) for (let side = 0; side < 4; side++) paintUrbanFacade(face, building, style, style.form, side);
    return;
  }
  roof(face, building, style, detailed);
  if (detailed) for (let side = 0; side < 4; side++) drawFacade(face, building, style, side);
}

type IndexRange = { start: number; count: number };

interface BuildingBatch {
  x: number;
  z: number;
  near: THREE.Group;
  far?: UrbanGeometry;
  signs?: UrbanGeometry;
  farIndices?: THREE.BufferAttribute | null;
  farIndexStart?: number;
  signIndices?: THREE.BufferAttribute | null;
  rubble?: UrbanRubbleBatch;
}

interface BuildingVisual {
  batch: BuildingBatch;
  local: THREE.Group;
  mesh: THREE.Mesh;
  style: BuildingStyle;
  farRange?: IndexRange;
  signRange?: IndexRange;
}

function paintRange(geometry: UrbanGeometry, paint: () => void): IndexRange {
  const start = geometry.indexCount;
  paint();
  return { start, count: geometry.indexCount - start };
}

/** Collapse the removed triangles while leaving neighboring buildings' indices intact. */
function hideRange(indices: THREE.BufferAttribute | null | undefined, range: IndexRange | undefined, offset = 0): void {
  if (!indices || !range?.count) return;
  const start = offset + range.start;
  const { count } = range;
  indices.array.fill(indices.getX(start), start, start + count);
  indices.addUpdateRange(start, count);
  indices.needsUpdate = true;
}

export const URBAN_BUILDING_OVERVIEW_HEIGHT = 5000;
export const URBAN_BUILDING_OVERVIEW_HYSTERESIS = 0.10;

export function renderUrbanBuildings(parent: THREE.Group, map: GameMap, groundAt: TerrainSampler,
  tier: TextureTier, resources: SurfaceResources,
  scheduleRubble: (paint: () => void) => void = paint => paint()): ((building: Building) => void) | undefined {
  const group = new THREE.Group();
  group.name = 'buildings';
  if (!map.buildings.length) { parent.add(group); return; }
  const texture = createUrbanTexture(map.seed, tier, 'masonry');
  const material = new THREE.MeshStandardMaterial({ vertexColors: true, map: texture, roughness: 0.88 });
  resources.textures.add(texture);
  resources.materials.add(material);

  const large = isWideMap(map.size);
  const scale = sceneryScale(map);
  const chunkSize = large ? 320 * scale : 160;
  const districtSpan = 5;
  const batches = new Map<string, BuildingBatch>();
  const districts = new Map<string, BuildingBatch[]>();
  const small: BuildingBatch = { x: 0, z: 0, near: group };
  const visuals = new Map<Building, BuildingVisual>();
  const neighborhoods = new Map(map.urban?.blocks.map(block => [block.id, block.neighborhood]));
  const cityId = map.urban?.cityId;
  const appearance = getUrbanCityAppearance(cityId);
  const cityProfile = cityId ? getUrbanCityProfile(cityId) : undefined;
  const architecture = cityProfile?.architecture;
  const shopSigns = map.buildings.some(isUrbanStorefront)
    ? createUrbanShopSigns(cityProfile?.shopSigns ?? MELBOURNE_SHOP_SIGNS, tier, resources)
    : undefined;
  for (const building of map.buildings) {
    const style = buildingStyle(building, map.seed, neighborhoods.get(building.urbanBlockId ?? ''), appearance, architecture);
    const detail = new UrbanGeometry();
    drawBuilding((points, tint) => detail.face(points, tint), building, style, true);
    const mesh = new THREE.Mesh(detail.build(), material);
    mesh.name = 'urban-building';
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    const local = new THREE.Group();
    const elevation = groundAt(building.x, building.z) + 0.08;
    local.rotation.y = building.rotation ?? 0;
    local.position.set(building.x, elevation, building.z);
    local.userData['building'] = building;
    local.add(mesh);
    let batch = small;
    if (map.size !== 'small') {
      const column = Math.floor((building.x + map.width / 2) / chunkSize);
      const row = Math.floor((building.z + map.height / 2) / chunkSize);
      const key = `${column},${row}`;
      const existing = batches.get(key);
      if (existing) batch = existing;
      else {
        batch = { x: (column + 0.5) * chunkSize - map.width / 2, z: (row + 0.5) * chunkSize - map.height / 2,
          near: new THREE.Group(), far: new UrbanGeometry() };
        batches.set(key, batch);
        if (large) {
          const districtKey = `${Math.floor(column / districtSpan)},${Math.floor(row / districtSpan)}`;
          const district = districts.get(districtKey);
          if (district) district.push(batch);
          else districts.set(districtKey, [batch]);
        }
      }
    }
    local.position.x -= batch.x;
    local.position.z -= batch.z;
    batch.near.add(local);
    const visual: BuildingVisual = { batch, local, mesh, style };
    visuals.set(building, visual);
    if (shopSigns && isUrbanStorefront(building)) {
      const signs = batch.signs ??= new UrbanGeometry();
      visual.signRange = paintRange(signs, () => shopSigns.paint(signs, building, local.position, map.seed));
    }
    const far = batch.far;
    if (far) {
      const cos = Math.cos(local.rotation.y);
      const sin = Math.sin(local.rotation.y);
      visual.farRange = paintRange(far, () => drawBuilding((points, tint) => far.face(points.map(([x, y, z]) => [
        x * cos + z * sin + local.position.x, y + elevation, z * cos - x * sin + local.position.z,
      ]), tint), building, style, false));
    }
  }

  function mountSigns(batch: BuildingBatch): void {
    if (!batch.signs) return;
    batch.signIndices = shopSigns?.mount(batch.near, batch.signs)?.geometry.getIndex() ?? null;
    delete batch.signs;
  }

  function silhouetteMesh(geometry: THREE.BufferGeometry, name: string): THREE.Mesh {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.name = name;
    mesh.receiveShadow = true;
    mesh.raycast = () => {};
    mesh.visible = false;
    return mesh;
  }

  function mountChunk(batch: BuildingBatch, target: THREE.Group, sharedView?: THREE.BufferGeometry): void {
    const { x, z, near } = batch;
    mountSigns(batch);
    const geometry = sharedView ?? batch.far!.build();
    const silhouette = silhouetteMesh(geometry, 'urban-building-overview');
    batch.farIndices = geometry.getIndex();
    batch.farIndexStart = geometry.drawRange.start;
    delete batch.far;
    const lod = new THREE.LOD();
    lod.position.set(x, groundAt(x, z), z);
    near.position.y = silhouette.position.y = -lod.position.y;
    if (sharedView) {
      silhouette.position.x = -x;
      silhouette.position.z = -z;
    }
    lod.raycast = () => {};
    lod.addLevel(near, 0);
    lod.addLevel(silhouette, large ? 650 * scale : 400, 0.10);
    target.add(lod);
  }

  for (const district of districts.values()) {
    if (district.length === 1) {
      mountChunk(district[0]!, group);
      continue;
    }
    const tiles = district.map(batch => batch.far!.build().translate(batch.x, 0, batch.z));
    const { merged, views } = mergeUrbanGeometryViews(tiles);
    tiles.forEach(tile => tile.dispose());
    const lod = new UrbanOverviewLOD();
    lod.name = 'urban-building-district';
    merged.boundingBox!.getCenter(lod.position);
    lod.raycast = () => {};
    const chunks = new THREE.Group();
    const overview = silhouetteMesh(merged, 'urban-building-district-silhouette');
    chunks.position.copy(lod.position).negate();
    overview.position.copy(chunks.position);
    district.forEach((batch, index) => mountChunk(batch, chunks, views[index]!));
    lod.addLevel(chunks, 0);
    lod.addLevel(overview, URBAN_BUILDING_OVERVIEW_HEIGHT, URBAN_BUILDING_OVERVIEW_HYSTERESIS);
    group.add(lod);
  }
  if (!districts.size) for (const batch of batches.values()) mountChunk(batch, group);
  mountSigns(small);
  parent.add(group);

  function showDestroyed(building: Building): void {
    const visual = visuals.get(building);
    if (!visual) return;
    visuals.delete(building);
    const { batch, local, mesh, farRange, signRange } = visual;
    local.removeFromParent();
    mesh.geometry.dispose();
    hideRange(batch.farIndices, farRange, batch.farIndexStart);
    hideRange(batch.signIndices, signRange);
    scheduleRubble(() => addRubble(building, visual));
  }

  function addRubble(building: Building, { batch, local, style }: BuildingVisual): void {
    if (!batch.rubble) {
      batch.rubble = new UrbanRubbleBatch(material, batch.x, batch.z);
      parent.add(batch.rubble.mesh);
    }
    const rubble = new UrbanGeometry();
    const cos = Math.cos(local.rotation.y);
    const sin = Math.sin(local.rotation.y);
    const placed = new Map<Point3, Point3>();
    const place = (point: Point3): Point3 => {
      const existing = placed.get(point);
      if (existing) return existing;
      const [x, y, z] = point;
      const dx = x * cos + z * sin + local.position.x;
      const dz = z * cos - x * sin + local.position.z;
      const position: Point3 = [dx, y + groundAt(dx + batch.x, dz + batch.z) + 0.05, dz];
      placed.set(point, position);
      return position;
    };
    paintUrbanBuildingRubble((points, tint) => rubble.face(points.map(place), tint), building, style, map.seed, tier);
    batch.rubble.append(rubble.build());
  }

  for (const building of map.buildings) if (building.destroyed) showDestroyed(building);
  return showDestroyed;
}
