import { validateDeck } from '@shared/data/deckRules';
import { getBuiltInFriendTestDeckById } from '@shared/data/starterDecks';
import * as data from './ServerDataLoader';

/** Local guest decks and Headless Mode both accept the same Armoury export. */
export function customDeck(value: unknown): ReturnType<typeof validateDeck> {
  const result = validateDeck(value, data);
  if (result.deck && getBuiltInFriendTestDeckById(result.deck.id))
    return { error: 'Reserved starter deck ID' } as const;
  return result;
}
