import type { GameMap } from '../../data/types';
import { getBridgeTravelProfiles } from '../../simulation/BridgeTravelElevation';
import { getGroundNavigation } from '../../simulation/GroundNavigation';
import { getTerrainElevation } from '../../simulation/TerrainElevation';
import { buildCountrysideMap } from './buildCountrysideMap.mjs';
import { applyObjectiveTerrain } from '../generation/ObjectiveTerrain';
import { buildCountrysideRiverMesh, getBridgeWaterClearance } from './countrysideRiverMesh';
import { CountrysideGenerationError } from './generationError.mjs';

const minimumDeckClearance = 0.85;
const knownPlayableSeed = 46;

function generate(seed: number, requestedSeed: number): GameMap {
  const map = buildCountrysideMap(seed);
  const river = buildCountrysideRiverMesh(map);
  for (const bridge of map.bridges) {
    const [westBank, eastBank] = bridge.deckElevations;
    const offsetX = Math.cos(bridge.angle) * bridge.length / 2;
    const offsetZ = Math.sin(bridge.angle) * bridge.length / 2;
    const deck: [number, number] = [
      Math.max(westBank + 1, getTerrainElevation(map, bridge.x - offsetX, bridge.z - offsetZ) + 1.3),
      Math.max(eastBank + 1, getTerrainElevation(map, bridge.x + offsetX, bridge.z + offsetZ) + 1.3),
    ];
    const clearance = getBridgeWaterClearance(bridge, deck, river);
    if (!Number.isFinite(clearance)) throw new CountrysideGenerationError(`Bridge ${bridge.id} misses the river`);
    const lift = Math.max(0, minimumDeckClearance - clearance);
    bridge.deckElevations = [deck[0] + lift, deck[1] + lift];
    bridge.elevation = (bridge.deckElevations[0] + bridge.deckElevations[1]) / 2;
  }

  const navigation = getGroundNavigation(map);
  for (const { id, points } of map.roads) {
    if (!points.slice(1).every((point, index) => navigation.canMoveDirectly(points[index]!, point))) {
      throw new CountrysideGenerationError(`Road ${id} is obstructed`);
    }
  }
  for (const { id, ends } of getBridgeTravelProfiles(map)) {
    if (!navigation.canMoveDirectly(ends[0], ends[1])) {
      throw new CountrysideGenerationError(`Bridge ${id} cannot be crossed`);
    }
  }
  map.seed = requestedSeed;
  applyObjectiveTerrain(map);
  return map;
}

export function generateCountrysideMap(seed: number): GameMap {
  let candidate = seed >>> 0;
  for (let attempt = 0; attempt < 4; attempt++) {
    try {
      return generate(candidate, seed);
    } catch (error) {
      if (!(error instanceof CountrysideGenerationError)) throw error;
      candidate = (candidate + 0x9e3779b9) >>> 0;
    }
  }
  return generate(knownPlayableSeed, seed);
}
