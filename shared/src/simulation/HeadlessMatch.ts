import { insideCaptureZone, matchTickLimit, TICKS_PER_SECOND } from './MatchRules';
import { GamePhase } from '../core/GamePhase';
import type { CaptureZone, DeckData, GameMap, MapSize } from '../data/types';
import { deploymentCost } from '../data/deckRules';
import { deploymentBudget, deploymentSeed, planDeployment } from '../ai/Deployment';
import type { Difficulty } from '../ai/PlayerAI';
import { getBuiltInFriendTestDeckById } from '../data/starterDecks';
import { MapGenerator } from '../maps/generation/MapGenerator';
import { DeterministicRNG } from '../utils/DeterministicRNG';
import { SkirmishSimulation, type Commander, type SkirmishSetup } from './SkirmishSimulation';
import type { AuthoritativeGame, SimulationData } from './AuthoritativeGame';

interface Settings {
  seed: number;
  mapSize: MapSize;
  playerDeck: string | DeckData;
  enemyDeck: string | DeckData;
  difficulty: Difficulty;
  playerDifficulty?: Difficulty | undefined;
  enemyDifficulty?: Difficulty | undefined;
}
export type HeadlessMatch = Settings & { action: 'run_match'; ticks?: number | undefined };
type Session = Settings & { action: 'start_session'; mode: 'agent-vs-ai' | 'two-agent' | 'ai-vs-ai' };

export function deckId(choice: string | DeckData) {
  return typeof choice === 'string' ? choice : choice.id;
}

// Match the browser's single CPU slot. Reset deployment randomness for each side
// so a change to one opening cannot perturb the other side's formation.
function deploy(data: SimulationData, map: GameMap, units: SkirmishSetup['units'], team: Commander['team'], choice: string | DeckData, cpu?: Commander['difficulty']) {
  const deck = typeof choice === 'string' ? getBuiltInFriendTestDeckById(choice)! : choice;
  const zone = map.deploymentZones.find(zone => zone.team === team);
  if (!zone) throw new Error('Missing deployment zone for ' + team);
  // Manual sides use the standard opening, then wait for orders.
  const difficulty = cpu ?? 'Medium';
  const opening = planDeployment({
    map, deck, team, zone, difficulty, budget: deploymentBudget[difficulty],
    ownerId: team, slotIndex: 0, totalSlots: 1, getUnitById: data.getUnitById,
    rng: new DeterministicRNG(deploymentSeed(map.seed)),
  });
  opening.units.forEach((unit, index) => units.push({ ...unit, id: team + '_' + index }));
  if (!cpu) delete opening.commander.difficulty;
  return opening.commander;
}

export function prepareHeadlessMatch(options: HeadlessMatch | Session, data: SimulationData) {
  const map = new MapGenerator(options.seed, options.mapSize).generate();
  const units: SkirmishSetup['units'] = [];
  const mode = options.action === 'run_match' ? 'ai-vs-ai' : options.mode;
  const players = [
    deploy(data, map, units, 'player', options.playerDeck, mode === 'ai-vs-ai' ? options.playerDifficulty ?? options.difficulty : undefined),
    deploy(data, map, units, 'enemy', options.enemyDeck, mode === 'two-agent' ? undefined : options.enemyDifficulty ?? options.difficulty),
  ];
  const match = new SkirmishSimulation({ map, players, units }, data);
  return { match, map, players, units };
}

/** Observe once per second. Passengers count with their carrier until dismount.
 * A route is redirected only if the destination flag changes before arrival. */
function trackDecisions(game: AuthoritativeGame, team: Commander['team']) {
  const zones = game.getCaptureZones();
  const peakCommittedByZone = Object.fromEntries(zones.map(z => [z.id, 0]));
  const committed = new Map<CaptureZone, number>();
  const previous = new Map<string, { x: number; z: number; route: CaptureZone | undefined }>();
  let samples = 0, moving = 0, redirects = 0, contestedUnitSeconds = 0;
  function sample() {
    committed.clear();
    for (const unit of game.getAllUnits(team)) {
      if (unit.isMounted || game.isReturning(unit)) {
        previous.delete(unit.id);
        continue;
      }
      const { x, z } = unit.simPosition;
      const target = unit.getCurrentCommand().target;
      const here = zones.find(zone => insideCaptureZone(zone, x, z));
      const goal = target && zones.find(zone => insideCaptureZone(zone, target.x, target.z));
      const route = goal === here ? undefined : goal;
      const prior = previous.get(unit.id);
      if (prior) {
        samples++;
        // Ignore idle separation movements of less than one metre.
        if ((x - prior.x) ** 2 + (z - prior.z) ** 2 >= 1) moving++;
        if (prior.route && goal && prior.route !== here && prior.route !== goal) redirects++;
        prior.x = x;
        prior.z = z;
        prior.route = route;
      } else previous.set(unit.id, { x, z, route });
      if (here?.isContested) contestedUnitSeconds++;
      const zone = goal ?? here;
      if (zone) committed.set(zone, (committed.get(zone) ?? 0) + 1);
    }
    for (const [zone, n] of committed) peakCommittedByZone[zone.id] = Math.max(peakCommittedByZone[zone.id]!, n);
  }
  sample();
  return { sample, summary: () => ({
    travelPercent: samples ? Math.round(1000 * moving / samples) / 10 : 0,
    redirects, peakCommittedByZone, contestedUnitSeconds,
  }) };
}

/** Run the same match for CLI jobs, parallel tournament workers and Armoury trials. */
export function runHeadlessMatch(options: HeadlessMatch, data: SimulationData) {
  const { match, map, players, units } = prepareHeadlessMatch(options, data);
  const game = match.game;
  try {
    const owners = game.getCaptureZones().map(zone => zone.owner);
    const decisions = { player: trackDecisions(game, 'player'), enemy: trackDecisions(game, 'enemy') };
    let ticks = 0;
    let captures = 0;
    let firstCaptureTick: number | null = null;
    let lastCaptureTick: number | null = null;
    let leaderAtTwoMinutes: Commander['team'] | null = null;
    let relayRecovered = 0;
    let leadChanges = 0;
    let leader = 0;
    let contestedTicks = 0;
    let invalidPositionTicks = 0;
    const outsideMap = ({ team }: Commander) => game.getAllUnits(team).some(({ simPosition }) =>
      !(Math.abs(simPosition.x) <= map.width / 2 && Math.abs(simPosition.z) <= map.height / 2));
    const limit = options.ticks ?? matchTickLimit(map.size);
    while (ticks < limit && game.phase === GamePhase.Battle) {
      match.step(1);
      ticks++;
      if (players.some(outsideMap)) invalidPositionTicks++;
      const score = game.getScore();
      const lead = Math.sign(score.player - score.enemy);
      if (ticks === 120 * TICKS_PER_SECOND) leaderAtTwoMinutes = lead > 0 ? 'player' : lead < 0 ? 'enemy' : null;
      if (ticks % TICKS_PER_SECOND === 0) {
        relayRecovered ||= game.getRelayState()?.recovered ?? 0;
        decisions.player.sample();
        decisions.enemy.sample();
      }
      if (lead && leader && lead !== leader) leadChanges++;
      if (lead) leader = lead;
      const zones = game.getCaptureZones();
      if (zones.some(zone => zone.isContested)) contestedTicks++;
      zones.forEach((zone, i) => {
        if (zone.owner !== owners[i] && zone.owner !== 'neutral') {
          firstCaptureTick ??= ticks;
          lastCaptureTick = ticks;
          captures++;
        }
        owners[i] = zone.owner;
      });
    }
    const result = match.snapshot().result;
    const side = ({ id, team, difficulty, credits, deck }: Commander) => {
      const opening = units.filter(u => u.team === team);
      const choice = team === 'player' ? options.playerDeck : options.enemyDeck;
      const inventory = game.getPlayerInventory(team);
      // Gross purchases include deployment, mounts and queued cards, before any resale refunds.
      const creditsSpent = deck!.units.reduce((total, card, i) =>
        total + (card.quantity - inventory.remainingByCard![i]!) * deploymentCost(card, data.getUnitById), 0);
      return {
        deck: deckId(choice), difficulty: difficulty!,
        openingCost: deploymentBudget[difficulty!] - credits,
        openingCredits: credits, deployed: opening.length,
        mounted: opening.filter(u => u.cardIndex !== undefined && deck?.units[u.cardIndex]?.transportId).length,
        remaining: game.getAllUnits(team).length,
        credits: inventory.credits,
        decisions: {
          ...decisions[team].summary(), ...match.getStrategy(id), creditsSpent,
          vpPerCredit: creditsSpent ? game.getScore()[team] / creditsSpent : 0,
          remainingStock: Object.values(inventory.remainingByUnitType).reduce((n, count) => n + count, 0),
          comeback: result?.winner === team && leaderAtTwoMinutes !== null && leaderAtTwoMinutes !== team,
        },
      };
    };
    return {
      type: 'match_completed' as const, seed: map.seed, size: map.size, biome: map.biome, ticks, seconds: game.getBattleSecondsElapsed(),
      finished: !!result, outcome: result ? result.winner ?? 'draw' : 'budget',
      reason: result?.reason ?? 'tick_limit', score: game.getScore(), firstCaptureTick, captures,
      lastCaptureTick, leaderAtTwoMinutes, relayRecovered, contestedTicks, leadChanges, invalidPositionTicks, player: side(players[0]!), enemy: side(players[1]!),
    };
  } finally {
    game.dispose();
  }
}
