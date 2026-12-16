import type { DeckData } from '@shared/data/types';
import { DEFAULT_MAP_SIZE, mapSizeLabel } from '@shared/data/mapSizes';
import { matchTickLimit } from '@shared/simulation/MatchRules';
import type { HeadlessMatch, runHeadlessMatch } from '@shared/simulation/HeadlessMatch';
import workerUrl from './deckTrialWorker.ts?worker&url';

/** Mirror the selected matchup on a fixed battlefield so one-card edits can be compared. */
export function addDeckTrial(element: HTMLElement, getDeck: () => DeckData | undefined) {
  const run = element.querySelector<HTMLButtonElement>('#trial-run')!;
  const opponent = element.querySelector<HTMLSelectElement>('#trial-opponent')!;
  const status = element.querySelector<HTMLElement>('#trial-status')!;
  opponent.value = 'starter_vanguard_1st_veteran';
  const active = new Set<Worker>();
  const map = mapSizeLabel(DEFAULT_MAP_SIZE) + ' · Seed 45';
  let previous: { deck: string; opponent: string; scores: string } | undefined;
  function reset(message = '') {
    for (const worker of active) worker.terminate();
    active.clear();
    run.textContent = 'Simulate both sides';
    status.textContent = message;
  }
  opponent.onchange = () => reset();
  run.onclick = () => {
    if (active.size) return reset();
    const deck = getDeck();
    if (!deck) return;
    const id = opponent.value;
    const scores: string[] = [];
    let wins = 0;
    const fail = () => reset('Simulation failed. Try again.');
    run.textContent = 'Cancel simulation';
    status.textContent = map + ' · Playing both sides…';
    try {
      for (const side of [0, 1]) {
        const worker = new Worker(workerUrl, { type: 'module' });
        active.add(worker);
        worker.onerror = fail;
        worker.onmessage = ({ data }: MessageEvent<ReturnType<typeof runHeadlessMatch>>) => {
          if (!active.has(worker)) return;
          if (!data.finished) return fail();
          const { player, enemy } = data.score;
          const ours = side ? enemy : player;
          const theirs = side ? player : enemy;
          if (ours > theirs) wins++;
          scores[side] = ours + '–' + theirs;
          worker.terminate();
          active.delete(worker);
          if (active.size) return;
          const result = scores.join(' · ');
          const last = previous?.deck === deck.id && previous.opponent === id ? '\nPrevious ' + previous.scores : '';
          reset(map + ' · ' + wins + '/2 wins\nYour scores first · ' + result + last);
          previous = { deck: deck.id, opponent: id, scores: result };
        };
        worker.postMessage({
          action: 'run_match', seed: 45, mapSize: DEFAULT_MAP_SIZE, ticks: matchTickLimit(DEFAULT_MAP_SIZE), difficulty: 'Medium',
          playerDeck: side ? id : deck, enemyDeck: side ? deck : id,
        } satisfies HeadlessMatch);
      }
    } catch { fail(); }
  };
  return reset;
}
