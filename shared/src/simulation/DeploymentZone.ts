import type { DeploymentZone, GameMap, UnitData } from '../data/types';
import { getGroundNavigation } from './GroundNavigation';
import { insideCaptureZone } from './MatchRules';

// The valley runs west to east. Swap its axes so Z is always depth in formation space.
export function orientDeployment(zone: DeploymentZone, map?: GameMap | null): DeploymentZone {
  return map?.countryside
    ? { team: zone.team, minX: zone.minZ, maxX: zone.maxZ, minZ: zone.minX, maxZ: zone.maxX }
    : zone;
}

/** The playable card supplies the range, even when it enters in a vehicle. */
export function forwardDeployRange(unit?: UnitData): number {
  return unit?.transportCapacity ? 0 : unit?.forwardDeploy ?? 0;
}

function forwardLine(zone: DeploymentZone, unit?: UnitData, map?: GameMap | null) {
  const local = orientDeployment(zone, map);
  const edge = local.team === 'player' ? 'maxZ' : 'minZ';
  const direction = local.team === 'player' ? 1 : -1;
  const distanceToCentre = Math.max(0, -direction * local[edge]);
  // Legacy 300 m and 1 km recordings need separation between the two openings.
  const limit = map?.size === 'small' || map?.size === 'medium' ? distanceToCentre * 0.35 : distanceToCentre;
  return { local, edge, advance: direction * Math.min(forwardDeployRange(unit), limit) } as const;
}

export function deploymentBounds(zone: DeploymentZone, unit?: UnitData, map?: GameMap | null): DeploymentZone {
  const { local, edge, advance } = forwardLine(zone, unit, map);
  return advance ? orientDeployment({ ...local, [edge]: local[edge] + advance }, map) : zone;
}

export function insideDeployment(map: GameMap | null, zone: DeploymentZone, unit: UnitData, x: number, z: number) {
  const bounds = deploymentBounds(zone, unit, map);
  if (x < bounds.minX || x > bounds.maxX || z < bounds.minZ || z > bounds.maxZ) return false;
  if (!map || (x >= zone.minX && x <= zone.maxX && z >= zone.minZ && z <= zone.maxZ)) return true;
  // The additional strip can overlap terrain or a generated objective.
  return !map.captureZones.some(c => insideCaptureZone(c, x, z))
    && getGroundNavigation(map).contains({ x, z });
}

/** Try the forward line first, then step back towards the normal formation slot. */
export function forwardDeploymentPosition(
  map: GameMap | null, zone: DeploymentZone, slot: { x: number; z: number }, unit: UnitData,
  isOpen?: (x: number, z: number) => boolean,
) {
  const { local, edge, advance } = forwardLine(zone, unit, map);
  if (!advance) return slot;
  for (const fraction of [1, 0.75, 0.5, 0.25]) {
    const depth = local[edge] + advance * fraction;
    const point = map?.countryside ? { x: depth, z: slot.z } : { x: slot.x, z: depth };
    if (insideDeployment(map, zone, unit, point.x, point.z) && (!isOpen || isOpen(point.x, point.z))) return point;
  }
  return slot;
}
