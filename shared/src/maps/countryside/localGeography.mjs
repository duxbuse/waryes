import { createFarmland, distanceToField } from './farmland.mjs';
import { createLocalRelief, sampleTerraceRelief } from './localLandforms.mjs';
import { createLocalRiverCourse, sampleLocalRiverCourse } from './localRiver.mjs';
import { addLocalRoadLinks, clearRoadPath } from './localRoadLinks.mjs';
import { CountrysideGenerationError } from './generationError.mjs';

const SIZE = 10_000;
const RIVER_STEP = 20;
const BANK_CLEARANCE = 13;
const APPROACH_LENGTH = 170;
const MAX_APPROACH_GRADE = 7;
const TAU = 2 * Math.PI;
// The settlement and crossing stream starts after the original 34 terrain draws.
const SITE_RANDOM_OFFSET = 34;

const layouts = [
  {
    name: 'Lower crossing', main: [6580, 7250, 7800], farm: [1850, 2420, 3080],
    exits: [6300, 7920], townOffsets: [-720, 620], bypasses: ['west'], southRoad: 'west-town',
  },
  {
    name: 'Long valley', main: [1780, 2370, 2860], farm: [7440, 8160, 8680],
    exits: [1750, 3820], townOffsets: [-380, 980], bypasses: ['east'], southRoad: 'west-farm',
  },
  {
    name: 'Staggered approaches', main: [3470, 4110, 4620], farm: [6190, 6760, 7440],
    exits: [2600, 5700], townOffsets: [-650, 1360], bypasses: ['west', 'east'], southRoad: 'west-farm',
  },
  {
    name: 'Upper shortcut', main: [6450, 7100, 7680], farm: [2390, 2880, 3460],
    exits: [2030, 3490], townOffsets: [-1660, -1800], bypasses: ['west', 'east'], southRoad: 'west-town',
  },
];

const distance = (a, b) => Math.hypot(b.x - a.x, b.y - a.y);
const pathLength = points => points.slice(1).reduce((length, point, index) => length + distance(points[index], point), 0);
const move = (point, direction, amount) => ({ x: point.x + direction.x * amount, y: point.y + direction.y * amount });
const interpolate = (a, b, t) => ({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
const clamp = (value, min, max) => Math.max(min, Math.min(max, value));
const bell = (value, spread) => Math.exp(-((value / spread) ** 2));

function seededRandom(seed, skip = 0) {
  let state = (seed + Math.imul(skip, 0x6d2b79f5)) >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let word = Math.imul(state ^ (state >>> 15), state | 1);
    word ^= word + Math.imul(word ^ (word >>> 7), word | 61);
    return ((word ^ (word >>> 14)) >>> 0) / 4_294_967_296;
  };
}

function createTerrain(seed, variedRelief) {
  const riverRandom = seededRandom(seed);
  const riverRange = (min, max) => min + riverRandom() * (max - min);
  const terrain = {
    phase: Array.from({ length: 5 }, () => riverRange(0, TAU)),
    center: riverRange(4780, 5220),
    meander: riverRange(550, 920),
    bend: riverRange(110, 290),
    bankWidth: riverRange(40, 56),
    scarpY: riverRange(4930, 5350),
    riverCourse: createLocalRiverCourse(seed),
  };
  if (variedRelief) {
    return { ...terrain, ...createLocalRelief(seed, y => getRiverAt({ terrain }, y), SIZE) };
  }

  const reliefRandom = seededRandom(seed ^ 0x5ac48621);
  const range = (min, max) => min + reliefRandom() * (max - min);
  const landform = ['lowland', 'ridge', 'broken-hills'][Math.floor(reliefRandom() * 3)];
  const side = reliefRandom() < 0.5 ? -1 : 1;
  const hill = (x, y, height, length, width, angle) => ({
    x, y, height, length, width, cos: Math.cos(angle), sin: Math.sin(angle),
  });
  const inland = (x, y, bank) => {
    const { west, east } = getRiverAt({ terrain }, y);
    const clearance = 1650;
    const center = bank < 0 ? Math.min(x, west - clearance) : Math.max(x, east + clearance);
    return clamp(center, 430, 9570);
  };
  let hills;

  if (landform === 'lowland') {
    const count = Math.floor(range(1, 4));
    hills = Array.from({ length: count }, () => hill(
      range(800, 9200), range(700, 9300), range(16, 41),
      range(1550, 3200), range(1100, 2200), range(0, Math.PI),
    ));
  } else if (landform === 'ridge') {
    const fromNorth = reliefRandom() < 0.5;
    const head = range(-550, 1300);
    const spacing = range(1580, 1950);
    const angle = range(1.03, 2.12);
    const x = terrain.center + side * range(2350, 3480);
    const count = Math.floor(range(2, 5));
    hills = Array.from({ length: count }, (_, i) => {
      const along = i * spacing;
      const y = fromNorth ? head + along : SIZE - head - along;
      return hill(inland(x + along * Math.cos(angle) + range(-280, 280), y, side),
        y, range(100, 168), range(1620, 2560), range(850, 1240),
        fromNorth ? angle + range(-0.17, 0.17) : -angle + range(-0.17, 0.17));
    });
  } else {
    const clusterY = range(2400, 7550);
    const count = Math.floor(range(3, 6));
    hills = Array.from({ length: count }, (_, i) => {
      const opposite = i === count - 1 && reliefRandom() < 0.65;
      const bank = opposite ? -side : side;
      const x = terrain.center + bank * range(1550, 3860);
      const y = clamp(clusterY + range(-2850, 2850), 300, 9700);
      return hill(inland(x, y, bank), y, opposite ? range(42, 88) : range(65, 137),
        range(890, 1710), range(540, 1080), range(0, Math.PI));
    });
  }

  return { ...terrain, landform, hills, terrace: range(145, 265), valleyWidth: range(700, 995) };
}

export function getRiverAt(region, y) {
  const { phase, center, meander, bend, bankWidth, riverCourse } = region.terrain;
  if (riverCourse && riverCourse.kind !== 'meandering') return sampleLocalRiverCourse(riverCourse, y, SIZE);
  const angle = y * TAU / SIZE;
  const x = center + Math.sin(angle * 1.18 + phase[0]) * meander
    + Math.sin(angle * 2.27 + phase[1]) * bend
    + Math.sin(angle * 4.29 + phase[2]) * 61;
  const width = bankWidth + (1 + Math.sin(angle * 2.1 + phase[3])) * 18
    + (1 + Math.sin(angle * 3.2 + phase[4])) * 12;
  return { center: x, west: x - width, east: x + width };
}

const valleyFloorAt = y => 190 - y * 0.0105 + 6 * Math.sin(y / 1750);

export function getElevation(region, x, y) {
  const profile = getRiverAt(region, y);
  const channel = x >= profile.west && x <= profile.east;
  const bankOffset = Math.max(profile.west - x, x - profile.east, 0);
  const valley = valleyFloorAt(y);
  if (channel) return valley - 3 - 5 * Math.sin(Math.PI * (x - profile.west) / (profile.east - profile.west));

  let relief = 0;
  for (const hill of region.terrain.hills) {
    const dx = x - hill.x;
    const dy = y - hill.y;
    const along = (dx * hill.cos + dy * hill.sin) / hill.length;
    const across = (dy * hill.cos - dx * hill.sin) / hill.width;
    relief += hill.height * Math.exp(-(along * along + across * across));
  }
  // Blend overlapping hills so a cluster forms one landform without stacking every summit.
  relief /= 1 + relief / 1000;
  const roughness = (region.terrain.roughness ?? 8) * Math.sin(x / 540 + region.terrain.phase[1]) * Math.cos(y / 570)
    + 3 * Math.sin(x / 220 + y / 370);
  const steepBank = region.terrain.scarpSide === 'west' ? x < profile.west : x > profile.east;
  const scarp = steepBank ? 35 * bell(bankOffset - 135, 64) * bell(y - region.terrain.scarpY, 160) : 0;
  const riseFromTerrace = Math.max(0, bankOffset - region.terrain.terrace);
  const terraces = region.terrain.reliefStyle
    ? sampleTerraceRelief(region.seed, region.terrain, x, y, bankOffset, x < profile.west) : 0;
  return valley + (1 - bell(riseFromTerrace, region.terrain.valleyWidth)) * (relief + roughness) + scarp + terraces;
}

function sampleRiver(region) {
  const center = [];
  const west = [];
  const east = [];
  for (let y = 0; y <= SIZE; y += RIVER_STEP) {
    const profile = getRiverAt(region, y);
    center.push({ x: profile.center, y });
    west.push({ x: profile.west, y });
    east.push({ x: profile.east, y });
  }
  return { center, west, east };
}

function approachGrade(region, start, dir) {
  let previous = getElevation(region, start.x, start.y);
  let worst = 0;
  for (let offset = 10; offset <= APPROACH_LENGTH; offset += 10) {
    const next = move(start, dir, offset);
    const elevation = getElevation(region, next.x, next.y);
    worst = Math.max(worst, Math.abs(elevation - previous) * 10);
    previous = elevation;
  }
  return worst;
}

function inspectCrossing(region, y) {
  const point = { x: getRiverAt(region, y).center, y };
  const slope = (getRiverAt(region, y + 4).center - getRiverAt(region, y - 4).center) / 8;
  const normal = Math.hypot(1, slope);
  const eastHeading = { x: 1 / normal, y: -slope / normal };
  const westHeading = { x: -eastHeading.x, y: -eastHeading.y };

  function findLanding(side, heading) {
    let inside = 0;
    let outside = 350;
    for (let i = 0; i < 18; i++) {
      const offset = (inside + outside) / 2;
      const sample = move(point, heading, offset);
      const profile = getRiverAt(region, sample.y);
      const clearance = side === 'west' ? profile.west - sample.x : sample.x - profile.east;
      if (clearance < BANK_CLEARANCE) inside = offset;
      else outside = offset;
    }
    const landing = move(point, heading, outside);
    return { point: landing, heading, elevation: getElevation(region, landing.x, landing.y) };
  }

  const west = findLanding('west', westHeading);
  const east = findLanding('east', eastHeading);
  const westGrade = approachGrade(region, west.point, westHeading);
  const eastGrade = approachGrade(region, east.point, eastHeading);
  const width = distance(west.point, east.point);
  const score = width + 20 * (westGrade + eastGrade);
  return { west, east, width, westGrade, eastGrade, score };
}

function planCrossings(region, random) {
  const pickWindows = stations => stations.map(y => inspectCrossing(region, y + (random() - 0.5) * 145));
  const main = pickWindows(region.layout?.main ?? [2980, 3510, 4090]);
  const farm = pickWindows(region.layout?.farm ?? [6620, 7190, 7760]);
  return [['main', 'Main bridge', 14, main], ['farm', 'Farm bridge', 8, farm]].map(([id, name, width, candidates]) => {
    const candidate = candidates.toSorted((a, b) => a.score - b.score).find(site =>
      Math.max(site.westGrade, site.eastGrade) <= MAX_APPROACH_GRADE,
    );
    if (!candidate) throw new CountrysideGenerationError(`No usable site for ${name}`);
    const west = { ...candidate.west, id: id + '-west' };
    const east = { ...candidate.east, id: id + '-east' };
    return {
      id, name, width, west, east, points: [west.point, east.point],
      length: candidate.width, westGrade: candidate.westGrade, eastGrade: candidate.eastGrade,
    };
  });
}

function positionSteepBank(region) {
  const hill = region.terrain.hills.toSorted((a, b) => b.height - a.height)[0];
  const stations = [...region.layout.main, ...region.layout.farm];
  const target = hill.y;
  let best = Infinity;
  for (let y = 920; y < 9300; y += 430) {
    if (stations.some(station => Math.abs(station - y) < 650)) continue;
    const distance = Math.abs(y - target);
    if (distance >= best) continue;
    best = distance;
    region.terrain.scarpY = y;
  }
  region.terrain.scarpSide = hill.x < getRiverAt(region, hill.y).center ? 'west' : 'east';
}

function createPlaces(region, random) {
  const [main, farm] = region.bridges;
  if (region.layout) {
    const { exits, townOffsets, main: mainStations, farm: farmStations } = region.layout;
    const downstream = mainStations[0] < farmStations[0];
    const pointOnBank = (side, y, setback) => ({
      x: clamp(getRiverAt(region, y)[side] + (side === 'west' ? -setback : setback), 1230, 8770),
      y,
    });
    const near = (bridge, side, offsetY, setback) => {
      let best;
      let cost = Infinity;
      for (let i = 0; i < 12; i++) {
        const dy = (random() - 0.5) * 1400;
        const dx = (random() - 0.5) * 1080;
        const y = clamp(bridge[side].point.y + offsetY + dy, 720, 9280);
        const point = pointOnBank(side, y, setback + dx);
        const span = 165;
        const elevation = (x, y) => getElevation(region, x, y);
        const grade = Math.hypot(
          elevation(point.x + span, y) - elevation(point.x - span, y),
          elevation(point.x, y + span) - elevation(point.x, y - span),
        ) / (span * 2);
        const score = grade * 4800 + (Math.abs(dy) + Math.abs(dx)) * 0.45;
        if (score < cost) {
          best = point;
          cost = score;
        }
      }
      return best;
    };
    const [westExitY, eastExitY] = exits.map(y => y + (random() - 0.5) * 720);
    const westSouth = getRiverAt(region, SIZE).west;
    const southExitX = clamp(westSouth * (0.45 + random() * 0.17), 1450, westSouth - 870);
    return [
      { id: 'west-town', name: 'West town', kind: 'town', point: near(main, 'west', townOffsets[0], 1880) },
      { id: 'east-town', name: 'East town', kind: 'town', point: near(main, 'east', townOffsets[1], 1820) },
      { id: 'west-farm', name: 'West farms', kind: 'farm', point: near(farm, 'west', downstream ? 520 : -610, 1360) },
      { id: 'east-farm', name: 'East farms', kind: 'farm', point: near(farm, 'east', downstream ? -430 : -260, 1230) },
      { id: 'west-exit', name: 'To the northwest', kind: 'exit', point: { x: 0, y: westExitY }, heading: { x: 1, y: 0 } },
      { id: 'east-exit', name: 'To the east', kind: 'exit', point: { x: SIZE, y: eastExitY }, heading: { x: -1, y: 0 } },
      { id: 'south-exit', name: 'To the south', kind: 'exit', point: { x: southExitX, y: SIZE }, heading: { x: 0, y: -1 } },
    ];
  }
  const local = (bridge, side, distanceFromBank, offsetY) => ({
    x: clamp(bridge[side].point.x + (side === 'west' ? -1 : 1) * distanceFromBank, 800, 9200),
    y: bridge[side].point.y + offsetY + (random() - 0.5) * 200,
  });
  return [
    { id: 'west-town', name: 'West town', kind: 'town', point: local(main, 'west', 1670 + random() * 250, -420) },
    { id: 'east-town', name: 'East town', kind: 'town', point: local(main, 'east', 1410 + random() * 340, 390) },
    { id: 'west-farm', name: 'West farms', kind: 'farm', point: local(farm, 'west', 1040 + random() * 260, 440) },
    { id: 'east-farm', name: 'East farms', kind: 'farm', point: local(farm, 'east', 890 + random() * 310, -440) },
    { id: 'west-exit', name: 'To the northwest', kind: 'exit', point: { x: 0, y: 1850 + random() * 900 } },
    { id: 'east-exit', name: 'To the east', kind: 'exit', point: { x: SIZE, y: 2750 + random() * 850 } },
    { id: 'south-exit', name: 'To the south', kind: 'exit', point: { x: 1800 + random() * 760, y: SIZE } },
  ];
}

function roadCurve(start, end, bow, startHeading, endHeading) {
  const span = distance(start, end);
  const perpendicular = { x: (start.y - end.y) / span, y: (end.x - start.x) / span };
  const a = startHeading
    ? move(start, startHeading, span / 3)
    : move(interpolate(start, end, 0.33), perpendicular, bow);
  const b = endHeading
    ? move(end, endHeading, span / 3)
    : move(interpolate(start, end, 0.67), perpendicular, bow);
  const samples = Math.ceil(span / 35);
  return Array.from({ length: samples + 1 }, (_, i) => {
    if (i === 0) return start;
    if (i === samples) return end;
    const t = i / samples;
    const p = interpolate(interpolate(start, a, t), interpolate(a, b, t), t);
    const q = interpolate(interpolate(a, b, t), interpolate(b, end, t), t);
    return interpolate(p, q, t);
  });
}

function makeRoad(region, kind, name, from, to, accept, maximumGrade = Infinity) {
  const width = kind === 'main' ? 14 : 8;
  const depart = from.heading ? move(from.point, from.heading, APPROACH_LENGTH) : from.point;
  const arrive = to.heading ? move(to.point, to.heading, APPROACH_LENGTH) : to.point;
  const span = distance(depart, arrive);
  const side = from.point.x < getRiverAt(region, from.point.y).center ? 'west' : 'east';
  const candidates = [-0.53, -0.34, -0.19, -0.08, 0, 0.08, 0.19, 0.34, 0.53].map(scale => {
    const points = roadCurve(depart, arrive, scale * span, from.heading, to.heading);
    if (from.heading) points.unshift(from.point);
    if (to.heading) points.push(to.point);
    let cost = 0;
    let steepest = 0;
    let previous = points[0];
    let previousElevation = getElevation(region, previous.x, previous.y);
    for (const point of points.slice(1)) {
      const profile = getRiverAt(region, point.y);
      const clearance = side === 'west' ? profile.west - point.x : point.x - profile.east;
      if (clearance < width / 2 || point.x < 0 || point.x > SIZE || point.y < 0 || point.y > SIZE) {
        cost += 1_000_000;
      }
      const length = distance(previous, point);
      const elevation = getElevation(region, point.x, point.y);
      const grade = Math.abs(elevation - previousElevation) / length;
      cost += length * (1 + 95 * grade ** 2);
      steepest = Math.max(steepest, grade);
      previous = point;
      previousElevation = elevation;
    }
    return { points, cost, steepest };
  });
  const best = candidates.toSorted((a, b) => a.cost - b.cost)
    .find(({ points, cost, steepest }) => !accept || (cost < 1_000_000 && steepest <= maximumGrade && accept(points)));
  if (!best) return null;
  const { points } = best;
  return { id: from.id + '--' + to.id, name, kind, width, from: from.id, to: to.id, points };
}

function createRoads(region) {
  const [main, farm] = region.bridges;
  const nodes = new Map([...region.places, main.west, main.east, farm.west, farm.east].map(node => [node.id, node]));
  const connections = [
    ['west-exit', 'west-town', 'main', 'Northwest road'],
    ['west-town', 'main-west', 'main', 'West bridge approach'],
    ['main-east', 'east-town', 'main', 'East bridge approach'],
    ['east-town', 'east-exit', 'main', 'East regional road'],
    ['west-town', 'west-farm', 'local', 'West farm lane'],
    ['west-farm', 'farm-west', 'local', 'West farm bridge approach'],
    ['farm-east', 'east-farm', 'local', 'East farm bridge approach'],
    ['east-farm', 'east-town', 'local', 'East farm lane'],
    [region.layout?.southRoad ?? 'west-farm', 'south-exit', 'local', 'South lane'],
  ];
  const roads = [];
  for (const [from, to, kind, name] of connections) {
    const clearPath = region.layout ? clearRoadPath(roads) : undefined;
    const road = makeRoad(region, kind, name, nodes.get(from), nodes.get(to), clearPath);
    if (!road) return null;
    roads.push(road);
  }
  return roads;
}

function splitRoadAtNode(region, road, index, nodeId) {
  const first = { ...road, id: road.from + '--' + nodeId, to: nodeId, points: road.points.slice(0, index + 1) };
  const second = { ...road, id: nodeId + '--' + road.to, from: nodeId, points: road.points.slice(index) };
  region.roads.splice(region.roads.indexOf(road), 1, first, second);
}

function placeDeployments(region) {
  for (const [side, name] of [['west', 'West deployment'], ['east', 'East deployment']]) {
    const exitId = side + '-exit';
    const road = region.roads.find(edge => edge.from === exitId || edge.to === exitId);
    const exitFirst = road.from === exitId;
    const pointsFromExit = exitFirst ? road.points : road.points.toReversed();
    let roadDistance = 0;
    let edgeClearance = 0;
    let waypoint = 0;
    while ((roadDistance < 800 || edgeClearance < 650) && waypoint < pointsFromExit.length - 2) {
      roadDistance += distance(pointsFromExit[waypoint], pointsFromExit[waypoint + 1]);
      waypoint++;
      edgeClearance = Math.abs(pointsFromExit[waypoint].x - pointsFromExit[0].x);
    }
    const index = exitFirst ? waypoint : road.points.length - waypoint - 1;
    const id = side + '-deploy';
    splitRoadAtNode(region, road, index, id);
    region.places.push({ id, name, kind: 'deployment', point: road.points[index] });
  }
}

function getRoute(region, from, to, closedBridge) {
  const graph = new Map();
  function addEdge(fromNode, toNode, points, bridgeId) {
    if (!graph.has(fromNode)) graph.set(fromNode, []);
    if (!graph.has(toNode)) graph.set(toNode, []);
    const length = pathLength(points);
    graph.get(fromNode).push({ node: toNode, points, length, bridgeId });
    graph.get(toNode).push({ node: fromNode, points: points.toReversed(), length, bridgeId });
  }
  for (const road of region.roads) addEdge(road.from, road.to, road.points);
  for (const bridge of region.bridges) {
    if (bridge.id !== closedBridge) addEdge(bridge.west.id, bridge.east.id, bridge.points, bridge.id);
  }
  if (!graph.has(from) || !graph.has(to)) return null;
  if (from === to) {
    const point = graph.get(from)[0].points[0];
    return { points: [point], distance: 0, bridgeIds: [] };
  }

  const remaining = new Set(graph.keys());
  const best = new Map([[from, 0]]);
  const previous = new Map();
  while (remaining.size) {
    let node;
    let length = Infinity;
    for (const candidate of remaining) {
      if ((best.get(candidate) ?? Infinity) >= length) continue;
      node = candidate;
      length = best.get(candidate);
    }
    if (node === undefined || node === to) break;
    remaining.delete(node);
    for (const edge of graph.get(node)) {
      const newLength = length + edge.length;
      if (newLength >= (best.get(edge.node) ?? Infinity)) continue;
      best.set(edge.node, newLength);
      previous.set(edge.node, { ...edge, from: node });
    }
  }
  if (!previous.has(to)) return null;

  const legs = [];
  for (let node = to; node !== from;) {
    const leg = previous.get(node);
    legs.push(leg);
    node = leg.from;
  }
  legs.reverse();
  return {
    points: [legs[0].points[0], ...legs.flatMap(leg => leg.points.slice(1))],
    distance: best.get(to),
    bridgeIds: legs.flatMap(leg => leg.bridgeId ? [leg.bridgeId] : []),
  };
}

function placeObjective(region) {
  const approachRoads = region.roads.filter(road => road.to === 'main-west' || road.from === 'main-east'
    || (region.layout && (road.to === 'farm-west' || road.from === 'farm-east')));
  const candidates = approachRoads.flatMap(road => {
    const westFrom = getRoute(region, 'west-deploy', road.from).distance;
    const westTo = getRoute(region, 'west-deploy', road.to).distance;
    const eastFrom = getRoute(region, 'east-deploy', road.from).distance;
    const eastTo = getRoute(region, 'east-deploy', road.to).distance;
    const length = pathLength(road.points);
    const choices = [];
    let fromStart = 0;
    for (let i = 1; i < road.points.length - 1; i++) {
      fromStart += distance(road.points[i - 1], road.points[i]);
      const fromEnd = length - fromStart;
      const fromBridge = road.to.endsWith('-west') ? fromEnd : fromStart;
      if (fromBridge < 205 || fromBridge > (region.layout ? 1850 : 615)) continue;
      // Leave a separate approach between the market and nearby scoring junctions.
      if (region.places.some(p => (p.kind === 'town' || p.kind === 'farm') && distance(p.point, road.points[i]) < 560)) continue;
      const west = Math.min(westFrom + fromStart, westTo + fromEnd);
      const east = Math.min(eastFrom + fromStart, eastTo + fromEnd);
      choices.push({ road, i, score: Math.abs(west - east) + (region.layout ? (west + east) * 0.14 : 0) });
    }
    return choices;
  });
  const site = candidates.toSorted((a, b) => a.score - b.score)[0];
  if (!site) throw new CountrysideGenerationError('No accessible Valley crossroads site');
  const { road, i } = site;
  const objective = { id: 'objective', name: road.kind === 'main' ? 'Valley crossroads' : 'Lane crossroads', point: road.points[i] };
  splitRoadAtNode(region, road, i, objective.id);
  return objective;
}

function validateRegion(region) {
  const issues = [];
  for (const road of region.roads) {
    const side = road.points[0].x < getRiverAt(region, road.points[0].y).center ? 'west' : 'east';
    const dry = road.points.slice(1).every((end, index) => {
      const start = road.points[index];
      const samples = Math.ceil(distance(start, end) / 10);
      for (let i = 0; i <= samples; i++) {
        const point = interpolate(start, end, i / samples);
        const profile = getRiverAt(region, point.y);
        const clearance = side === 'west' ? profile.west - point.x : point.x - profile.east;
        if (clearance < road.width / 2) return false;
      }
      return true;
    });
    if (!dry) issues.push(road.name + ' reaches water outside a bridge');
  }

  for (const bridge of region.bridges) {
    for (const landing of [bridge.west, bridge.east]) {
      const road = region.roads.find(edge => edge.from === landing.id || edge.to === landing.id);
      const endpoint = road?.from === landing.id ? road?.points[0] : road?.points.at(-1);
      if (!endpoint || distance(endpoint, landing.point) > 0.01) {
        issues.push(bridge.name + ' has a disconnected road approach');
      }
    }
    if (Math.max(bridge.westGrade, bridge.eastGrade) > MAX_APPROACH_GRADE) {
      issues.push(bridge.name + ' has a steep approach');
    }
    if (!getRoute(region, 'west-deploy', 'east-deploy', bridge.id)) {
      issues.push('No alternative route when ' + bridge.name.toLowerCase() + ' is closed');
    }
  }
  return { valid: issues.length === 0, issues };
}

export function generateRegion(seed = 42) {
  const normalized = Math.trunc(Number(seed)) >>> 0;
  const random = seededRandom(normalized, SITE_RANDOM_OFFSET);
  // Keep the two existing reference maps available to compare with newly generated layouts.
  const layoutRandom = seededRandom(normalized ^ 0xa3ec58d1);
  const reference = normalized === 42 || normalized === 265;
  const firstLayout = Math.floor(layoutRandom() * layouts.length);
  const region = { seed: normalized, size: SIZE, terrain: createTerrain(normalized, !reference) };
  region.river = sampleRiver(region);
  // Resurvey the town sites if their approaches cannot fit without crossing a road.
  for (let attempt = 0; attempt < layouts.length * 3; attempt++) {
    region.layout = reference ? null : layouts[(firstLayout + Math.floor(attempt / 3)) % layouts.length];
    if (region.layout) positionSteepBank(region);
    region.bridges = planCrossings(region, random);
    region.places = createPlaces(region, random);
    region.roads = createRoads(region);
    if (region.roads) break;
  }
  if (!region.roads) throw new CountrysideGenerationError(`Could not connect the battlefield roads for seed ${normalized}`);
  placeDeployments(region);
  if (region.layout) addLocalRoadLinks(region, region.layout.bypasses, (kind, name, from, to, accept) =>
    makeRoad(region, kind, name, from, to, accept, 0.18));
  region.objective = placeObjective(region);
  region.routes = {
    west: getRoute(region, 'west-deploy', region.objective.id),
    east: getRoute(region, 'east-deploy', region.objective.id),
  };
  const { valid, issues } = validateRegion(region);
  if (!valid) throw new CountrysideGenerationError(issues.join('. '));
  region.fields = createFarmland(region, {
    elevationAt: (x, y) => getElevation(region, x, y),
    valleyFloorAt,
    isUsable(x, y) {
      const { west, east } = getRiverAt(region, y);
      return x < west - 40 || x > east + 40;
    },
  });
  for (const place of region.places) {
    if (place.kind === 'farm' && !region.fields.some(({ points }) => distanceToField(place.point, points) <= 650)) {
      place.name = place.name.replace(' farms', ' junction');
    }
  }
  return region;
}
