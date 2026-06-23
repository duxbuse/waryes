import { describe, expect, it, vi } from 'vitest';
import { resolveCombatAttack } from '@shared/simulation/CombatResolution';

const createRng = (...values: number[]) => {
  let index = 0;
  return {
    next: vi.fn(() => values[Math.min(index++, values.length - 1)] ?? 0.5),
  };
};

describe('CombatResolution', () => {
  it('resolves a deterministic penetrated hit from fixed inputs', () => {
    const rng = createRng(0.1, 0.9, 0.05);

    const result = resolveCombatAttack({
      attackOrigin: { x: 0, y: 0, z: 0 },
      targetPosition: { x: 10, y: 0, z: 0 },
      targetFacingY: 0,
      targetArmor: {
        front: 12,
        side: 5,
        rear: 3,
      },
      weapon: {
        id: 'test_rifle',
        name: 'Test Rifle',
        damage: 20,
        rateOfFire: 60,
        range: 100,
        accuracy: 0.8,
        penetration: 10,
        suppression: 4,
        isAntiAir: false,
        canTargetGround: true,
      },
      attackerMorale: 50,
      targetCoverValue: 0.25,
      defenseBonus: 0.5,
      rng,
    });

    expect(result.launch.hitChance).toBeCloseTo(0.4365);
    expect(result.launch.hit).toBe(true);
    expect(result.launch.kineticScale).toBeCloseTo(1.45);
    expect(result.launch.projectileDamage).toBe(29);
    expect(result.launch.projectilePenetration).toBeCloseTo(14.5);
    expect(result.impact.armorFace).toBe('side');
    expect(result.impact.damageResult).toEqual({
      damage: 29,
      penetrated: true,
      criticalHit: true,
      suppression: 4,
    });
    expect(rng.next).toHaveBeenCalledTimes(3);
  });

  it('reduces suppression on a miss without rolling penetration', () => {
    const rng = createRng(0.99);

    const result = resolveCombatAttack({
      attackOrigin: { x: 0, y: 0, z: 0 },
      targetPosition: { x: 10, y: 0, z: 0 },
      targetFacingY: 0,
      targetArmor: {
        front: 12,
        side: 5,
        rear: 3,
      },
      weapon: {
        id: 'test_rifle',
        name: 'Test Rifle',
        damage: 20,
        rateOfFire: 60,
        range: 100,
        accuracy: 0.8,
        penetration: 10,
        suppression: 4,
        isAntiAir: false,
        canTargetGround: true,
      },
      attackerMorale: 100,
      targetCoverValue: 0,
      rng,
    });

    expect(result.launch.hit).toBe(false);
    expect(result.impact.damageResult).toEqual({
      damage: 0,
      penetrated: false,
      criticalHit: false,
      suppression: 0.6,
    });
    expect(rng.next).toHaveBeenCalledTimes(1);
  });
});
