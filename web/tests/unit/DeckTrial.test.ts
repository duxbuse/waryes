import { afterEach, expect, it, vi } from 'vitest';
import { createArmouryScreen } from '../../src/screens/ArmouryScreen';
import type { HeadlessMatch } from '@shared/simulation/HeadlessMatch';
import { DEFAULT_MAP_SIZE, mapSizeLabel } from '@shared/data/mapSizes';
import { matchTickLimit } from '@shared/simulation/MatchRules';

afterEach(() => vi.unstubAllGlobals());

it('runs both spawn positions against the chosen opponent, reports from our side and stops on exit', () => {
  const workers: Trial[] = [];
  class Trial {
    constructor() { workers.push(this); }
    postMessage = vi.fn<(request: HeadlessMatch) => void>();
    terminate = vi.fn();
    onmessage!: (event: { data: unknown }) => void;
  }
  vi.stubGlobal('Worker', Trial);
  const screen = createArmouryScreen({ onSaveDeck() {}, onBack() {} });
  screen.onEnter?.();
  const button = screen.element.querySelector<HTMLButtonElement>('#trial-run')!;
  const status = screen.element.querySelector('#trial-status')!;
  expect(button.disabled).toBe(true);
  screen.element.querySelector<HTMLButtonElement>('#db-starter-btn')!.click();
  const opponent = screen.element.querySelector<HTMLSelectElement>('#trial-opponent')!;
  opponent.value = 'starter_sdf_212th_heavy_armor';
  opponent.dispatchEvent(new Event('change'));
  button.click();
  expect(workers).toHaveLength(2);
  const [a,b] = workers.map(worker => worker.postMessage.mock.calls[0]![0]);
  expect(a).toMatchObject({ action: 'run_match', enemyDeck: opponent.value, seed: 45, mapSize: DEFAULT_MAP_SIZE, difficulty: 'Medium' });
  expect(a!.ticks).toBe(matchTickLimit(DEFAULT_MAP_SIZE));
  expect(b).toEqual({ ...a, playerDeck: opponent.value, enemyDeck: a!.playerDeck });
  workers[1]!.onmessage({ data: { finished: true, score: { player: 13, enemy: 19 } } });
  workers[0]!.onmessage({ data: { finished: true, score: { player: 9, enemy: 10 } } });
  expect(status.textContent).toContain('9–10');
  expect(status.textContent).toContain(mapSizeLabel(DEFAULT_MAP_SIZE));
  expect(status.textContent).toContain('19–13');
  expect(status.textContent).toContain('1/2');
  button.click();
  screen.onExit?.();
  expect(workers).toHaveLength(4);
  expect(workers.every(w => w.terminate.mock.calls.length > 0)).toBe(true);
});
