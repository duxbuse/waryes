/**
 * CombatResolution - Shared deterministic combat resolution helpers.
 *
 * This keeps the reusable attack math in the shared layer while the client
 * and authoritative server own their own orchestration and presentation work.
 */

import type { WeaponData } from '../data/types';
import { calculateHitChance, calculateKineticScale, resolveDamage, type DamageResult } from './CombatMath';

export interface CombatPosition {
  x: number;
  y: number;
  z: number;
}

export interface CombatArmorProfile {
  front: number;
  side: number;
  rear: number;
  top?: number;
}

export interface CombatRng {
  next(): number;
}

export interface CombatLaunchInput {
  weapon: WeaponData;
  attackOrigin: CombatPosition;
  targetPosition: CombatPosition;
  attackerMorale: number;
  targetCoverValue: number;
  rng: CombatRng;
}

export interface CombatLaunchResult {
  distance: number;
  hitChance: number;
  hit: boolean;
  kineticScale: number;
  projectileDamage: number;
  projectilePenetration: number;
  projectileSuppression: number;
}

export interface CombatImpactInput {
  attackOrigin: CombatPosition;
  targetPosition: CombatPosition;
  targetFacingY: number;
  targetArmor: CombatArmorProfile;
  projectileDamage: number;
  projectilePenetration: number;
  projectileSuppression: number;
  defenseBonus?: number;
  rng: CombatRng;
}

export interface CombatImpactResult {
  armorFace: 'front' | 'side' | 'rear';
  armor: number;
  damageResult: DamageResult;
}

export interface CombatAttackInput extends CombatLaunchInput {
  targetFacingY: number;
  targetArmor: CombatArmorProfile;
  defenseBonus?: number;
}

export interface CombatAttackResult {
  launch: CombatLaunchResult;
  impact: CombatImpactResult | { armorFace: 'front' | 'side' | 'rear'; armor: number; damageResult: DamageResult };
}

function getArmorFace(
  attackOrigin: CombatPosition,
  targetPosition: CombatPosition,
  targetFacingY: number
): 'front' | 'side' | 'rear' {
  const dx = targetPosition.x - attackOrigin.x;
  const dz = targetPosition.z - attackOrigin.z;
  const distance = Math.hypot(dx, dz);
  if (distance <= 0.0001) return 'side';

  const attackDirX = dx / distance;
  const attackDirZ = dz / distance;
  const forwardX = Math.sin(targetFacingY);
  const forwardZ = Math.cos(targetFacingY);
  const dot = attackDirX * forwardX + attackDirZ * forwardZ;

  if (dot < -0.7) return 'front';
  if (dot > 0.7) return 'rear';
  return 'side';
}

function getArmorValue(face: 'front' | 'side' | 'rear', armor: CombatArmorProfile): number {
  return armor[face];
}

export function resolveCombatLaunch(input: CombatLaunchInput): CombatLaunchResult {
  const dx = input.targetPosition.x - input.attackOrigin.x;
  const dy = input.targetPosition.y - input.attackOrigin.y;
  const dz = input.targetPosition.z - input.attackOrigin.z;
  const distance = Math.hypot(dx, dy, dz);

  const hitChance = calculateHitChance({
    accuracy: input.weapon.accuracy,
    distance,
    range: input.weapon.range,
    coverValue: input.targetCoverValue,
    morale: input.attackerMorale,
  });

  const hit = input.rng.next() <= hitChance;
  const kineticScale = calculateKineticScale({
    firingDistance: distance,
    range: input.weapon.range,
  });

  return {
    distance,
    hitChance,
    hit,
    kineticScale,
    projectileDamage: hit ? Math.round(input.weapon.damage * kineticScale) : 0,
    projectilePenetration: input.weapon.penetration * kineticScale,
    projectileSuppression: hit ? input.weapon.suppression : input.weapon.suppression * 0.5,
  };
}

export function resolveCombatImpact(input: CombatImpactInput): CombatImpactResult {
  const armorFace = getArmorFace(input.attackOrigin, input.targetPosition, input.targetFacingY);
  const armor = getArmorValue(armorFace, input.targetArmor);

  const penetrationRoll = input.rng.next() * input.projectilePenetration;
  const penetrated = penetrationRoll > armor;
  const criticalHit = penetrated ? input.rng.next() < 0.1 : false;
  const damageInput = input.defenseBonus === undefined
    ? {
        damage: input.projectileDamage,
        penetration: input.projectilePenetration,
        armor,
        penetrated,
        criticalHit,
        suppression: input.projectileSuppression,
      }
    : {
        damage: input.projectileDamage,
        penetration: input.projectilePenetration,
        armor,
        penetrated,
        criticalHit,
        suppression: input.projectileSuppression,
        defenseBonus: input.defenseBonus,
      };

  return {
    armorFace,
    armor,
    damageResult: resolveDamage(damageInput),
  };
}

export function resolveCombatAttack(input: CombatAttackInput): CombatAttackResult {
  const launch = resolveCombatLaunch(input);

  if (!launch.hit) {
    const armorFace = getArmorFace(input.attackOrigin, input.targetPosition, input.targetFacingY);
    const armor = getArmorValue(armorFace, input.targetArmor);
    const damageInput = input.defenseBonus === undefined
      ? {
          damage: 0,
          penetration: launch.projectilePenetration,
          armor: 0,
          penetrated: false,
          criticalHit: false,
          suppression: launch.projectileSuppression,
        }
      : {
          damage: 0,
          penetration: launch.projectilePenetration,
          armor: 0,
          penetrated: false,
          criticalHit: false,
          suppression: launch.projectileSuppression,
          defenseBonus: input.defenseBonus,
        };

    return {
      launch,
      impact: {
        armorFace,
        armor,
        damageResult: resolveDamage(damageInput),
      },
    };
  }

  const impactInput = input.defenseBonus === undefined
    ? {
        attackOrigin: input.attackOrigin,
        targetPosition: input.targetPosition,
        targetFacingY: input.targetFacingY,
        targetArmor: input.targetArmor,
        projectileDamage: launch.projectileDamage,
        projectilePenetration: launch.projectilePenetration,
        projectileSuppression: launch.projectileSuppression,
        rng: input.rng,
      }
    : {
        attackOrigin: input.attackOrigin,
        targetPosition: input.targetPosition,
        targetFacingY: input.targetFacingY,
        targetArmor: input.targetArmor,
        projectileDamage: launch.projectileDamage,
        projectilePenetration: launch.projectilePenetration,
        projectileSuppression: launch.projectileSuppression,
        defenseBonus: input.defenseBonus,
        rng: input.rng,
      };

  return {
    launch,
    impact: resolveCombatImpact(impactInput),
  };
}
