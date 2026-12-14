import { createPaddockFences } from './paddockFences.mjs';
import { CountrysideGenerationError } from './generationError.mjs';

const opening = 7;
const feederWidth = 5;
const headlandWidth = 4.4;
const gatePostAllowance = 0.34;
const minGateApproach = feederWidth / (opening - gatePostAllowance);
const minHeadlandApproach = headlandWidth / (opening - gatePostAllowance);
const distance = (a, b) => Math.hypot(b.x - a.x, b.z - a.z);
const mix = (a, b, t) => ({ x: a.x + (b.x - a.x) * t, z: a.z + (b.z - a.z) * t });

function project(point, start, end) {
  const x = end.x - start.x;
  const z = end.z - start.z;
  return Math.max(0, Math.min(1, ((point.x - start.x) * x + (point.z - start.z) * z) / (x * x + z * z)));
}

function describeField({ points }) {
  const center = {
    x: points.reduce((sum, point) => sum + point.x, 0) / points.length,
    z: points.reduce((sum, point) => sum + point.z, 0) / points.length,
  };
  let perimeter = 0;
  const edges = points.map((start, i) => {
    const end = points[(i + 1) % points.length];
    const length = distance(start, end);
    const edge = { start, end, length, from: perimeter };
    perimeter += length;
    return edge;
  });
  const radius = Math.min(...edges.map(({ start, end }) => distance(center, mix(start, end, project(center, start, end)))));
  return { points, edges, perimeter, center, inset: Math.min(0.25, 8 / radius), seams: [] };
}

function onEdge(point, { start, end }) {
  return distance(point, mix(start, end, project(point, start, end))) < 1e-5;
}

function insideField(point, { edges }) {
  let inside = false;
  for (const { start: a, end: b } of edges) {
    if ((a.z > point.z) !== (b.z > point.z) && point.x < a.x + (b.x - a.x) * (point.z - a.z) / (b.z - a.z)) inside = !inside;
  }
  return inside;
}

function positionOnBoundary(field, point) {
  const edge = field.edges.find(edge => onEdge(point, edge));
  return edge.from + distance(edge.start, point);
}

function gateAt(seam, along) {
  const { start, end, length, fields } = seam;
  return {
    point: mix(start, end, along / length),
    start: mix(start, end, (along - opening / 2) / length),
    end: mix(start, end, (along + opening / 2) / length),
    fields,
  };
}

function endsOf(seam) {
  const setback = Math.min(16, seam.length / 3);
  return [setback, seam.length - setback];
}

function roadSegments(roads) {
  return roads.map(({ id, width, points }) => {
    let length = 0;
    const segments = [];
    for (let i = 1; i < points.length; i++) {
      const start = points[i - 1];
      const end = points[i];
      const span = distance(start, end);
      if (span === 0) continue;
      segments.push({ start, end, length: span, from: length });
      length += span;
    }
    return { id, width, length, segments };
  });
}

function approachAngle(point, gate, { start, end, length }) {
  const run = distance(point, gate);
  return Math.abs((end.x - start.x) * (gate.z - point.z) - (end.z - start.z) * (gate.x - point.x)) / (length * run);
}

function findYard({ point, gate, length }, fields, roads, isDry) {
  for (const setback of [45, 55, 65, 75, 38, 32]) {
    if (length - setback < 30) continue;
    const yard = mix(gate.point, point, setback / length);
    const nearField = fields.some(field => insideField(yard, field) || field.edges.some(({ start, end }) =>
      distance(yard, mix(start, end, project(yard, start, end))) < 25));
    if (nearField) continue;
    const nearRoad = roads.some(road => road.segments.some(({ start, end }) =>
      distance(yard, mix(start, end, project(yard, start, end))) < road.width / 2 + 24));
    if (nearRoad) continue;
    if ([{ x: 0, z: 0 }, { x: -24, z: 0 }, { x: 24, z: 0 }, { x: 0, z: -24 }, { x: 0, z: 24 }]
      .every(({ x, z }) => isDry({ x: yard.x + x, z: yard.z + z }))) return yard;
  }
  return null;
}

function clearApproach({ point, gate, length }, fields, isDry) {
  const perpendicularX = (gate.point.z - point.z) * feederWidth / (2 * length);
  const perpendicularZ = (point.x - gate.point.x) * feederWidth / (2 * length);
  const steps = Math.ceil(length / 5);
  for (let i = 0; i <= steps; i++) {
    const sample = mix(point, gate.point, i / steps);
    if ([-1, 0, 1].some(side => !isDry({ x: sample.x + side * perpendicularX, z: sample.z + side * perpendicularZ }))) return false;
    if (i < steps && fields.some(field => insideField(sample, field))) return false;
  }
  return true;
}

function findEntrance(exterior, fields, roads, isDry) {
  const options = [];
  for (const seam of exterior) {
    for (const along of [...endsOf(seam), ...[0.2, 0.35, 0.5, 0.65, 0.8].map(t => t * seam.length)]) {
      if (along < opening || seam.length - along < opening) continue;
      const gate = gateAt(seam, along);
      for (const road of roads) {
        let best;
        for (const segment of road.segments) {
          const t = project(gate.point, segment.start, segment.end);
          const station = segment.from + t * segment.length;
          if (station < 35 || road.length - station < 35) continue;
          const point = mix(segment.start, segment.end, t);
          const length = distance(point, gate.point);
          if (length < 62 || length >= (best?.length ?? Infinity)) continue;
          if (approachAngle(point, gate.point, segment) < 0.55 || approachAngle(point, gate.point, seam) < minGateApproach) continue;
          best = { point, gate, length, roadId: road.id };
        }
        if (best) options.push(best);
      }
    }
  }
  options.sort((a, b) => a.length - b.length);
  for (const option of options) {
    const yard = findYard(option, fields, roads, isDry);
    if (yard && clearApproach(option, fields, isDry)) return { ...option, yard };
  }
  return null;
}

function expandAccess(root, fields, operation) {
  const entries = new Map([[root.fields[0], { gate: root, cost: 0 }]]);
  const remaining = new Map(entries);
  while (remaining.size) {
    const [index, { gate, cost }] = [...remaining].sort(([, a], [, b]) => a.cost - b.cost)[0];
    remaining.delete(index);
    const field = fields[index];
    const station = positionOnBoundary(field, gate.point);
    for (const seam of field.seams) {
      const neighbor = seam.fields.find(candidate => candidate !== index);
      for (const along of endsOf(seam)) {
        const next = gateAt(seam, along);
        const around = Math.abs(positionOnBoundary(field, next.point) - station);
        const nextCost = cost + Math.min(around, field.perimeter - around) + 16;
        if (entries.has(neighbor) && (nextCost >= entries.get(neighbor).cost || !remaining.has(neighbor))) continue;
        const entry = { gate: next, cost: nextCost };
        entries.set(neighbor, entry);
        remaining.set(neighbor, entry);
      }
    }
    operation(index, gate);
  }
}

function fieldTracks(field, gates, addTrack) {
  const inset = point => mix(point, field.center, field.inset);
  const links = gates.map(gate => {
    const edge = field.edges.find(edge => onEdge(gate.point, edge));
    const start = inset(edge.start);
    const end = inset(edge.end);
    const along = project(gate.point, start, end);
    return { gate, edge, from: edge.from + edge.length * along, point: mix(start, end, along) };
  });
  links.sort((a, b) => a.from - b.from);
  for (const { gate, point, edge } of links) {
    const approach = [gate.point];
    if (approachAngle(point, gate.point, edge) < minHeadlandApproach) {
      // Enter square to the opening before turning towards the headland.
      const nx = (edge.start.z - edge.end.z) / edge.length;
      const nz = (edge.end.x - edge.start.x) / edge.length;
      const direction = Math.sign((field.center.x - gate.point.x) * nx + (field.center.z - gate.point.z) * nz);
      approach.push({ x: gate.point.x + nx * direction * 4, z: gate.point.z + nz * direction * 4 });
    }
    addTrack([...approach, point], headlandWidth);
  }
  if (links.length < 2) return;

  // Leave the longest unused headland empty and connect the remaining gates around the perimeter.
  let largestGap = -Infinity;
  let last;
  for (let i = 0; i < links.length; i++) {
    const next = (i + 1) % links.length;
    const gap = links[next].from - links[i].from + (next === 0 ? field.perimeter : 0);
    if (gap <= largestGap) continue;
    largestGap = gap;
    last = i;
  }
  for (let i = (last + 1) % links.length; i !== last; i = (i + 1) % links.length) {
    const next = (i + 1) % links.length;
    const from = links[i];
    const to = links[next];
    const corners = field.edges.filter(edge => next === 0 ? edge.from > from.from || edge.from < to.from : edge.from > from.from && edge.from < to.from);
    if (next === 0) corners.sort((a, b) => (a.from + field.perimeter - from.from) % field.perimeter - (b.from + field.perimeter - from.from) % field.perimeter);
    addTrack([from.point, ...corners.map(({ start }) => inset(start)), to.point], headlandWidth);
  }
}

export function createFarmAccess(paddocks, roads, isDry = () => true) {
  const fields = paddocks.map(describeField);
  const roadLines = roadSegments(roads);
  const exterior = [];
  for (const { start, end } of createPaddockFences(paddocks)) {
    const length = distance(start, end);
    if (length < opening * 2) continue;
    const adjoining = fields.flatMap((field, index) => field.edges.some(edge => onEdge(start, edge) && onEdge(end, edge)) ? [index] : []);
    const seam = { start, end, length, fields: adjoining };
    if (adjoining.length === 1) exterior.push(seam);
    if (adjoining.length === 2) for (const index of adjoining) fields[index].seams.push(seam);
  }

  const gates = [];
  const tracks = [];
  const farmsteads = [];
  const roadConnections = [];
  const addGate = gate => gates.push({ ...gate, id: `farm-gate-${gates.length + 1}` });
  const addTrack = (points, width) => tracks.push({ points, width, id: `farm-track-${tracks.length + 1}` });
  const visited = new Set();
  const fieldGates = fields.map(() => []);

  for (const [first] of fields.entries()) {
    if (visited.has(first)) continue;
    const component = new Set([first]);
    for (const index of component) for (const seam of fields[index].seams) for (const neighbor of seam.fields) component.add(neighbor);
    const entrance = findEntrance(exterior.filter(seam => component.has(seam.fields[0])), fields, roadLines, isDry);
    if (!entrance) throw new CountrysideGenerationError(`No dry road access to the paddock district beginning at field ${first}`);
    const { gate, point, roadId, yard } = entrance;
    roadConnections.push({ roadId, point });
    farmsteads.push({
      id: `farmstead-${farmsteads.length + 1}`, point: yard, roadId, field: gate.fields[0],
      heading: Math.atan2(gate.point.z - yard.z, gate.point.x - yard.x),
    });
    addTrack([point, yard], feederWidth);
    addTrack([yard, gate.point], feederWidth);
    expandAccess(gate, fields, (index, entry) => {
      addGate(entry);
      visited.add(index);
      for (const fieldIndex of entry.fields) fieldGates[fieldIndex].push(entry);
    });
  }

  for (const [index, field] of fields.entries()) fieldTracks(field, fieldGates[index], addTrack);
  return { gates, tracks, farmsteads, roadConnections };
}
