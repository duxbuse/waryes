import { ROAD_WIDTHS, type BiomeType, type Bridge, type CaptureZone, type DeploymentZone, type ObjectiveType, type Road,
  type TerrainCell, type TerrainFeature, type WaterBody } from '../../data/types';
import { DeterministicRNG } from '../../utils/DeterministicRNG';
import { findGridPath } from '../../simulation/GridPathfinding';

type Point = { x: number; z: number };
type Bank = -1 | 1;
const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.z - b.z);
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const smooth = (t: number) => t <= 0 ? 0 : t >= 1 ? 1 : t * t * (3 - 2 * t);
const relief = { mountains: .051, mesa: .038, plains: .021, tundra: .032, rainforest: .039, cities: 0 };
const woodland = { mountains: .47, mesa: .77, plains: .59, tundra: .67, rainforest: .35, cities: 1 };

// Sample in fractions of the board, preserving a recognisable landscape at all three scales.
function noiseField(rng: DeterministicRNG) {
  const values = Float32Array.from({ length: 128 * 128 }, () => rng.next());
  const value = (x: number, z: number) => values[(x & 127) + ((z & 127) << 7)]!;
  return (x: number, z: number) => {
    const i = Math.floor(x), j = Math.floor(z);
    const a = smooth(x - i), b = smooth(z - j);
    return mix(mix(value(i, j), value(i + 1, j), a), mix(value(i, j + 1), value(i + 1, j + 1), a), b);
  };
}

function landscape(seed: number, width: number, biome: BiomeType, terrain: TerrainCell[][]) {
  const rng = new DeterministicRNG(seed ^ 0xd47a1);
  const n = terrain.length, step = width / n;
  const phase = () => rng.next() * Math.PI * 2;
  const a = phase(), b = phase(), c = phase();
  const tilt = rng.nextFloat(-.27, .27);
  // Broad diagonal valleys have longer bends than the winding lowland rivers.
  const frequency = 12 - Math.abs(tilt) * 12;
  const breadth = .047 + .032 * Math.abs(Math.cos(c));
  const riverWidth = step * rng.nextFloat(2.5, 4.5);
  const islands = rng.next() < .55
    ? [rng.nextFloat(-.29, -.11), rng.nextFloat(.12, .31)]
    : [rng.nextFloat(-.25, .25)];
  const radius = islands.length === 1 ? rng.nextFloat(.115, .175) : .093;
  const north: Point[] = [], south: Point[] = [];
  const channels: WaterBody[] = [{ id: 'main', type: 'river', points: north, width: riverWidth, sectionStep: step }];
  for (let i = 0; i <= n; i++) {
    const x = i / n - .5;
    const bend = tilt * x + breadth * Math.sin(frequency * x + a)
      + .021 * Math.sin(21 * x + b) + .006 * Math.sin(46 * x + c);
    const split = Math.max(...islands.map(mid => smooth(1 - Math.abs(x - mid) / radius)));
    const half = split * ((islands.length === 1 ? .066 : .045) + .009 * Math.sin(25 * x + b));
    north.push({ x: x * width, z: (bend - half) * width });
    south.push({ x: x * width, z: (bend + half) * width });
  }
  for (const mid of islands) {
    const start = Math.floor((mid - radius + .5) * n), end = Math.ceil((mid + radius + .5) * n);
    channels.push({ id: 'braid_' + start, type: 'river', points: south.slice(start, end + 1), width: riverWidth, sectionStep: step });
  }

  const noise = noiseField(rng);
  const scale = relief[biome] * width;
  for (let j = 0; j < n; j++) {
    const z = j / n - .5;
    for (let i = 0; i < n; i++) {
      const x = i / n - .5;
      const tile = terrain[j]![i]!;
      const bank = Math.min(Math.abs(z * width - north[i]!.z), Math.abs(z * width - south[i]!.z)) - riverWidth / 2;
      // Warped ridges separated by low tributary valleys. Leave a flat apron at the waterline.
      const u = x + .10 * noise(5 * x, 5 * z);
      const v = z + .10 * noise(5 * x + 18, 5 * z);
      const fold = Math.abs(2 * noise(5 * u + 1, 5 * v + 6) - 1);
      const rock = noise(14 * u, 14 * v);
      let ridge = fold * (.52 + .48 * rock);
      if (biome === 'mesa') ridge = .68 * smooth((ridge - .18) * 4) + .14 * rock;
      const hills = .17 * noise(9 * u, 10 * v) + .055 * noise(25 * u, 25 * v) + .018 * noise(54 * x, 54 * z);
      const height = scale * (ridge + hills) * smooth((bank - step * 1.7) / (width * .077));
      const trees = noise(12 * u - 32, 14 * v) * .63 + noise(43 * x, 43 * z) * .37;
      tile.elevation = height;
      tile.type = bank <= 0 ? 'river' : height > scale * .56 ? 'hill' :
        trees > woodland[biome] ? 'forest' : 'field';
      tile.cover = tile.type === 'forest' ? 'heavy' : tile.type === 'field' ? 'light' : 'none';
    }
  }

  // Bound the steepest grade along either diagonal without lifting the riverbed.
  for (const d of [1, -1]) {
    for (let z = d === 1 ? 0 : n - 1; z >= 0 && z < n; z += d) {
      for (let x = d === 1 ? 0 : n - 1; x >= 0 && x < n; x += d) {
        const cell = terrain[z]![x]!;
        cell.elevation = Math.min(cell.elevation, step * .38 +
          Math.min(terrain[z - d]?.[x]?.elevation ?? Infinity, terrain[z]![x - d]?.elevation ?? Infinity));
      }
    }
  }
  return { north, south, channels, riverWidth, islands, rng, scale };
}

// The initial doubles as the single-letter code on the tactical chart.
const names = 'Ash Black Cinder Dusk Exile Flint Gloom Harrow Iron Jackal Kiln Lost'.split(' ');
const crossingCount = 5;
type Landmark = Point & {
  feature: string;
  type: ObjectiveType;
  town: boolean;
  variant: number;
};

/** Keep all roads and settlements, but put flags on only some of them. */
export function valleyObjectives(landmarks: Landmark[], count: number): CaptureZone[] {
  const pairs = Math.round(count / 3);
  const front = count - 2 * pairs;
  const crossings = landmarks.slice(0, crossingCount);
  const selected = [crossings[0]!]; // Always include the first island.
  while (selected.length < front) {
    // Counterbalance a bend towards one team and favour separated crossings.
    const bias = selected.reduce((sum, p) => sum + p.z, 0);
    const quality = (site: Point) => {
      const gap = Math.min(...selected.map(other => distance(other, site)));
      return gap - 2 * Math.abs(bias + site.z);
    };
    const remaining = crossings.filter(site => !selected.includes(site));
    const opposite = remaining.filter(site => site.z * bias < 0);
    const options = opposite.length ? opposite : remaining;
    selected.push(options.reduce((best, site) => quality(site) > quality(best) ? site : best));
  }
  // The survey stores inland landmarks in pairs with matched approach distances.
  selected.push(...landmarks.slice(crossingCount, crossingCount + 2 * pairs));
  return selected.map(({ x, z, feature, type, variant }, index) => {
    const size = type === 'radio_tower' ? 98 : 130;
    const name = names[index] + ' ' + feature;
    return { id: 'zone_' + name[0], name, x, z, width: size, height: size * .85,
      owner: 'neutral', captureProgress: 0, pointsPerTick: 2, objectiveType: type, visualVariant: variant };
  });
}

export function generateRiverValley(seed: number, width: number, biome: BiomeType,
  terrain: TerrainCell[][], deployment: DeploymentZone[]) {
  const { north, south, channels, riverWidth, islands, rng, scale } = landscape(seed, width, biome, terrain);
  const n = terrain.length, step = width / n;
  const column = (x: number) => Math.max(0, Math.min(n - 1, Math.floor((x / width + .5) * n)));
  const world = (i: number) => (i + .5) * step - width / 2;
  const elevation = (x: number, z: number) => terrain[column(z)]![column(x)]!.elevation;
  const landmarks: Landmark[] = [], roads: Road[] = [], bridges: Bridge[] = [], features: TerrainFeature[] = [];
  const banks = [-1, 1] as const;
  const approaches = { '-1': [] as Point[], '1': [] as Point[] };
  const addSite = (p: Point, feature: string, type: ObjectiveType, town: boolean) => {
    landmarks.push({ ...p, feature, type, town, variant: rng.nextInt(0, 2) });
  };
  const separation = (p: Point) => Math.min(...landmarks.map(other => distance(other, p)));
  const section = (i: number) => {
    const near = (north[i]!.z + north[i + 1]!.z) / 2;
    const far = (south[i]!.z + south[i + 1]!.z) / 2;
    return { x: world(i), z: (near + far) / 2, near, far };
  };

  // Join both shores at an island's broadest reach. Other crossings prefer
  // straight, low approaches and alternate which bridgehead holds the site.
  const ford = (i: number, island: boolean) => {
    const { x, z, near, far } = section(i);
    const reach = riverWidth / 2 + step * 1.25;
    const roadId = 'crossing_' + i;
    const start = { x, z: near - reach }, end = { x, z: far + reach };
    approaches[-1].push(start);
    approaches[1].push(end);
    roads.push({ id: roadId, type: 'highway', points: [start, end], width: ROAD_WIDTHS.highway });
    for (const center of island ? [near, far] : [z]) {
      bridges.push({ id: 'span_' + bridges.length, x, z: center, angle: Math.PI / 2,
        width: 22, length: riverWidth + 96, elevation: 3, deckElevations: [3, 3], roadId });
    }
    const sign = (landmarks.length + seed) % 2 ? 1 : -1;
    addSite({ x: x + 23, z: island ? z : z + sign * (reach + 62) }, island ? 'Isle' : 'Bridge',
      island ? 'supply_depot' : 'supply_cache', island);
  };
  for (const mid of islands) ford(column(mid * width), true);
  const crossings = Array.from({ length: n - 1 }, (_, i) => i).filter(i => {
    const p = section(i);
    return Math.abs(p.x) < .44 * width && p.near === p.far && Math.abs(north[i + 1]!.z - north[i]!.z) < .8 * step;
  });
  while (landmarks.length < crossingCount) {
    let best = -1, score = -Infinity;
    const bias = landmarks.reduce((sum, q) => sum + q.z, 0);
    for (const i of crossings) {
      const p = section(i);
      const gap = separation(p) / width;
      if (gap < .105) continue;
      const slopes = banks.map(side => elevation(p.x, p.z + side * width * .055) / scale);
      const value = Math.min(.20, gap) - .065 * (slopes[0]! + slopes[1]!)
        - .33 * Math.abs(bias + p.z) / width + rng.next() * .036;
      if (value > score) { score = value; best = i; }
    }
    if (best === -1) return;
    ford(best, false);
  }

  // Survey the relief in opposing directions. A valley has banks on both
  // sides, whereas a lookout has a drop in several directions.
  const survey = (side: Bank) => {
    const sites = [];
    const starts = deployment.filter(d => d.team === (side < 0 ? 'player' : 'enemy'));
    for (let sample = 0; sample < 850; sample++) {
      const i = rng.nextInt(column(-.44 * width), column(.44 * width) - 1);
      const x = world(i), z = side * world(rng.nextInt(column(.075 * width), column(.345 * width)));
      const water = section(i);
      if (side * (z - (side < 0 ? water.near : water.far)) < .058 * width) continue;
      const height = elevation(x, z);
      let trough = -Infinity, prominence = 0;
      for (let j = 0; j < 4; j++) {
        const dx = .04 * width * Math.cos(Math.PI / 4 * j);
        const dz = .04 * width * Math.sin(Math.PI / 4 * j);
        const a = elevation(x - dx, z - dz) - height;
        const b = elevation(x + dx, z + dz) - height;
        trough = Math.max(trough, Math.min(a, b));
        prominence -= (a + b) / 8;
      }
      const approach = Math.min(...starts.map(d => Math.hypot(
        Math.max(0, d.minX - x, x - d.maxX), Math.max(0, d.minZ - z, z - d.maxZ),
      ))) / width;
      sites.push({ x, z, trough, prominence, height, approach });
    }
    return sites;
  };
  const candidates = { '-1': survey(-1), '1': survey(1) };
  for (const [index, lookout] of [false, true, false, false, true].entries()) {
    // Pair landmarks by travel from the deployment edge, not their coordinates.
    // Alternate the first pick so neither bank always gets the best terrain.
    let target = 0;
    for (const side of (index + seed) % 2 ? [1, -1] as const : banks) {
      let score = -Infinity, best;
      for (const site of candidates[side]) {
        if ((lookout ? site.prominence : site.trough) < scale * .025) continue;
        const gap = separation(site) / width;
        if (gap < .104) continue;
        const relief = lookout ? site.prominence + .35 * site.height : site.trough - .24 * site.height;
        const travelBias = target ? Math.abs(target - site.approach)
          : index === 0 ? Math.max(0, site.approach - .10) : 0;
        const value = relief / scale + Math.min(.23, gap) * 1.55 - 7 * travelBias + rng.next() * .09;
        if (value > score) { score = value; best = site; }
      }
      if (!best) return;
      const { x, z, prominence, trough } = best;
      target = best.approach;
      approaches[side].push({ x, z });
      features.push({ id: 'relief_' + landmarks.length, type: lookout ? 'ridge' : 'valley', x, z,
        params: { radius: width * .04, elevationDelta: lookout ? prominence : -trough } });
      const name = lookout ? (index === 1 ? 'Ridge' : 'Peak') : (index === 2 ? 'Pass' : 'Vale');
      addSite({ x, z }, name, lookout ? 'radio_tower' : 'supply_depot', index === 0);
    }
  }

  // Roads prefer gentle grades. Keep the two networks on their own banks
  // so the only roads spanning water are the crossings surveyed above.
  const sections = north.slice(0, n).map((_, i) => section(i));
  const costs = terrain.map((row, j) => row.map((cell, i) => {
    const rise = Math.max(Math.abs((row[i + 1] ?? cell).elevation - cell.elevation),
      Math.abs((terrain[j + 1]?.[i] ?? cell).elevation - cell.elevation));
    return 1 + 8 * rise / step + .9 * cell.elevation / scale;
  }));
  const grid = (p: Point) => ({ x: column(p.x), z: column(p.z) });
  for (const side of banks) {
    const navGrid = costs.map((row, j) => row.map((cost, i) => {
      const bank = side < 0 ? sections[i]!.near : sections[i]!.far;
      return (world(j) - bank) * side > riverWidth / 2 + step * .65 ? cost : Infinity;
    }));
    const connect = (a: Point, b: Point, type: Road['type']) => {
      const path = findGridPath({ navGrid, start: grid(a), goal: grid(b), heuristicWeight: 1.5,
        straightLineDistanceLimit: n * 2, maxIterations: n * n });
      if (!path) return;
      const points = [a];
      for (let k = 0; k < path.length; k++) {
        const p = path[k]!;
        const tile = terrain[p.z]![p.x]!;
        if (tile.type !== 'river') {
          tile.type = 'road';
          tile.cover = 'none';
        }
        if (k > 0 && k + 1 < path.length) {
          const l = path[k - 1]!, r = path[k + 1]!;
          if (l.x + r.x === p.x * 2 && l.z + r.z === p.z * 2) continue;
          points.push({ x: world((l.x + p.x * 2 + r.x) / 4), z: world((l.z + p.z * 2 + r.z) / 4) });
        }
      }
      points.push(b);
      roads.push({ id: 'route_' + roads.length, type, width: ROAD_WIDTHS[type], points });
    };

    const stops = approaches[side];
    const network = [stops[0]!], remaining = stops.slice(1);
    while (remaining.length) {
      let nearest = Infinity, start = network[0]!, end = 0;
      for (const node of network) for (const [i, target] of remaining.entries()) {
        const gap = distance(node, target);
        if (gap < nearest) { nearest = gap; start = node; end = i; }
      }
      const next = remaining.splice(end, 1)[0]!;
      connect(start, next, 'town');
      network.push(next);
    }
    for (let i = -2; i <= 2; i++) {
      const entry = { x: width * (i * .18 + rng.nextFloat(-.045, .045)), z: side * width / 2 };
      const target = stops.reduce((a, b) => distance(a, entry) < distance(b, entry) ? a : b);
      connect(entry, target, 'highway');
    }
  }
  return { landmarks, roads, bridges, terrainFeatures: features, waterBodies: channels };
}
