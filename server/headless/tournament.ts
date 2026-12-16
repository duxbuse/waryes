import { matchTickLimit } from '@shared/simulation/MatchRules';
import { availableParallelism } from 'node:os';
import { Worker } from 'node:worker_threads';
import { z } from 'zod';
import { STARTER_DECKS } from '@shared/data/starterDecks';
import { deckChoice, deckId, deckRevision, mapSize, matchRequest, positive, request, seed, type Match, type Report } from './match';

const starters = STARTER_DECKS.map(deck => deck.id);
const unique = (items: unknown[]) => new Set(items).size === items.length;
export const tournamentRequest = request.extend({
  action: z.literal('tournament'), mapSize, workers: positive.default(4), resume: z.string().min(1).optional(),
  seeds: z.array(seed).min(1).refine(unique, 'Duplicate seeds'),
  decks: z.array(deckChoice)
    .min(2).refine(decks => unique(decks.map(deckId)), 'Duplicate decks').default(starters),
});
type Tournament = z.infer<typeof tournamentRequest>;
type Result = Pick<Report, 'seed' | 'size' | 'finished' | 'outcome' | 'invalidPositionTicks'> & {
  [side in 'player' | 'enemy']: Pick<Report['player'], 'deck' | 'difficulty'> & { revision?: string };
};

export function schedule({ seeds, decks, mapSize }: Tournament) {
  const matches: Match[] = [];
  const ticks = matchTickLimit(mapSize);
  for (const seed of seeds) for (const playerDeck of decks) for (const enemyDeck of decks) {
    if (playerDeck !== enemyDeck) {
      matches.push(matchRequest.parse({ action: 'run_match', seed, mapSize, ticks, playerDeck, enemyDeck }));
    }
  }
  return matches;
}

function key(seed: number, size: string, player: string, enemy: string) {
  return JSON.stringify([seed, size, player, enemy]);
}

export class Standings {
  private readonly pending = new Map<string, number>();
  private readonly results: Result[] = [];
  private readonly totals = new Map<string, { wins: number; played: number }>();

  constructor(private readonly matches: Match[]) {
    matches.forEach((m, i) => {
      this.pending.set(key(m.seed, m.mapSize, deckId(m.playerDeck), deckId(m.enemyDeck)), i);
      this.totals.set(deckId(m.playerDeck), { wins: 0, played: 0 });
      this.totals.set(deckId(m.enemyDeck), { wins: 0, played: 0 });
    });
  }

  add(report: Result) {
    const { player, enemy, outcome } = report;
    const id = key(report.seed, report.size, player.deck, enemy.deck);
    const index = this.pending.get(id);
    if (report.finished !== true || !['player', 'enemy', 'draw'].includes(outcome) || report.invalidPositionTicks !== 0)
      throw new Error('Unfinished or invalid match ' + id);
    if (player.difficulty !== 'Medium' || enemy.difficulty !== 'Medium' || index === undefined)
      throw new Error('Unexpected or duplicate match ' + id);
    const expected = this.matches[index]!;
    if (player.revision !== deckRevision(expected.playerDeck) || enemy.revision !== deckRevision(expected.enemyDeck))
      throw new Error('Custom deck changed since the saved match ' + id);
    this.pending.delete(id);
    this.results[index] = report;
    for (const side of ['player', 'enemy'] as const) {
      const total = this.totals.get(report[side].deck)!;
      total.played++;
      if (outcome === side) total.wins++;
    }
  }

  remaining() {
    return [...this.pending.values()].map(index => this.matches[index]!);
  }

  summary() {
    if (this.pending.size) throw new Error(`Missing ${this.pending.size} matches`);
    return [...this.totals].map(([deck, { wins, played }]) => ({
      deck, wins, played, winRate: Number((100 * wins / played).toFixed(1)), belowFloor: wins * 100 < played * 33,
    }));
  }

  async play(workers: number, emit: (message: object) => void) {
    // Stream in schedule order even when threads finish out of order.
    let next = 0;
    const flush = () => {
      while (this.results[next]) emit({ ...this.results[next++], type: 'match_completed' });
    };
    flush();
    const pending = this.remaining();
    const count = Math.min(workers, pending.length, availableParallelism());
    const threads = new Set<number>();
    const pool = Array.from({ length: count }, (_, i) =>
      new Worker(new URL('./worker.ts', import.meta.url), { workerData: pending.filter((_, j) => j % count === i) }));
    try {
      await Promise.all(pool.map(worker => new Promise<void>((resolve, reject) => {
        worker.on('message', (report: Report) => {
          threads.add(worker.threadId);
          try { this.add(report); flush(); } catch (error) { reject(error); }
        });
        worker.on('error', reject);
        worker.on('exit', code => code === 0 ? resolve() : reject(new Error('Worker exited with code ' + code)));
      })));
    } finally {
      for (const worker of pool) void worker.terminate();
    }
    return {
      type: 'tournament_completed', matches: this.matches.length, workers: threads.size,
      resumed: this.matches.length - pending.length, standings: this.summary(),
    };
  }
}

export async function runTournament(input: Tournament, emit: (message: object) => void) {
  const table = new Standings(schedule(input));
  if (input.resume) {
    try {
      for (const line of (await Bun.file(input.resume).text()).split('\n')) {
        if (!line.trim()) continue;
        const row = JSON.parse(line);
        if (row.type === 'tournament_completed' || row.type === 'session_ended') continue;
        if (row.type !== undefined && row.type !== 'match_completed') throw new Error('Expected match results');
        table.add(row);
      }
    } catch (error) {
      return { type: 'action_rejected', message: 'Cannot resume tournament. ' + String(error) };
    }
  }
  return table.play(input.workers, emit);
}
