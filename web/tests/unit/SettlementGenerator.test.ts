import { afterEach, expect, it, vi } from 'vitest';
import { SettlementGenerator } from '@shared/maps/generation/SettlementGenerator';

afterEach(() => vi.restoreAllMocks());

it('places village buildings without using ambient Math.random', () => {
  const random = vi.spyOn(Math, 'random');
  const village = new SettlementGenerator(42).generate({ x: 0, z: 0 }, 'village', 'organic');

  expect(village.buildings.length).toBeGreaterThan(0);
  expect(random).not.toHaveBeenCalled();
});
