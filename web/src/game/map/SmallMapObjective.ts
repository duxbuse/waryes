import type { CaptureZone, GameMap, TerrainType } from '../../data/types';

function isDryGround(type: TerrainType): boolean {
  return type !== 'river' && type !== 'water' && type !== 'building';
}

/** Keep generated objectives when both teams can reach and score at one. */
export function ensureSmallMapObjective(map: GameMap): boolean {
  const cells = map.terrain.flat();
  const columns = map.terrain[0]!.length;
  const positions = cells.map((_, index) => ({
    x: (index % columns) * map.cellSize - map.width / 2,
    z: Math.floor(index / columns) * map.cellSize - map.height / 2,
  }));

  const reachableFrom = (team: 'player' | 'enemy'): Set<number> => {
    const deployment = map.deploymentZones.filter(zone => zone.team === team);
    const queue: number[] = [];
    const visited = new Set<number>();
    for (const [index, { x, z }] of positions.entries()) {
      if (isDryGround(cells[index]!.type) && deployment.some(zone =>
        x >= zone.minX && x <= zone.maxX && z >= zone.minZ && z <= zone.maxZ,
      )) {
        queue.push(index);
        visited.add(index);
      }
    }

    // Live movement permits segments up to a 1:1 slope. The terrain grid's
    // cardinal edges give us ground orders that stay within that limit.
    for (let i = 0; i < queue.length; i++) {
      const index = queue[i]!;
      const neighbors = [index - columns, index + columns];
      if (index % columns > 0) neighbors.push(index - 1);
      if (index % columns < columns - 1) neighbors.push(index + 1);
      for (const next of neighbors) {
        const neighbor = cells[next];
        if (neighbor && !visited.has(next) &&
            Math.abs(cells[index]!.elevation - neighbor.elevation) <= map.cellSize) {
          queue.push(next);
          visited.add(next);
        }
      }
    }
    return visited;
  };

  const blue = reachableFrom('player');
  const red = reachableFrom('enemy');
  const drySharedGround = positions.filter((_, index) =>
    blue.has(index) && red.has(index) && isDryGround(cells[index]!.type),
  );
  const existing = map.captureZones.some(zone => zone.pointsPerTick > 0 && drySharedGround.some(({ x, z }) =>
    Math.abs(x - zone.x) <= zone.width / 2 && Math.abs(z - zone.z) <= zone.height / 2,
  ));
  if (existing) return true;

  const radius = 16;
  const placement = drySharedGround.filter(({ x, z }) =>
    Math.abs(x) + radius < map.width / 2 && Math.abs(z) + radius < map.height / 2 &&
    map.deploymentZones.every(zone =>
      x + radius < zone.minX || x - radius > zone.maxX || z + radius < zone.minZ || z - radius > zone.maxZ,
    ),
  ).sort((a, b) => (a.x ** 2 + a.z ** 2) - (b.x ** 2 + b.z ** 2))[0];
  if (!placement) return false;

  const fallback: CaptureZone = {
    id: 'zone_fallback',
    name: map.captureZones.length === 0 ? 'ALPHA' : 'CENTRAL',
    ...placement,
    width: radius * 2,
    height: radius * 2,
    pointsPerTick: 2,
    owner: 'neutral',
    captureProgress: 0,
    objectiveType: 'supply_cache',
    visualVariant: 0,
  };
  map.captureZones.push(fallback);
  return true;
}
