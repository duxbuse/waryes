function reliefRandom(seed) {
  let state = (seed ^ 0x5ac48621) >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let word = Math.imul(state ^ (state >>> 15), state | 1);
    word ^= word + Math.imul(word ^ (word >>> 7), word | 61);
    return ((word ^ (word >>> 14)) >>> 0) / 4_294_967_296;
  };
}

function transition(value, from, to) {
  const t = Math.max(0, Math.min(1, (value - from) / (to - from)));
  return t * t * (3 - 2 * t);
}

function terrainNoise(seed, x, y, scale) {
  const column = Math.floor(x / scale);
  const row = Math.floor(y / scale);
  const fx = transition(x / scale - column, 0, 1);
  const fy = transition(y / scale - row, 0, 1);
  function sample(column, row) {
    let hash = Math.imul(column, 0x9e3779b1) ^ Math.imul(row, 0x85ebca77) ^ seed;
    hash = Math.imul(hash ^ (hash >>> 16), 0x7feb352d);
    return ((hash ^ (hash >>> 15)) >>> 0) / 4_294_967_296;
  }
  const north = sample(column, row) * (1 - fx) + sample(column + 1, row) * fx;
  const south = sample(column, row + 1) * (1 - fx) + sample(column + 1, row + 1) * fx;
  return north * (1 - fy) + south * fy;
}

export function sampleTerraceRelief(seed, terrain, x, y, bankOffset, westBank) {
  if (bankOffset < 185) return 0;
  const bankSeed = seed ^ (westBank ? 0x45bd03b : 0x2d669c9);
  const reach = terrainNoise(bankSeed, 0, y, 870);
  // A low floodplain separates the channel from an asymmetric terrace shoulder.
  const toe = Math.max(185, terrain.terrace * 0.57) + 92 * reach;
  const shoulder = transition(bankOffset, toe, toe + 180 + reach * 95);
  const terrace = (16 + 13 * terrainNoise(bankSeed ^ 0x8f1e3, 0, y, 1240)) * shoulder;
  const inland = transition(bankOffset, toe + 55, toe + 430);
  const hummocks = 23 * (terrainNoise(seed ^ 0x5dfac0, x, y, 520) - 0.5)
    + 5.5 * (terrainNoise(seed ^ 0x892c7, x, y, 175) - 0.5);
  return terrace * (1 - 0.68 * transition(bankOffset, 1500, 3600)) + hummocks * inland;
}

export function createLocalRelief(seed, riverAt, size = 10_000) {
  const random = reliefRandom(seed);
  const range = (min, max) => min + (max - min) * random();
  const ground = fraction => fraction * size;
  const landform = ['lowland', 'ridge', 'broken-hills'][Math.floor(random() * 3)];
  const flank = random() < 0.5 ? -1 : 1;
  const longForm = random() < 0.5;
  const hill = (x, y, height, length, width, angle) => ({
    x, y, height, length: ground(length), width: ground(width), cos: Math.cos(angle), sin: Math.sin(angle),
  });
  const inland = (x, y, side) => {
    const { west, east } = riverAt(y);
    return side < 0 ? Math.min(x, west - ground(0.16)) : Math.max(x, east + ground(0.16));
  };

  if (landform === 'lowland') {
    const count = longForm ? Math.floor(range(1, 3)) : Math.floor(range(2, 5));
    const hills = Array.from({ length: count }, (_, index) => {
      const side = index === 0 || random() < 0.7 ? flank : -flank;
      const x = ground(0.5 + side * range(0.24, 0.49));
      const y = ground(range(0.06, 0.96));
      return hill(inland(x, y, side), y, longForm ? range(15, 30) : range(23, 53),
        range(0.19, 0.38), range(0.10, 0.22), range(0, Math.PI));
    });
    return {
      landform, hills, reliefStyle: longForm ? 'Floodplain' : 'Rolling terraces',
      terrace: ground(range(0.028, 0.052)), valleyWidth: ground(range(0.095, 0.14)), roughness: range(3, 5),
    };
  }

  if (landform === 'ridge') {
    const direction = random() < 0.5 ? 1 : -1;
    const start = longForm ? range(-0.055, 0.075) : range(0.04, 0.50);
    const run = longForm ? range(0.60, 0.89) : range(0.32, 0.52);
    const bend = range(-0.09, 0.09);
    const drift = longForm ? range(-0.095, 0.095) : -flank * range(0.13, 0.21);
    const center = ground(0.5 + flank * range(0.29, 0.41));
    const count = longForm ? Math.floor(range(4, 6)) : Math.floor(range(3, 5));
    const positions = Array.from({ length: count }, (_, index) => {
      const t = index / (count - 1);
      const step = start + t * run;
      const y = ground(direction > 0 ? step : 1 - step);
      const x = center + ground(t * drift + bend * Math.sin(Math.PI * t) + range(-0.012, 0.012));
      return { x: inland(x, y, flank), y };
    });
    const hills = positions.map(({ x, y }, index) => {
      const a = positions[Math.max(0, index - 1)];
      const b = positions[Math.min(positions.length - 1, index + 1)];
      const heading = Math.atan2(b.y - a.y, b.x - a.x) + range(-0.12, 0.12);
      return hill(x, y, longForm ? range(115, 164) : range(105, 177),
        longForm ? range(0.15, 0.235) : range(0.15, 0.24), range(0.067, 0.14), heading);
    });
    return {
      landform, hills, reliefStyle: longForm ? 'Escarpment' : 'Spur ridge',
      terrace: ground(range(0.019, 0.032)), valleyWidth: ground(range(0.083, 0.12)), roughness: range(5, 8),
    };
  }

  const clusterY = ground(range(0.18, 0.84));
  const clusterX = ground(0.5 + flank * range(0.23, 0.38));
  const count = longForm ? Math.floor(range(3, 5)) : Math.floor(range(4, 7));
  const hills = Array.from({ length: count }, (_, index) => {
    const opposite = index === count - 1 && random() < (longForm ? 0.64 : 0.40);
    const side = opposite ? -flank : flank;
    const x = opposite ? ground(0.5 + side * range(0.25, 0.42)) : clusterX + ground(range(-0.10, 0.10));
    const y = index === 0 ? clusterY : clusterY + ground(range(-0.32, 0.32));
    const massif = index === 0 && longForm;
    const height = massif ? range(188, 271) : opposite ? range(38, 80) : range(56, 118);
    return hill(inland(x, y, side), y, height, massif ? range(0.22, 0.28) : range(0.095, 0.155),
      massif ? range(0.12, 0.17) : range(0.055, 0.105), range(0, Math.PI));
  });
  return {
    landform, hills, reliefStyle: longForm ? 'Isolated massif' : 'Broken uplands',
    terrace: ground(range(0.017, 0.028)), valleyWidth: ground(range(0.079, 0.11)), roughness: range(7, 11),
  };
}
