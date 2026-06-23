import { describe, expect, it } from 'vitest';
import {
  calculateHitChance,
  calculateKineticScale,
  resolveDamage,
} from '@shared/simulation/CombatMath';

describe('CombatMath', () => {
  it('calculates hit chance from accuracy, distance, cover, and morale', () => {
    expect(
      calculateHitChance({
        accuracy: 0.8,
        distance: 50,
        range: 100,
        coverValue: 0.25,
        morale: 50,
      })
    ).toBeCloseTo(0.3825);
  });

  it('scales kinetic damage up at close range', () => {
    expect(
      calculateKineticScale({
        firingDistance: 50,
        range: 100,
      })
    ).toBeCloseTo(1.25);
  });

  it('resolves penetrated damage and garrison reduction', () => {
    expect(
      resolveDamage({
        damage: 20,
        penetration: 8,
        armor: 5,
        penetrated: true,
        criticalHit: false,
        suppression: 4,
        defenseBonus: 0.5,
      })
    ).toEqual({
      damage: 9.5,
      penetrated: true,
      criticalHit: false,
      suppression: 4,
    });
  });

  it('reduces suppression when a hit bounces', () => {
    expect(
      resolveDamage({
        damage: 20,
        penetration: 3,
        armor: 10,
        penetrated: false,
        criticalHit: true,
        suppression: 4,
      })
    ).toEqual({
      damage: 0,
      penetrated: false,
      criticalHit: false,
      suppression: 1.2,
    });
  });
});
