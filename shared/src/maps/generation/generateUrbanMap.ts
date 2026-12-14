import { MAP_SIZES, ROAD_WIDTHS, type Building, type CaptureZone, type DeploymentZone, type EntryPoint,
  type GameMap, type MapSize, type ResupplyPoint, type UrbanBlock, type UrbanNeighborhood } from '../../data/types';
import { getTerrainElevation } from '../../simulation/TerrainElevation';
import type { UrbanCityProfile, UrbanStreetPattern } from '@shared/maps/urban/urbanCityProfiles';
import { DeterministicRNG } from '../../utils/DeterministicRNG';
import { inlandUrbanStreets, shapeUrbanBuildings, urbanTerrain } from './urban/urbanLandUse';
import { addUrbanDistrictStreets } from './urban/urbanDistrictStreets';
import { planUrbanCoast, planUrbanRiver } from './urban/urbanRiverPlan';
import { shapeUrbanPlan, type UrbanAxis, type UrbanParcel, type UrbanStreet } from './urban/urbanStreetPlan';
import type { UrbanPoint } from './urban/urbanStreetShape';

const cityProfiles = {
  small: { columns: 5, rows: 5, relief: 2.5, crossings: 2 },
  medium: { columns: 10, rows: 11, relief: 6, crossings: 3 },
  large: { columns: 24, rows: 22, relief: 26, crossings: 4 },
};

const publicSquares = [
  ['Central Square', 0.5, 0.5],
  ['West Market', 0.24, 0.33],
  ['East Station', 0.77, 0.67],
  ['Museum Court', 0.7, 0.24],
  ['Library Square', 0.27, 0.76],
  ['Foundry Gate', 0.12, 0.56],
  ['Union Place', 0.89, 0.43],
  ['North Exchange', 0.48, 0.19],
  ['South Market', 0.59, 0.81],
  ['West Works', 0.18, 0.19],
  ['Old Exchange', 0.16, 0.81],
  ['East Common', 0.83, 0.18],
  ['Mill Court', 0.88, 0.82],
  ['Central Gardens', 0.41, 0.35],
  ['Court House', 0.56, 0.65],
] as const;

type Frontage = { start: number; end: number; curb: number; normal: UrbanAxis; face: -1 | 1; depth: number };
type BuildingPlan = Required<Pick<Building, 'type' | 'category' | 'subtype'>> & { floors: number; depth: number };
type DistrictHeights = { architecture: NonNullable<UrbanCityProfile['architecture']>; random: DeterministicRNG };

function makeStreets(axis: UrbanAxis, extent: number, span: number, divisions: number, cellSize: number,
  large: boolean, random: DeterministicRNG, layout?: UrbanCityProfile['layout'], profile?: UrbanStreetPattern): UrbanStreet[] {
  const half = extent / 2;
  const majorEvery = layout === 'avenues' ? (large ? 4 : 3) : large ? 5 : divisions > 6 ? 3 : 10;
  const irregularity = profile?.pattern === 'grid' ? 0.25 : layout === 'grid' ? 0.53 : 1;
  const focus = profile?.center?.[axis === 'x' ? 0 : 1] ?? 0;
  const concentration = profile?.pattern === 'lanes' ? 0.19 : profile?.pattern === 'superblocks' ? 0.12 : 0.10;
  const minimumGap = Math.ceil(Math.min(extent / divisions * 0.48, 120) / cellSize) * cellSize;
  let previous = -half + cellSize / 2;
  return Array.from({ length: divisions - 1 }, (_, index) => {
    const i = index + 1;
    const normalized = i * 2 / divisions - 1;
    // Bring the large city's streets closer together downtown while keeping room in its outer wards.
    const offset = large ? normalized * (0.43 + 0.57 * Math.abs(normalized) ** 1.2) : normalized;
    const compression = Math.sin(Math.PI * i / divisions) * (axis === 'x' ? -0.063 : 0.035) * extent * irregularity;
    const spacing = (0.19 * Math.sin(i * 2.21) + random.nextFloat(-0.14, 0.14)) * irregularity;
    const focusShift = profile ? Math.sin(Math.PI * i / divisions) * (focus - normalized / 2) * (large ? concentration / 2 : concentration) * extent : 0;
    const desired = offset * half + compression + spacing * extent / divisions + focusShift;
    // The ground navigator samples cell centers. Keep one continuous row of samples in each street.
    const snapped = (Math.floor((desired + half) / cellSize) + 0.5) * cellSize - half;
    const available = half - (divisions - i) * minimumGap - cellSize / 2;
    const at = Math.max(previous + minimumGap, Math.min(available, snapped));
    previous = at;
    const type = i === Math.floor(divisions / 2) || i % majorEvery === 0 ? 'highway' : 'town';
    const width = type === 'highway' ? ROAD_WIDTHS[type] : i < divisions * 0.46 ? 6.8 : 9.2;
    const points = axis === 'x'
      ? [{ x: at, z: -span / 2 }, { x: at, z: span / 2 }]
      : [{ x: -span / 2, z: at }, { x: span / 2, z: at }];
    return { at, road: { id: `urban-street-${axis}-${i}`, type, width, points } };
  });
}

function neighborhoodAt(column: number, row: number, columns: number, rows: number): UrbanNeighborhood {
  const x = (column + 0.5) / columns - 0.5;
  const z = (row + 0.5) / rows - 0.5;
  if (x > 0.06 && z > 0.14 + 0.04 * Math.sin(10 * x)) return 'industrial';
  if (Math.abs(z) < 0.30 && x < 0.04 + z * 0.27) return 'old-town';
  if (Math.abs(z) < 0.32 && x > -0.04) return 'commercial';
  return 'garden';
}

function blockKind(neighborhood: UrbanNeighborhood, random: DeterministicRNG): UrbanBlock['kind'] {
  if (neighborhood === 'industrial') return 'industrial';
  if (neighborhood === 'garden' && random.nextBool(0.26)) return 'park';
  if (neighborhood === 'commercial' || (neighborhood === 'old-town' && random.nextBool(0.57))) return 'mixed';
  return 'residential';
}

function makeBlocks(xStreets: UrbanStreet[], zStreets: UrbanStreet[], width: number, height: number,
  random: DeterministicRNG): UrbanParcel[][] {
  const columns = xStreets.length + 1;
  const rows = zStreets.length + 1;
  return Array.from({ length: rows }, (_, row) => Array.from({ length: columns }, (_, column) => {
    const west = xStreets[column - 1];
    const east = xStreets[column];
    const north = zStreets[row - 1];
    const south = zStreets[row];
    const neighborhood = neighborhoodAt(column, row, columns, rows);
    return { column, row, lastColumn: column, lastRow: row, block: {
      id: `urban-block-${column}-${row}`,
      minX: west ? west.at + west.road.width / 2 : -width / 2,
      maxX: east ? east.at - east.road.width / 2 : width / 2,
      minZ: north ? north.at + north.road.width / 2 : -height / 2,
      maxZ: south ? south.at - south.road.width / 2 : height / 2,
      kind: column === 0 && row === Math.floor(rows / 2) ? 'park' : blockKind(neighborhood, random),
      neighborhood,
    } };
  }));
}

function chooseBuilding(kind: UrbanBlock['kind'], neighborhood: UrbanNeighborhood, random: DeterministicRNG): BuildingPlan {
  if (kind === 'industrial') {
    return { category: 'industrial', subtype: random.nextBool(0.68) ? 'warehouse' : 'workshop', type: 'factory',
      floors: random.nextInt(1, 2), depth: random.nextFloat(14, 23) };
  }
  if (neighborhood === 'old-town') {
    if (kind === 'mixed' && random.nextBool(0.62)) {
      return { category: 'commercial', subtype: random.nextBool(0.30) ? 'inn' : 'shop', type: 'shop',
        floors: random.nextInt(2, 3), depth: random.nextFloat(8, 12) };
    }
    return { category: 'residential', subtype: random.nextBool(0.45) ? 'townhouse' : 'row_house', type: 'house',
      floors: random.nextInt(2, 4), depth: random.nextFloat(7.9, 12.5) };
  }
  if (kind === 'mixed') {
    if (random.nextBool(0.27)) {
      return { category: 'commercial', subtype: 'office_building', type: 'shop', floors: random.nextInt(5, 8),
        depth: random.nextFloat(14, 19) };
    }
    if (random.nextBool(0.45)) {
      return { category: 'commercial', subtype: 'shop', type: 'shop', floors: random.nextInt(2, 4),
        depth: random.nextFloat(9, 15) };
    }
    return { category: 'residential', subtype: 'tenement', type: 'house', floors: random.nextInt(3, 5),
      depth: random.nextFloat(12, 18) };
  }
  return { category: 'residential', subtype: random.nextBool(0.53) ? 'detached_house' : 'townhouse', type: 'house',
    floors: random.nextInt(1, 2), depth: random.nextFloat(8.5, 12.5) };
}

function fillFrontage(buildings: Building[], frontage: Frontage, block: UrbanBlock, capacity: number,
  compact: boolean, random: DeterministicRNG, heights: DistrictHeights | undefined): void {
  const { start, end, curb, normal, face } = frontage;
  const { kind, neighborhood = 'garden' } = block;
  const yard = kind === 'industrial';
  const setback = yard ? 4.7 : neighborhood === 'garden' ? 4.8 : neighborhood === 'old-town' ? 2.05 : 2.6;
  const depthLimit = frontage.depth - setback;
  const length = end - start - 3;
  const desiredWidth = yard ? 17 : neighborhood === 'garden' ? 11 : neighborhood === 'old-town' ? 7.5 : 9;
  const lotWidth = compact && !yard ? desiredWidth - 1.4 : desiredWidth;
  const count = Math.min(capacity, Math.floor(length / lotWidth));
  if (count < 1 || depthLimit < 7) return;

  const frontageLength = Math.min(length, count * (yard ? 25 : 13));
  const pitch = frontageLength / count;
  const offset = start + (end - start - frontageLength) / 2 + random.nextFloat(-0.27, 0.27) * (length - frontageLength);
  const rotation = normal === 'x' ? face * Math.PI / 2 : face === 1 ? 0 : Math.PI;
  for (let lot = 0; lot < count; lot++) {
    const { category, type, subtype, floors: baseFloors, depth: plannedDepth } = chooseBuilding(kind, neighborhood, random);
    const office = subtype === 'office_building';
    const commercialCenter = neighborhood === 'commercial' || office;
    const form = commercialCenter ? heights?.architecture.center : heights?.architecture.street;
    let floors = baseFloors;
    if (heights && form?.floors && (category === 'residential' || category === 'commercial')) {
      const [minimum, maximum] = form.floors;
      const ceiling = compact ? Math.max(minimum, Math.min(8, maximum)) : maximum;
      const middle = Math.floor((minimum + ceiling) / 2);
      // Keep offices above surrounding houses while using the same profile limits for the whole district.
      floors = heights.random.nextInt(office ? middle : minimum, commercialCenter && !office ? middle : ceiling);
    }
    const depth = Math.min(depthLimit, plannedDepth);
    const across = offset + pitch * (lot + 0.5);
    const recess = random.nextFloat(0, neighborhood === 'garden' || yard ? 2.3 : 0.7);
    const behindCurb = curb - (setback + recess + depth / 2) * face;
    buildings.push({
      x: normal === 'x' ? behindCurb : across,
      z: normal === 'z' ? behindCurb : across,
      rotation, category, type, subtype, floors, depth,
      width: pitch - random.nextFloat(yard ? 2 : neighborhood === 'garden' ? 2.2 : 0.8,
        yard ? 5 : neighborhood === 'garden' ? 3.7 : 1.6),
      height: floors * (yard ? 4.8 : 3.05) + 0.55,
      garrisonCapacity: Math.min(20, floors * 3),
      defenseBonus: yard ? 0.42 : 0.48,
      settlementId: 'urban-district',
      urbanBlockId: block.id,
    });
  }
}

function buildLots(parcels: UrbanParcel[], columns: number, rows: number, riverRow: number | undefined, size: MapSize,
  random: DeterministicRNG, architecture?: UrbanCityProfile['architecture']): Building[] {
  const buildings: Building[] = [];
  const compact = size === 'small';
  // Height choices must leave the lot, street and water random draws intact.
  const heights = architecture ? { architecture, random: new DeterministicRNG(random.getState() ^ 0x6d7e37c) } : undefined;
  for (const { column, row, lastColumn, lastRow, block } of parcels) {
    const { minX, maxX, minZ, maxZ, kind } = block;
    if (kind === 'park' || kind === 'plaza') continue;
    const facesNorthQuay = lastRow === riverRow;
    const facesSouthQuay = riverRow !== undefined && row === riverRow + 1;
    const shallowWaterfront = maxZ - minZ < 28 && (facesNorthQuay || facesSouthQuay);
    // Thin waterfront blocks have a single quay-facing row and share a service yard behind it.
    const north = row > 0 && !(shallowWaterfront && facesNorthQuay);
    const south = lastRow < rows - 1 && !(shallowWaterfront && facesSouthQuay);
    const primaryDepth = Math.min(kind === 'industrial' ? 22 : 18, (maxZ - minZ - 4) * (shallowWaterfront ? 0.83 : 0.43));
    const capacity = size === 'large' ? (kind === 'mixed' ? 4 : kind === 'industrial' ? 2 : 3) : 7;
    if (north) fillFrontage(buildings, { start: minX, end: maxX, curb: minZ, normal: 'z', face: -1, depth: primaryDepth }, block, capacity, compact, random, heights);
    if (south) fillFrontage(buildings, { start: minX, end: maxX, curb: maxZ, normal: 'z', face: 1, depth: primaryDepth }, block, capacity, compact, random, heights);
    // Leave a service court between opposing rows. Short return rows give the side streets front doors too.
    if (size === 'large') continue;
    const start = minZ + (north ? primaryDepth + 1 : 2);
    const end = maxZ - (south ? primaryDepth + 1 : 2);
    const depth = Math.min(17, (maxX - minX - 5) * 0.35);
    const gardenReturns = block.neighborhood === 'garden' ? Math.min(4, Math.floor((end - start) / 13)) : 0;
    const returnCapacity = size === 'medium' ? Math.max(kind === 'mixed' ? 2 : 1, gardenReturns) : 5;
    if (column > 0) fillFrontage(buildings, { start, end, curb: minX, normal: 'x', face: -1, depth }, block, returnCapacity, compact, random, heights);
    if (lastColumn < columns - 1) fillFrontage(buildings, { start, end, curb: maxX, normal: 'x', face: 1, depth }, block, returnCapacity, compact, random, heights);
  }
  return buildings;
}

function squareObjectives(parcels: UrbanParcel[][], zoneCount: number, mainStreet: UrbanStreet): CaptureZone[] {
  const available = parcels.slice(1, -1).flat();
  const columns = parcels[0]!.length;
  const rows = parcels.length;
  const centralRow = parcels[Math.floor(rows / 2)]!;
  const east = centralRow.findIndex(({ block }) => block.minX === mainStreet.at + mainStreet.road.width / 2);
  const westSquare = centralRow[east - 1]!.block;
  const eastSquare = centralRow[east]!.block;
  westSquare.kind = eastSquare.kind = 'plaza';
  const used = new Set([westSquare, eastSquare]);
  const central: CaptureZone = {
    id: 'urban-square-0', name: publicSquares[0][0], x: mainStreet.at, z: (eastSquare.minZ + eastSquare.maxZ) / 2,
    width: Math.min(60, (eastSquare.maxX - westSquare.minX) * 0.66),
    height: Math.min(60, (eastSquare.maxZ - eastSquare.minZ) * 0.70),
    owner: 'neutral', captureProgress: 0, pointsPerTick: 3,
  };
  const squares = publicSquares.slice(1, zoneCount).map(([name, x, z], i): CaptureZone => {
    const separation = (p: UrbanParcel) => Math.hypot((p.column + 0.5) / columns - x, (p.row + 0.5) / rows - z);
    const { block } = available.filter(p => !used.has(p.block)).sort((a, b) => separation(a) - separation(b))[0]!;
    used.add(block);
    block.kind = 'plaza';
    return {
      id: `urban-square-${i + 1}`, name, x: (block.minX + block.maxX) / 2, z: (block.minZ + block.maxZ) / 2,
      width: Math.min(60, (block.maxX - block.minX) * 0.70), height: Math.min(60, (block.maxZ - block.minZ) * 0.70),
      owner: 'neutral', captureProgress: 0, pointsPerTick: 2,
      ...(zoneCount === 3 && { objectiveType: i === 0 ? 'supply_cache' : 'supply_depot' }),
    };
  });
  return [central, ...squares];
}

function stageTeams(parcels: UrbanParcel[][], mainStreet: UrbanStreet): Pick<GameMap, 'deploymentZones' | 'resupplyPoints' | 'entryPoints'> {
  const deploymentZones: DeploymentZone[] = [];
  const resupplyPoints: ResupplyPoint[] = [];
  const entryPoints: EntryPoint[] = [];
  for (const team of ['player', 'enemy'] as const) {
    const row = team === 'player' ? parcels[0]! : parcels.at(-1)!;
    const { block } = row.find(({ block }) => block.minX === mainStreet.at + mainStreet.road.width / 2)!;
    block.kind = 'plaza';
    const minZ = block.minZ + 4;
    const maxZ = block.maxZ - 4;
    const x = mainStreet.at;
    const z = (minZ + maxZ) / 2;
    const depotX = x + Math.min(22, (block.maxX - x) * 0.6);
    deploymentZones.push({ team, minX: x - 4, maxX: block.maxX - 3, minZ, maxZ });
    resupplyPoints.push(
      { id: `${team}_avenue`, team, x, z, radius: 5, capacity: 6, isActive: true, direction: team === 'player' ? 0 : Math.PI },
      { id: `${team}_depot`, team, x: depotX, z, radius: 5, capacity: 6, isActive: true, direction: team === 'player' ? 0 : Math.PI },
    );
    entryPoints.push(
      { id: `${team}_entry`, team, x, z, type: 'highway', spawnRate: 2, queue: [], rallyPoint: null },
      { id: `${team}_air`, team, x: depotX, z, type: 'air', spawnRate: 5, queue: [], rallyPoint: null },
    );
  }
  return { deploymentZones, resupplyPoints, entryPoints };
}

function shapeStaging(staging: ReturnType<typeof stageTeams>, warp: (point: UrbanPoint) => UrbanPoint): ReturnType<typeof stageTeams> {
  const deploymentZones = staging.deploymentZones.map(zone => {
    const nw = warp({ x: zone.minX, z: zone.minZ });
    const ne = warp({ x: zone.maxX, z: zone.minZ });
    const sw = warp({ x: zone.minX, z: zone.maxZ });
    const se = warp({ x: zone.maxX, z: zone.maxZ });
    return { ...zone, minX: Math.max(nw.x, sw.x), maxX: Math.min(ne.x, se.x),
      minZ: Math.max(nw.z, ne.z), maxZ: Math.min(sw.z, se.z) };
  });
  const stagePoint = (point: UrbanPoint & { team: DeploymentZone['team'] }): UrbanPoint => {
    const { x, z } = warp(point);
    const zone = deploymentZones.find(area => area.team === point.team)!;
    // The slanted shore can shorten the common dry rectangle. Slide supplies along their avenue.
    const margin = Math.min(5, (zone.maxZ - zone.minZ) / 2);
    return { x, z: Math.max(zone.minZ + margin, Math.min(zone.maxZ - margin, z)) };
  };
  return {
    deploymentZones,
    resupplyPoints: staging.resupplyPoints.map(point => ({ ...point, ...stagePoint(point) })),
    entryPoints: staging.entryPoints.map(point => ({ ...point, ...stagePoint(point) })),
  };
}

function districtSurveyWarp(width: number, height: number, north: number, south: number, profile: UrbanStreetPattern | undefined,
  reserve?: { center: number; radius: number }): ((point: UrbanPoint) => UrbanPoint) | undefined {
  if (!profile?.skew) return undefined;
  const [centerX, centerZ] = profile.center ?? [0, 0];
  const angle = Math.max(-24, Math.min(24, profile.skew)) * Math.PI / 180;
  const pivotZ = centerZ * height;
  const reach = width * 0.40;
  return ({ x, z }) => {
    if (z <= north || z >= south || Math.abs(x) >= width / 2) return { x, z };
    const riverRoom = reserve ? Math.min(1, Math.max(0, (Math.abs(z - reserve.center) - reserve.radius) / (height * 0.10))) : 1;
    const edgeRoom = 1 - (2 * x / width) ** 2;
    const district = 1 / (1 + ((x - centerX * width) / reach) ** 2);
    const stagingRoom = Math.sin(Math.PI * (z - north) / (south - north)) ** 2;
    const shift = (z - pivotZ) * Math.tan(angle) * edgeRoom * riverRoom * district * stagingRoom;
    return { x: x + shift, z };
  };
}

export function generateUrbanMap(seed: number, size: MapSize, city?: UrbanCityProfile): GameMap {
  const { width, height, zones } = MAP_SIZES[size];
  const { columns: baseColumns, rows: baseRows, relief: baseRelief, crossings } = cityProfiles[size];
  const relief = baseRelief * (city?.relief ?? 1);
  const cellSize = Math.max(4, Math.ceil(Math.max(width, height) / 250));
  const large = size === 'large';
  const streets = city?.streets;
  const scaledDensity = (base: number, multiplier: number) => Math.max(5, Math.min(large ? 30 : size === 'small' ? 7 : 17, Math.round(base * multiplier)));
  const columns = streets ? scaledDensity(baseColumns, streets.blocks[0]) : baseColumns;
  const rows = streets ? scaledDensity(baseRows, streets.blocks[1]) : baseRows;
  const random = new DeterministicRNG(seed);
  const xStreets = makeStreets('x', width, height, columns, cellSize, large, random, city?.layout, streets);
  const zStreets = makeStreets('z', height, width, rows, cellSize, large, random, city?.layout, streets);
  const mainStreet = xStreets[Math.floor(columns / 2) - 1]!;
  const geographySeed = city ? Array.from(city.id).reduce((hash, char) => Math.imul(hash, 31) + char.charCodeAt(0), 0) : 0;
  const geographyRandom = new DeterministicRNG(random.getState() ^ geographySeed);
  const stage = 3 + relief * 0.48 - 1.1;
  const riverPlan = !city || city.terrain === 'river'
    ? planUrbanRiver(width, height, cellSize, stage, xStreets, zStreets, mainStreet, crossings, geographyRandom, city)
    : undefined;
  const coastPlan = city?.terrain === 'coast'
    ? planUrbanCoast(width, height, cellSize, stage, city, geographyRandom, zStreets[0]!.at)
    : undefined;
  const river = riverPlan?.river ?? coastPlan?.river;
  if (riverPlan) zStreets[riverPlan.row]!.road.width = riverPlan.corridorHalfWidth * 2;
  const cityPhase = city ? geographyRandom.nextFloat(0, Math.PI * 2) : undefined;
  const inlandWarp = city && !riverPlan && (!coastPlan || city.layout === 'avenues')
    ? inlandUrbanStreets(width, height, city, cityPhase!, zStreets[0]!.at, zStreets.at(-1)!.at)
    : undefined;
  const districtWarp = districtSurveyWarp(width, height, zStreets[0]!.at, zStreets.at(-1)!.at, streets, riverPlan && {
    center: zStreets[riverPlan.row]!.at,
    radius: riverPlan.corridorHalfWidth + Math.max(12, cellSize * 1.45),
  });
  const surveyWarp = districtWarp ? (point: UrbanPoint) => districtWarp(inlandWarp?.(point) ?? point) : inlandWarp;
  const dryWarp = coastPlan ? (point: UrbanPoint) => coastPlan.warp(surveyWarp?.(point) ?? point) : riverPlan ? undefined : surveyWarp;
  const riverSurvey = riverPlan && districtWarp ? { ...riverPlan, warp: (point: UrbanPoint) => riverPlan.warp(districtWarp(point)) } : riverPlan;
  const districtParcels = makeBlocks(xStreets, zStreets, width, height, random);
  const originalZones = squareObjectives(districtParcels, zones, mainStreet);
  const surveyStaging = stageTeams(districtParcels, mainStreet);
  const plan = shapeUrbanPlan(width, height, cellSize, districtParcels, xStreets, zStreets, riverSurvey, random, dryWarp, streets);
  const { warp, roads, intersections, parcels, bridges } = plan;
  const staging = dryWarp ? shapeStaging(surveyStaging, dryWarp) : surveyStaging;
  const captureZones = originalZones.map(zone => ({ ...zone, ...warp(zone) }));
  const lots = shapeUrbanBuildings(buildLots(parcels, columns, rows, riverPlan?.row, size, random, city?.architecture), plan.blocks, warp);
  const buildings = addUrbanDistrictStreets(plan, lots, streets, riverPlan?.row, width);
  const { blocks } = plan;
  const focalPoint = { x: captureZones[0]!.x, z: captureZones[0]!.z };

  const map: GameMap = {
    seed, size, biome: 'cities', width, height, cellSize, roads, intersections, buildings, captureZones,
    ...staging,
    ...urbanTerrain(width, height, cellSize, relief, cityPhase ?? random.nextFloat(0, Math.PI * 2), roads, blocks, buildings, river, city),
    settlements: [{
      id: 'urban-district', name: city?.name ?? 'Central District', position: focalPoint, size: 'city',
      layoutType: 'mixed', mainAxis: 0, focalPoint,
      radius: Math.min(width, height) / 2, bounds: { minX: -width / 2, maxX: width / 2, minZ: -height / 2, maxZ: height / 2 },
      streets: roads, buildings, captureZoneId: captureZones[0]!.id,
      entryPoints: staging.resupplyPoints.filter(point => point.id.endsWith('_avenue')).map(point => ({
        x: point.x, z: point.z, direction: point.team === 'player' ? Math.PI / 2 : -Math.PI / 2, roadType: 'highway',
      })),
    }],
    urban: { blocks, ...(river && { river }), ...(city && { cityId: city.id }) },
    waterBodies: river ? [{
      id: river.kind === 'coast' ? 'urban-coast' : 'urban-river', type: 'river',
      width: river.sections[0]!.south - river.sections[0]!.north,
      points: river.sections.map(({ x, north, south }) => ({ x, z: (north + south) / 2 })),
    }] : [],
    bridges, terrainFeatures: [],
  };
  for (const bridge of bridges) {
    const north = Math.max(stage + 0.7, getTerrainElevation(map, bridge.x, bridge.z - bridge.length / 2));
    const south = Math.max(stage + 0.7, getTerrainElevation(map, bridge.x, bridge.z + bridge.length / 2));
    bridge.deckElevations = [north, south];
    bridge.elevation = (north + south) / 2;
  }
  return map;
}
