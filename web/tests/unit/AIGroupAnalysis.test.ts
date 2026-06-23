import { describe, expect, it } from 'vitest';
import { analyzeGroupComposition, type AIUnitView } from '@shared/simulation/AIGroupAnalysis';
import type { WeaponData } from '@shared/data/types';

const weapons: Record<string, WeaponData> = {
  cannon: {
    id: 'cannon',
    name: 'Cannon',
    damage: 15,
    rateOfFire: 1,
    range: 100,
    accuracy: 0.7,
    penetration: 6,
    suppression: 2,
    isAntiAir: false,
    canTargetGround: true,
  },
  rifle: {
    id: 'rifle',
    name: 'Rifle',
    damage: 25,
    rateOfFire: 2,
    range: 60,
    accuracy: 0.8,
    penetration: 2,
    suppression: 1,
    isAntiAir: false,
    canTargetGround: true,
  },
  rocket: {
    id: 'rocket',
    name: 'Rocket',
    damage: 50,
    rateOfFire: 1,
    range: 120,
    accuracy: 0.6,
    penetration: 8,
    suppression: 4,
    isAntiAir: false,
    canTargetGround: true,
  },
};

const makeUnit = (
  category: string,
  health: number,
  maxHealth: number,
  weaponId: keyof typeof weapons,
  count: number
): AIUnitView => ({
  health,
  maxHealth,
  category,
  getWeapons: () => [{ weaponId, count, turretMounted: false, maxAmmo: count }],
});

describe('AIGroupAnalysis', () => {
  it('summarizes the unit mix and weapon capability from fixed inputs', () => {
    const composition = analyzeGroupComposition(
      [
        makeUnit('LOG', 50, 100, 'cannon', 2),
        makeUnit('INF', 25, 50, 'rifle', 1),
        makeUnit('TNK', 80, 100, 'rocket', 3),
      ],
      weaponId => weapons[weaponId]
    );

    expect(composition.totalUnits).toBe(3);
    expect(composition.totalStrength).toBe(155);
    expect(composition.averageHealth).toBeCloseTo(0.6);
    expect(composition.hasLogistics).toBe(true);
    expect(composition.canCapture).toBe(true);
    expect(composition.hasInfantry).toBe(true);
    expect(composition.hasArmor).toBe(true);
    expect(composition.maxWeaponRange).toBe(120);
    expect(composition.antiArmorCapability).toBe(36);
    expect(composition.antiInfantryCapability).toBe(25);
    expect(composition.isBalanced).toBe(true);
  });

  it('returns the empty-group baseline without guessing', () => {
    const composition = analyzeGroupComposition([], weaponId => weapons[weaponId]);

    expect(composition).toMatchObject({
      totalUnits: 0,
      totalStrength: 0,
      averageHealth: 0,
      hasLogistics: false,
      canCapture: false,
      isBalanced: false,
    });
  });
});
