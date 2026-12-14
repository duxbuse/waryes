import { Vector3 } from 'three';
import { computeGameStateChecksum } from '@shared/multiplayer/StateChecksum';
import type { CaptureZone, GameMap } from '@shared/data/types';
import { AuthoritativeGame, type AuthoritativeGameMessage } from '@shared/simulation/AuthoritativeGame';

/** Exclude map creation, rendering and networking. Discard the first warmup sample. */
export function benchmark(local: boolean) {
  const zones: CaptureZone[] = Array.from({ length: 9 }, (_, i) => ({
    id: 'zone_' + i, name: String(i), owner: 'neutral', captureProgress: 0,
    x: i % 3 * 80 - 80, z: Math.floor(i / 3) * 80 - 80,
    pointsPerTick: 2, width: 68, height: 68,
  }));
  const map: GameMap = {
    seed: 42, size: 'medium', biome: 'plains', width: 1000, height: 1000, cellSize: 4,
    terrain: Array.from({ length: 250 }, () => Array.from({ length: 250 }, () => ({
      type: 'field' as const, elevation: 0, cover: 'none' as const,
    }))),
    roads: [], intersections: [], buildings: [], settlements: [], captureZones: zones,
    deploymentZones: [], entryPoints: [], resupplyPoints: [], waterBodies: [], bridges: [],
    terrainFeatures: [], baseElevation: 0, maxElevation: 0,
  };
  let checksum = 0;
  const game = new AuthoritativeGame({
    data: { getUnitById: () => undefined, getWeaponById: () => undefined },
    mapSeed: map.seed, mapSize: map.size,
    ...(local ? { onEvent() {} } : { broadcast(message: AuthoritativeGameMessage) {
      if (message.type === 'tick_update') checksum = message.checksum;
    } }),
  });
  game.initialize(map);
  for (let i = 0; i < 256; i++) {
    const team = i % 2 === 0 ? 'player' : 'enemy';
    game.spawnUnit({
      id: 'unit_' + i, team, ownerId: team, name: 'Unit', unitType: 'scout',
      position: new Vector3((i % 16 - 7.5) * 12, 0, (Math.floor(i / 16) - 7.5) * 12),
      maxHealth: 10, speed: 4, rotationSpeed: 6,
    });
  }

  game.finishDeployment();
  game.advanceTicks(1);
  const blue = game.getAllUnits('player');
  const red = game.getAllUnits('enemy');

  function run() {
    const ticks: number[] = [];
    const visibility: number[] = [];
    let visible = 0;
    for (let j = 0; j < 300; j++) {
      const before = performance.now();
      game.advanceTicks(1);
      const ticked = performance.now();
      for (let i = 0; i < blue.length; i++) {
        if (game.getAttackVisibility(blue[i]!, red[i]!) === 'clear') visible++;
      }
      const after = performance.now();
      ticks.push(ticked - before);
      visibility.push(after - ticked);
    }
    const median = (samples: number[]) => Number(samples.sort((a,b) => a - b)[150]!.toFixed(3));
    if (local) checksum = computeGameStateChecksum([...blue, ...red]);
    return { tickMs: median(ticks), visibility128Ms: median(visibility), visible, checksum };
  }
  try {
    run();
    return Array.from({ length: 5 }, run);
  } finally {
    game.dispose();
  }
}
