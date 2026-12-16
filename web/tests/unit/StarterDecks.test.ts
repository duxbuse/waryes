import { describe, expect, it } from 'vitest';
import { DIVISIONS, UNITS, getDivisionById, getUnitById } from '@shared/data/gameData';
import { cardStock, deploymentCost, requiresTransport, transportOptions } from '@shared/data/deckRules';
import { createQuickStartDeck, getStarterDeckByDivision, getStarterOpening, STARTER_DECKS } from '@shared/data/starterDecks';
import { GAME_CONSTANTS, getVisionRadiusForOptics, STEALTH_PENALTY, VISION_RADIUS, type UnitCategory } from '@shared/data/types';

describe('starter decks', () => {
  it.each(STARTER_DECKS)('$name offers an opening and two distinct follow-ups affordable from one payout', deck => {
    expect(deck.description?.length).toBeGreaterThan(0);
    expect(deck.groups).toHaveLength(3);
    const [opening, ...waves] = deck.groups!;
    expect(getStarterOpening(deck)).toEqual(opening!.cards);
    expect(getStarterOpening({ ...deck, id: 'my-copy' })).toBeUndefined();
    expect(new Set(waves.map(g => [...g.cards].sort().join())).size).toBe(2);
    for (const wave of waves) {
      expect(wave.cards.length).toBeGreaterThanOrEqual(2);
      const cards = wave.cards.map(i => deck.units[i]!);
      expect(cards.every(card => card.quantity > 1)).toBe(true);
      expect(cards.reduce((sum, card) => sum + deploymentCost(card, getUnitById), 0))
        .toBeLessThanOrEqual(GAME_CONSTANTS.INCOME_PER_WAVE);
    }
  });

  it('keeps the division’s signature units in its opening group', () => {
    const cores = {
      sdf_7th_mechanized: ['sdf_trooper_mech', 'sdf_engineer_mech'],
      sdf_212th_heavy_armor: ['sdf_behemoth', 'sdf_bastion_mbt_hunter'],
      sdf_45th_siege: ['sdf_sniper_team', 'sdf_tremor_cannon', 'sdf_barrage_launcher'],
      sdf_101st_airborne: ['sdf_stormtrooper_airborne', 'sdf_trooper_airborne', 'sdf_falcon_gunship_rotary'],
      vanguard_1st_veteran: ['vanguard_fortress_tank', 'vanguard_infantry_mech'],
      vanguard_2nd_battle: ['vanguard_infantry', 'vanguard_infantry_ion', 'vanguard_recon_bike'],
      vanguard_8th_assault: ['vanguard_jetpack_squad', 'vanguard_jetpack_assault', 'vanguard_exo_armor_shock'],
      vanguard_10th_scout: ['vanguard_infantry_recon', 'vanguard_recon', 'vanguard_recon_sniper'],
    };
    for (const [division, ids] of Object.entries(cores)) {
      const deck = getStarterDeckByDivision(division)!;
      expect(getStarterOpening(deck)?.map(i => deck.units[i]!.unitId), division).toEqual(expect.arrayContaining(ids));
    }
    expect(getStarterOpening(createQuickStartDeck())).toEqual(getStarterOpening(STARTER_DECKS[0]!));
  });

  it.each(STARTER_DECKS)('$name reserves a compatible vehicle for every squad', deck => {
    const division = getDivisionById(deck.divisionId)!;
    for (const card of deck.units) {
      const unit = getUnitById(card.unitId)!;
      expect(unit.transportCapacity, unit.id).toBe(0);
      if (requiresTransport(unit)) expect(transportOptions(division, unit.id)).toContain(card.transportId);
      else expect(card.transportId).toBeUndefined();
    }
  });

  it('trades early reach for the largest pool of replacement squads and armed carriers', () => {
    const reserves = STARTER_DECKS.map(deck => {
      const roster = deck.units;
      return {
        division: deck.divisionId,
        squads: roster.reduce((n, c) => n + (c.transportId ? c.quantity : 0), 0),
        forward: roster.reduce((n, c) => n + (getUnitById(c.unitId)!.forwardDeploy ? c.quantity : 0), 0),
        armed: roster.reduce((n, c) => n + (c.transportId && getUnitById(c.transportId)!.weapons.length ? c.quantity : 0), 0),
      };
    });
    const mech = reserves.find(r => r.division === 'sdf_7th_mechanized')!;
    const scout = reserves.find(r => r.division === 'vanguard_10th_scout')!;
    for (const other of reserves.filter(r => r !== mech)) {
      expect(mech.squads).toBeGreaterThan(other.squads);
      expect(mech.armed).toBeGreaterThan(other.armed);
    }
    expect(mech.squads).toBeGreaterThanOrEqual(scout.squads * 2);
    expect(scout.forward).toBeGreaterThan(mech.forward);
    expect(getStarterDeckByDivision(scout.division)!.units.some(c => c.veterancy && getUnitById(c.unitId)!.forwardDeploy)).toBe(true);
  });

  it('lets mechanised infantry keep pace with their tanks while motorised squads stay faster and lighter', () => {
    const carrier = (division: string) => {
      const deck = getStarterDeckByDivision(division)!;
      const card = deck.units.find(c => c.transportId && getUnitById(c.unitId)!.category === 'INF')!;
      return getUnitById(card.transportId!)!;
    };
    const tracked = carrier('sdf_7th_mechanized');
    const wheeled = carrier('vanguard_2nd_battle');
    expect(tracked.speed.road).toBeGreaterThanOrEqual(getUnitById('sdf_bastion_mbt')!.speed.road);
    expect(wheeled.speed.road).toBeGreaterThan(tracked.speed.road);
    expect(wheeled.armor.front).toBeLessThan(tracked.armor.front);
    expect(tracked.armor.front).toBeLessThan(getUnitById('sdf_bastion_mbt')!.armor.front);
    expect(wheeled.weapons.length).toBeGreaterThan(0);
    expect(wheeled.weapons.length).toBeLessThan(tracked.weapons.length);
  });

  it('gives Siege the deepest mobile artillery reserve for the default 100 km battlefield', () => {
    const batteries = STARTER_DECKS.map(deck => {
      const support = deck.units.filter(card => getUnitById(card.unitId)!.category === 'ART');
      const mobile = support.filter(card => getUnitById(card.transportId ?? card.unitId)!.speed.road >= 50);
      return { id: deck.divisionId, mobile: mobile.length, total: support.length };
    });
    const siege = batteries.find(d => d.id === 'sdf_45th_siege')!;
    expect(siege.mobile).toBe(siege.total);
    expect(batteries.filter(d => d !== siege).every(d => d.mobile < siege.mobile)).toBe(true);
  });

  it('prices armed wheels at or below the refundable truck and reserves the premium for tracked mounts', () => {
    const cost = (id: string) => getUnitById(id)!.cost;
    const truck = cost('sdf_transport_truck');
    expect(truck).toBe(20);
    for (const id of ['sdf_wheeled_apc_mk1', 'vanguard_apc_mk1', 'vanguard_storm_transport', 'vanguard_supply_transport'])
      expect(cost(id), id).toBe(15);
    for (const id of ['sdf_wheeled_apc_mk2', 'sdf_wheeled_apc_mk3', 'vanguard_apc', 'vanguard_apc_mk3'])
      expect(cost(id), id).toBeLessThanOrEqual(truck);
    expect(['sdf_centurion_mk1', 'sdf_centurion_apc', 'sdf_centurion_mk3'].map(cost)).toEqual([30, 35, 40]);
    expect(['vanguard_heavy_ifv_mk1', 'vanguard_heavy_ifv_mk2', 'vanguard_heavy_ifv_mk3'].map(cost)).toEqual([30, 35, 40]);
  });

  it('gives every unit valid optics and stealth, including independent vehicles and mounts', () => {
    expect(getVisionRadiusForOptics('Normal')).toBe(1500);
    for (const unit of UNITS) {
      expect(VISION_RADIUS[unit.optics], unit.id).toBeGreaterThanOrEqual(1200);
      expect(STEALTH_PENALTY[unit.stealth], unit.id).toBeGreaterThanOrEqual(0);
    }
  });

  it('keeps both airborne squads forward deployable and gives scout rides better optics than ordinary trucks', () => {
    expect(getUnitById('sdf_trooper_airborne')!.forwardDeploy).toBeGreaterThan(0);
    expect(getUnitById('sdf_stormtrooper_airborne')!.forwardDeploy).toBeGreaterThan(0);
    expect(getUnitById('vanguard_scout_skimmer')!.optics).toBe('Good');
  });

  it('gives every division distinct cards, valid pairings and access to its full roster', () => {
    const idsFor = (division: typeof DIVISIONS[number]) => new Set(
      division.roster.flatMap(r => [r.unitId, ...r.transportOptions ?? []]));
    const all = DIVISIONS.flatMap(d => [...idsFor(d)]);
    expect(new Set(all)).toEqual(new Set(UNITS.map(u => u.id)));
    for (const division of DIVISIONS) {
      const ids = new Set(division.roster.map(r => r.unitId));
      expect(ids.size, division.id).toBe(division.roster.length);
      expect([...idsFor(division)].filter(id => all.indexOf(id) === all.lastIndexOf(id)).length, division.id).toBeGreaterThanOrEqual(2);
      for (const entry of division.roster) {
        const unit = getUnitById(entry.unitId)!;
        if (requiresTransport(unit)) expect(entry.transportOptions?.length, entry.unitId).toBeGreaterThan(0);
        expect(unit.transportCapacity, unit.id).toBe(0);
        for (const id of entry.transportOptions ?? []) {
          expect(ids.has(id), entry.unitId).toBe(false);
          expect(getUnitById(id)!.transportCapacity, id).toBeGreaterThan(0);
          expect(getUnitById(id)!.speed.road, entry.unitId).toBeGreaterThan(unit.speed.road);
        }
      }
    }
  });

  it('provides one distinct starter for every division and reuses the first for Quick Start', () => {
    expect(STARTER_DECKS.map(deck => deck.divisionId).sort()).toEqual(DIVISIONS.map(d => d.id).sort());
    expect(new Set(STARTER_DECKS.map(deck => deck.id)).size).toBe(STARTER_DECKS.length);
    expect(createQuickStartDeck().units).toEqual(STARTER_DECKS[0]!.units);
  });

  it.each(STARTER_DECKS)('$name respects roster stock, category slots and activation points', deck => {
    const division = getDivisionById(deck.divisionId)!;
    const cards = new Map<string, number>();
    const slots = new Map<UnitCategory, number>();
    expect(deck.units.length).toBeGreaterThan(0);
    for (const card of deck.units) {
      const unit = getUnitById(card.unitId);
      const entry = division.roster.find(row => row.unitId === card.unitId);
      expect(unit, card.unitId).toBeDefined();
      expect(entry, card.unitId).toBeDefined();
      expect(card.quantity, card.unitId).toBeGreaterThan(0);
      const stock = cardStock(entry!, card.veterancy);
      expect(card.quantity, card.unitId).toBe(stock);
      const copies = (cards.get(card.unitId) ?? 0) + 1;
      expect(copies, card.unitId).toBeLessThanOrEqual(entry!.maxCards);
      cards.set(card.unitId, copies);
      const category = unit!.category;
      slots.set(category, (slots.get(category) ?? 0) + 1);
    }

    let points = 0;
    for (const [category, count] of slots) {
      const costs = division.slotCosts[category] ?? [];
      expect(count, category).toBeLessThanOrEqual(costs.length);
      points += costs.slice(0, count).reduce((sum, cost) => sum + cost, 0);
    }
    expect(deck.activationPoints).toBe(points);
    expect(points).toBeLessThanOrEqual(GAME_CONSTANTS.MAX_ACTIVATION_POINTS);
  });
});
