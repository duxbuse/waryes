import { generateRegion, getElevation, getRiverAt } from './localGeography.mjs';
import { createWoodland } from './woodland.mjs';
import { createFarmAccess } from './farmAccess.mjs';
import { connectFarmTracks } from './farmTrackJoins.mjs';
import { CountrysideGenerationError } from './generationError.mjs';
import { createPaddockFences } from './paddockFences.mjs';
import { surveyPaddockLandUse } from './paddockLandUse.mjs';
import { createPaddockWindbreaks } from './windbreaks.mjs';

const cellSize = 40;

function segmentDistance(x, y, start, end) {
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  const along = ((x - start.x) * dx + (y - start.y) * dy) / (dx * dx + dy * dy || 1);
  const t = Math.min(1, Math.max(0, along));
  return Math.hypot(x - start.x - t * dx, y - start.y - t * dy);
}

function nearRoad(point, roads, margin) {
  return roads.some(({ points, width }) => points.some((end, index) => index > 0
    && segmentDistance(point.x, point.y, points[index - 1], end) < width / 2 + margin));
}

function pointInPolygon(x, y, points) {
  let inside = false;
  for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
    const a = points[i];
    const b = points[j];
    if ((a.y > y) !== (b.y > y) && x < a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y)) inside = !inside;
  }
  return inside;
}

function rasterizeRoads(map, paths) {
  const cells = map.size / cellSize;
  const raster = new Uint8Array(cells * cells);
  const grid = coordinate => Math.max(0, Math.min(cells - 1, Math.floor(coordinate / cellSize)));
  for (const { points, width } of paths) {
    // Include cells touched by narrow lanes when sampling their surfaces on the coarse grid.
    const margin = width / 2 + cellSize / Math.SQRT2;
    for (let i = 1; i < points.length; i++) {
      const start = points[i - 1];
      const end = points[i];
      for (let row = grid(Math.min(start.y, end.y) - margin); row <= grid(Math.max(start.y, end.y) + margin); row++) {
        for (let column = grid(Math.min(start.x, end.x) - margin); column <= grid(Math.max(start.x, end.x) + margin); column++) {
          const x = (column + 0.5) * cellSize;
          const y = (row + 0.5) * cellSize;
          if (segmentDistance(x, y, start, end) <= margin) raster[row * cells + column] = 1;
        }
      }
    }
  }
  return raster;
}

function rasterizeBuildings(map, buildings) {
  const cells = map.size / cellSize;
  const half = map.size / 2;
  const raster = new Uint8Array(cells * cells);
  for (const building of buildings) {
    const x = building.x + half;
    const y = building.z + half;
    const radius = Math.max(building.width, building.depth) / 2;
    const minColumn = Math.max(0, Math.floor((x - radius) / cellSize));
    const maxColumn = Math.min(cells - 1, Math.floor((x + radius) / cellSize));
    const minRow = Math.max(0, Math.floor((y - radius) / cellSize));
    const maxRow = Math.min(cells - 1, Math.floor((y + radius) / cellSize));
    for (let row = minRow; row <= maxRow; row++) {
      for (let column = minColumn; column <= maxColumn; column++) {
        if (Math.hypot(x - (column + 0.5) * cellSize, y - (row + 0.5) * cellSize) <= radius) raster[row * cells + column] = 1;
      }
    }
  }
  return raster;
}

function sampleRoad(points, distance) {
  let rest = distance;
  for (let i = 1; i < points.length; i++) {
    const from = points[i - 1];
    const to = points[i];
    const dx = to.x - from.x;
    const dy = to.y - from.y;
    const length = Math.hypot(dx, dy);
    if (rest <= length && length > 0) {
      return { x: from.x + dx * rest / length, y: from.y + dy * rest / length, dx: dx / length, dy: dy / length };
    }
    rest -= length;
  }
  return null;
}

const house = { width: 11, depth: 13, height: 7, type: 'house', subtype: 'detached_house', category: 'residential', garrisonCapacity: 8 };
const cottage = { width: 8, depth: 10, height: 4, type: 'house', subtype: 'cottage', category: 'residential', garrisonCapacity: 4 };
const farmhouse = { width: 10, depth: 15, height: 7, type: 'house', subtype: 'farmhouse', category: 'agricultural', garrisonCapacity: 8 };
const barn = { width: 15, depth: 19, height: 7, type: 'factory', subtype: 'barn', category: 'agricultural', garrisonCapacity: 8 };
const shop = { width: 10, depth: 12, height: 7, type: 'shop', subtype: 'shop', category: 'commercial', garrisonCapacity: 6 };
const inn = { width: 13, depth: 14, height: 8, type: 'shop', subtype: 'inn', category: 'commercial', garrisonCapacity: 8 };
const chapel = { width: 8, depth: 13, height: 7, type: 'church', subtype: 'chapel', category: 'civic', garrisonCapacity: 6 };

function settlementAt(id, name, position, size, radius, buildings, mainAxis = 0) {
  return {
    id, name, position, focalPoint: position, mainAxis, size, layoutType: 'organic', radius,
    bounds: { minX: position.x - radius, maxX: position.x + radius, minZ: position.z - radius, maxZ: position.z + radius },
    entryPoints: [], streets: [], buildings,
  };
}

function createSettlements(map, world, roadsAndTracks) {
  return map.places.filter(({ kind }) => kind === 'town' || kind === 'farm').map(place => {
    const farm = place.kind === 'farm';
    const connected = map.roads
      .filter(road => road.from === place.id || road.to === place.id)
      .map(road => road.from === place.id ? road.points : road.points.toReversed());
    const placed = [];

    const addBuilding = (roadside, side, setback, spec) => {
      const point = { x: roadside.x - roadside.dy * side * setback, y: roadside.y + roadside.dx * side * setback };
      const radius = Math.hypot(spec.width, spec.depth) / 2;
      const banks = getRiverAt(map, point.y);
      if (point.x > banks.west - radius - 5 && point.x < banks.east + radius + 5) return;
      if (nearRoad(point, roadsAndTracks, radius + 3)) return;
      if (placed.some(other => Math.hypot(point.x - other.point.x, point.y - other.point.y) < radius + other.radius + 4)) return;
      placed.push({
        point,
        radius,
        building: {
          ...spec, ...world(point), rotation: -Math.atan2(roadside.dy, roadside.dx), settlementId: place.id,
        },
      });
    };

    for (const [roadIndex, road] of connected.entries()) {
      const stations = farm ? [44, 76] : [32, 56, 83, 111, 138];
      for (const [stationIndex, station] of stations.entries()) {
        const roadside = sampleRoad(road, station);
        if (!roadside) continue;
        const setback = (farm ? 25 : 22) + ((stationIndex + roadIndex) % 3) * 3;
        const spec = farm ? (stationIndex === 0 ? farmhouse : barn) : (stationIndex % 2 === 0 ? house : cottage);
        addBuilding(roadside, 1, setback, spec);
        if (!farm) addBuilding(roadside, -1, setback + 2, spec);
      }
      if (farm && placed.length >= 2) break;
    }

    return settlementAt(place.id, place.name, world(place.point), farm ? 'hamlet' : 'town',
      farm ? 105 : 170, placed.map(({ building }) => building));
  });
}

function createRoadVillages(map, world, paths, established) {
  const half = map.size / 2;
  const extent = (building) => Math.hypot(building.width, building.depth) / 2;
  const occupied = established.flatMap(({ buildings }) => buildings.map(building => ({
    x: building.x + half, y: building.z + half, radius: extent(building),
  })));
  const fields = map.fields.map(({ points }) => ({
    points,
    west: Math.min(...points.map(p => p.x)), east: Math.max(...points.map(p => p.x)),
    north: Math.min(...points.map(p => p.y)), south: Math.max(...points.map(p => p.y)),
  }));
  const settlements = [];

  function clearField(point, radius) {
    return !fields.some(({ points, west, east, north, south }) => {
      if (point.x < west - radius || point.x > east + radius || point.y < north - radius || point.y > south + radius) return false;
      return pointInPolygon(point.x, point.y, points) || points.some((end, i) =>
        segmentDistance(point.x, point.y, points[(i + points.length - 1) % points.length], end) < radius);
    });
  }

  function buildVillage(id, name, center, frontages, market) {
    const buildings = [];
    const reserved = [];
    for (const [roadIndex, road] of frontages.entries()) {
      for (const [i, station] of [26, 48, 71, 97, 125, 154].entries()) {
        const edge = sampleRoad(road, station);
        if (!edge) break;
        for (const side of [-1, 1]) {
          let spec = i % 2 === 0 ? house : cottage;
          if (market && i < 3 && side === 1) spec = i === 0 ? inn : shop;
          if (!market && roadIndex === 0 && i === 1 && side === -1) spec = chapel;
          const setback = 22 + (i * 7 + roadIndex * 3 + side * 2 + 5) % 8;
          const point = { x: edge.x - edge.dy * side * setback, y: edge.y + edge.dx * side * setback };
          const radius = extent(spec);
          const banks = getRiverAt(map, point.y);
          const margin = radius + 5;
          if (point.x > banks.west - margin && point.x < banks.east + margin) continue;
          if (Math.min(point.x, point.y, map.size - point.x, map.size - point.y) < margin) continue;
          if (!clearField(point, margin) || nearRoad(point, paths, radius + 3)) continue;
          const overlaps = other => Math.hypot(point.x - other.x, point.y - other.y) < radius + other.radius + 3;
          if (occupied.some(overlaps) || reserved.some(overlaps)) continue;
          const heights = [[-radius, 0], [radius, 0], [0, -radius], [0, radius]]
            .map(([dx, dy]) => getElevation(map, point.x + dx, point.y + dy));
          if (Math.max(...heights) - Math.min(...heights) > 3) continue;
          reserved.push({ ...point, radius });
          buildings.push({ ...spec, ...world(point), rotation: -Math.atan2(edge.dy, edge.dx), settlementId: id });
        }
      }
    }
    if (buildings.length < (market ? 4 : 8)) return false;
    occupied.push(...reserved);
    const axis = sampleRoad(frontages[0], 0);
    const heading = axis ? Math.atan2(axis.dy, axis.dx) : 0;
    settlements.push(settlementAt(id, name, world(center), 'village', 185, buildings, heading));
    return true;
  }

  const { id, point } = map.objective;
  const approach = map.roads.filter(road => road.from === id || road.to === id)
    .map(road => road.from === id ? road.points : road.points.toReversed());
  buildVillage('valley-market', 'Bridge End', point, approach, true);

  const centers = [...established.map(place => ({ x: place.position.x + half, y: place.position.z + half })),
    point, ...map.places.filter(place => place.kind === 'deployment').map(place => place.point)];
  const candidates = map.roads.flatMap(({ points, kind }) => points.flatMap((center, index) => {
    if (index < 6 || index > points.length - 7 || index % 5 !== 0) return [];
    const banks = getRiverAt(map, center.y);
    const sides = [banks.west - center.x, center.x - banks.east];
    if (Math.max(...sides) < 85 || Math.min(center.x, center.y, map.size - center.x, map.size - center.y) < 310) return [];
    const side = sides[0] > sides[1] ? 'west' : 'east';
    return [{ center, side, points, index, main: kind === 'main' }];
  }));

  for (const [side, names] of [['west', ['Alder Green', 'Miller’s Row']], ['east', ['Orchard End', 'Hawthorn Lane']]]) {
    for (const [index, name] of names.entries()) {
      const sites = candidates.filter(site => site.side === side).map(site => ({ ...site, separation: Math.min(
        ...centers.map(center => Math.hypot(site.center.x - center.x, site.center.y - center.y)),
      ) })).filter(site => site.separation > 560)
        .sort((a, b) => Math.min(b.separation, 2600) - Math.min(a.separation, 2600) + (Number(b.main) - Number(a.main)) * 230);
      for (const site of sites) {
        const frontages = [site.points.slice(site.index), site.points.slice(0, site.index + 1).toReversed()];
        if (!buildVillage(`${side}-road-village-${index + 1}`, name, site.center, frontages, false)) continue;
        centers.push(site.center);
        break;
      }
    }
  }
  return settlements;
}

function farmyardNames(farms) {
  if (farms.length !== 2) return new Map(farms.map(({ id }, i) => [id, farms.length === 1 ? 'Paddock farm' : `Paddock farm ${i + 1}`]));

  const [a, b] = farms.map(({ point }) => point);
  const sameHalf = Math.sign(a.x) === Math.sign(b.x);
  const northSouth = sameHalf && Math.abs(a.z - b.z) > Math.abs(a.x - b.x);
  const axis = northSouth ? 'z' : 'x';
  const names = northSouth ? ['North paddock farm', 'South paddock farm'] : ['West paddock farm', 'East paddock farm'];
  return new Map([...farms].sort((a, b) => a.point[axis] - b.point[axis]).map(({ id }, i) => [id, names[i]]));
}

function addFieldFarmyards(access) {
  const drives = [];
  const names = farmyardNames(access.farmsteads);
  const settlements = access.farmsteads.map(({ id, point, heading }) => {
    const dx = -Math.sin(heading);
    const dz = Math.cos(heading);
    const buildings = [];
    for (const { spec, side } of [{ spec: farmhouse, side: -1 }, { spec: barn, side: 1 }]) {
      const setback = 18;
      const distance = setback - spec.depth / 2 - 1;
      const frontage = { x: point.x + dx * distance * side, z: point.z + dz * distance * side };
      buildings.push({
        ...spec,
        type: 'house',
        x: point.x + dx * setback * side,
        z: point.z + dz * setback * side,
        rotation: -heading + (side === 1 ? Math.PI : 0),
        settlementId: id,
      });
      drives.push({ id: `${id}-${spec.subtype}-drive`, width: 4.8, points: [point, frontage] });
    }
    const radius = 40;
    return {
      id, name: names.get(id),
      position: point, focalPoint: point, mainAxis: heading, radius, size: 'hamlet', layoutType: 'organic',
      bounds: { minX: point.x - radius, maxX: point.x + radius, minZ: point.z - radius, maxZ: point.z + radius },
      entryPoints: [], streets: [], buildings,
    };
  });
  return { settlements, drives };
}

function createTerrain(map, buildings, roadsAndTracks) {
  const cells = map.size / cellSize;
  const roads = rasterizeRoads(map, roadsAndTracks);
  const bridges = rasterizeRoads(map, map.bridges);
  const structures = rasterizeBuildings(map, buildings);
  const woodland = createWoodland(map, getElevation, getRiverAt);
  const paddocks = map.fields.map(({ points }) => {
    const xs = points.map(({ x }) => x);
    const ys = points.map(({ y }) => y);
    return { points, minX: Math.min(...xs), maxX: Math.max(...xs), minY: Math.min(...ys), maxY: Math.max(...ys) };
  });
  let baseElevation = Infinity;
  let maxElevation = -Infinity;

  const terrain = Array.from({ length: cells }, (_, row) => {
    const y = row * cellSize;
    const centerY = y + cellSize / 2;
    const banks = getRiverAt(map, centerY);
    const woodlandRow = Math.min(woodland.cells - 1, Math.floor(centerY / map.size * woodland.cells));
    return Array.from({ length: cells }, (_, column) => {
      const x = column * cellSize;
      const centerX = x + cellSize / 2;
      const elevation = getElevation(map, x, y);
      baseElevation = Math.min(baseElevation, elevation);
      maxElevation = Math.max(maxElevation, elevation);
      const index = row * cells + column;
      if (bridges[index]) return { type: 'road', elevation, cover: 'none' };
      if (centerX >= banks.west && centerX <= banks.east) return { type: 'river', elevation, cover: 'none' };
      if (structures[index]) return { type: 'building', elevation, cover: 'full' };
      if (roads[index]) return { type: 'road', elevation, cover: 'none' };
      const field = paddocks.find(plot => centerX >= plot.minX && centerX <= plot.maxX
        && centerY >= plot.minY && centerY <= plot.maxY && pointInPolygon(centerX, centerY, plot.points));
      if (field) return { type: 'field', elevation, cover: 'none' };

      const woodlandColumn = Math.min(woodland.cells - 1, Math.floor(centerX / map.size * woodland.cells));
      const canopy = woodland.coverage[woodlandRow * woodland.cells + woodlandColumn];
      if (canopy >= 45) return { type: 'forest', elevation, cover: canopy >= 110 ? 'heavy' : 'light' };
      return { type: 'field', elevation, cover: 'none' };
    });
  });
  return { terrain, baseElevation, maxElevation };
}

function roadIntersections(roads) {
  const junctions = new Map();
  for (const { id, points } of roads) {
    for (const { x, z } of [points[0], points.at(-1)]) {
      const key = `${x.toFixed(6)},${z.toFixed(6)}`;
      if (!junctions.has(key)) junctions.set(key, { x, z, roadIds: [] });
      junctions.get(key).roadIds.push(id);
    }
  }
  return [...junctions.values()].filter(({ roadIds }) => roadIds.length >= 3).map((junction, index) => ({
    ...junction, id: `countryside-junction-${index + 1}`, type: junction.roadIds.length === 3 ? 'T' : 'cross',
  }));
}

function valleyObjectives(map, world, settlements) {
  // The market controls one crossing. Pair it with the other crossing on the
  // opposite shore so each bank has one bridge, one town and one farm junction.
  const { id, name, point } = map.objective;
  const crossing = map.bridges.find(bridge => !map.roads.some(road =>
    (road.from === id && road.to === bridge.west.id) || (road.to === id && road.from === bridge.east.id)));
  const landing = point.x < getRiverAt(map, point.y).west ? crossing.east : crossing.west;
  const approach = map.roads.find(r => r.from === landing.id || r.to === landing.id);
  const path = approach.from === landing.id ? approach.points : approach.points.toReversed();
  const position = path.find(p => Math.hypot(p.x - landing.point.x, p.y - landing.point.y) >= 200) ?? path.at(-1);
  const zones = [];
  function add(letter, label, center, size, settlement) {
    const zone = { id: 'zone_' + letter, name: label, ...center, width: size, height: size,
      pointsPerTick: 2, owner: 'neutral', captureProgress: 0 };
    if (settlement) settlement.captureZoneId = zone.id;
    zones.push(zone);
  }
  add('A', name, world(point), 240, settlements.find(s => s.id === 'valley-market'));
  add('B', crossing.name, world(position), 180);
  for (const [letter, site] of [['C', 'west-town'], ['D', 'east-town'], ['E', 'west-farm'], ['F', 'east-farm']]) {
    const settlement = settlements.find(s => s.id === site);
    add(letter, settlement.name, settlement.position, settlement.size === 'town' ? 240 : 180, settlement);
  }
  return zones;
}

export function buildCountrysideMap(seed) {
  const map = generateRegion(seed);
  const world = ({ x, y }) => ({ x: x - map.size / 2, z: y - map.size / 2 });
  const lanes = map.roads.map(({ id, kind, points, width }) => ({
    id, points: points.map(world), width, type: kind === 'main' ? 'highway' : 'dirt',
  }));
  const plots = map.fields.map(({ points, rowAngle }) => ({ points: points.map(world), rowAngle }));
  const half = map.size / 2;
  if (!plots.length) throw new CountrysideGenerationError('No suitable land for paddocks');
  const farmAccess = createFarmAccess(plots, lanes, ({ x, z }) => {
    if (Math.abs(x) > half - 5 || Math.abs(z) > half - 5) return false;
    const banks = getRiverAt(map, z + half);
    return x + half < banks.west - 15 || x + half > banks.east + 15;
  });
  const landUses = surveyPaddockLandUse(map, farmAccess.farmsteads);
  const paddocks = plots.map((plot, index) => ({ ...plot, landUse: landUses[index] }));
  const farmyards = addFieldFarmyards(farmAccess);
  farmAccess.tracks.push(...farmyards.drives);
  const roads = connectFarmTracks(lanes, farmAccess.tracks, farmAccess.roadConnections);
  const roadsAndTracks = [...map.roads, ...farmAccess.tracks.map(({ points, width }) => ({
    width, points: points.map(({ x, z }) => ({ x: x + half, y: z + half })),
  }))];
  const bridges = map.bridges.map(({ id, west, east, width, length }) => ({
    id,
    ...world({ x: (west.point.x + east.point.x) / 2, y: (west.point.y + east.point.y) / 2 }),
    width,
    length,
    angle: Math.atan2(east.point.y - west.point.y, east.point.x - west.point.x),
    deckElevations: [west.elevation, east.elevation],
    roadId: roads.find(({ points }) => [points[0], points.at(-1)].some(point =>
      point.x === west.point.x - half && point.z === west.point.y - half)).id,
  }));
  const established = [...createSettlements(map, world, roadsAndTracks), ...farmyards.settlements];
  const settlements = [...established, ...createRoadVillages(map, world, roadsAndTracks, established)];
  const buildings = settlements.flatMap(settlement => settlement.buildings);
  const captureZones = valleyObjectives(map, world, settlements);
  const deploymentZones = [];
  const entryPoints = [];
  const resupplyPoints = [];
  for (const [side, team, direction] of [['west', 'player', Math.PI / 2], ['east', 'enemy', -Math.PI / 2]]) {
    const { x, z } = world(map.places.find(({ id }) => id === side + '-deploy').point);
    deploymentZones.push({ team, minX: x - 150, maxX: x + 150, minZ: z - 155, maxZ: z + 155 });
    const exit = map.roads.find(road => road.from === side + '-exit' || road.to === side + '-exit');
    const path = exit.from === side + '-exit' ? exit.points : exit.points.toReversed();
    entryPoints.push({
      id: team + '-entry', team, ...world(sampleRoad(path, 55)), type: 'secondary', spawnRate: 3, queue: [], rallyPoint: null,
    });
    resupplyPoints.push({
      id: team + '-resupply', team, ...world(sampleRoad(path, 125)), radius: 24, capacity: 5, isActive: true, direction,
    });
  }
  const centers = map.river.center;
  const widths = centers.map((point, index) => {
    const previous = centers[Math.max(0, index - 1)];
    const next = centers[Math.min(centers.length - 1, index + 1)];
    const slope = (next.x - previous.x) / (next.y - previous.y);
    return (map.river.east[index].x - map.river.west[index].x) / Math.hypot(1, slope);
  });
  const waterBodies = [{
    id: 'river-valley', type: 'river', points: centers.map(world),
    width: widths.reduce((sum, width) => sum + width, 0) / widths.length,
  }];

  const windbreaks = createPaddockWindbreaks({ seed: map.seed, paddocks, farmAccess, buildings, roads: lanes });
  const river = centers.map((point, index) => ({
    z: point.y - half,
    west: map.river.west[index].x - half,
    east: map.river.east[index].x - half,
    stage: getElevation(map, point.x, point.y) + 6.7,
  }));
  return {
    seed: map.seed,
    size: 'large',
    biome: 'plains',
    width: map.size,
    height: map.size,
    cellSize,
    ...createTerrain(map, buildings, roadsAndTracks),
    roads,
    intersections: roadIntersections(roads),
    settlements,
    buildings,
    waterBodies,
    bridges,
    captureZones,
    deploymentZones,
    entryPoints,
    resupplyPoints,
    terrainFeatures: [],
    countryside: { paddocks, farmAccess, windbreaks, fences: createPaddockFences(paddocks, farmAccess.gates), river },
  };
}
