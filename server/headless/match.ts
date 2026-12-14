import { z } from 'zod';
import { GamePhase } from '@shared/core/GamePhase';
import type { GameMap } from '@shared/data/types';
import { deploymentBudget, deploymentSeed, planDeployment } from '@shared/ai/Deployment';
import { FRIEND_TEST_DEFAULT_DECK_ID, getBuiltInFriendTestDeckById } from '@shared/data/starterDecks';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { DeterministicRNG } from '@shared/utils/DeterministicRNG';
import { SkirmishSimulation, type Commander, type SkirmishSetup } from '@shared/simulation/SkirmishSimulation';
import { getUnitById, getWeaponById, loadGameData } from '../game/ServerDataLoader';

export const request = z.object({ requestId: z.string().optional() }).strict();
export const seed = z.number().int().safe();
export const positive = z.number().int().positive().safe();
export const mapSize = z.enum(['small', 'medium', 'large']).default('small');
const deck = z.string().refine(id => getBuiltInFriendTestDeckById(id), 'Unknown starter deck')
  .default(FRIEND_TEST_DEFAULT_DECK_ID);
const difficulty = z.enum(['Easy', 'Medium', 'Hard']);
const settings = request.extend({
  seed: seed.default(42), mapSize, playerDeck: deck, enemyDeck: deck,
  difficulty: difficulty.default('Medium'), playerDifficulty: difficulty.optional(), enemyDifficulty: difficulty.optional(),
});
export const sessionRequest = settings.extend({
  action: z.literal('start_session'), mode: z.enum(['agent-vs-ai', 'two-agent', 'ai-vs-ai']).default('agent-vs-ai'),
});
export const matchRequest = settings.extend({ action: z.literal('run_match'), ticks: positive.default(37800) });
export type Match = z.infer<typeof matchRequest>;
export type Report = Awaited<ReturnType<typeof runMatch>>;

// Match the browser's single CPU slot. Reset deployment randomness for each side
// so a change to one opening cannot perturb the other side's formation.
function deploy(map: GameMap, units: SkirmishSetup['units'], team: Commander['team'], deckId: string, cpu?: Commander['difficulty']) {
  const deck = getBuiltInFriendTestDeckById(deckId)!;
  const zone = map.deploymentZones.find(zone => zone.team === team);
  if (!zone) throw new Error('Missing deployment zone for ' + team);
  // Manual sides use the standard opening, then wait for orders.
  const difficulty = cpu ?? 'Medium';
  const opening = planDeployment({
    deck, team, zone, difficulty, budget: deploymentBudget[difficulty],
    ownerId: team, slotIndex: 0, totalSlots: 1, getUnitById,
    rng: new DeterministicRNG(deploymentSeed(map.seed)),
  });
  opening.units.forEach((unit, index) => units.push({ ...unit, id: team + '_' + index }));
  return { ...opening.commander, difficulty: cpu };
}

export async function createHeadlessSkirmish(options: Match | z.infer<typeof sessionRequest>) {
  await loadGameData();
  const map = new MapGenerator(options.seed, options.mapSize).generate();
  const units: SkirmishSetup['units'] = [];
  const mode = options.action === 'run_match' ? 'ai-vs-ai' : options.mode;
  const players = [
    deploy(map, units, 'player', options.playerDeck, mode === 'ai-vs-ai' ? options.playerDifficulty ?? options.difficulty : undefined),
    deploy(map, units, 'enemy', options.enemyDeck, mode === 'two-agent' ? undefined : options.enemyDifficulty ?? options.difficulty),
  ];
  const match = new SkirmishSimulation({ map, players, units }, { getUnitById, getWeaponById });
  return { match, map, players, units };
}

/** One run_match command, used directly and by each tournament worker. */
export async function runMatch(options: Match) {
  const { match, map, players, units } = await createHeadlessSkirmish(options);
  const game = match.game;
  try {
    const owners = game.getCaptureZones().map(zone => zone.owner);
    let ticks = 0;
    let captures = 0;
    let firstCaptureTick: number | null = null;
    let leadChanges = 0;
    let leader = 0;
    let contestedTicks = 0;
    let invalidPositionTicks = 0;
    const outsideMap = ({ team }: Commander) => game.getAllUnits(team).some(({ simPosition }) =>
      !(Math.abs(simPosition.x) <= map.width / 2 && Math.abs(simPosition.z) <= map.height / 2));
    while (ticks < options.ticks && game.phase === GamePhase.Battle) {
      match.step(1);
      ticks++;
      if (players.some(outsideMap)) invalidPositionTicks++;
      const score = game.getScore();
      const lead = Math.sign(score.player - score.enemy);
      if (lead && leader && lead !== leader) leadChanges++;
      if (lead) leader = lead;
      const zones = game.getCaptureZones();
      if (zones.some(zone => zone.isContested)) contestedTicks++;
      zones.forEach((zone, i) => {
        if (zone.owner !== owners[i] && zone.owner !== 'neutral') {
          firstCaptureTick ??= ticks;
          captures++;
        }
        owners[i] = zone.owner;
      });
    }
    const result = match.snapshot().result;
    const side = ({ team, difficulty, credits }: Commander) => {
      const opening = units.filter(u => u.team === team);
      return {
        deck: team === 'player' ? options.playerDeck : options.enemyDeck, difficulty: difficulty!,
        openingCost: opening.reduce((sum, u) => sum + getUnitById(u.unitType)!.cost, 0),
        openingCredits: credits, deployed: opening.length, remaining: game.getAllUnits(team).length,
        credits: game.getPlayerInventory(team).credits,
      };
    };
    return {
      type: 'match_completed' as const, seed: map.seed, size: map.size, biome: map.biome, ticks, seconds: game.getBattleSecondsElapsed(),
      finished: !!result, outcome: result ? result.winner ?? 'draw' : 'budget',
      reason: result?.reason ?? 'tick_limit', score: game.getScore(), firstCaptureTick, captures,
      contestedTicks, leadChanges, invalidPositionTicks, player: side(players[0]!), enemy: side(players[1]!),
    };
  } finally {
    game.dispose();
  }
}
