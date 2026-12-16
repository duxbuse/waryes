import { beforeAll, expect, it } from 'bun:test';
import { STARTER_DECKS } from '@shared/data/starterDecks';
import { validateDeck, validateSavedDeck } from '@shared/data/deckRules';
import * as data from '../game/ServerDataLoader';

beforeAll(data.loadGameData);

const truck = { unitId: 'sdf_transport_truck', veterancy: 0, quantity: 6 };
const airborne = {
  id: 'custom_1', divisionId: 'sdf_101st_airborne', name: 'Night watch',
  units: [{ unitId: 'sdf_stormtrooper', veterancy: 1, quantity: 6, transportId: truck.unitId }],
};
const card = airborne.units[0]!;

it('prices every starter from division slots and preserves valid custom card choices', () => {
  for (const deck of STARTER_DECKS) expect(validateDeck(deck, data).deck).toEqual(deck);
  const groups = [{ name: 'Watch', cards: [0] }];
  expect(validateDeck({ ...airborne, groups, activationPoints: 99, injected: true }, data).deck)
    .toEqual({ ...airborne, groups, activationPoints: 1 });
});

it('uses the division’s options for the same squad and charges a single slot for either mount', () => {
  const lander = { ...card, transportId: 'sdf_grav_lander', quantity: 2 };
  const siege = { ...airborne, divisionId: 'sdf_45th_siege' };
  expect(validateDeck({ ...airborne, units: [lander] }, data).deck?.activationPoints).toBe(1);
  expect(validateDeck({ ...siege, units: [lander] }, data).error).toContain('Invalid transport');
  const ifv = { ...lander, transportId: 'sdf_centurion_apc' };
  expect(validateDeck({ ...siege, units: [ifv] }, data).deck?.units).toEqual([ifv]);
  expect(validateDeck({ ...airborne, units: [ifv] }, data).error).toContain('Invalid transport');
});

it('rejects invalid cards, transport pairs, stock, card counts, activation costs and group indices', () => {
  const division = data.getDivisionById(airborne.divisionId)!;
  expect(validateDeck(airborne, { ...data, getDivisionById: () => ({
    ...division, slotCosts: { ...division.slotCosts, INF: [51] },
  }) }).error).toContain('activation points');
  for (const deck of [
    null, {}, { ...airborne, units: [] }, { ...airborne, units: [null] },
    { ...airborne, units: [{ ...card, veterancy: 3 }] },
    { ...airborne, units: [{ ...card, quantity: 7 }] },
    { ...airborne, units: [{ ...card, unitId: 'vanguard_apc' }] },
    { ...airborne, units: [{ ...card, transportId: 'sdf_scout_carrier' }] },
    { ...airborne, units: Array(5).fill(card) },
    { ...airborne, groups: [{ name: 'Missing', cards: [2] }] },
    { ...airborne, groups: [{ name: 'Duplicates', cards: [0, 0] }] },
  ]) expect(validateDeck(deck, data).error).toBeTruthy();
});

it('requires a compatible mount per squad and forbids standalone transport cards and group orders', () => {
  for (const units of [
    [truck], [card, truck], [{...card, transportId: undefined}], [card, {...truck, quantity: 5}],
    [card, {...truck, quantity: 7}], [{...card, transportId: 'sdf_grav_lander'}, truck],
  ]) expect(validateDeck({ ...airborne, units }, data).error).toBeTruthy();
  expect(validateDeck({ ...airborne, groups: [{name:'Truck', cards:[1]}] }, data).error).toBeTruthy();
  expect(validateDeck(airborne, data).deck?.units).toEqual(airborne.units);
});

it('prices create and import requests by slots even when unit counts exceed fifty', async () => {
  const { createDeckSchema, importDecksSchema } = await import('../validation/schemas');
  const starter = { ...STARTER_DECKS[0]!, activationPoints: 0 };
  expect(createDeckSchema.parse(starter).activationPoints).toBe(STARTER_DECKS[0]!.activationPoints);
  expect(importDecksSchema.parse({ decks: [starter] }).decks[0]!.activationPoints).toBe(STARTER_DECKS[0]!.activationPoints);
  const legacy = { ...airborne, units: [card, truck] };
  expect(createDeckSchema.safeParse(legacy).success).toBe(false);
  expect(importDecksSchema.parse({ decks: [legacy] }).decks[0]).toMatchObject({ units: [card], activationPoints: 1 });
  expect(importDecksSchema.safeParse({ decks: [starter, { ...airborne, units: Array(5).fill(card) }] }).success).toBe(false);
});

it('migrates matched legacy saves and group indices without granting independent or unchosen mounts', () => {
  const saved = { ...airborne, units: [truck, card], groups: [{ name: 'Watch', cards: [1] }] };
  expect(validateSavedDeck(saved, data).deck).toEqual({
    ...airborne, activationPoints: 1, groups: [{ name: 'Watch', cards: [0] }],
  });
  expect(validateSavedDeck({ ...saved, groups: [{ name: 'Truck', cards: [0] }] }, data).error).toBeTruthy();
  expect(validateSavedDeck({ ...airborne, units: [truck, { ...card, transportId: undefined }] }, data).error).toBeTruthy();
  expect(validateSavedDeck({ ...airborne, units: [card, { ...truck, quantity: 5 }] }, data).error).toBeTruthy();
  expect(validateSavedDeck({ ...airborne, units: [card, { ...truck, quantity: 7 }, { ...truck, quantity: -1 }] }, data).error).toBeTruthy();
});

it('mirrors browser trial and headless match results with identical decks and seed', async () => {
  const { runHeadlessMatch } = await import('@shared/simulation/HeadlessMatch');
  const { matchRequest, runMatch } = await import('../headless/match');
  const options = matchRequest.parse({ action: 'run_match', seed: 45, ticks: 600, playerDeck: airborne });
  const trial = runHeadlessMatch(options, data);
  const command = await runMatch(options);
  expect(command).toMatchObject(trial);
});

it('respects category slots even with room in the activation budget', () => {
  const extra = { unitId: 'sdf_hwt_heavy_bolter', veterancy: 0, quantity: 1, transportId: truck.unitId };
  const units = [...Array(4).fill({...card, quantity: 1}), ...Array(3).fill(extra)];
  expect(validateDeck({ ...airborne, units }, data).deck?.activationPoints).toBe(9);
  expect(validateDeck({ ...airborne, units: [...units, extra] }, data).error).toContain('INF');
});
