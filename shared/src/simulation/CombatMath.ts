/**
 * CombatMath - Shared deterministic combat calculations.
 *
 * Keeps combat math in the shared layer so the managers only handle
 * orchestration and presentation side effects.
 */

export interface HitChanceInput {
  accuracy: number;
  distance: number;
  range: number;
  coverValue: number;
  morale: number;
}

export interface DamageResolutionInput {
  damage: number;
  penetration: number;
  armor: number;
  penetrated: boolean;
  criticalHit: boolean;
  suppression: number;
  defenseBonus?: number;
}

export interface DamageResult {
  damage: number;
  penetrated: boolean;
  criticalHit: boolean;
  suppression: number;
}

export interface KineticScaleInput {
  firingDistance: number;
  range: number;
}

export function calculateHitChance(input: HitChanceInput): number {
  if (input.range <= 0) return 0;

  const distanceRatio = input.distance / input.range;
  const moralePenalty = (100 - input.morale) / 100;

  let hitChance = input.accuracy;
  hitChance *= 1 - (distanceRatio * 0.3);
  hitChance *= 1 - input.coverValue;
  hitChance *= 1 - (moralePenalty * 0.5);

  return Math.max(0, Math.min(1, hitChance));
}

export function calculateKineticScale(input: KineticScaleInput): number {
  if (input.range <= 0) return 1;
  return 1 + (1 - input.firingDistance / input.range) * 0.5;
}

export function resolveDamage(input: DamageResolutionInput): DamageResult {
  if (!input.penetrated) {
    return {
      damage: 0,
      penetrated: false,
      criticalHit: false,
      suppression: input.suppression * 0.3,
    };
  }

  const damageMultiplier = input.criticalHit ? 2 : 1;
  const armorReduction = Math.max(0, input.armor - input.penetration * 0.5);
  let damage = Math.max(1, input.damage * damageMultiplier - armorReduction);

  if (input.defenseBonus !== undefined) {
    const damageReduction = 1 - input.defenseBonus;
    damage = Math.max(1, damage * damageReduction);
  }

  return {
    damage,
    penetrated: true,
    criticalHit: input.criticalHit,
    suppression: input.suppression,
  };
}
