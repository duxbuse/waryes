import { SHARED_FIELD_ASPECT, sharedParcelGrid } from './parcelGrid.mjs';
import { clipToSide, createFieldRoads, polygonArea } from './parcelRoadClearance.mjs';

const MAX_FIELD_SLOPE = 0.17;
const MINIMUM_PARCEL_AREA = 80_000;
const buildingSetbacks = { town: 720, farm: 100 };

const distance = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
const mix = (a, b, t) => a + (b - a) * t;
const pointAlong = (a, b, t) => ({ x: mix(a.x, b.x, t), y: mix(a.y, b.y, t) });

export function distanceToField(point, points) {
  let nearest = Infinity;
  let inside = false;
  for (const [index, a] of points.entries()) {
    const b = points[(index + 1) % points.length];
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const along = Math.max(0, Math.min(1, ((point.x - a.x) * dx + (point.y - a.y) * dy) / (dx * dx + dy * dy || 1)));
    nearest = Math.min(nearest, Math.hypot(point.x - a.x - dx * along, point.y - a.y - dy * along));
    if ((a.y > point.y) !== (b.y > point.y) && point.x < a.x + (point.y - a.y) * dx / dy) inside = !inside;
  }
  return inside ? 0 : nearest;
}

function randomFor(seed) {
  let state = (seed ^ 0x51c08209) >>> 0;
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state / 4_294_967_296;
  };
}

function centerOf(points) {
  return points.reduce(({ x, y }, point) => ({ x: x + point.x / points.length, y: y + point.y / points.length }), { x: 0, y: 0 });
}

function parcelContains(points, x, y) {
  let side = 0;
  for (const [index, a] of points.entries()) {
    const b = points[(index + 1) % points.length];
    const cross = (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
    if (Math.abs(cross) < 1e-6) continue;
    if (side && side !== Math.sign(cross)) return false;
    side = Math.sign(cross);
  }
  return true;
}

function sharedFieldEdge(first, second) {
  if (first.points === first.corners && second.points === second.corners) return true;
  const [a, b] = first.corners.filter(point => second.corners.includes(point));
  if (!b) return false;
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const length = Math.hypot(dx, dy);
  const span = points => {
    const positions = points.filter(({ x, y }) => Math.abs((x - a.x) * dy - (y - a.y) * dx) < length * 1e-5)
      .map(({ x, y }) => ((x - a.x) * dx + (y - a.y) * dy) / length);
    return [Math.min(...positions), Math.max(...positions)];
  };
  const [firstStart, firstEnd] = span(first.points);
  const [secondStart, secondEnd] = span(second.points);
  return Math.min(firstEnd, secondEnd) - Math.max(firstStart, secondStart) >= Math.min(length * 0.72, 120);
}

function cropGrid(size, random, elevationAt, roads, river) {
  // Floodplain meadows can end at the bank rather than dropping out whenever a corner reaches water.
  const banks = river ? [river.west, river.east].map(points => ({
    width: 76, points: points.filter((_, index) => index % 4 === 0 || index === points.length - 1),
  })) : [];
  const { trim } = createFieldRoads([...roads, ...banks], size);
  const pitch = Math.sqrt(290_000 / SHARED_FIELD_ASPECT);
  const cells = [];
  for (const cell of sharedParcelGrid(size, pitch, random, elevationAt)) {
    const { points: corners, center: { x, y } } = cell;
    if (x < 0 || y < 0 || x > size || y > size) continue;
    const points = trim(corners);
    if (!points) continue;
    const area = polygonArea(points);
    if (area < MINIMUM_PARCEL_AREA) continue;
    if (points === corners) {
      cells.push({ ...cell, corners });
    } else {
      const center = centerOf(points);
      const reach = Math.max(...points.map(point => distance(point, center)));
      cells.push({ ...cell, corners, points, center, reach });
    }
  }
  return cells;
}

function subdivideParcel({ points, corners: [a, b, c, d], variation }, random) {
  // Some older strips have been divided while their neighbors still retain the original boundary.
  if (variation > 0.58 || polygonArea(points) < 2.4 * MINIMUM_PARCEL_AREA) return [points];
  const corner = variation < 0.28;
  const across = variation < 0.37;
  const firstCut = corner ? 0.70 + 0.14 * random() : 0.31 + 0.35 * random();
  const secondCut = corner ? 0.68 + 0.16 * random() : 0.40 + 0.27 * random();
  const start = pointAlong(a, across ? b : d, firstCut);
  const end = corner ? pointAlong(a, d, secondCut) : across ? pointAlong(d, c, secondCut) : pointAlong(b, c, secondCut);
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  const halves = [clipToSide(points, start, -dy, dx, 0), clipToSide(points, start, dy, -dx, 0)];
  return halves.every(half => polygonArea(half) >= MINIMUM_PARCEL_AREA) ? halves : [points];
}

function rowBearing(points, contour, grade) {
  if (grade >= 0.075) return contour;
  const cos = Math.cos(contour);
  const sin = Math.sin(contour);
  const along = points.map(({ x, y }) => x * cos + y * sin);
  const across = points.map(({ x, y }) => y * cos - x * sin);
  // On easier ground machinery can work along the long axis of an enclosed strip.
  return Math.max(...across) - Math.min(...across) > 1.4 * (Math.max(...along) - Math.min(...along))
    ? contour + Math.PI / 2 : contour;
}

function surveyLand(size, builtUp, { elevationAt, isUsable, valleyFloorAt }) {
  const samplePitch = 48;
  const slopeRadius = 20;
  const maximumTerraceRise = 90;
  const slopeAt = (x, y) => Math.hypot(
    elevationAt(x + slopeRadius, y) - elevationAt(x - slopeRadius, y),
    elevationAt(x, y + slopeRadius) - elevationAt(x, y - slopeRadius),
  ) / (2 * slopeRadius);
  // Broad hillsides and crests can have gentle grades while sitting well above the valley.
  const usable = (x, y) => x >= 0 && x <= size && y >= 0 && y <= size && isUsable(x, y)
    && (!valleyFloorAt || elevationAt(x, y) - valleyFloorAt(y) <= maximumTerraceRise);

  const results = new WeakMap();
  return ({ corners, points, center, reach }) => {
    if (results.has(points)) return results.get(points);
    const [a, b, c, d] = corners;
    let slope = Infinity;
    const survey = (x, y) => {
      slope = usable(x, y) ? Math.max(slope, slopeAt(x, y)) : Infinity;
    };
    if (usable(center.x, center.y) && points.every(({ x, y }) => usable(x, y))
      && builtUp.every(({ point, setback }) => distance(point, center) >= setback + reach
        || distanceToField(point, points) >= setback)) {
      slope = 0;
      // The road-facing border can cut across the original survey grid.
      if (points !== corners) {
        for (const [index, start] of points.entries()) {
          const end = points[(index + 1) % points.length];
          const steps = Math.ceil(distance(start, end) / samplePitch);
          for (let i = 0; i < steps && slope <= MAX_FIELD_SLOPE; i++) {
            survey(mix(start.x, end.x, i / steps), mix(start.y, end.y, i / steps));
          }
        }
      }
      const width = Math.ceil(Math.max(distance(a, b), distance(d, c)) / samplePitch);
      const height = Math.ceil(Math.max(distance(a, d), distance(b, c)) / samplePitch);
      for (let row = 0; row <= height && slope <= MAX_FIELD_SLOPE; row++) {
        const v = row / height;
        for (let column = 0; column <= width; column++) {
          const u = column / width;
          const x = mix(mix(a.x, b.x, u), mix(d.x, c.x, u), v);
          const y = mix(mix(a.y, b.y, u), mix(d.y, c.y, u), v);
          if (points === corners || parcelContains(points, x, y)) survey(x, y);
          if (slope > MAX_FIELD_SLOPE) break;
        }
      }
    }
    results.set(points, slope);
    return slope;
  };
}

function growDistrict(first, nearby, fieldGrade, target) {
  const pending = new Map([[first.id, { parcel: first, priority: 0, borders: 0 }]]);
  const selected = new Set();
  const parcels = [];
  const score = ({ priority, borders }) => priority - borders * 0.14;
  while (pending.size && parcels.length < target) {
    // Prefer plots that fill a gap between several fields in the district.
    const { parcel } = [...pending.values()].reduce((best, next) => score(next) < score(best) ? next : best);
    pending.delete(parcel.id);
    selected.add(parcel.id);
    parcels.push(parcel);
    for (const neighbor of parcel.neighbors) {
      if (selected.has(neighbor)) continue;
      const candidate = nearby.get(neighbor);
      if (!candidate || !sharedFieldEdge(parcel, candidate.cell)) continue;
      const existing = pending.get(neighbor);
      if (existing) {
        existing.borders++;
        continue;
      }
      const grade = fieldGrade(candidate.cell);
      if (grade <= MAX_FIELD_SLOPE) {
        pending.set(neighbor, { parcel: candidate.cell, priority: candidate.priority + grade * 5, borders: 1 });
      }
    }
  }
  return parcels;
}

export function createFarmland({ size, seed, places, roads = [], bridges = [], river }, terrain) {
  const builtUp = places.filter(({ kind }) => Object.hasOwn(buildingSetbacks, kind))
    .map(({ point, kind }) => ({ point, kind, setback: buildingSetbacks[kind] }));
  const towns = builtUp.filter(({ kind }) => kind === 'town');
  const random = randomFor(seed);
  const grid = cropGrid(size, random, terrain.elevationAt, [...roads, ...bridges], river);
  const viablePlots = new Set(grid.map(({ id }) => id));
  const maxParcelReach = grid.reduce((maximum, { reach }) => Math.max(maximum, reach), 0);
  const surveyedSlope = surveyLand(size, builtUp, terrain);
  const searchRadius = size * 0.33;
  const openDistance = 1100;
  const riverSide = ({ x, y }) => {
    if (!river?.center.length) return 0;
    const station = Math.max(0, Math.min(1, y / size));
    const section = river.center[Math.round(station * (river.center.length - 1))];
    return x < section.x ? -1 : 1;
  };
  const ruralCells = grid.map(cell => {
    const { x, y } = cell.center;
    const clearance = Math.min(...towns.map(({ point, setback }) => distance(cell.center, point) - setback));
    const nearTown = Math.max(0, 1 - clearance / openDistance);
    const nearEdge = Math.max(0, 1 - Math.min(x, y, size - x, size - y) / (searchRadius * 0.65));
    const neighbors = cell.neighbors.filter(id => viablePlots.has(id)).length;
    return { cell, clearance, nearTown, side: riverSide(cell.center),
      rank: nearTown * 0.68 + nearEdge * 0.23 + cell.variation * 0.44 - neighbors * 0.04 };
  }).filter(({ clearance }) => clearance >= 0);
  const starts = ruralCells.toSorted((a, b) => a.rank - b.rank);
  const alreadyFarmed = new Set();
  const centers = [];
  const settledBanks = new Set();
  const fields = [];

  while (starts.length && centers.length < 2) {
    const { cell: start, side } = starts.shift();
    if (settledBanks.has(side) || alreadyFarmed.has(start.id)
      || centers.some(point => distance(point, start.center) < searchRadius)) continue;

    // A district grows on the open side of nearby towns instead of circling a built-up centre.
    const divides = towns.filter(({ point }) => distance(point, start.center) < searchRadius + maxParcelReach)
      .map(({ point }) => ({ point, dx: start.center.x - point.x, dy: start.center.y - point.y }));
    const fieldGrade = cell => divides.every(({ point, dx, dy }) => cell.points.every(({ x, y }) =>
      (x - point.x) * dx + (y - point.y) * dy >= 0)) ? surveyedSlope(cell) : Infinity;
    if (fieldGrade(start) > MAX_FIELD_SLOPE) continue;
    const nearby = new Map();
    for (const { cell, nearTown, side: bank } of ruralCells) {
      if (bank !== side || alreadyFarmed.has(cell.id)) continue;
      const relativeDistance = distance(cell.center, start.center) / searchRadius;
      if (relativeDistance > 1) continue;
      nearby.set(cell.id, { cell, priority: relativeDistance + cell.variation * 0.09 + nearTown * 0.22 });
    }

    const target = 22 + Math.round(random() * 8);
    const parcels = growDistrict(start, nearby, fieldGrade, target);
    if (parcels.length < 6) continue;
    for (const parcel of parcels) {
      alreadyFarmed.add(parcel.id);
      const [a, b] = parcel.corners;
      const contour = Math.atan2(b.y - a.y, b.x - a.x);
      for (const points of subdivideParcel(parcel, random)) {
        fields.push({ points, rowAngle: rowBearing(points, contour, surveyedSlope(parcel)) });
      }
    }
    centers.push(start.center);
    if (side !== 0) settledBanks.add(side);
  }
  return fields;
}
