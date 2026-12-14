import { expect, it } from 'vitest';
import { starterGroup } from '../../src/game/StarterGroup';

const zone = { minX: -90, maxX: 40, minZ: 50, maxZ: 100 };
const cards = [
  { category: 'TNK', cost: 200, available: 1 },
  { category: 'INF', cost: 20, available: 3 },
  { category: 'REC', cost: 60, available: 0 },
];

it('suggests a mixed group within stock and wallet, only on open deployment ground', () => {
  const plan = starterGroup(cards, 245, zone, (x, z) => x < -10 && z > 60);
  expect(plan.map((p) => p.index).sort()).toEqual([0, 1, 1]);
  expect(plan.every((p) => p.x >= -90 && p.x < -10 && p.z > 60 && p.z <= 100)).toBe(true);
  expect(new Set(plan.map((p) => p.x + ',' + p.z)).size).toBe(3);
  expect(cards[1]?.available).toBe(3);
});
it('never overspends, invents stock, or falls back to blocked ground', () => {
  expect(starterGroup(cards, 19, zone, () => true)).toHaveLength(0);
  expect(starterGroup(cards, 1000, zone, () => true)).toHaveLength(4);
  expect(starterGroup(cards, 1000, zone, () => false)).toHaveLength(0);
});
