import type { DeckData } from './types';
import { STARTER_DECKS } from './starterDecks';

export const FRIEND_TEST_DECK_CACHE_KEY = 'waryes_friend_test_deck_id';
export const FRIEND_TEST_SAVED_DECK_KEYS = ['stellarSiege_decks', 'waryes_decks'] as const;
export const FRIEND_TEST_DEFAULT_DECK_ID = 'default_deck';

export function createQuickStartDeck(): DeckData {
  const starterDeck = STARTER_DECKS[0];
  if (starterDeck) {
    return {
      ...starterDeck,
      id: FRIEND_TEST_DEFAULT_DECK_ID,
      name: 'Quick Start Deck',
    };
  }

  return {
    id: FRIEND_TEST_DEFAULT_DECK_ID,
    name: 'Quick Start Deck',
    divisionId: 'sdf_7th_mechanized',
    units: [
      { unitId: 'sdf_trooper', veterancy: 0, quantity: 1 },
      { unitId: 'sdf_trooper', veterancy: 0, quantity: 1 },
      { unitId: 'sdf_militia', veterancy: 0, quantity: 1 },
      { unitId: 'sdf_hwt_heavy_bolter', veterancy: 0, quantity: 1 },
      { unitId: 'sdf_hwt_missile', veterancy: 0, quantity: 1 },
      { unitId: 'sdf_bastion_mbt', veterancy: 0, quantity: 1 },
      { unitId: 'sdf_scout_walker', veterancy: 0, quantity: 1 },
      { unitId: 'sdf_skysweeper', veterancy: 0, quantity: 1 },
      { unitId: 'sdf_field_gun_bombast', veterancy: 0, quantity: 1 },
      { unitId: 'sdf_falcon_gunship_rotary', veterancy: 0, quantity: 1 },
    ],
    activationPoints: 24,
  };
}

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

      for (const deck of parsed) {
        if (deck && typeof deck.id === 'string') {
          decksById.set(deck.id, deck);
        }
      }
    } catch {
      // Ignore malformed deck caches and keep scanning other known keys.
    }
  }

  return Array.from(decksById.values());
}

export function resolveFriendTestDeck(deckId: string | null, savedDecks: DeckData[] = loadFriendTestSavedDecks()): DeckData | null {
  if (!deckId) return null;

  if (deckId === FRIEND_TEST_DEFAULT_DECK_ID) {
    return createQuickStartDeck();
  }

  const starterDeck = STARTER_DECKS.find((deck) => deck.id === deckId);
  if (starterDeck) return starterDeck;

  const savedDeck = savedDecks.find((deck) => deck.id === deckId);
  if (savedDeck) return savedDeck;

  return null;
}
