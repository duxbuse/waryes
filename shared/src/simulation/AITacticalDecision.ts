import type * as THREE from 'three';

export type AIDifficulty = 'easy' | 'medium' | 'hard';

export interface AITargetView {
  id: string;
  position: THREE.Vector3;
  health: number;
  maxHealth: number;
  category: string;
  combatTargetId?: string | null;
}

export interface SelectBestTargetOptions {
  attacker: AITargetView;
  candidates: readonly AITargetView[];
  alliedUnits: readonly AITargetView[];
  difficulty: AIDifficulty;
  range: number;
  rng: { next(): number };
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
