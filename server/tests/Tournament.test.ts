import { describe, expect, it } from 'bun:test';
import { STARTER_DECKS } from '@shared/data/starterDecks';
import { deckId } from '../headless/match';
import { schedule, Standings, tournamentRequest } from '../headless/tournament';

const settings = tournamentRequest.parse({ action: 'tournament', seeds: [42, 43, 44], mapSize: 'medium' });
const matches = schedule(settings);
const duel = matches.filter(m => m.playerDeck === matches[0]!.playerDeck && m.enemyDeck === matches[0]!.enemyDeck);
function result(i: number, outcome: string) {
  const m = duel[i]!;
  return {
    seed: m.seed, size: m.mapSize, finished: outcome !== 'budget', outcome, invalidPositionTicks: 0,
    player: { deck: deckId(m.playerDeck), difficulty: m.difficulty }, enemy: { deck: deckId(m.enemyDeck), difficulty: m.difficulty },
  };
}

describe('starter deck tournament', () => {
  it('budgets regulation and overtime on the default map', () => {
    const job = tournamentRequest.parse({ action: 'tournament', seeds: [45] });
    expect(schedule(job)[0]).toMatchObject({ mapSize: 'xl', ticks: 361800 });
  });
  it('pairs every distinct starter on both sides of each specified map', () => {
    const expected = new Set<string>();
    for (const seed of settings.seeds) {
      for (const a of STARTER_DECKS) for (const b of STARTER_DECKS) {
        if (a.id !== b.id) expected.add([seed, a.id, b.id].join('/'));
      }
    }
    expect(matches.length).toBe(expected.size);
    for (const match of matches) {
      expect(match).toMatchObject({ action: 'run_match', mapSize: 'medium', difficulty: 'Medium', ticks: 37800 });
      expect(expected.delete([match.seed, match.playerDeck, match.enemyDeck].join('/'))).toBe(true);
    }
  });

  it('counts draws against both win rates and flags only decks below 33 percent', () => {
    const standings = new Standings(duel);
    standings.add(result(0, 'enemy'));
    standings.add(result(1, 'draw'));
    standings.add(result(2, 'draw'));
    expect(standings.summary()).toEqual([
      { deck: deckId(duel[0]!.playerDeck), wins: 0, played: 3, winRate: 0, belowFloor: true },
      { deck: deckId(duel[0]!.enemyDeck), wins: 1, played: 3, winRate: 33.3, belowFloor: false },
    ]);
  });

  it('resumes only matching, valid results and refuses partial standings', () => {
    const standings = new Standings(duel);
    const report = result(0, 'player');
    expect(() => standings.add(result(0, 'budget'))).toThrow();
    expect(() => standings.add({ ...report, seed: 1000 })).toThrow();
    expect(() => standings.add({ ...report, invalidPositionTicks: 1 })).toThrow();
    expect(() => standings.add({ ...report, player: { ...report.player, difficulty: 'Easy' } })).toThrow();
    standings.add(report);
    expect(() => standings.add(report)).toThrow();
    expect(standings.remaining()).toEqual(duel.slice(1));
    expect(() => standings.summary()).toThrow();
  });
});
