import type { Bridge, GameMap } from '../data/types';
import { isUrbanRiverPoint } from '../maps/urban/urbanRiver';
import { getTerrainElevation } from './TerrainElevation';
import { hasValleyChannels } from './ValleyNavigation';

interface BridgeLanding {
  x: number;
  z: number;
  height: number;
}

export interface BridgeTravelProfile extends Bridge {
  dx: number;
  dz: number;
  ends: [BridgeLanding, BridgeLanding];
}

const bridgeProfiles = new WeakMap<GameMap, BridgeTravelProfile[]>();
export const rampLength = 70;
export const urbanRampLength = 12;
export const bridgeDeckTolerance = 1e-8;
const urbanShoulderWidth = 4;

export function bridgeRampBlend(distance: number, length = rampLength): number {
  const t = Math.min(1, Math.max(0, distance / length));
  return 1 - t * t * (3 - 2 * t);
}

export function getBridgeTravelProfiles(map: GameMap): readonly BridgeTravelProfile[] {
  let profiles = bridgeProfiles.get(map);
  if (profiles) return profiles;

  profiles = map.bridges.flatMap(bridge => {
    if (!bridge.deckElevations) return [];
    const dx = Math.cos(bridge.angle);
    const dz = Math.sin(bridge.angle);
    const landing = (offset: number, height: number): BridgeLanding => ({
      x: bridge.x + dx * offset,
      z: bridge.z + dz * offset,
      height,
    });
    const [first, second] = bridge.deckElevations;
    return [{ ...bridge, dx, dz, ends: [landing(-bridge.length / 2, first), landing(bridge.length / 2, second)] }];
  });
  bridgeProfiles.set(map, profiles);
  return profiles;
}

export function bridgeLocalPosition(bridge: BridgeTravelProfile, x: number, z: number): { along: number; across: number } {
  const offsetX = x - bridge.x;
  const offsetZ = z - bridge.z;
  return { along: offsetX * bridge.dx + offsetZ * bridge.dz, across: offsetZ * bridge.dx - offsetX * bridge.dz };
}

export function getTravelElevation(map: GameMap | null, x: number, z: number): number {
  const urbanRiver = map?.urban?.river;
  const valley = hasValleyChannels(map);
  if (map && (map.countryside || urbanRiver || valley)) {
    const approachLength = urbanRiver || valley ? urbanRampLength : rampLength;
    const shoulderWidth = valley ? 6 : urbanShoulderWidth;
    for (const bridge of getBridgeTravelProfiles(map)) {
      if (valley && Math.abs(x - bridge.x) >= bridge.width / 2 + shoulderWidth) continue;
      const { across, along } = bridgeLocalPosition(bridge, x, z);
      const distance = Math.abs(along) - bridge.length / 2;
      if (distance >= approachLength) continue;

      const shoulder = Math.max(0, Math.abs(across) - bridge.width / 2 - (urbanRiver || valley ? bridgeDeckTolerance : 0));
      // Put a grade on the dry shoulder so local avoidance can steer onto the deck.
      if (shoulder > 0 && (shoulder >= shoulderWidth || (urbanRiver ? isUrbanRiverPoint(urbanRiver, x, z) : !valley))) continue;

      const fraction = Math.min(1, Math.max(0, along / bridge.length + 0.5));
      const bridgeHeight = bridge.ends[0].height + (bridge.ends[1].height - bridge.ends[0].height) * fraction;
      if (distance <= 0 && shoulder === 0) return bridgeHeight;

      const ground = getTerrainElevation(map, x, z);
      const rise = bridgeHeight - ground;
      const approachBlend = bridgeRampBlend(distance, approachLength);
      if (!urbanRiver && !valley) return ground + Math.max(0, rise) * approachBlend;
      return ground + rise * approachBlend * bridgeRampBlend(shoulder, shoulderWidth);
    }
  }
  return getTerrainElevation(map, x, z);
}
