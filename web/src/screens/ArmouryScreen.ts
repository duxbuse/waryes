/**
 * ArmouryScreen - Full deck construction UI
 */

import '../styles/armoury.css';
import { createEl, div } from '../ui/elements';
import { ScreenType, type Screen } from '../core/ScreenManager';
import type { DeckData, DeckUnit, UnitData, UnitCategory, UnitAvailability } from '../data/types';
import { FACTIONS, UNITS, getUnitById, getWeaponById, getDivisionById, getDivisionsByFaction } from '../data/factions';
import { GAME_CONSTANTS } from '../data/types';
import { showNotification } from '../core/UINotifications';

export interface ArmouryCallbacks {
  onBack: () => void;
  onSaveDeck: (deck: DeckData) => void;
}

const CATEGORIES: UnitCategory[] = ['LOG', 'INF', 'TNK', 'REC', 'AA', 'ART', 'HEL', 'AIR'];

function createStatRow(label: string, value: string | number, highlight = false) {
  const field = createEl('span', { className: 'stat-value', text: String(value) });
  if (highlight) field.style.color = 'var(--amber)';
  const row = div('stat-row', field);
  if (label) row.prepend(createEl('span', { className: 'stat-label', text: label }));
  return row;
}

function cardStat(label: string, value: number | string) {
  return div('card-stat',
    createEl('span', { className: 'card-stat-label', text: label }),
    createEl('span', { className: 'card-stat-value', text: String(value) }));
}

function createSection(title: string, rows: HTMLElement[]): HTMLDivElement {
  return createEl('div', { className: 'stat-section' }, [
    createEl('div', { className: 'stat-section-title', text: title }),
    ...rows,
  ]);
}

function createUnitCard(unit: UnitData, remaining: number, totalAvail: number, primaryWeapon: { name: string; range: number } | null): HTMLDivElement {
  const card = createEl('div', {
    className: `unit-card ${remaining <= 0 ? 'unavailable' : ''}`.trim(),
    dataset: {
      unitId: unit.id,
      ...(remaining <= 0 ? { unavailable: 'true' } : {}),
    },
    attrs: remaining > 0 ? { tabindex: '0' } : {},
  });

  card.append(
    createEl('div', { className: 'card-bracket-tr' }),
    createEl('div', { className: 'card-bracket-bl' }),
    createEl('div', { className: 'unit-card-header' }, [
      createEl('span', { className: 'unit-card-name', text: unit.name }),
      createEl('span', { className: 'unit-card-cost', text: String(unit.cost) }),
    ]),
    createEl('div', { className: 'unit-card-category', text: `[${unit.category}]` }),
    createEl('div', { className: 'unit-card-divider' }),
    div('unit-card-stats',
      cardStat('HP', unit.health),
      cardStat('SPD', unit.speed.road),
      cardStat('ARM', unit.armor.front),
      cardStat('RNG', primaryWeapon ? `${primaryWeapon.range}m` : '—')),
    createEl('div', { className: 'unit-card-weapon', text: primaryWeapon ? primaryWeapon.name : '—' }),
    createEl('div', { className: 'unit-card-tags' }, unit.tags.slice(0, 3).map((tag) => createEl('span', { className: 'unit-tag', text: `+ ${tag}` }))),
    createEl('div', { className: 'unit-card-availability', text: `Available: ${remaining}/${totalAvail}` }),
  );

  return card;
}

function createDeckChip(unit: UnitData, unitId: string, count: number): HTMLDivElement {
  return createEl('div', { className: 'deck-unit-chip', dataset: { unitId } }, [
    createEl('button', {
      className: 'remove-btn',
      dataset: { removeUnit: unitId },
      attrs: {
        style: 'background:none;border:none;color:var(--red-glow);cursor:pointer;font-size:12px;margin-right:4px;padding:0;',
      },
      text: '×',
    }),
    document.createTextNode(count > 1 ? `${unit.name} x${count}` : unit.name),
  ]);
}

function createTransportOption(unit: UnitData): HTMLDivElement {
  return createEl('div', {
    className: 'transport-option',
    dataset: { transportId: unit.id },
    attrs: { tabindex: '0' },
  }, [
    document.createTextNode(`${unit.name} (${unit.transportCapacity} slots, ${unit.cost}c)`),
  ]);
}

function createSavedDeckItem(deck: DeckData): HTMLDivElement {
  const unitCount = deck.units.reduce((sum, unit) => sum + (unit.quantity || 1), 0);
  return createEl('div', {
    className: 'saved-deck-item',
    dataset: { deckId: deck.id },
    attrs: { tabindex: '0' },
  }, [
    createEl('span', { text: `${deck.name} (${unitCount} units)` }),
    createEl('span', { className: 'delete-deck', dataset: { deleteDeck: deck.id }, text: '×' }),
  ]);
}

function createArmouryShell(): DocumentFragment {
  const fragment = document.createDocumentFragment();

  fragment.append(
    createEl('div', { className: 'armoury-container' }, [
      createEl('div', { className: 'deck-header' }, [
        createEl('button', { className: 'back-btn', id: 'db-back-btn', text: '\u2190 Back' }),
        createEl('div', { className: 'deck-header-center' }, [
          createEl('span', { className: 'header-diamond', text: '\u25C6' }),
          createEl('h2', { text: 'ARMOURY MANIFEST' }),
          createEl('span', { className: 'header-diamond', text: '\u25C6' }),
        ]),
        createEl('div', { className: 'deck-actions' }, [
          createEl('span', { className: 'deck-id-label', id: 'deck-id-label', text: 'DECK: NEW DECK' }),
          createEl('button', { className: 'action-btn', id: 'db-load-btn', text: 'Load' }),
          createEl('button', { className: 'action-btn', id: 'db-save-btn', text: 'Save' }),
        ]),
      ]),
      createEl('div', { className: 'deck-main' }, [
        createEl('div', { className: 'deck-sidebar' }, [
          createEl('div', { className: 'faction-portrait', attrs: { 'aria-hidden': 'true' } }),
          createEl('div', { className: 'faction-selection' }, [
            createEl('label', { text: 'Faction:' }),
            createEl('select', { id: 'faction-select' }),
          ]),
          createEl('div', { className: 'division-selection' }, [
            createEl('label', { text: 'Division:' }),
            createEl('select', { id: 'division-select' }),
          ]),
          createEl('div', { className: 'deck-name-input' }, [
            createEl('label', { text: 'Deck Name:' }),
            createEl('input', { id: 'deck-name', attrs: { type: 'text', value: 'New Deck' } }),
          ]),
          createEl('div', { className: 'deck-stats' }, [
            createEl('div', { className: 'stat' }, [
              createEl('span', { text: 'Activation Points:' }),
              createEl('span', { id: 'ap-used', text: '0' }),
              document.createTextNode(` / ${GAME_CONSTANTS.MAX_ACTIVATION_POINTS}`),
            ]),
            createEl('div', { className: 'stat' }, [
              createEl('span', { text: 'Total Cost:' }),
              createEl('span', { id: 'total-cost', text: '0' }),
            ]),
            createEl('div', { className: 'stat' }, [
              createEl('span', { text: 'Units:' }),
              createEl('span', { id: 'unit-count', text: '0' }),
            ]),
          ]),
        ]),
        createEl('div', { className: 'deck-content' }, [
          createEl('div', { className: 'category-tabs', id: 'category-tabs' }),
          createEl('div', { className: 'unit-library', id: 'unit-library' }),
        ]),
        createEl('div', { className: 'deck-right' }, [
          createEl('div', { className: 'stats-panel' }, [
            createEl('div', { className: 'stats-header' }, [
              createEl('span', { id: 'stats-title', text: 'Unit Stats' }),
              createEl('button', { className: 'pin-btn', id: 'pin-btn', title: 'Pin for comparison', text: 'Pin' }),
            ]),
            createEl('div', {
              id: 'stats-content',
              className: 'stats-content',
            }, [
              createEl('p', { className: 'placeholder', text: 'Hover over a unit to see stats' }),
            ]),
            createEl('div', { id: 'pinned-stats', className: 'pinned-stats hidden' }),
          ]),
        ]),
      ]),
      createEl('div', { className: 'deck-strip' }, [
        createEl('div', { className: 'deck-strip-header' }, [
          createEl('span', { text: '\u2730 ACTIVE DECK' }),
          createEl('div', { className: 'deck-strip-right' }, [
            createEl('div', { className: 'deck-strip-units', id: 'deck-strip-units' }),
            createEl('span', { className: 'ap-counter' }, [
              createEl('span', { id: 'ap-display', text: '0', style: { color: 'var(--amber)' } }),
              document.createTextNode(` / ${GAME_CONSTANTS.MAX_ACTIVATION_POINTS} AP`),
            ]),
          ]),
          createEl('button', { className: 'clear-btn', id: 'clear-deck-btn', text: 'Clear All' }),
        ]),
      ]),
    ]),
    createEl('div', { id: 'transport-popup', className: 'transport-popup hidden' }, [
      createEl('div', { className: 'popup-content' }, [
        createEl('h3', { text: 'Select Transport' }),
        createEl('div', { id: 'transport-options' }),
        createEl('button', { className: 'popup-close', id: 'close-transport-popup', text: 'No Transport' }),
      ]),
    ]),
    createEl('div', { id: 'load-popup', className: 'load-popup hidden' }, [
      createEl('div', { className: 'popup-content' }, [
        createEl('h3', { text: 'Load Deck' }),
        createEl('div', { id: 'saved-decks-list' }),
        createEl('button', { className: 'popup-close', id: 'close-load-popup', text: 'Cancel' }),
      ]),
    ]),
  );

  return fragment;
}

// Helper to calculate total availability from UnitAvailability object
function getTotalAvailability(avail: UnitAvailability): number {
  return avail.rookie + avail.trained + avail.veteran + avail.elite + avail.legend;
}

function bindActivation(container: HTMLElement, selector: string, action: (item: HTMLElement) => void) {
  const activate = (event: MouseEvent | KeyboardEvent) => {
    const item = (event.target as HTMLElement).closest<HTMLElement>(selector);
    if (!item) return;
    if (event instanceof KeyboardEvent) {
      if (event.key !== 'Enter' && event.key !== ' ') return;
      event.preventDefault();
    }
    action(item);
  };
  container.addEventListener('click', activate);
  container.addEventListener('keydown', activate);
}

export function createArmouryScreen(callbacks: ArmouryCallbacks): Screen {
  let currentFactionId = FACTIONS[0]?.id ?? '';
  let currentDivisionId = '';
  let currentCategory: UnitCategory = 'INF';
  let deckUnits: DeckUnit[] = [];
  let activationPoints = 0;
  let pinnedUnit: UnitData | null = null;
  let hoveredUnit: UnitData | null = null;

  const element = document.createElement('div');
  element.id = 'armoury-screen';
  element.replaceChildren(createArmouryShell());

  const byId = (id: string) => element.querySelector<HTMLElement>('#' + id)!;
  const nameInput = element.querySelector<HTMLInputElement>('#deck-name')!;
  const library = byId('unit-library');
  const popup = byId('transport-popup');

  function roster() {
    const entries = getDivisionById(currentDivisionId)?.roster ?? [];
    return new Map(entries.map(entry => [entry.unitId, entry]));
  }

  function getUsedCount(unitId: string): number {
    return deckUnits.filter(du => du.unitId === unitId).length;
  }

  function calculateTotalAP(): number {
    const division = getDivisionById(currentDivisionId);
    if (!division) return 0;
    let total = 0;
    const slots = new Map<UnitCategory, number>();

    for (const { unitId } of deckUnits) {
      const unit = getUnitById(unitId);
      if (!unit) continue;
      const { category } = unit;
      const costs = division.slotCosts[category];
      const index = slots.get(category) ?? 0;
      total += costs?.[Math.min(index, costs.length - 1)] ?? 0;
      slots.set(category, index + 1);
    }

    return total;
  }

  function calculateTotalCost(): number {
    return deckUnits.reduce((sum, du) => {
      const unit = getUnitById(du.unitId);
      return sum + (unit?.cost ?? 0);
    }, 0);
  }

  function renderFactionSelect(): void {
    const select = element.querySelector('#faction-select') as HTMLSelectElement;
    select.replaceChildren(...FACTIONS.map((f) => createEl('option', { attrs: { value: f.id }, text: f.name })));
    select.value = currentFactionId;
  }

  function renderDivisionSelect(): void {
    element.querySelector<HTMLElement>('.faction-portrait')!.dataset.faction = currentFactionId;
    const select = element.querySelector('#division-select') as HTMLSelectElement;
    const divisions = getDivisionsByFaction(currentFactionId);
    select.replaceChildren(...divisions.map((d) => createEl('option', { attrs: { value: d.id }, text: d.name })));

    if (divisions.length > 0 && !divisions.find(d => d.id === currentDivisionId)) {
      currentDivisionId = divisions[0]!.id;
    }
    select.value = currentDivisionId;
  }

  function renderCategoryTabs(): void {
    const tabs = element.querySelector('#category-tabs')!;
    tabs.replaceChildren(...CATEGORIES.map((cat) => createEl('button', {
      className: `category-tab ${cat === currentCategory ? 'active' : ''}`.trim(),
      dataset: { category: cat },
      text: cat,
    })));
  }

  function renderUnitLibrary(): void {
    const available = roster();

    // Only show units available in the current division
    const categoryUnits = UNITS.filter(u => u.category === currentCategory && available.has(u.id));

    library.replaceChildren(...categoryUnits.map((unit) => {
      const availability = available.get(unit.id)!;
      const usedCount = getUsedCount(unit.id);
      const totalAvail = getTotalAvailability(availability.availability);
      const remaining = totalAvail - usedCount;
      const primaryWeapon = unit.weapons.length > 0 ? getWeaponById(unit.weapons[0]!.weaponId) : undefined;

      return createUnitCard(unit, remaining, totalAvail, primaryWeapon ?? null);
    }));
  }

  function renderUnitStats(unit: UnitData | null): void {
    const content = element.querySelector('#stats-content')!;

    if (!unit) {
      content.replaceChildren(createEl('p', { className: 'placeholder', text: 'Hover over a unit to see stats' }));
      return;
    }

    const other = [createStatRow('Optics:', unit.optics), createStatRow('Stealth:', unit.stealth)];
    if (unit.transportCapacity > 0) other.push(createStatRow('Transport:', `${unit.transportCapacity} slots`));
    if (unit.isCommander) other.push(createStatRow('Commander:', 'Yes', true));

    content.replaceChildren(
      createStatRow('Name:', unit.name),
      createStatRow('Cost:', unit.cost, true),
      createStatRow('Category:', unit.category),
      createStatRow('Health:', unit.health),
      ...(unit.modelCount ? [createStatRow('Strength', `${unit.modelCount} × ${unit.health / unit.modelCount} HP`)] : []),
      createSection('Speed', [
        createStatRow('Road:', `${unit.speed.road} km/h`),
        createStatRow('Off-road:', `${unit.speed.offRoad} km/h`),
      ]),
      createSection('Armor', [
        createStatRow('Front:', unit.armor.front),
        createStatRow('Side:', unit.armor.side),
        createStatRow('Rear:', unit.armor.rear),
        createStatRow('Top:', unit.armor.top),
      ]),
      createSection('Other', other),
      createSection(`Weapons (${unit.weapons.length})`,
        unit.weapons.map(weapon => createStatRow('', `${weapon.count}x ${weapon.weaponId}`))),
    );
  }

  function renderPinnedStats(): void {
    const pinnedEl = element.querySelector('#pinned-stats')!;
    const pinBtn = element.querySelector('#pin-btn')!;

    pinnedEl.classList.toggle('hidden', !pinnedUnit);
    pinBtn.classList.toggle('pinned', !!pinnedUnit);
    pinBtn.textContent = pinnedUnit ? 'Unpin' : 'Pin';
    if (!pinnedUnit) return;
    const { armor, name, cost, health } = pinnedUnit;
    pinnedEl.replaceChildren(
      div('pinned-header', 'Pinned: ' + name),
      createStatRow('Cost:', cost),
      createStatRow('Health:', health),
      ...(pinnedUnit.modelCount ? [createStatRow('Strength', `${pinnedUnit.modelCount} × ${health / pinnedUnit.modelCount} HP`)] : []),
      createStatRow('Armor (F/S/R):', `${armor.front}/${armor.side}/${armor.rear}`),
    );
  }

  function renderDeckStrip(): void {
    const strip = element.querySelector('#deck-strip-units')!;

    if (deckUnits.length === 0) {
      strip.replaceChildren(createEl('p', {
        text: 'Add units from the library above',
        style: { color: '#aaa', padding: '10px' },
      }));
      return;
    }

    const counts = new Map<string, number>();
    for (const { unitId } of deckUnits) counts.set(unitId, (counts.get(unitId) ?? 0) + 1);
    strip.replaceChildren();
    for (const [id, count] of counts) {
      const unit = getUnitById(id);
      if (unit) strip.append(createDeckChip(unit, id, count));
    }
  }

  function updateName() {
    byId('deck-id-label').textContent = 'DECK: ' + (nameInput.value || 'NEW DECK').toUpperCase();
  }

  function renderDeck() {
    renderDeckStrip();
    renderUnitLibrary();
    activationPoints = calculateTotalAP();
    byId('total-cost').textContent = String(calculateTotalCost());
    byId('unit-count').textContent = String(deckUnits.reduce((sum, u) => sum + (u.quantity || 1), 0));
    const overLimit = activationPoints > GAME_CONSTANTS.MAX_ACTIVATION_POINTS;
    for (const id of ['ap-used', 'ap-display']) {
      const total = byId(id);
      total.textContent = String(activationPoints);
      total.style.color = overLimit ? 'var(--red-glow)' : id === 'ap-used' ? '#e0e0e0' : 'var(--amber)';
    }
    updateName();
  }

  function clearDeck() {
    deckUnits = [];
    renderDeck();
  }

  function addCard(unitId: string, transportId?: string) {
    const available = roster();
    const quantity = (id: string) => available.get(id)?.availability.trained ?? 1;
    deckUnits.push({ unitId, veterancy: 0, quantity: quantity(unitId), ...(transportId && { transportId }) });
    if (transportId && !getUsedCount(transportId)) {
      deckUnits.push({ unitId: transportId, veterancy: 0, quantity: quantity(transportId) });
    }
    popup.classList.add('hidden');
    renderDeck();
  }

  function selectUnit(unitId: string) {
    const unit = getUnitById(unitId);
    const available = roster();
    function hasStock(id: string) {
      const entry = available.get(id);
      return entry && getUsedCount(id) < getTotalAvailability(entry.availability);
    }
    if (!unit || !hasStock(unitId)) return;
    if (!unit.canBeTransported) return addCard(unitId);

    const transports = UNITS.filter(u => u.transportCapacity > 0 && hasStock(u.id));
    byId('transport-options').replaceChildren(...transports.map(createTransportOption));
    popup.dataset.addingUnit = unitId;
    popup.classList.remove('hidden');
  }

  function removeUnit(unitId: string): void {
    const index = deckUnits.findIndex(du => du.unitId === unitId);
    if (index >= 0) {
      deckUnits.splice(index, 1);
      renderDeck();
    }
  }

  function saveDeck(): void {
    const deckName = nameInput.value || 'New Deck';
    const deck: DeckData = {
      id: `deck_${Date.now()}`,
      name: deckName,
      divisionId: currentDivisionId,
      units: [...deckUnits],
      activationPoints,
    };

    // Save to localStorage
    const savedDecks = loadSavedDecks();
    const existingIndex = savedDecks.findIndex((d: DeckData) => d.name === deckName);
    if (existingIndex >= 0) {
      savedDecks[existingIndex] = deck;
    } else {
      savedDecks.push(deck);
    }
    localStorage.setItem('stellarSiege_decks', JSON.stringify(savedDecks));

    callbacks.onSaveDeck(deck);
    showNotification(`Deck "${deckName}" saved!`);
  }

  function showLoadPopup(): void {
    const popup = element.querySelector('#load-popup')!;
    const list = element.querySelector('#saved-decks-list')!;

    const savedDecks = loadSavedDecks();

    if (savedDecks.length === 0) {
      list.replaceChildren(createEl('p', {
        text: 'No saved decks',
        style: { color: '#bbb', textAlign: 'center' },
      }));
    } else {
      list.replaceChildren(...savedDecks.map((deck) => createSavedDeckItem(deck)));
    }

    popup.classList.remove('hidden');
  }

  function loadDeck(deckId: string): void {
    const savedDecks = loadSavedDecks();
    const deck = savedDecks.find(d => d.id === deckId);

    if (deck) {
      nameInput.value = deck.name;
      deckUnits = [...deck.units];
      currentDivisionId = deck.divisionId;
      currentFactionId = getDivisionById(currentDivisionId)?.factionId ?? currentFactionId;
      renderFactionSelect();
      renderDivisionSelect();
      renderDeck();
    }

    element.querySelector('#load-popup')!.classList.add('hidden');
  }

  function deleteDeck(deckId: string): void {
    const savedDecks = loadSavedDecks();
    const filtered = savedDecks.filter((d: DeckData) => d.id !== deckId);
    localStorage.setItem('stellarSiege_decks', JSON.stringify(filtered));
    showLoadPopup();
  }

  function escHandler(event: KeyboardEvent) {
    if (event.key === 'Escape') callbacks.onBack();
  }

  byId('db-back-btn').addEventListener('click', callbacks.onBack);
  byId('db-save-btn').addEventListener('click', saveDeck);
  byId('db-load-btn').addEventListener('click', showLoadPopup);
  byId('clear-deck-btn').addEventListener('click', clearDeck);
  byId('faction-select').addEventListener('change', event => {
    currentFactionId = (event.target as HTMLSelectElement).value;
    renderDivisionSelect();
    clearDeck();
  });
  byId('division-select').addEventListener('change', event => {
    currentDivisionId = (event.target as HTMLSelectElement).value;
    clearDeck();
  });
  nameInput.addEventListener('input', updateName);
  byId('category-tabs').addEventListener('click', event => {
    const tab = (event.target as HTMLElement).closest<HTMLElement>('.category-tab');
    if (!tab) return;
    currentCategory = tab.dataset.category as UnitCategory;
    renderCategoryTabs();
    renderUnitLibrary();
  });
  bindActivation(library, '.unit-card:not([data-unavailable])', card => selectUnit(card.dataset.unitId!));
  library.addEventListener('mouseover', event => {
    const card = (event.target as HTMLElement).closest<HTMLElement>('.unit-card');
    if (!card) return;
    hoveredUnit = getUnitById(card.dataset.unitId!) ?? null;
    renderUnitStats(hoveredUnit);
  });
  library.addEventListener('mouseout', event => {
    if (!(event.target as HTMLElement).closest('.unit-card')) return;
    hoveredUnit = null;
    renderUnitStats(pinnedUnit);
  });
  byId('pin-btn').addEventListener('click', () => {
    pinnedUnit = pinnedUnit ? null : hoveredUnit;
    renderPinnedStats();
    renderUnitStats(hoveredUnit ?? pinnedUnit);
  });
  byId('deck-strip-units').addEventListener('click', event => {
    const remove = (event.target as HTMLElement).closest<HTMLElement>('.remove-btn');
    if (remove) removeUnit(remove.dataset.removeUnit!);
  });
  bindActivation(byId('transport-options'), '.transport-option', option => {
    addCard(popup.dataset.addingUnit!, option.dataset.transportId);
  });
  byId('close-transport-popup').addEventListener('click', () => {
    if (popup.dataset.addingUnit) addCard(popup.dataset.addingUnit);
  });
  byId('close-load-popup').addEventListener('click', () => byId('load-popup').classList.add('hidden'));
  bindActivation(byId('saved-decks-list'), '.saved-deck-item, .delete-deck', item => {
    if (item.dataset.deleteDeck) deleteDeck(item.dataset.deleteDeck);
    else if (item.dataset.deckId) loadDeck(item.dataset.deckId);
  });

  return {
    type: ScreenType.Armoury,
    element,
    onEnter() {
      renderFactionSelect();
      renderDivisionSelect();
      renderCategoryTabs();
      renderDeck();
      document.addEventListener('keydown', escHandler);
    },
    onExit: () => document.removeEventListener('keydown', escHandler),
  };
}

function loadSavedDecks(): DeckData[] {
  try {
    return JSON.parse(localStorage.getItem('stellarSiege_decks') || '[]');
  } catch {
    return [];
  }
}
