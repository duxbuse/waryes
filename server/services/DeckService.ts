/**
 * DeckService - CRUD operations for player decks
 */

import { eq, and } from 'drizzle-orm';
import { validateSavedDeck } from '@shared/data/deckRules';
import * as data from '../game/ServerDataLoader';
import { db } from '../db/client';
import { decks, deckUnits } from '../db/schema';
import { createDeckSchema, type CreateDeckInput, type ImportDecksInput, type UpdateDeckInput } from '../validation/schemas';

export class DeckService {
  async listDecks(playerId: string) {
    const playerDecks = await db
      .select({
        id: decks.id,
        name: decks.name,
        divisionId: decks.divisionId,
        activationPoints: decks.activationPoints,
        createdAt: decks.createdAt,
        updatedAt: decks.updatedAt,
      })
      .from(decks)
      .where(eq(decks.playerId, playerId));

    return { decks: playerDecks };
  }

  async getDeck(deckId: string, playerId: string) {
    const [deck] = await db
      .select()
      .from(decks)
      .where(and(eq(decks.id, deckId), eq(decks.playerId, playerId)))
      .limit(1);

    if (!deck) {
      return { error: 'Deck not found' };
    }

    const units = await db
      .select({
        id: deckUnits.id,
        unitId: deckUnits.unitId,
        veterancy: deckUnits.veterancy,
        quantity: deckUnits.quantity,
        transportId: deckUnits.transportId,
      })
      .from(deckUnits)
      .where(eq(deckUnits.deckId, deckId));

    const { id, name, divisionId, activationPoints } = deck;
    const saved = { id, name, divisionId, activationPoints, units };
    const checked = validateSavedDeck(saved, data).deck;
    // Preserve row IDs and keep invalid drafts editable until the player fixes them.
    if (checked) {
      saved.activationPoints = checked.activationPoints;
      if (checked.units.length !== units.length)
        saved.units = units.filter(row => !data.getUnitById(row.unitId)?.transportCapacity);
    }
    return { deck: saved };
  }

  async createDeck(playerId: string, input: CreateDeckInput) {
    const { name, divisionId, activationPoints, units } = input;
    return db.transaction(async tx => {
      const [deck] = await tx.insert(decks).values({ playerId, name, divisionId, activationPoints }).returning();
      if (!deck) return { error: 'Failed to create deck' };
      await tx.insert(deckUnits).values(units.map(unit => ({ ...unit, deckId: deck.id })));
      return { deck: { id: deck.id, name, divisionId, activationPoints } };
    });
  }

  async updateDeck(deckId: string, playerId: string, input: UpdateDeckInput) {
    const existing = await this.getDeck(deckId, playerId);
    if (!existing.deck) return { error: 'Deck not found' };
    const checked = createDeckSchema.safeParse({ ...existing.deck, ...input });
    if (!checked.success) return { error: checked.error.issues[0]?.message ?? 'Invalid deck' };
    const { units, ...fields } = checked.data;
    return db.transaction(async tx => {
      await tx.update(decks).set({ ...fields, updatedAt: new Date() })
        .where(and(eq(decks.id, deckId), eq(decks.playerId, playerId)));
      if (input.units) {
        await tx.delete(deckUnits).where(eq(deckUnits.deckId, deckId));
        await tx.insert(deckUnits).values(units.map(unit => ({ ...unit, deckId })));
      }
      return { success: true };
    });
  }

  async deleteDeck(deckId: string, playerId: string) {
    const result = await db
      .delete(decks)
      .where(and(eq(decks.id, deckId), eq(decks.playerId, playerId)));

    if (result.length === 0) {
      return { error: 'Deck not found' };
    }

    return { success: true };
  }

  async importDecks(playerId: string, input: ImportDecksInput) {
    const imported: string[] = [];

    for (const deckInput of input.decks) {
      const result = await this.createDeck(playerId, deckInput);
      if (result.deck) imported.push(result.deck.id);
    }

    return { imported: imported.length, deckIds: imported };
  }
}

export const deckService = new DeckService();
