import { describe, expect, it, vi } from 'vitest';
import * as THREE from 'three';
import {
  calculateCurvedFlankWaypoint,
  identifyFlankingOpportunities,
  selectBestTarget,
  type AIFlankView,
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

const makeFlankUnit = (
  id: string,
  x: number,
  z: number,
  category: string,
  speed: number,
  forward: THREE.Vector3,
): AIFlankView => ({
  ...makeTarget(id, x, z, category),
  speed,
  forward,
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

  it('builds flanking vectors and curved flank waypoints from fixed inputs', () => {
    const opportunities = identifyFlankingOpportunities({
      friendlyUnits: [
        makeFlankUnit('rec-1', -20, 0, 'REC', 20, new THREE.Vector3(0, 0, -1)),
        makeFlankUnit('hel-1', -24, 6, 'HEL', 28, new THREE.Vector3(0, 0, -1)),
        makeFlankUnit('inf-1', -30, -8, 'INF', 10, new THREE.Vector3(0, 0, -1)),
      ],
      enemyUnits: [
        makeFlankUnit('enemy-1', 50, 0, 'INF', 10, new THREE.Vector3(0, 0, 1)),
        makeFlankUnit('enemy-2', 58, 6, 'TNK', 8, new THREE.Vector3(0, 0, 1)),
        makeFlankUnit('enemy-3', 46, -4, 'ART', 8, new THREE.Vector3(0, 0, 1)),
        makeFlankUnit('enemy-4', 200, 0, 'INF', 10, new THREE.Vector3(0, 0, 1)),
      ],
      getElevationAt: () => 12,
    });

    expect(opportunities).toHaveLength(1);
    expect(opportunities[0]?.cluster).toHaveLength(3);
    expect(opportunities[0]?.availableFlankers.map(unit => unit.id)).toEqual(['rec-1', 'hel-1']);

    const flankPositions = opportunities[0]?.flankPositions;
    expect(flankPositions?.center.x).toBeCloseTo(51.333, 3);
    expect(flankPositions?.center.z).toBeCloseTo(0.667, 3);
    expect(flankPositions?.left.y).toBe(12);
    expect(flankPositions?.right.y).toBe(12);
    expect(opportunities[0]?.priority).toBeGreaterThan(0);

    const waypoint = calculateCurvedFlankWaypoint({
      currentPosition: new THREE.Vector3(0, 0, 0),
      flankPosition: new THREE.Vector3(80, 0, 0),
      enemyCenter: new THREE.Vector3(20, 0, 0),
      getElevationAt: () => 12,
      flankWaypointDistance: 60,
    });

    expect(waypoint).toEqual(new THREE.Vector3(0, 12, 60));
  });
});
