import { DEFAULT_MAP_SIZE, MAP_SIZE_IDS } from '@shared/data/mapSizes';
import { z } from 'zod';
import { customDeck } from '../game/customDeck';
import type { DeckData } from '@shared/data/types';
import { FRIEND_TEST_DEFAULT_DECK_ID, getBuiltInFriendTestDeckById } from '@shared/data/starterDecks';
import { prepareHeadlessMatch, runHeadlessMatch } from '@shared/simulation/HeadlessMatch';
import * as data from '../game/ServerDataLoader';
export { deckId } from '@shared/simulation/HeadlessMatch';

export const request = z.object({ requestId: z.string().optional() }).strict();
export const seed = z.number().int().safe();
export const positive = z.number().int().positive().safe();
export const mapSize = z.enum(MAP_SIZE_IDS).default(DEFAULT_MAP_SIZE);
export const deckChoice = z.unknown().transform((value, ctx): string | DeckData => {
  if (typeof value === 'string' && getBuiltInFriendTestDeckById(value)) return value;
  const checked = customDeck(value);
  if (checked.deck) return checked.deck;
  ctx.addIssue({ code: 'custom', message: typeof value === 'string' ? 'Unknown starter deck' : checked.error });
  return z.NEVER;
});
export function deckRevision(choice: string | DeckData) {
  return typeof choice === 'string' ? undefined : Bun.hash(JSON.stringify(choice)).toString(16);
}
const deck = deckChoice.default(FRIEND_TEST_DEFAULT_DECK_ID);
const difficulty = z.enum(['Easy', 'Medium', 'Hard']);
const settings = request.extend({
  seed: seed.default(42), mapSize, playerDeck: deck, enemyDeck: deck,
  difficulty: difficulty.default('Medium'), playerDifficulty: difficulty.optional(), enemyDifficulty: difficulty.optional(),
});
export const sessionRequest = settings.extend({
  action: z.literal('start_session'), mode: z.enum(['agent-vs-ai', 'two-agent', 'ai-vs-ai']).default('agent-vs-ai'),
});
export const matchRequest = settings.extend({ action: z.literal('run_match'), ticks: positive.optional() });
export type Match = z.infer<typeof matchRequest>;
export type Report = Awaited<ReturnType<typeof runMatch>>;

export async function createHeadlessSkirmish(options: Match | z.infer<typeof sessionRequest>) {
  await data.loadGameData();
  return prepareHeadlessMatch(options, data);
}

export async function runMatch(options: Match) {
  await data.loadGameData();
  const report = runHeadlessMatch(options, data);
  return {
    ...report,
    player: { ...report.player, revision: deckRevision(options.playerDeck) },
    enemy: { ...report.enemy, revision: deckRevision(options.enemyDeck) },
  };
}
