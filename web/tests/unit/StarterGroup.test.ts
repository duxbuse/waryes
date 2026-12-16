import { expect, it } from 'vitest';
import { getUnitById } from '@shared/data/gameData';
import { getStarterOpening, STARTER_DECKS } from '@shared/data/starterDecks';
import { GAME_CONSTANTS } from '@shared/data/types';
import { deploymentCost } from '@shared/data/deckRules';
import { starterGroup } from '../../src/game/StarterGroup';

const zone = { minX: -90, maxX: 40, minZ: 50, maxZ: 100 };
const cards = [
  { category: 'TNK', cost: 200, available: 1 },
  { category: 'INF', cost: 20, available: 3 },
  { category: 'REC', cost: 60, available: 0 },
];

it.each(STARTER_DECKS)('fields a mixed opening across $name while leaving room for a manual pick', deck => {
  const opening = deck.units.map(card => ({ ...getUnitById(card.unitId)!, available: card.quantity, cost: deploymentCost(card, getUnitById) }));
  const budget = GAME_CONSTANTS.STARTING_CREDITS;
  const group = getStarterOpening(deck) ?? [];
  const plan = starterGroup(opening, budget, zone, () => true, undefined, group);
  expect(plan.slice(0, group.length).map(p => p.index)).toEqual(group);
  for (const wave of deck.groups!.slice(1)) {
    const left = opening.map(card => ({ ...card }));
    for (const { index } of plan) left[index]!.available--;
    expect(starterGroup(left, GAME_CONSTANTS.INCOME_PER_WAVE, zone, () => true, wave.cards)
      .map(p => p.index), wave.name).toEqual(wave.cards);
  }
  const units = plan.map(({ index }) => opening[index]!);
  const spend = units.reduce((total, unit) => total + unit.cost, 0);
  expect(spend).toBeGreaterThanOrEqual(1200);
  expect(spend).toBeLessThanOrEqual(budget - GAME_CONSTANTS.INCOME_PER_WAVE / 2);
  expect(units.map(u => u.category)).toEqual(expect.arrayContaining(['INF', 'TNK', 'REC', 'AA', 'ART']));
  expect(units.some(u => u.category === 'LOG')).toBe(false);
  expect(units.every(u => !u.transportCapacity)).toBe(true);
  expect(new Set(units.filter(u => u.category === 'INF').map(u => u.id)).size).toBeGreaterThan(1);
});

it('deploys a saved group exactly or leaves it untouched if it cannot fit', () => {
  const custom = [...cards, { category: 'LOG', cost: 10, available: 1 }];
  const group = [3, 0];
  expect(starterGroup(custom, 1500, zone, () => true, group).map(p => p.index)).toEqual(group);
  expect(starterGroup(custom, 209, zone, () => true, group)).toEqual([]);
  expect(starterGroup(custom, 1500, zone, () => false, group)).toEqual([]);
  expect(starterGroup(custom, 1500, zone, () => true).map(p => p.index)).not.toContain(3);
  const expensive = { ...cards[0]!, cost: 750 };
  expect(starterGroup([expensive, expensive], 1500, zone, () => true, [0, 1])).toHaveLength(2);
  expect(starterGroup([expensive, expensive], 1500, zone, () => true, undefined, [0, 1])).toHaveLength(1);
});

it('leads with the opening cards, then fills from unspent stock within the automatic budget', () => {
  const army = [...cards, { category: 'INF', cost: 20, available: 1 }];
  const plan = starterGroup(army, 260, zone, () => true, undefined, [0, 1]);
  expect(plan.map(p => p.index)).toEqual([0, 1, 3, 1]);
  expect(starterGroup(army, 40, zone, () => true, undefined, [0, 2, 3]).map(p => p.index)).toEqual([3, 1]);
});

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
