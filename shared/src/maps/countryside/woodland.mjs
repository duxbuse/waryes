const cells = 384;
const clearingRadii = { town: 2_600, farm: 480 };

function transition(value, start, end) {
  const t = Math.min(1, Math.max(0, (value - start) / (end - start)));
  return t * t * (3 - 2 * t);
}

function noiseAt(seed, x, y) {
  let hash = Math.imul(x + 0x519b3, 0x9e3779b1) ^ Math.imul(y + 0x18f53, 0x85ebca77) ^ seed;
  hash = Math.imul(hash ^ (hash >>> 16), 0x7feb352d);
  hash = Math.imul(hash ^ (hash >>> 15), 0x846ca68b);
  return ((hash ^ (hash >>> 16)) >>> 0) / 4_294_967_296;
}

function localNoise(seed, x, y) {
  const left = Math.floor(x);
  const top = Math.floor(y);
  const u = transition(x - left, 0, 1);
  const v = transition(y - top, 0, 1);
  const north = noiseAt(seed, left, top) * (1 - u) + noiseAt(seed, left + 1, top) * u;
  const south = noiseAt(seed, left, top + 1) * (1 - u) + noiseAt(seed, left + 1, top + 1) * u;
  return north * (1 - v) + south * v;
}

function cropMask(fields, step) {
  const mask = new Uint8Array(cells * cells);
  for (const { points } of fields) {
    const xs = points.map(({ x }) => x);
    const ys = points.map(({ y }) => y);
    const minColumn = Math.max(0, Math.floor(Math.min(...xs) / step));
    const maxColumn = Math.min(cells - 1, Math.floor(Math.max(...xs) / step));
    const minRow = Math.max(0, Math.floor(Math.min(...ys) / step));
    const maxRow = Math.min(cells - 1, Math.floor(Math.max(...ys) / step));
    for (let row = minRow; row <= maxRow; row++) {
      const y = (row + 0.5) * step;
      for (let column = minColumn; column <= maxColumn; column++) {
        const x = (column + 0.5) * step;
        let inside = false;
        for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
          const a = points[i];
          const b = points[j];
          if ((a.y > y) !== (b.y > y) && x < a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y)) inside = !inside;
        }
        if (inside) mask[row * cells + column] = 1;
      }
    }
  }
  return mask;
}

function dryGradient(elevations, dryBanks, cell, before, after, step) {
  const sameBank = dryBanks[cell];
  const useBefore = before !== cell && dryBanks[before] === sameBank;
  const useAfter = after !== cell && dryBanks[after] === sameBank;
  if (!useBefore && !useAfter) return 0;
  const low = elevations[useBefore ? before : cell];
  const high = elevations[useAfter ? after : cell];
  return (high - low) / (useBefore && useAfter ? 2 * step : step);
}

export function createWoodland(network, getElevation, getRiverAt) {
  const { seed, size } = network;
  const step = size / cells;
  // Feature sizes shrink in a battlefield, with enough detail to show a wooded bank.
  const landscapeScale = Math.sqrt(size / 100_000);
  const mainBankReach = 1700 * landscapeScale;
  const strongSlope = 0.039 / landscapeScale ** 0.4;
  const elevations = new Float32Array(cells * cells);
  const dryBanks = new Int8Array(cells * cells);
  const rivers = Array.from({ length: cells }, (_, row) => getRiverAt(network, (row + 0.5) * step));
  for (let row = 0; row < cells; row++) {
    const y = (row + 0.5) * step;
    const river = rivers[row];
    for (let column = 0; column < cells; column++) {
      const x = (column + 0.5) * step;
      const cell = row * cells + column;
      if (x >= river.west && x <= river.east) continue;
      dryBanks[cell] = x < river.west ? -1 : 1;
      elevations[cell] = getElevation(network, x, y);
    }
  }

  const crops = cropMask(network.fields, step);
  const clearings = network.places.filter(({ kind }) => Object.hasOwn(clearingRadii, kind))
    .map(({ point, kind }) => ({ ...point, radius: clearingRadii[kind] * landscapeScale }));
  const coverage = new Uint8ClampedArray(cells * cells);
  for (let row = 0; row < cells; row++) {
    const y = (row + 0.5) * step;
    const river = rivers[row];
    for (let column = 0; column < cells; column++) {
      const x = (column + 0.5) * step;
      const i = row * cells + column;
      if (!dryBanks[i] || crops[i]) continue;

      const eastWest = dryGradient(elevations, dryBanks, i, row * cells + Math.max(0, column - 1),
        row * cells + Math.min(cells - 1, column + 1), step);
      const northSouth = dryGradient(elevations, dryBanks, i, Math.max(0, row - 1) * cells + column,
        Math.min(cells - 1, row + 1) * cells + column, step);
      const grade = Math.hypot(eastWest, northSouth);
      const slope = transition(grade, 0.011, strongSlope);
      const district = localNoise(seed ^ 0x57d87e3, x / (16_000 * landscapeScale), y / (16_000 * landscapeScale));
      const glades = localNoise(seed ^ 0xce8532c, x / (4800 * landscapeScale), y / (4800 * landscapeScale));
      const fringe = localNoise(seed ^ 0x17e351b, x / (1300 * landscapeScale), y / (1300 * landscapeScale));
      const grain = noiseAt(seed ^ 0x7619f32, column, row);

      const openings = transition(glades * 0.69 + fringe * 0.31, 0.24, 0.52);
      const canopy = transition(0.58 * slope + 0.25 * district + 0.22 * glades + 0.17 * fringe, 0.46, 0.63) * openings;
      const groves = 0.32 * transition(district * 0.52 + glades * 0.28 + fringe * 0.20, 0.65, 0.84);
      const bankDistance = Math.max(river.west - x, x - river.east);
      const nearBank = 1 - transition(bankDistance, 0, mainBankReach);
      const banks = 0.82 * nearBank * transition(grade, 0.016, strongSlope * 1.6) * (0.54 + 0.46 * openings);
      let outsideClearing = 1;
      for (const clearing of clearings) {
        const dx = x - clearing.x;
        const dy = y - clearing.y;
        if (Math.abs(dx) >= clearing.radius || Math.abs(dy) >= clearing.radius) continue;
        const distance = Math.hypot(dx, dy) / clearing.radius;
        outsideClearing = Math.min(outsideClearing, transition(distance, 0.25, 1));
      }

      const density = Math.max(canopy, groves, banks) * outsideClearing;
      if (density <= 0.025) continue;
      coverage[i] = 208 * density * (0.76 + grain * 0.24);
    }
  }
  return { coverage, cells };
}
