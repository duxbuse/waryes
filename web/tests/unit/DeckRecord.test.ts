import { it, expect } from 'vitest';
import { recordDeckResult } from '../../src/game/DeckRecord';

it('keeps independent local results by deck and survives a corrupt saved record', () => {
  const key = 'stellarSiege_stats_alpha';
  localStorage.setItem(key, 'bad data');
  recordDeckResult('alpha', 'player');
  recordDeckResult('alpha', 'enemy');
  recordDeckResult('alpha', null);
  recordDeckResult('beta', 'enemy');
  expect(JSON.parse(localStorage.getItem(key)!)).toEqual({ wins: 1, losses: 1, draws: 1 });
});
