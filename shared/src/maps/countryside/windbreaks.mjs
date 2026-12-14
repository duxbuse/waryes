import { createPaddockFences } from './paddockFences.mjs';

const canopyLimit = 3.5;
const lateralLimit = 0.7;
const roadClearance = 1.5;
const gateClearance = 20;
const buildingClearance = 5;
const minLineLength = 55;
const maxLines = 10;
const distance = (a, b) => Math.hypot(b.x - a.x, b.z - a.z);

function randomFor(seed) {
  let state = seed >>> 0;
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state / 0x100000000;
  };
}

function distanceToSegment(point, start, end) {
  const x = end.x - start.x;
  const z = end.z - start.z;
  const along = Math.max(0, Math.min(1, ((point.x - start.x) * x + (point.z - start.z) * z) / (x * x + z * z || 1)));
  return Math.hypot(point.x - start.x - x * along, point.z - start.z - z * along);
}

function sharedFences(paddocks) {
  return createPaddockFences(paddocks).flatMap(seam => {
    const fields = paddocks.flatMap(({ points }, index) => points.some((a, i) => {
      const b = points[(i + 1) % points.length];
      return distanceToSegment(seam.start, a, b) < 1e-6 && distanceToSegment(seam.end, a, b) < 1e-6;
    }) ? [index] : []);
    return fields.length === 2 ? [{ ...seam, fields }] : [];
  });
}

function fieldDistricts(paddocks, seams) {
  const neighbors = paddocks.map(() => []);
  for (const { fields: [a, b] } of seams) {
    neighbors[a].push(b);
    neighbors[b].push(a);
  }
  const district = new Map();
  for (const first of neighbors.keys()) {
    if (district.has(first)) continue;
    const connected = new Set([first]);
    for (const field of connected) {
      district.set(field, first);
      for (const neighbor of neighbors[field]) connected.add(neighbor);
    }
  }
  return district;
}

function clearanceFor(map, { start, end }) {
  const { tracks, gates } = map.farmAccess;
  const overlaps = (a, b, margin) => {
    const reach = margin + lateralLimit + canopyLimit;
    return Math.max(a.x, b.x) + reach >= Math.min(start.x, end.x)
      && Math.min(a.x, b.x) - reach <= Math.max(start.x, end.x)
      && Math.max(a.z, b.z) + reach >= Math.min(start.z, end.z)
      && Math.min(a.z, b.z) - reach <= Math.max(start.z, end.z);
  };
  const paths = new Set([...map.roads, ...tracks]);
  const lanes = [];
  for (const { points, width } of paths.values()) {
    const reach = width / 2 + roadClearance;
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1];
      const b = points[i];
      if (overlaps(a, b, reach)) lanes.push({ a, b, reach });
    }
  }
  const keepClear = [
    ...gates.map(({ point }) => ({ point, reach: gateClearance })),
    ...map.buildings.map(building => ({ point: building, reach: Math.hypot(building.width, building.depth) / 2 + buildingClearance })),
  ].filter(({ point, reach }) => overlaps(point, point, reach));
  return (point, radius) => lanes.every(({ a, b, reach }) => distanceToSegment(point, a, b) >= reach + radius)
    && keepClear.every(blocker => distance(point, blocker.point) >= blocker.reach + radius);
}

function findClearRuns(length, at, free) {
  const runs = [];
  let run;
  for (let station = 11; station <= length - 11; station += 2) {
    if (free(at(station), canopyLimit + lateralLimit)) {
      run ??= { start: station, end: station };
      run.end = station;
    } else {
      if (run && run.end - run.start >= minLineLength) runs.push(run);
      run = undefined;
    }
  }
  if (run && run.end - run.start >= minLineLength) runs.push(run);
  return runs;
}

function placeLine(seam, map, random, featuredGate) {
  const { start, end, fields } = seam;
  const length = distance(start, end);
  const dx = (end.x - start.x) / length;
  const dz = (end.z - start.z) / length;
  const at = (station, offset = 0) => ({ x: start.x + station * dx - offset * dz, z: start.z + station * dz + offset * dx });
  const free = clearanceFor(map, seam);
  const runs = findClearRuns(length, at, free);
  const gateAt = featuredGate && distance(start, featuredGate.point);
  const distanceFromGate = run => Math.min(Math.abs(run.start - gateAt), Math.abs(run.end - gateAt));
  runs.sort((a, b) => featuredGate ? distanceFromGate(a) - distanceFromGate(b) : (b.end - b.start) - (a.end - a.start));

  for (const run of runs) {
    const span = Math.min(run.end - run.start, 76 + random() * 84);
    const offset = featuredGate ? (gateAt < run.start ? 0 : 1) : random();
    const first = run.start + (run.end - run.start - span) * offset;
    const bias = random() < 0.5 ? -0.32 : 0.32;
    let planting = [];
    for (let station = first; station <= first + span; station += 5.8 + random() * 3.8) {
      const age = random();
      const radius = 2.15 + age * 1.2 + random() * 0.1;
      const height = 7.3 + age * 5.2 + random() * 0.5;
      const point = at(station, bias + (random() - 0.5) * 0.74);
      if (!free(point, radius)) {
        if (planting.length && planting.at(-1).station - planting[0].station >= minLineLength) break;
        planting = [];
      } else {
        planting.push({ station, tree: { ...point, height, radius } });
      }
    }
    if (planting.length < 7 || planting.at(-1).station - planting[0].station < minLineLength) continue;
    return { id: `windbreak-${fields.join('-')}`, start: at(planting[0].station), end: at(planting.at(-1).station), fields, trees: planting.map(({ tree }) => tree) };
  }
  return null;
}

function westernSharedGate({ farmsteads, gates }) {
  const farm = [...farmsteads].sort((a, b) => a.point.x - b.point.x)[0];
  const entrance = gates.find(gate => gate.fields.length === 1 && gate.fields[0] === farm?.field);
  if (!entrance) return null;
  return gates.filter(gate => gate.fields.length === 2 && gate.fields.includes(farm.field))
    .sort((a, b) => distance(a.point, entrance.point) - distance(b.point, entrance.point))[0];
}

export function createPaddockWindbreaks(map) {
  const priority = westernSharedGate(map.farmAccess);
  const seams = sharedFences(map.paddocks);
  const districts = fieldDistricts(map.paddocks, seams);
  const groups = new Map();
  for (const [index, seam] of seams.entries()) {
    const random = randomFor(map.seed ^ Math.imul(index + 1, 0x9e3779b1));
    const featuredGate = priority && distanceToSegment(priority.point, seam.start, seam.end) < 1e-6 ? priority : null;
    const district = districts.get(seam.fields[0]);
    if (!groups.has(district)) groups.set(district, { candidates: [], total: 0, planted: 0 });
    const group = groups.get(district);
    group.candidates.push({ seam, random, featuredGate, rank: featuredGate ? -1 : random() });
    group.total++;
  }
  for (const { candidates } of groups.values()) candidates.sort((a, b) => a.rank - b.rank);

  const lines = [];
  while (lines.length < maxLines) {
    const group = [...groups.values()].filter(group => group.candidates.length)
      .sort((a, b) => a.planted / a.total - b.planted / b.total || a.candidates[0].rank - b.candidates[0].rank)[0];
    if (!group) break;
    const { seam, random, featuredGate } = group.candidates.shift();
    const id = `windbreak-${seam.fields.join('-')}`;
    if (lines.some(line => line.id === id)) continue;
    const line = placeLine(seam, map, random, featuredGate);
    if (!line) continue;
    const center = line.trees[Math.floor(line.trees.length / 2)];
    if (lines.some(existing => distance(center, existing.trees[Math.floor(existing.trees.length / 2)]) < 320)) continue;
    lines.push(line);
    group.planted++;
  }
  return lines;
}
