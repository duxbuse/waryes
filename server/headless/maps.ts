import { Vector3 } from 'three';
import { isWideMap, MAX_PLAYABLE_ZONES, MIN_PLAYABLE_ZONES } from '@shared/data/mapSizes';
import type { CaptureZone, GameMap } from '@shared/data/types';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { getMatchRules, insideCaptureZone, totalValue, type MatchRules } from '@shared/simulation/MatchRules';

export function auditMap(map: GameMap, overrides?: Partial<MatchRules>) {
  const nav = getGroundNavigation(map);
  const rules = getMatchRules(map.size, overrides, map.captureZones);
  const issues: string[] = [];
  const starts = map.deploymentZones.map(d => ({
    team: d.team,
    point: new Vector3((d.minX + d.maxX) / 2, 0, (d.minZ + d.maxZ) / 2),
  }));

  function shortestRoute(team: 'player' | 'enemy', zone: CaptureZone) {
    let distance = Infinity;
    for (const { team: side, point } of starts) {
      if (side !== team) continue;
      const route = nav.findPath(point, new Vector3(zone.objectiveX ?? zone.x, 0, zone.objectiveZ ?? zone.z));
      if (!route) continue;
      const length = route.reduce((sum, p, i) => {
        const previous = route[i - 1] ?? point;
        return sum + Math.hypot(p.x - previous.x, p.z - previous.z);
      }, 0);
      distance = Math.min(distance, length);
    }
    return Number.isFinite(distance) ? Math.round(distance) : null;
  }

  const count = map.captureZones.length;
  if (isWideMap(map.size) && (count < MIN_PLAYABLE_ZONES || count > MAX_PLAYABLE_ZONES)) {
    issues.push(`expected ${MIN_PLAYABLE_ZONES}–${MAX_PLAYABLE_ZONES} objectives`);
  }
  if (map.size === 'small' && map.captureZones.length !== 3) issues.push('expected three small objectives');
  const scoreCeiling = totalValue(map.captureZones) * Math.floor(rules.durationSeconds / rules.tickSeconds);
  if (rules.victoryPoints !== null && scoreCeiling < rules.victoryPoints) issues.push('score target exceeds the map ceiling');

  const objectives = map.captureZones.map((zone, i) => {
    const { id, x, z, width, height, pointsPerTick, objectiveX = x, objectiveZ = z } = zone;
    if (!insideCaptureZone(zone, objectiveX, objectiveZ)) {
      issues.push(`${id} excludes its flag`);
    }
    if (!Number.isSafeInteger(pointsPerTick) || pointsPerTick <= 0) issues.push(`${id} has invalid VP`);
    if (Math.abs(x) + width / 2 > map.width / 2 || Math.abs(z) + height / 2 > map.height / 2) {
      issues.push(`${id} crosses the map boundary`);
    }
    if (map.deploymentZones.some(d => x + width / 2 > d.minX && x - width / 2 < d.maxX &&
      z + height / 2 > d.minZ && z - height / 2 < d.maxZ)) issues.push(`${id} overlaps deployment`);
    for (const other of map.captureZones.slice(0, i)) {
      if (Math.abs(x - other.x) < (width + other.width) / 2 &&
        Math.abs(z - other.z) < (height + other.height) / 2) issues.push(`${id} overlaps ${other.id}`);
    }
    const playerDistance = shortestRoute('player', zone);
    const enemyDistance = shortestRoute('enemy', zone);
    if (playerDistance === null || enemyDistance === null) issues.push(`${id} cannot be reached by both teams`);
    return { id, x, z, objectiveX, objectiveZ, width, height, pointsPerTick, playerDistance, enemyDistance };
  });
  return { seed: map.seed, size: map.size, biome: map.biome, victoryPoints: rules.victoryPoints, scoreCeiling, objectives, issues };
}

export function validateMaps(size: GameMap['size'], count: number, seed: number) {
  return Array.from({ length: count }, (_, i) => {
    const sampleSeed = i === 0 ? seed : (seed + 79193 * i) % 1000000;
    return auditMap(new MapGenerator(sampleSeed, size).generate());
  });
}
