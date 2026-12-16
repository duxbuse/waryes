import { Vector3 } from 'three';
import type { CaptureZone, DeploymentZone, GameMap } from '../../data/types';
import { getGroundNavigation } from '../../simulation/GroundNavigation';

/** Reserve a high-value center and two supply sites before generating the scenery. */
export function planSmallObjectives(width: number): CaptureZone[] {
  const common = { z: 0, width: 36, height: 36, owner: 'neutral', captureProgress: 0 } as const;
  return [
    { ...common, id: 'zone_A', name: 'ALPHA', x: -width * 0.28, pointsPerTick: 2, objectiveType: 'supply_cache' },
    { ...common, id: 'zone_B', name: 'BRAVO', x: 0, pointsPerTick: 3, objectiveType: 'radio_tower' },
    { ...common, id: 'zone_C', name: 'CHARLIE', x: width * 0.28, pointsPerTick: 2, objectiveType: 'supply_depot' },
  ];
}

function center(zone: DeploymentZone): Vector3 {
  return new Vector3((zone.minX + zone.maxX) / 2, 0, (zone.minZ + zone.maxZ) / 2);
}

function candidatesFor(map: GameMap, zone: CaptureZone, starts: Vector3[][], reserved: CaptureZone[]) {
  const choices: { x: number; z: number; cost: number }[] = [];
  const halfWidth = zone.width / 2;
  const halfHeight = zone.height / 2;
  const clearance = zone.objectiveType === 'radio_tower' ? 5 : 12;
  const pad = Math.ceil(clearance / map.cellSize);
  const stride = Math.ceil(map.terrain.length / 75);
  for (let row = pad; row < map.terrain.length - pad; row += stride) {
    const z = row * map.cellSize - map.height / 2;
    if (Math.abs(z) + halfHeight > map.height / 2 - 4) continue;
    for (let col = pad; col < map.terrain[row]!.length - pad; col += stride) {
      const x = col * map.cellSize - map.width / 2;
      if (Math.abs(x) + halfWidth > map.width / 2 - 4) continue;
      if (map.deploymentZones.some(d => x + halfWidth + 10 > d.minX && x - halfWidth - 10 < d.maxX &&
        z + halfHeight + 10 > d.minZ && z - halfHeight - 10 < d.maxZ)) continue;

      if (reserved.some(other => Math.abs(x - other.x) < halfWidth + other.width / 2 + 16 &&
        Math.abs(z - other.z) < halfHeight + other.height / 2 + 16)) continue;

      const tile = map.terrain[row]![col]!;
      if (tile.type === 'building' || tile.type === 'river' || tile.type === 'water') continue;
      if (map.buildings.some(b => Math.hypot(b.x - x, b.z - z) < Math.hypot(b.width, b.depth) / 2 + clearance)) continue;

      // Keep objectives near their planned lane, favor even approaches, and
      // prefer a dry, level clearing over a road junction or riverbank.
      const distances = starts.map(team => Math.min(...team.map(p => Math.hypot(p.x - x, p.z - z))));
      let cost = Math.hypot(x - zone.x, z - zone.z);
      if (map.size === 'small') cost += Math.abs(distances[0]! - distances[1]!);
      for (let dy = -pad; dy <= pad; dy++) {
        for (let dx = -pad; dx <= pad; dx++) {
          const neighbor = map.terrain[row + dy]![col + dx]!;
          if (neighbor.type === 'river' || neighbor.type === 'water') cost += 10;
          if (neighbor.type === 'road') cost += 2;
          cost += Math.abs(neighbor.elevation - tile.elevation) / 4;
        }
      }
      choices.push({ x, z, cost });
    }
  }
  return choices.sort((a, b) => a.cost - b.cost);
}

/** Verify actual orders after roads, buildings and terrain smoothing are complete. */
export function placeRuralObjectives(map: GameMap): boolean {
  const starts = ['player', 'enemy'].map(team => map.deploymentZones.filter(d => d.team === team).map(center));
  if (!map.captureZones.length || starts.some(team => !team.length)) return false;
  const nav = getGroundNavigation(map);
  if (map.size === 'small' && starts.some(team => team.some(point => !nav.contains(point)))) return false;
  if (map.size === 'small' && !connectResupplyPoints(map, starts)) return false;
  const entryPoints = map.resupplyPoints.map(entry => new Vector3(entry.x, 0, entry.z));
  const reachable = ({ x, z }: { x: number; z: number }) => {
    const goal = new Vector3(x, 0, z);
    const hasRoute = (from: Vector3) => nav.findPath(from, goal) !== null;
    if (map.size !== 'small') return starts.every(team => team.some(hasRoute));
    return starts.every(team => team.every(hasRoute)) && entryPoints.every(hasRoute);
  };

  for (const zone of map.captureZones) {
    if (map.size !== 'small' && Math.abs(zone.x) + zone.width / 2 < map.width / 2 &&
      Math.abs(zone.z) + zone.height / 2 < map.height / 2 && reachable(zone)) continue;

    // A surveyed site belongs to its landmark. Retry the map if its approaches
    // failed, rather than silently moving a flag to the next accessible field.
    if (map.waterBodies[0]?.sectionStep) return false;
    const others = map.captureZones.filter(other => other !== zone);
    const choices = candidatesFor(map, zone, starts, others);
    // Bound the number of A* searches on disconnected or exceptionally steep seeds.
    const candidate = choices.slice(0, 24).find(reachable);
    if (!candidate) return false;
    zone.x = candidate.x;
    zone.z = candidate.z;
    zone.objectiveX = zone.x;
    zone.objectiveZ = zone.z;
  }
  return true;
}

function connectResupplyPoints(map: GameMap, starts: Vector3[][]): boolean {
  const nav = getGroundNavigation(map);
  // A river can separate an edge spawn from the rest of the board. Preserve
  // its approach whenever possible, otherwise shift along the same edge.
  for (const entry of map.resupplyPoints) {
    const team = starts[entry.team === 'player' ? 0 : 1]!;
    const nearest = [...team].sort((a, b) => Math.abs(a.x - entry.x) - Math.abs(b.x - entry.x))[0]!;
    const connected = (x: number) => nav.findPath(new Vector3(x, 0, entry.z), nearest) !== null;
    if (connected(entry.x)) continue;
    const alternatives = Array.from({ length: map.terrain[0]!.length },
      (_, i) => (i + 0.5) * map.cellSize - map.width / 2)
      .filter(x => Math.abs(x) <= map.width / 2 - entry.radius && !map.resupplyPoints.some(other =>
        other !== entry && other.team === entry.team && Math.abs(other.x - x) < other.radius + entry.radius))
      .sort((a, b) => Math.abs(a - entry.x) - Math.abs(b - entry.x));
    const replacement = alternatives.find(connected);
    if (replacement === undefined) return false;
    entry.x = replacement;
  }
  return true;
}
