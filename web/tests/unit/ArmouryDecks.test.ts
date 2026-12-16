import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { getStarterDeckByDivision } from '@shared/data/starterDecks';
import { getDivisionById, getUnitById } from '@shared/data/gameData';
import { getVisionRadiusForOptics } from '@shared/data/types';
import { createArmouryScreen } from '../../src/screens/ArmouryScreen';

vi.mock('../../src/core/UINotifications', () => ({ showNotification: vi.fn() }));

describe('Conquest deck authoring', () => {
  const starter = getStarterDeckByDivision('sdf_101st_airborne')!;
  const save = vi.fn(), testDeck = vi.fn();
  let screen: ReturnType<typeof createArmouryScreen>;
  const get = <T extends HTMLElement = HTMLElement>(s: string) => screen.element.querySelector<T>(s)!;
  const click = (s: string) => get(s).click();
  function choose(s: string, value: string) {
    const el = get<HTMLInputElement>(s);
    el.value = value;
    el.dispatchEvent(new Event(el.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }));
  }
  function fillSlots(category: string) {
    const tab = get('[data-category="' + category + '"]');
    tab.click();
    const [used, slots] = tab.dataset.slots!.split('/').map(Number);
    for (let i = used!; i < slots!; i++) {
      const card = get('.unit-card:not([data-unavailable])');
      if (!card) break;
      card.click();
      if (!get('#transport-popup').classList.contains('hidden'))
        click(get('#close-transport-popup').hidden ? '.transport-option' : '#close-transport-popup');
    }
  }
  beforeEach(() => {
    localStorage.clear();
    vi.clearAllMocks();
    screen = createArmouryScreen({ onSaveDeck: save, onTestDeck: testDeck, onBack: vi.fn() });
    screen.onEnter?.();
    choose('#division-select', 'sdf_101st_airborne');
  });
  afterEach(() => screen.onExit?.());

  it('previews the division starter before cloning and leaves the plan editable', () => {
    const plan = get<HTMLTextAreaElement>('textarea#deck-description');
    expect(get('#deck-strip-units').textContent).toContain(starter.name);
    expect(get('#deck-strip-units').textContent).toContain(starter.description);
    expect(plan.value).toBe('');
    click('#db-starter-btn');
    expect(plan.value).toBe(starter.description);
    for (const group of starter.groups!) expect(get('#deck-groups').textContent).toContain(group.name);
    choose('#division-select', 'sdf_45th_siege');
    expect(get('#deck-strip-units').textContent).toContain('45th Siege');
    expect(get<HTMLInputElement>('#deck-name').value).toBe('New Deck');
    expect(plan.value).toBe('');
  });

  it('requires an explicit mount choice before saving an older draft with unpaired infantry', () => {
    const legacy = {
      id:'legacy', name:'Old guard', divisionId:'sdf_101st_airborne', activationPoints:2,
      units: [
        {unitId:'sdf_transport_truck', veterancy:0, quantity:8},
        {unitId:'sdf_stormtrooper', veterancy:1, quantity:6},
      ],
      groups: [{name:'Opening', cards:[0,1]}],
    };
    localStorage.setItem('stellarSiege_decks', JSON.stringify([legacy]));
    click('#db-load-btn');
    click('[data-deck-id="legacy"]');
    expect(get('#deck-strip-units').textContent).toContain('Choose transport');
    expect(get<HTMLButtonElement>('#db-save-btn').disabled).toBe(true);
    expect(get('#deck-groups').textContent).not.toContain('Infinity');
    expect(JSON.parse(localStorage.getItem('stellarSiege_decks')!)).toEqual([legacy]);
    click('[data-edit-card="0"]');
    click('[data-transport-id="sdf_transport_truck"]');
    click('#db-save-btn');
    expect(save.mock.calls[0]![0]).toMatchObject({
      id:'legacy',
      units: [
        {unitId:'sdf_stormtrooper', transportId:'sdf_transport_truck', quantity:6},
      ],
      groups:[{name:'Opening', cards:[0]}],
    });
  });

  it('offers the three stock tiers and enforces the actual card cap', () => {
    const entry = '.unit-card[data-unit-id="sdf_stormtrooper"]';
    click(entry);
    const rank = get<HTMLSelectElement>('#card-rank');
    expect(Array.from(rank.options, o => o.text)).toEqual(['Trained · 8 units', 'Veteran · 6 units', 'Elite · 4 units']);
    choose('#card-rank', '2');
    click('[data-transport-id="sdf_grav_lander"]');
    for (let i=0;i<3;i++) {
      click(entry);
      click('[data-transport-id="sdf_grav_lander"]');
    }
    expect(get(entry).dataset.unavailable).toBe('true');
    click('#db-save-btn');
    const deck = save.mock.calls[0]![0];
    expect(deck.units).toHaveLength(4);
    expect(deck.units.every((card: {transportId:string}) => card.transportId === 'sdf_grav_lander')).toBe(true);
    expect(deck.units[0]).toMatchObject({veterancy:2,quantity:4});
    expect(deck.units[1]).toMatchObject({veterancy:0,quantity:8});
  });

  it('keeps an oversized old roster open for repairs without allowing it into play', () => {
    const old = {...starter, id:'over', units:starter.units.map(({transportId, ...card}) => card)};
    old.units.unshift({...old.units[1]!});
    localStorage.setItem('stellarSiege_decks', JSON.stringify([old]));
    click('#db-load-btn');
    click('[data-deck-id="over"]');
    expect(get('#load-popup').classList.contains('hidden')).toBe(true);
    expect(get('#deck-warning').textContent).not.toBe('');
    expect(get<HTMLButtonElement>('#db-test-btn').disabled).toBe(true);
    expect(get<HTMLButtonElement>('#db-save-btn').disabled).toBe(true);
    expect(screen.element.querySelector('[data-edit-card="0"]')).not.toBeNull();
  });

  it('clones a starter, edits an individual card and tests the saved deck under a stable ID', () => {
    const i = starter.units.findIndex(u => u.transportId === 'sdf_grav_lander');
    const original = { ...starter.units[i]! };
    const stock = getDivisionById(starter.divisionId)!.roster.find(r => r.unitId === original.unitId)!.availability;
    const rank = original.veterancy === 1 ? 0 : 1;
    click('#db-starter-btn');
    click('[data-edit-card="' + i + '"]');
    choose('#card-rank', String(rank));
    click('[data-transport-id="sdf_grav_lander"]');
    click('#db-save-btn');
    const deck = save.mock.calls[0]![0];
    expect(deck.id).not.toBe(starter.id);
    expect(starter.units[i]).toEqual(original);
    expect(deck.units[i]).toEqual({ ...original, veterancy: rank, quantity: rank ? stock.veteran : stock.trained });
    choose('#deck-name', 'Forlorn');
    click('#db-save-btn');
    expect(JSON.parse(localStorage.getItem('stellarSiege_decks')!)).toMatchObject([{ id: deck.id, name: 'Forlorn' }]);
    click('#db-test-btn');
    expect(testDeck).toHaveBeenCalledWith(save.mock.calls[1]![0]);
  });

  it('prevents invalid saves and tests for a deck above 50 activation points', () => {
    click('#db-starter-btn');
    for (const category of ['HEL', 'REC', 'AIR', 'INF', 'ART', 'AA', 'TNK', 'LOG']) {
      fillSlots(category);
      if (Number(get('#ap-used').textContent) > 50) break;
    }
    expect(Number(get('#ap-used').textContent)).toBeGreaterThan(50);
    click('#db-save-btn');
    click('#db-test-btn');
    expect(save).not.toHaveBeenCalled();
    expect(testDeck).not.toHaveBeenCalled();
    expect(get('#deck-warning').textContent).toContain('50');
  });

  it('retains the intended group after card removal and shares it as a fresh editable copy', () => {
    click('#db-starter-btn');
    choose('#deck-name', 'Légion ☉');
    choose('#deck-description', 'Keep a reserve');
    click('#db-groups-btn');
    choose('#group-name', 'Vespers');
    click('[data-group-card="1"]');
    click('[data-group-card="2"]');
    click('#save-group');
    click('[data-remove-index="0"]');
    click('#db-save-btn');
    const original = save.mock.calls[0]![0];
    expect(original.description).toBe('Keep a reserve');
    expect(original.groups.at(-1)).toEqual({name: 'Vespers', cards: [0, 1]});
    click('#db-share-btn');
    const code = get<HTMLTextAreaElement>('#deck-code').value;
    click('#close-code');
    click('#db-load-btn');
    choose('#import-code', code);
    click('#db-import-btn');
    click('#db-save-btn');
    const imported = save.mock.calls[1]![0];
    expect(imported.id).not.toBe(original.id);
    expect(imported).toEqual({ ...original, id: imported.id });
  });

  it('compares the spotting limits of a squad and its vehicle before purchase', () => {
    const squad = get('.unit-card[data-unit-id="sdf_stormtrooper"]');
    squad.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
    expect(get('#stats-content').textContent).toContain('up to ' + getVisionRadiusForOptics('Good', 'xl') + ' m');
    expect(get('#stats-content').textContent).toContain('Stealth and cover');
    squad.click();
    const truck = get('[data-transport-id="sdf_transport_truck"]');
    expect(truck.textContent).toContain('up to ' + getVisionRadiusForOptics('Poor', 'xl') + ' m');
    expect(truck.textContent).toContain('Stealth');
  });

  it('keeps forward deployment tied to the squad across all mounts and counts each squad once', () => {
    choose('#faction-select', 'vanguard');
    choose('#division-select', 'vanguard_10th_scout');
    const skimmer = '[data-transport-id="vanguard_scout_skimmer"]';
    click('.unit-card[data-unit-id="vanguard_jetpack_squad"]');
    expect(get('#card-transport-heading').textContent).not.toContain('Forward');
    click(skimmer);
    expect(get('#deck-analysis').textContent).toContain('0 forward');
    click('[data-category="REC"]');
    click('.unit-card[data-unit-id="vanguard_recon"]');
    expect(get('#card-transport-heading').textContent).toContain('Forward +2 km with any transport');
    click(skimmer);
    expect(get('#deck-analysis').textContent).toContain('4 forward');
    const sniper = get('.unit-card[data-unit-id="vanguard_recon_sniper"]');
    expect(sniper.textContent).toContain('Forward +3 km');
    sniper.click();
    expect(get('#card-transport-heading').textContent).toContain('Forward +3 km with any transport');
    click('[data-transport-id="vanguard_apc"]');
    expect(get('#deck-analysis').textContent).toContain('8 forward');
    expect(get('#deck-analysis').textContent).toContain('4 at +2 km · 4 at +3 km');
  });

  it('shows each mount price, the squad total and which vehicles can be sold', () => {
    click('.unit-card[data-unit-id="sdf_stormtrooper"]');
    const squadCost = getUnitById('sdf_stormtrooper')!.cost;
    for (const [id, policy] of [
      ['sdf_transport_truck', 'Sell empty for a full refund on return'],
      ['sdf_grav_lander', 'Armed · Cannot sell'],
    ] as const) {
      const cost = getUnitById(id)!.cost;
      const option = get('[data-transport-id="' + id + '"]');
      expect(option.textContent).toContain(cost + ' cr · ' + policy);
      expect(option.textContent).toContain((cost + squadCost) + ' cr combined');
    }
  });

  it('requires a mount even when there is one choice and changes the choices with the division', () => {
    const choices = () => Array.from(screen.element.querySelectorAll<HTMLElement>('[data-transport-id]'), el => el.dataset.transportId);
    expect(get('.unit-card[data-unit-id="sdf_stormtrooper_airborne"]').textContent).toContain('1 transport');
    expect(get('.unit-card[data-unit-id="sdf_stormtrooper"]').textContent).toContain('2 transports');
    click('.unit-card[data-unit-id="sdf_stormtrooper_airborne"]');
    expect(get('#card-transport-heading').textContent).toContain('Choose a transport');
    expect(choices()).toEqual(['sdf_grav_lander']);
    click('#cancel-card');
    expect(get('#ap-used').textContent).toBe('0');
    expect(get<HTMLButtonElement>('#db-save-btn').disabled).toBe(true);
    click('.unit-card[data-unit-id="sdf_stormtrooper"]');
    expect(choices()).toEqual(['sdf_grav_lander', 'sdf_transport_truck']);
    click('#cancel-card');
    choose('#division-select', 'sdf_45th_siege');
    click('.unit-card[data-unit-id="sdf_stormtrooper"]');
    expect(choices()).toEqual(['sdf_centurion_apc', 'sdf_transport_truck']);
  });

  it('saves and edits a squad and its vehicle as one card, spending only the squad slot', () => {
    click('.unit-card[data-unit-id="sdf_stormtrooper"]');
    const lander = get('[data-transport-id="sdf_grav_lander"]');
    expect(get('#close-transport-popup').hidden).toBe(true);
    expect(lander.textContent).toContain('combined');
    expect(lander.textContent).not.toContain('HEL cards');
    expect(screen.element.querySelector('[data-transport-id="sdf_scout_carrier"]')).toBeNull();
    lander.click();
    expect(get('[data-category="HEL"]').dataset.slots).toMatch(/^0\//);
    expect(get('#ap-used').textContent).toBe('1');
    expect(get('#deck-analysis').textContent).toContain('8 squads · 64 infantry');
    expect(get('#deck-analysis').textContent).toContain('8 armed carriers');
    click('#db-save-btn');
    expect(save.mock.calls[0]![0].units).toHaveLength(1);
    expect(save.mock.calls[0]![0].units[0].transportId).toBe('sdf_grav_lander');
    expect(screen.element.querySelector('[data-remove-unit="sdf_grav_lander"]')).toBeNull();
    click('[data-edit-card="0"]');
    click('[data-transport-id="sdf_transport_truck"]');
    expect(get('#deck-analysis').textContent).toContain('0 armed carriers');
    click('#db-save-btn');
    expect(save.mock.calls[1]![0].units).toMatchObject([
      {unitId:'sdf_stormtrooper',transportId:'sdf_transport_truck',quantity:8},
    ]);
    click('[data-remove-unit="sdf_stormtrooper"]');
    expect(get('#ap-used').textContent).toBe('0');
  });

  it('can swap an explicitly chosen full-category card and preserve its place in a wave', () => {
    click('#db-starter-btn');
    fillSlots('INF');
    expect(get('[data-category="INF"]').dataset.slots).toBe('7/7');
    const index = starter.units.map(u => getUnitById(u.unitId)!.category).lastIndexOf('INF');
    const previous = getUnitById(starter.units[index]!.unitId)!;
    const points = Number(get('#ap-used').textContent);
    click('#db-groups-btn');
    click('[data-group-card="' + index + '"]');
    click('#save-group');
    const replacement = get('.unit-card:not([data-unavailable]):not([data-unit-id="' + previous.id + '"])');
    expect(replacement.textContent).toContain('Swap');
    replacement.click();
    choose('#swap-card', String(index));
    expect(get<HTMLSelectElement>('#swap-card').selectedOptions[0]?.text).toContain(previous.name);
    click('.transport-option');
    click('#db-save-btn');
    const deck = save.mock.calls[0]![0];
    expect(deck.units[index].unitId).toBe(replacement.dataset.unitId);
    expect(deck.groups.slice(0, -1)).toEqual(starter.groups);
    expect(deck.groups.at(-1).cards).toEqual([index]);
    expect(deck.activationPoints).toBe(points);
  });
});
