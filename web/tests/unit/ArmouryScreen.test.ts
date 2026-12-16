import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../src/core/UINotifications', () => ({
  showNotification: vi.fn(),
}));

vi.mock('../../src/data/factions', () => {
  const factions = [
    { id: 'faction-a', name: 'Faction A' },
    { id: 'faction-b', name: 'Faction B' },
  ];

  const baseUnit = {
    health: 12, speed: { road: 40, offRoad: 30 }, armor: { front: 1, side: 1, rear: 1, top: 1 },
    optics: 'Basic', stealth: 'Low', isCommander: false, category: 'INF', transportCapacity: 0,
    canBeTransported: false, tags: ['core', 'line'], weapons: [{ weaponId: 'rifle-1', count: 1 }],
  };
  const units = [
    { ...baseUnit, id: 'inf-1', name: 'Infantry Squad', cost: 45 },
    { ...baseUnit, id: 'truck-1', name: 'Transport Truck', cost: 70, category: 'TNK', transportCapacity: 4,
      weapons: [{ weaponId: 'mg-1', count: 1 }] },
    { ...baseUnit, id: 'apc-1', name: 'Armoured Carrier', cost: 90, transportCapacity: 6,
      weapons: [{ weaponId: 'cannon-1', count: 1 }] },
    { ...baseUnit, id: 'inf-2', name: 'Rifle Team', cost: 55, canBeTransported: true,
      weapons: [{ weaponId: 'rifle-2', count: 2 }] },
  ];
  const divisionA = {
    id: 'division-a', factionId: 'faction-a', name: 'Division A', slotCosts: { INF: [2, 4], TNK: [3] },
    roster: units.filter(u => !u.transportCapacity).map(({ id: unitId }) => ({
      unitId, maxCards: 2, transportOptions: unitId === 'inf-2' ? ['truck-1', 'apc-1'] : [],
      availability: { rookie: 0, trained: unitId === 'inf-1' ? 2 : 1, veteran: 0, elite: 0, legend: 0 },
    })),
  };
  const divisionB = { id: 'division-b', factionId: 'faction-b', name: 'Division B', roster: [], slotCosts: {} };

  const weapons = new Map([
    ['rifle-1', { name: 'Rifle', range: 500 }],
    ['rifle-2', { name: 'Rifle', range: 450 }],
    ['mg-1', { name: 'Machine Gun', range: 900 }],
    ['cannon-1', { name: 'Cannon', range: 1200 }],
  ]);

  return {
    FACTIONS: factions,
    UNITS: units,
    getUnitById: vi.fn((id: string) => units.find((unit) => unit.id === id) ?? null),
    getWeaponById: vi.fn((id: string) => weapons.get(id) ?? null),
    getDivisionById: vi.fn((id: string) => (id === 'division-a' ? divisionA : id === 'division-b' ? divisionB : null)),
    getDivisionsByFaction: vi.fn((id: string) => (id === 'faction-a' ? [divisionA] : id === 'faction-b' ? [divisionB] : [])),
  };
});

import { createArmouryScreen } from '../../src/screens/ArmouryScreen';

describe('createArmouryScreen', () => {
  beforeEach(() => localStorage.clear());

  it('updates the sidebar portrait when the selected faction changes', () => {
    const screen = createArmouryScreen({ onBack: vi.fn(), onSaveDeck: vi.fn() });
    screen.onEnter?.();
    const portrait = screen.element.querySelector<HTMLElement>('.faction-portrait');
    expect(portrait?.dataset.faction).toBe('faction-a');
    expect(portrait?.getAttribute('aria-hidden')).toBe('true');
    const select = screen.element.querySelector<HTMLSelectElement>('#faction-select')!;
    select.value = 'faction-b';
    select.dispatchEvent(new Event('change'));
    expect(portrait?.dataset.faction).toBe('faction-b');
    screen.onExit?.();
  });

  it('renders the armoury shell and visible selection states through DOM nodes', () => {
    const onBack = vi.fn();
    const onSaveDeck = vi.fn();

    const screen = createArmouryScreen({
      onBack,
      onSaveDeck,
    });

    screen.onEnter?.();

    const element = screen.element;
    const factionSelect = element.querySelector('#faction-select') as HTMLSelectElement | null;
    const divisionSelect = element.querySelector('#division-select') as HTMLSelectElement | null;
    const categoryTabs = element.querySelectorAll('#category-tabs .category-tab');
    const unitCards = element.querySelectorAll('#unit-library .unit-card');
    const statsContent = element.querySelector('#stats-content') as HTMLElement | null;
    const deckStrip = element.querySelector('#deck-strip-units') as HTMLElement | null;
    const transportPopup = element.querySelector('#transport-popup') as HTMLElement | null;
    const loadPopup = element.querySelector('#load-popup') as HTMLElement | null;

    expect(element.id).toBe('armoury-screen');
    expect(factionSelect?.options).toHaveLength(2);
    expect(divisionSelect?.options).toHaveLength(1);
    expect(categoryTabs).toHaveLength(8);
    expect(unitCards).toHaveLength(2);
    expect(unitCards[0]?.textContent).toContain('Infantry Squad');
    expect(unitCards[0]?.textContent).toContain('Rifle');
    expect(statsContent?.textContent).toContain('Hover over a unit to see stats');
    expect(deckStrip?.textContent).toContain('Add units from the library above');
    expect(transportPopup?.classList.contains('hidden')).toBe(true);
    expect(loadPopup?.classList.contains('hidden')).toBe(true);

    const tnkTab = Array.from(categoryTabs).find((tab) => tab.textContent?.trim() === 'TNK') as HTMLElement | undefined;
    tnkTab?.dispatchEvent(new MouseEvent('click', { bubbles: true }));

    expect(element.querySelectorAll('#unit-library .unit-card')).toHaveLength(0);

    screen.onExit?.();
    expect(onBack).not.toHaveBeenCalled();
    expect(onSaveDeck).not.toHaveBeenCalled();
  });

  it('renders transport options, deck chips, and saved decks from visible DOM state', () => {
    localStorage.setItem(
      'stellarSiege_decks',
      JSON.stringify([
        {
          id: 'deck-1',
          name: 'Quick Start Deck',
          divisionId: 'division-a',
          units: [{ unitId: 'inf-1', veterancy: 0, quantity: 2 }],
          activationPoints: 2,
        },
      ]),
    );

    const screen = createArmouryScreen({
      onBack: vi.fn(),
      onSaveDeck: vi.fn(),
    });

    screen.onEnter?.();

    const element = screen.element;
    const transportUnit = Array.from(element.querySelectorAll('#unit-library .unit-card')).find((card) =>
      card.textContent?.includes('Rifle Team'),
    ) as HTMLElement | undefined;
    expect(transportUnit).toBeDefined();

    transportUnit?.dispatchEvent(new MouseEvent('click', { bubbles: true }));

    const transportPopup = element.querySelector('#transport-popup') as HTMLElement | null;
    const transportOptions = element.querySelectorAll('#transport-options .transport-option');
    expect(transportPopup?.classList.contains('hidden')).toBe(false);
    expect(transportOptions).toHaveLength(2);
    expect(transportOptions[0]?.textContent).toContain('Transport Truck');

    transportOptions[0]?.dispatchEvent(new MouseEvent('click', { bubbles: true }));

    const deckStrip = element.querySelector('#deck-strip-units') as HTMLElement | null;
    expect(deckStrip?.textContent).toContain('Rifle Team');
    expect(deckStrip?.textContent).toContain('Transport Truck');
    expect(element.querySelector('#total-cost')?.textContent).toBe('125 cr');
    expect(element.querySelector('#unit-count')?.textContent).toBe('0');
    element.querySelector<HTMLButtonElement>('#db-groups-btn')!.click();
    expect(element.querySelector('[data-group-card="0"]')?.textContent).toContain('125 cr');
    expect(element.querySelector('[data-group-card="1"]')).toBeNull();

    element.querySelector('#db-load-btn')?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    const savedDecks = element.querySelectorAll('#saved-decks-list .saved-deck-item');
    expect(savedDecks).toHaveLength(1);
    expect(savedDecks[0]?.textContent).toContain('Quick Start Deck');
    expect(savedDecks[0]?.textContent).toContain('2 units');
    screen.onExit?.();
  });

  it('charges activation points for successive cards in each category across different unit IDs', () => {
    const onSaveDeck = vi.fn();
    const screen = createArmouryScreen({ onBack: vi.fn(), onSaveDeck });
    screen.onEnter?.();
    const click = (selector: string) => screen.element.querySelector<HTMLElement>(selector)!.click();
    click('.unit-card[data-unit-id="inf-1"]');
    expect(screen.element.querySelector('#ap-display')?.textContent).toBe('2');
    expect(screen.element.querySelector('#total-cost')?.textContent).toBe('90 cr');
    click('.unit-card[data-unit-id="inf-2"]');
    click('[data-transport-id="truck-1"]');

    expect(screen.element.querySelector('#ap-used')?.textContent).toBe('6');
    expect(screen.element.querySelector('#ap-display')?.textContent).toBe('6');
    click('#db-save-btn');
    expect(onSaveDeck).toHaveBeenCalledWith(expect.objectContaining({ activationPoints: 6 }));
    click('[data-remove-unit="inf-1"]');
    expect(screen.element.querySelector('#ap-display')?.textContent).toBe('2');
    screen.onExit?.();
  });

  it('binds card actions only once when reopening the same screen', () => {
    const screen = createArmouryScreen({ onBack: vi.fn(), onSaveDeck: vi.fn() });
    screen.onEnter?.();
    screen.onExit?.();
    screen.onEnter?.();
    screen.element.querySelector<HTMLElement>('.unit-card[data-unit-id="inf-1"]')!.click();
    expect(screen.element.querySelector('#ap-display')?.textContent).toBe('2');
    screen.onExit?.();
  });

  it('keeps the inspected card when moving the pointer to Pin and comparing a second card', () => {
    const screen = createArmouryScreen({ onBack: vi.fn(), onSaveDeck: vi.fn() });
    screen.onEnter?.();
    const get = (s: string) => screen.element.querySelector<HTMLElement>(s)!;
    const first = get('.unit-card[data-unit-id="inf-1"]');
    first.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
    first.dispatchEvent(new MouseEvent('mouseout', { bubbles: true }));
    get('#pin-btn').click();
    get('.unit-card[data-unit-id="inf-2"]').dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
    expect(get('#pinned-stats').textContent).toContain('Infantry Squad');
    expect(get('#stats-content').textContent).toContain('Rifle Team');
    expect(get('#stats-content').textContent).toContain('45 → 55');
    screen.onExit?.();
  });
});
