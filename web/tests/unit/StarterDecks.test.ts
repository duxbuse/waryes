import { describe, expect, it } from 'vitest';
import { DIVISIONS, getDivisionById, getUnitById } from '@shared/data/gameData';
import { createQuickStartDeck, STARTER_DECKS } from '@shared/data/starterDecks';
import { GAME_CONSTANTS, type UnitCategory } from '@shared/data/types';

describe('starter decks', () => {
  it('provides one distinct starter for every division and reuses the first for Quick Start', () => {
    expect(STARTER_DECKS.map(deck => deck.divisionId).sort()).toEqual(DIVISIONS.map(d => d.id).sort());
    expect(new Set(STARTER_DECKS.map(deck => deck.id)).size).toBe(STARTER_DECKS.length);
    expect(createQuickStartDeck().units).toEqual(STARTER_DECKS[0]!.units);
  });

  it.each(STARTER_DECKS)('$name respects roster stock, category slots and activation points', deck => {
    const division = getDivisionById(deck.divisionId)!;
    const cards = new Map<string, number>();
    const slots = new Map<UnitCategory, number>();
    expect(deck.units.length).toBeGreaterThan(0);
    for (const card of deck.units) {
      const unit = getUnitById(card.unitId);
      const entry = division.roster.find(row => row.unitId === card.unitId);
      expect(unit, card.unitId).toBeDefined();
      expect(entry, card.unitId).toBeDefined();
      expect(card.veterancy, card.unitId).toBe(0);
      expect(card.quantity, card.unitId).toBeGreaterThan(0);
      expect(card.quantity, card.unitId).toBe(entry!.availability.trained);
      const copies = (cards.get(card.unitId) ?? 0) + 1;
      expect(copies, card.unitId).toBeLessThanOrEqual(entry!.maxCards);
      cards.set(card.unitId, copies);
      const category = unit!.category;
      slots.set(category, (slots.get(category) ?? 0) + 1);
    }

    let points = 0;
    for (const [category, count] of slots) {
      const costs = division.slotCosts[category] ?? [];
      expect(count, category).toBeLessThanOrEqual(costs.length);
      points += costs.slice(0, count).reduce((sum, cost) => sum + cost, 0);
    }
    expect(deck.activationPoints).toBe(points);
    expect(points).toBeLessThanOrEqual(GAME_CONSTANTS.MAX_ACTIVATION_POINTS);
  });
});
