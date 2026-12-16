import { expect, it } from 'vitest';
import { planWave, waveETA } from '@shared/ai/PlayerAI';
import { getUnitById, getWeaponById } from '@shared/data/gameData';
import { STARTER_DECKS } from '@shared/data/starterDecks';

it('counts the mounted speed and each queue slot when only the first delivery can arrive in time', () => {
  const deck = { ...STARTER_DECKS[0]!, units: [
    { unitId: 'sdf_trooper_mech', quantity: 2, veterancy: 0, transportId: 'sdf_centurion_apc' },
  ] };
  expect(waveETA(deck, 55, getUnitById, { size: 'xl' })(7000)).toBe(103);
  expect(waveETA(deck, 54, getUnitById, { size: 'xl' })(7000)).toBe(Infinity);
  const wave = planWave(200, { sdf_trooper_mech: 2 }, getUnitById, [], deck.divisionId, false, deck,
    { distance: 7000, secondsLeft: 105, size: 'xl' });
  expect(wave).toEqual([{ id: 'sdf_trooper_mech', cardIndex: 0 }]);
  const limited = { distance: 7000, secondsLeft: 500, size: 'xl' as const, limit: 1 };
  expect(planWave(200, { sdf_trooper_mech: 2 }, getUnitById, [], deck.divisionId, false, deck, limited)).toEqual(wave);
});

it('fills the requested role first when distant support can still contribute', () => {
  const context = { distance: 14_000, secondsLeft: 30, needs: ['ART'] as const,
    getRange: (id: string) => getWeaponById(id)?.range };
  const stock = { sdf_scout_walker: 2, sdf_tremor_cannon: 1 };
  const order = { id: 'sdf_tremor_cannon' };
  expect(planWave(100, stock, getUnitById, [], 'sdf_45th_siege', false, undefined, context)).toEqual([order]);
  expect(planWave(100, stock, getUnitById, [], 'sdf_45th_siege', false, undefined,
    { ...context, distance: 500 })).toEqual([order]);
});

it('saves for two missing roles together only if both can arrive after the next payout', () => {
  const wave = (credits: number, secondsLeft: number, canSave: boolean) => planWave(credits,
    { sdf_scout_walker: 1, sdf_bastion_mbt_hunter: 1 }, getUnitById, [], 'sdf_212th_heavy_armor', canSave,
    undefined, { distance: 6500, secondsLeft, needs: ['REC', 'TNK'] });
  const first = { id: 'sdf_scout_walker' };
  expect(wave(120, 300, true)).toEqual([]);
  expect(wave(320, 240, true)).toEqual([first, { id: 'sdf_bastion_mbt_hunter' }]);
  expect(wave(120, 150, true)).toEqual([first]);
  expect(wave(120, 300, false)).toEqual([first]);
});
