import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../src/core/UINotifications', () => ({
  showNotification: vi.fn(),
}));

vi.mock('../../src/data/factions', () => {
  const factions = [
    { id: 'faction-a', name: 'Faction A' },
    { id: 'faction-b', name: 'Faction B' },
  ];

  const divisionA = {
    id: 'division-a',
    factionId: 'faction-a',
    name: 'Division A',
    roster: [
      {
        unitId: 'inf-1',
        availability: { rookie: 0, trained: 2, veteran: 0, elite: 0, legend: 0 },
      },
      {
        unitId: 'truck-1',
        availability: { rookie: 0, trained: 1, veteran: 0, elite: 0, legend: 0 },
      },
      {
        unitId: 'apc-1',
        availability: { rookie: 0, trained: 1, veteran: 0, elite: 0, legend: 0 },
      },
      {
        unitId: 'inf-2',
        availability: { rookie: 0, trained: 1, veteran: 0, elite: 0, legend: 0 },
      },
    ],
    slotCosts: {
      INF: [2],
      TNK: [3],
    },
  };

  const divisionB = {
    id: 'division-b',
    factionId: 'faction-b',
    name: 'Division B',
    roster: [],
    slotCosts: {},
  };

  const units = [
    {
      id: 'inf-1',
      name: 'Infantry Squad',
      category: 'INF',
      cost: 45,
      health: 12,
      speed: { road: 40, offRoad: 30 },
      armor: { front: 1, side: 1, rear: 1, top: 1 },
      optics: 'Basic',
      stealth: 'Low',
      transportCapacity: 0,
      isCommander: false,
      canBeTransported: false,
      tags: ['core', 'line'],
      weapons: [{ weaponId: 'rifle-1', count: 1 }],
    },
    {
      id: 'truck-1',
      name: 'Transport Truck',
      category: 'TNK',
      cost: 70,
      health: 22,
      speed: { road: 80, offRoad: 55 },
      armor: { front: 2, side: 2, rear: 1, top: 1 },
      optics: 'Basic',
      stealth: 'Low',
      transportCapacity: 4,
      isCommander: false,
      canBeTransported: false,
      tags: ['transport'],
      weapons: [{ weaponId: 'mg-1', count: 1 }],
    },
    {
      id: 'apc-1',
      name: 'Armoured Carrier',
      category: 'INF',
      cost: 90,
      health: 26,
      speed: { road: 70, offRoad: 50 },
      armor: { front: 3, side: 2, rear: 2, top: 1 },
      optics: 'Good',
      stealth: 'Low',
      transportCapacity: 6,
      isCommander: false,
      canBeTransported: false,
      tags: ['transport', 'armoured'],
      weapons: [{ weaponId: 'cannon-1', count: 1 }],
    },
    {
      id: 'inf-2',
      name: 'Rifle Team',
      category: 'INF',
      cost: 55,
      health: 14,
      speed: { road: 38, offRoad: 28 },
      armor: { front: 1, side: 1, rear: 1, top: 1 },
      optics: 'Basic',
      stealth: 'Low',
      transportCapacity: 0,
      isCommander: false,
      canBeTransported: true,
      tags: ['transported'],
      weapons: [{ weaponId: 'rifle-2', count: 2 }],
    },
  ];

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

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const SOURCE_FILE = '../../src/screens/ArmouryScreen.ts';
const storage = new Map<string, string>();

describe('createArmouryScreen', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
    storage.clear();
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => {
        storage.set(key, value);
      },
      removeItem: (key: string) => {
        storage.delete(key);
      },
      clear: () => {
        storage.clear();
      },
    });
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
    expect(unitCards).toHaveLength(3);
    expect(unitCards[0]?.textContent).toContain('Infantry Squad');
    expect(unitCards[0]?.textContent).toContain('Rifle');
    expect(statsContent?.textContent).toContain('Hover over a unit to see stats');
    expect(deckStrip?.textContent).toContain('Add units from the library above');
    expect(transportPopup?.classList.contains('hidden')).toBe(true);
    expect(loadPopup?.classList.contains('hidden')).toBe(true);

    const tnkTab = Array.from(categoryTabs).find((tab) => tab.textContent?.trim() === 'TNK') as HTMLElement | undefined;
    tnkTab?.dispatchEvent(new MouseEvent('click', { bubbles: true }));

    expect(element.querySelectorAll('#unit-library .unit-card')).toHaveLength(1);
    expect(element.querySelector('#unit-library .unit-card')?.textContent).toContain('Transport Truck');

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

    element.querySelector('#db-load-btn')?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    const savedDecks = element.querySelectorAll('#saved-decks-list .saved-deck-item');
    expect(savedDecks).toHaveLength(1);
    expect(savedDecks[0]?.textContent).toContain('Quick Start Deck');
    expect(savedDecks[0]?.textContent).toContain('2 units');
  });

  it('does not use raw HTML assignment in the armoury screen', () => {
    const sourcePath = resolve(TEST_DIR, SOURCE_FILE);
    const source = readFileSync(sourcePath, 'utf8');

    expect(source).not.toMatch(/\b(?:innerHTML|outerHTML|insertAdjacentHTML)\b/);
  });
});
