import { describe, expect, it, vi } from 'vitest';
import * as THREE from 'three';
import {
  selectBestTarget,
  type AITargetView,
} from '@shared/simulation/AITacticalDecision';

const makeTarget = (
  id: string,
  x: number,
  z: number,
  category: string,
  health: number = 100,
  maxHealth: number = 100,
  combatTargetId: string | null = null,
): AITargetView => ({
  id,
  position: new THREE.Vector3(x, 0, z),
  health,
  maxHealth,
  category,
  combatTargetId,
});

describe('AITacticalDecision', () => {
  it('selects the highest-value target from fixed inputs', () => {
    const attacker = makeTarget('attacker', 0, 0, 'INF');
    const target = selectBestTarget({
      attacker,
      candidates: [
        makeTarget('tank', 40, 0, 'TNK'),
        makeTarget('wounded-infantry', 20, 0, 'INF', 50, 100),
        makeTarget('artillery', 10, 60, 'ART'),
      ],
      alliedUnits: [attacker],
      difficulty: 'medium',
      range: 100,
      rng: { next: vi.fn(() => 0.5) },
    });

    expect(target?.id).toBe('wounded-infantry');
  });

  it('makes an easy-difficulty targeting mistake deterministically when RNG says so', () => {
    const attacker = makeTarget('attacker', 0, 0, 'INF');
    const rng = {
      next: vi.fn()
        .mockReturnValueOnce(0.1)
        .mockReturnValueOnce(0.75),
    };

    const target = selectBestTarget({
      attacker,
      candidates: [
        makeTarget('best-choice', 20, 0, 'TNK'),
        makeTarget('random-choice', 30, 0, 'INF'),
      ],
      alliedUnits: [attacker],
      difficulty: 'easy',
      range: 100,
      rng,
    });

    expect(target?.id).toBe('random-choice');
    expect(rng.next).toHaveBeenCalledTimes(2);
  });

  it('prefers the focus-fired target on hard difficulty with the stronger bonus table', () => {
    const attacker = makeTarget('attacker', 0, 0, 'INF');

    const target = selectBestTarget({
      attacker,
      candidates: [
        makeTarget('focus-target', 100, 0, 'INF'),
        makeTarget('closer-target', 40, 0, 'INF'),
      ],
      alliedUnits: [
        attacker,
        makeTarget('ally-1', -10, 0, 'INF', 100, 100, 'focus-target'),
      ],
      difficulty: 'hard',
      range: 100,
      rng: { next: vi.fn(() => 0.5) },
    });

    expect(target?.id).toBe('focus-target');
  });
});
