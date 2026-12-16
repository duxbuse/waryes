import { validateSavedDeck } from '@shared/data/deckRules';
import { getDivisionById, getUnitById } from './factions';
import type { DeckData } from './types';
import { getBuiltInFriendTestDeckById } from './starterDecks';

export { FRIEND_TEST_DEFAULT_DECK_ID, createQuickStartDeck } from './starterDecks';

export const FRIEND_TEST_DECK_CACHE_KEY = 'waryes_friend_test_deck_id';
export const FRIEND_TEST_SAVED_DECK_KEYS = ['stellarSiege_decks', 'waryes_decks'] as const;

export function getCachedFriendTestDeckId(): string | null {
  try {
    return localStorage.getItem(FRIEND_TEST_DECK_CACHE_KEY);
  } catch {
    return null;
  }
}

export function setCachedFriendTestDeckId(deckId: string | null): void {
  try {
    if (deckId) {
      localStorage.setItem(FRIEND_TEST_DECK_CACHE_KEY, deckId);
    } else {
      localStorage.removeItem(FRIEND_TEST_DECK_CACHE_KEY);
    }
  } catch {
    // Ignore storage errors in private browsing or unsupported environments.
  }
}

export function loadFriendTestSavedDecks(): DeckData[] {
  const decksById = new Map<string, DeckData>();

  for (const key of FRIEND_TEST_SAVED_DECK_KEYS) {
    try {
      const raw = localStorage.getItem(key);
      if (!raw) continue;

      const parsed = JSON.parse(raw) as DeckData[];
      if (!Array.isArray(parsed)) continue;

      for (const entry of parsed) {
        const { deck } = validateSavedDeck(entry, { getDivisionById, getUnitById });
        if (deck && !getBuiltInFriendTestDeckById(deck.id) && !decksById.has(deck.id)) decksById.set(deck.id, deck);
      }
    } catch {
      // Ignore malformed deck caches and keep scanning other known keys.
    }
  }

  return Array.from(decksById.values());
}

export function resolveFriendTestDeck(deckId: string | null, savedDecks?: DeckData[]): DeckData | null {
  if (!deckId) return null;

  return getBuiltInFriendTestDeckById(deckId) ?? (savedDecks ?? loadFriendTestSavedDecks()).find((deck) => deck.id === deckId) ?? null;
}

export function lobbyDeckSelection(deck: DeckData): { deckId: string; customDeck?: DeckData } {
  return getBuiltInFriendTestDeckById(deck.id) ? { deckId: deck.id } : { deckId: deck.id, customDeck: deck };
}
