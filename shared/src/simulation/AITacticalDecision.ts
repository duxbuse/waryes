/**
 * AITacticalDecision - Shared deterministic helpers for tactical AI choices.
 *
 * This keeps target selection, flanking geometry, and curved flank pathing in
 * the shared simulation layer so they can be verified without the renderer or
 * browser-facing managers.
 */

import * as THREE from 'three';

export type AIDifficulty = 'easy' | 'medium' | 'hard';

export interface AITargetView {
  id: string;
  position: THREE.Vector3;
  health: number;
  maxHealth: number;
  category: string;
  combatTargetId?: string | null;
}

export interface AIFlankView extends AITargetView {
  speed: number;
  forward: THREE.Vector3;
}

export interface FlankingVectors {
  left: THREE.Vector3;
  right: THREE.Vector3;
  center: THREE.Vector3;
  frontLine: THREE.Vector3;
}

export interface FlankingOpportunity {
  cluster: AIFlankView[];
  flankPositions: FlankingVectors;
  availableFlankers: AIFlankView[];
  priority: number;
}

export interface SelectBestTargetOptions {
  attacker: AITargetView;
  candidates: readonly AITargetView[];
  alliedUnits: readonly AITargetView[];
  difficulty: AIDifficulty;
  range: number;
  rng: { next(): number };
}

export interface CalculateFlankingVectorsOptions {
  cluster: readonly AIFlankView[];
  getElevationAt: (x: number, z: number) => number;
  flankDistance?: number;
}

export interface CalculateCurvedFlankWaypointOptions {
  currentPosition: THREE.Vector3;
  flankPosition: THREE.Vector3;
  enemyCenter: THREE.Vector3;
  getElevationAt: (x: number, z: number) => number;
  flankWaypointDistance?: number;
}

export interface IdentifyFlankingOpportunitiesOptions {
  friendlyUnits: readonly AIFlankView[];
  enemyUnits: readonly AIFlankView[];
  getElevationAt: (x: number, z: number) => number;
  minClusterSize?: number;
  clusterRadius?: number;
}

export function getUnitCategoryValue(category: string): number {
  const categoryValues: Record<string, number> = {
    LOG: 100,
    TNK: 80,
    ART: 70,
    INF: 60,
    AA: 50,
    REC: 40,
    HEL: 30,
    AIR: 20,
  };

  return categoryValues[category] ?? 50;
}

export function calculateTargetPriority(
  attackingUnit: AITargetView,
  target: AITargetView,
  alliedUnits: readonly AITargetView[],
  difficulty: AIDifficulty,
): number {
  let score = 0;

  score += getUnitCategoryValue(target.category);

  const healthPercent = target.maxHealth > 0 ? target.health / target.maxHealth : 0;
  score += (1 - healthPercent) * 50;

  const distance = attackingUnit.position.distanceTo(target.position);
  score += Math.max(0, 30 - (distance / 100) * 30);

  if (isTargetAttackingAllies(target, alliedUnits)) {
    score += 20;
  }

  score += calculateFocusFireBonus(target, alliedUnits, difficulty);

  return score;
}

export function calculateFocusFireBonus(
  target: AITargetView,
  alliedUnits: readonly AITargetView[],
  difficulty: AIDifficulty,
): number {
  let attackerCount = 0;

  for (const ally of alliedUnits) {
    if (ally.combatTargetId === target.id) {
      attackerCount++;
    }
  }

  if (attackerCount === 0) return 0;

  if (difficulty === 'hard') {
    if (attackerCount === 1) return 20;
    if (attackerCount === 2) return 35;
    return 45;
  }

  if (attackerCount === 1) return 15;
  if (attackerCount === 2) return 25;
  return 30;
}

export function isTargetAttackingAllies(
  target: AITargetView,
  alliedUnits: readonly AITargetView[],
): boolean {
  if (!target.combatTargetId) return false;

  for (const ally of alliedUnits) {
    if (ally.id === target.combatTargetId) {
      return true;
    }
  }

  return false;
}

export function selectBestTarget(options: SelectBestTargetOptions): AITargetView | null {
  const validCandidates: AITargetView[] = [];
  let bestTarget: AITargetView | null = null;
  let bestScore = -Infinity;

  for (const candidate of options.candidates) {
    if (candidate.health <= 0) continue;

    const distance = options.attacker.position.distanceTo(candidate.position);
    if (distance > options.range) continue;

    validCandidates.push(candidate);

    const score = calculateTargetPriority(
      options.attacker,
      candidate,
      options.alliedUnits,
      options.difficulty,
    );
    if (score > bestScore) {
      bestScore = score;
      bestTarget = candidate;
    }
  }

  if (options.difficulty === 'easy' && bestTarget && validCandidates.length > 1) {
    if (options.rng.next() < 0.3) {
      const randomIndex = Math.floor(options.rng.next() * validCandidates.length);
      return validCandidates[randomIndex] ?? bestTarget;
    }
  }

  return bestTarget;
}

export function identifyEnemyClusters(
  enemyUnits: readonly AIFlankView[],
  minClusterSize: number = 3,
  clusterRadius: number = 40,
): AIFlankView[][] {
  const clusters: AIFlankView[][] = [];
  const processed = new Set<string>();

  for (const unit of enemyUnits) {
    if (processed.has(unit.id)) continue;

    const clusterUnits: AIFlankView[] = [];
    for (const nearby of enemyUnits) {
      if (processed.has(nearby.id)) continue;

      if (unit.position.distanceTo(nearby.position) <= clusterRadius) {
        clusterUnits.push(nearby);
        processed.add(nearby.id);
      }
    }

    if (clusterUnits.length >= minClusterSize) {
      clusters.push(clusterUnits);
    }
  }

  return clusters;
}

export function getAvailableFastUnits(friendlyUnits: readonly AIFlankView[]): AIFlankView[] {
  const fastUnits: AIFlankView[] = [];

  for (const unit of friendlyUnits) {
    if ((unit.category === 'REC' || unit.category === 'HEL') && unit.speed > 15) {
      fastUnits.push(unit);
    }
  }

  return fastUnits;
}

export function calculateFlankingVectors(
  options: CalculateFlankingVectorsOptions,
): FlankingVectors | null {
  const cluster = options.cluster;
  if (cluster.length === 0) return null;

  const center = new THREE.Vector3();
  for (const unit of cluster) {
    center.add(unit.position);
  }
  center.divideScalar(cluster.length);

  const avgForward = new THREE.Vector3();
  for (const unit of cluster) {
    avgForward.add(unit.forward);
  }
  avgForward.divideScalar(cluster.length);

  if (avgForward.lengthSq() < 1e-6) {
    avgForward.set(0, 0, 1);
  } else {
    avgForward.normalize();
  }

  const leftFlankDir = new THREE.Vector3(-avgForward.z, 0, avgForward.x).normalize();
  const rightFlankDir = new THREE.Vector3(avgForward.z, 0, -avgForward.x).normalize();
  const flankDistance = options.flankDistance ?? 40;

  const left = center.clone().add(leftFlankDir.multiplyScalar(flankDistance));
  left.y = options.getElevationAt(left.x, left.z);

  const right = center.clone().add(rightFlankDir.multiplyScalar(flankDistance));
  right.y = options.getElevationAt(right.x, right.z);

  const frontLine = avgForward.clone();
  frontLine.y = 0;

  return {
    left,
    right,
    center,
    frontLine,
  };
}

export function calculateCurvedFlankWaypoint(
  options: CalculateCurvedFlankWaypointOptions,
): THREE.Vector3 {
  const currentPosition = options.currentPosition;
  const flankPosition = options.flankPosition;
  const enemyCenter = options.enemyCenter;
  const flankWaypointDistance = options.flankWaypointDistance ?? 60;

  const distToFlank = currentPosition.distanceTo(flankPosition);
  const flankY = options.getElevationAt(flankPosition.x, flankPosition.z);

  if (distToFlank < 30) {
    return new THREE.Vector3(flankPosition.x, flankY, flankPosition.z);
  }

  const toEnemy = enemyCenter.clone().sub(currentPosition).normalize();
  const perpendicular = new THREE.Vector3(-toEnemy.z, toEnemy.y, toEnemy.x);
  const toFlank = flankPosition.clone().sub(currentPosition);

  if (perpendicular.dot(toFlank) < 0) {
    perpendicular.multiplyScalar(-1);
  }

  const waypoint = currentPosition.clone().add(perpendicular.multiplyScalar(flankWaypointDistance));
  waypoint.y = options.getElevationAt(waypoint.x, waypoint.z);
  return waypoint;
}

export function identifyFlankingOpportunities(
  options: IdentifyFlankingOpportunitiesOptions,
): FlankingOpportunity[] {
  const opportunities: FlankingOpportunity[] = [];
  const availableFlankers = getAvailableFastUnits(options.friendlyUnits);

  if (availableFlankers.length === 0 || options.enemyUnits.length === 0) {
    return opportunities;
  }

  const clusters = identifyEnemyClusters(
    options.enemyUnits,
    options.minClusterSize ?? 3,
    options.clusterRadius ?? 40,
  );

  for (const cluster of clusters) {
    const flankPositions = calculateFlankingVectors({
      cluster,
      getElevationAt: options.getElevationAt,
      flankDistance: 40,
    });

    if (!flankPositions) continue;

    let priority = cluster.length * 10;
    for (const unit of cluster) {
      priority += getUnitCategoryValue(unit.category) / 10;
    }

    let minDistance = Infinity;
    for (const flanker of availableFlankers) {
      const dist = flanker.position.distanceTo(flankPositions.center);
      if (dist < minDistance) minDistance = dist;
    }

    if (minDistance < 200) {
      priority += ((200 - minDistance) / 200) * 30;
    }

    opportunities.push({
      cluster,
      flankPositions,
      availableFlankers,
      priority,
    });
  }

  opportunities.sort((a, b) => b.priority - a.priority);
  return opportunities;
}
