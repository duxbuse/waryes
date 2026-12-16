/**
 * ArmouryScreen - Full deck construction UI
 */

import '../styles/armoury.css';
import { createEl, div } from '../ui/elements';
import { ScreenType, type Screen } from '../core/ScreenManager';
import type { DeckData, DeckUnit, DeploymentGroup, UnitData, UnitCategory } from '../data/types';
import { starterGroup } from '../game/StarterGroup';
import { addDeckTrial } from '../game/DeckTrial';
import { calculateActivationPoints, cardStock, deploymentCost, requiresTransport, transportOptions, validateDeck, validateSavedDeck } from '@shared/data/deckRules';
import { getStarterDeckByDivision, STARTER_DECKS } from '../data/starterDecks';
import { dismountHint, infantryStrength, sightHint, sightLine } from '../data/unitStats';
import { FACTIONS, UNITS, getUnitById, getWeaponById, getDivisionById, getDivisionsByFaction } from '../data/factions';
import { DECK_LIMITS, GAME_CONSTANTS, getVisionRadiusForOptics } from '../data/types';
import { DEFAULT_MAP_SIZE } from '@shared/data/mapSizes';
import { forwardDeployRange } from '@shared/simulation/DeploymentZone';
import { showNotification } from '../core/UINotifications';

export interface ArmouryCallbacks {
  onBack: () => void;
  onSaveDeck: (deck: DeckData) => void;
  onTestDeck?: (deck: DeckData) => void;
}

const catalog = { getUnitById, getDivisionById };
const newId = () => 'deck_' + (crypto.randomUUID?.() ?? Date.now());
const RANKS = ['Trained', 'Veteran', 'Elite'];
const CATEGORIES: UnitCategory[] = ['LOG', 'INF', 'TNK', 'REC', 'AA', 'ART', 'HEL', 'AIR'];
const LABELS = ['Logistics', 'Infantry', 'Armour', 'Recon', 'Air defence', 'Artillery', 'Helicopters', 'Aircraft'];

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
    attrs: remaining > 0 ? { tabindex: '0', role: 'button' } : { 'aria-disabled': 'true' },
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
    createEl('div', { className: 'unit-card-tags' }, unit.tags.slice(0, 3).map(tag =>
      createEl('span', { className: 'unit-tag', text: tag.replaceAll('_', ' ') }))),
    createEl('div', { className: 'unit-card-availability', text: `${remaining}/${totalAvail} cards available` }),
  );

  return card;
}

function labelCard(card: DeckUnit) {
  const unit = getUnitById(card.unitId);
  const mount = card.transportId && getUnitById(card.transportId);
  return `${unit?.name ?? card.unitId} · ${RANKS[card.veterancy]} ×${card.quantity}`
    + (mount ? ' + ' + mount.name : requiresTransport(unit) ? ' · Choose transport' : '');
}

function createDeckChip(card: DeckUnit, index: number) {
  const unitId = card.unitId;
  return createEl('div', { className: 'deck-unit-chip', dataset: { unitId } }, [
    createEl('button', { dataset: { editCard: String(index) }, title: 'Edit card', text: labelCard(card) }),
    createEl('button', { className: 'remove-btn', dataset: { removeUnit: unitId, removeIndex: String(index) },
      attrs: { 'aria-label': 'Remove ' + labelCard(card) }, text: '×' }),
  ]);
}

function action(id: string, text: string) {
  return createEl('button', { id, className: 'action-btn', text });
}

function field(label: string, id: string, limit: number) {
  return createEl('label', { className: 'deck-field', text: label }, [
    createEl('input', { id, attrs: { maxlength: String(limit) } }),
  ]);
}

function dialog(id: string, title: string, ...children: HTMLElement[]) {
  return createEl('div', { id, className: 'load-popup hidden', attrs: { role: 'dialog', 'aria-modal': 'true', 'aria-label': title } },
    [div('popup-content', createEl('h3', { text: title }), ...children)]);
}

function forwardLabel(metres: number) {
  return 'Forward +' + metres / 1000 + ' km';
}

function createTransportOption(unit: UnitData, cost: number, selected: boolean): HTMLDivElement {
  const weapon = unit.weapons[0];
  return createEl('div', {
    className: 'transport-option',
    dataset: { transportId: unit.id },
    attrs: { tabindex: '0', role: 'button' },
  }, [
    div('carrier-detail', (selected ? '✓ ' : '') + unit.name,
      createEl('small', {text: unit.cost + ' cr · ' + (weapon ? 'Armed · Cannot sell' : 'Sell empty for a full refund on return')}),
      createEl('small', {text: unit.speed.road + ' km/h · ' + unit.armor.front + ' front armour · ' +
        (weapon ? getWeaponById(weapon.weaponId)?.name : 'Unarmed')}),
      createEl('small', {text: sightLine(unit, DEFAULT_MAP_SIZE), title: sightHint})),
    createEl('strong', { text: (cost + unit.cost) + ' cr combined' }),
  ]);
}

function createSavedDeckItem(deck: DeckData): HTMLDivElement {
  const unitCount = deck.units.reduce((sum, card) =>
    sum + (getUnitById(card.unitId)?.transportCapacity ? 0 : card.quantity), 0);
  return createEl('div', {
    className: 'saved-deck-item',
    dataset: { deckId: deck.id },
    attrs: { tabindex: '0' },
  }, [
    createEl('span', { text: `${deck.name} (${unitCount} units)`, title: deck.description ?? '' }),
    createEl('button', { className: 'delete-deck', dataset: { deleteDeck: deck.id },
      attrs: { 'aria-label': 'Delete ' + deck.name }, text: '×' }),
  ]);
}

/** Keep old local rosters editable. Nothing in storage changes until Save. */
function editableDraft(deck: DeckData) {
  const division = getDivisionById(deck.divisionId);
  if (!division || typeof deck.name !== 'string' || deck.units.length > GAME_CONSTANTS.MAX_ACTIVATION_POINTS) return;
  if (deck.groups && (!Array.isArray(deck.groups) || deck.groups.some(g => !Array.isArray(g?.cards) || typeof g.name !== 'string'))) return;
  const available = new Map(division.roster.map(entry => [entry.unitId, entry]));
  const playable = deck.units.filter(card => !getUnitById(card.unitId)?.transportCapacity);
  if (!playable.length || playable.some(c => !available.has(c.unitId) || !getUnitById(c.unitId)
    || !Number.isInteger(c.quantity) || c.quantity < 1 || !Number.isInteger(c.veterancy))) return;
  const units = playable.map(card => {
    if (!card.transportId || transportOptions(division, card.unitId).includes(card.transportId)) return card;
    const {transportId, ...unpaired} = card;
    return unpaired;
  });
  const groups = (deck.groups ?? []).map(g => ({
    name: g.name, cards: g.cards.map(i => playable.indexOf(deck.units[i]!)).filter(i => i >= 0),
  })).filter(g => g.cards.length);
  return {...deck, units, groups};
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
          action('db-load-btn', 'Load'), action('db-share-btn', 'Share'), action('db-copy-btn', 'Duplicate'),
          action('db-save-btn', 'Save'), action('db-test-btn', 'Test deck'),
        ]),
      ]),
      createEl('div', { className: 'deck-main' }, [
        createEl('div', { className: 'deck-sidebar' }, [
          createEl('div', { className: 'faction-portrait', attrs: { 'aria-hidden': 'true' } }),
          createEl('div', { className: 'faction-selection' }, [
            createEl('label', { text: 'Faction', attrs: { for: 'faction-select' } }),
            createEl('select', { id: 'faction-select' }),
          ]),
          createEl('div', { className: 'division-selection' }, [
            createEl('label', { text: 'Division', attrs: { for: 'division-select' } }),
            createEl('select', { id: 'division-select' }),
          ]),
          action('db-starter-btn', 'Clone division starter'),
          field('Deck name', 'deck-name', DECK_LIMITS.name),
          createEl('label', { className: 'deck-field', text: 'Insignia' }, [
            createEl('select', { id: 'deck-emblem' }, ['☉ Eclipse', '✦ Star', '⚜ Lily', '◆ Thorn', '♜ Citadel', '☽ Crescent'].map(t => new Option(t, t))),
          ]),
          createEl('label', { className: 'deck-field', text: 'Deck plan' }, [
            createEl('textarea', { id: 'deck-description', attrs: { rows: '3', maxlength: String(DECK_LIMITS.description) } }),
          ]),
          createEl('div', { id: 'deck-history' }),
          createEl('div', { className: 'deck-stats' }, [
            createEl('div', { className: 'stat' }, [
              createEl('span', { text: 'Activation points' }),
              createEl('span', { id: 'ap-used', text: '0' }),
              document.createTextNode(` / ${GAME_CONSTANTS.MAX_ACTIVATION_POINTS}`),
            ]),
            createEl('div', { className: 'stat' }, [
              createEl('span', { text: 'Starter estimate', title: 'Auto-deployment cost before terrain restrictions' }),
              createEl('span', { id: 'total-cost', text: '0' }),
            ]),
            createEl('div', { className: 'stat' }, [
              createEl('span', { text: 'Units in reserve' }),
              createEl('span', { id: 'unit-count', text: '0' }),
            ]),
          ]),
        ]),
        createEl('div', { className: 'deck-content' }, [
          createEl('div', { className: 'category-tabs', id: 'category-tabs' }),
          createEl('div', { className: 'unit-library', id: 'unit-library' }),
        ]),
        createEl('div', { className: 'deck-right' }, [
          div('deck-readiness',
            createEl('h3', { text: 'Deployment groups' }),
            createEl('div', { id: 'deck-groups' }),
            action('db-groups-btn', '+ New group'),
            createEl('div', { id: 'deck-analysis' }),
            createEl('label', { className: 'deck-field', text: 'Simulate against' }, [
              createEl('select', { id: 'trial-opponent' }, STARTER_DECKS.map(d => new Option(d.name.replace(/ Starter$/, ''), d.id))),
            ]),
            action('trial-run', 'Simulate both sides'),
            createEl('div', { id: 'trial-status', attrs: { role: 'status' } }),
          ),
          createEl('div', { className: 'stats-panel' }, [
            createEl('div', { className: 'stats-header' }, [
              createEl('span', { id: 'stats-title', text: 'Unit Stats' }),
              createEl('button', { className: 'pin-btn', id: 'pin-btn', title: 'Pin for comparison', text: 'Pin' }),
            ]),
            createEl('div', { id: 'pinned-stats', className: 'pinned-stats hidden' }),
            createEl('div', { id: 'stats-content', className: 'stats-content' }),
          ]),
        ]),
      ]),
      createEl('div', { className: 'deck-strip' }, [
        createEl('div', { className: 'deck-strip-header' }, [
          createEl('span', { text: 'Roster' }),
          createEl('span', { id: 'deck-warning', attrs: { role: 'status' } }),
          createEl('div', { className: 'deck-strip-right' }, [
            createEl('span', { className: 'ap-counter' }, [
              createEl('span', { id: 'ap-display', text: '0', style: { color: 'var(--amber)' } }),
              document.createTextNode(` / ${GAME_CONSTANTS.MAX_ACTIVATION_POINTS} AP`),
            ]),
          ]),
          createEl('button', { className: 'clear-btn', id: 'clear-deck-btn', text: 'Clear All' }),
        ]),
        createEl('div', { className: 'deck-strip-units', id: 'deck-strip-units' }),
      ]),
    ]),
    createEl('div', { id: 'transport-popup', className: 'transport-popup hidden', attrs: {
      role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': 'card-title',
    } }, [
      createEl('div', { className: 'popup-content' }, [
        createEl('h3', { id: 'card-title' }),
        createEl('label', { id: 'swap-field', className: 'deck-field', text: 'Replace this roster card' },
          [createEl('select', { id: 'swap-card' })]),
        createEl('label', { className: 'deck-field', text: 'Veterancy and stock' }, [createEl('select', { id: 'card-rank' })]),
        createEl('p', { id: 'rank-detail' }),
        createEl('div', { id: 'card-transport-heading', className: 'stat-section-title' }),
        createEl('div', { id: 'transport-options' }),
        createEl('button', { className: 'popup-close', id: 'close-transport-popup', text: 'Apply' }),
        createEl('button', { className: 'popup-close', id: 'cancel-card', text: 'Cancel' }),
      ]),
    ]),
    dialog('load-popup', 'Load deck',
      createEl('div', { id: 'saved-decks-list' }),
      createEl('textarea', { id: 'import-code', attrs: { 'aria-label': 'Deck code', rows: '2', maxlength: '32768', placeholder: 'Paste a deck code to import' } }),
      div('dialog-actions', action('close-load-popup', 'Cancel'), action('db-import-btn', 'Import copy'))),
    dialog('code-popup', 'Share deck',
      createEl('textarea', { id: 'deck-code', attrs: { 'aria-label': 'Deck code', rows: '4', readonly: '' } }),
      div('dialog-actions', action('close-code', 'Close'), action('db-copy-code', 'Copy code'))),
    dialog('group-popup', 'Deployment group',
      field('Group name', 'group-name', DECK_LIMITS.groupName),
      createEl('p', { text: 'One unit per card. Each squad brings its chosen transport.' }),
      createEl('div', { id: 'group-budget', attrs: { 'aria-live': 'polite' } }),
      createEl('div', { id: 'group-cards' }),
      div('dialog-actions', action('delete-group', 'Delete'), action('close-group', 'Cancel'), action('save-group', 'Save group'))),
  );

  return fragment;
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
  let groups: DeploymentGroup[] = [];
  let deckId = newId();
  let pinnedUnit: UnitData | null = null;
  let hoveredUnit: UnitData | null = null;

  const element = document.createElement('div');
  element.id = 'armoury-screen';
  element.replaceChildren(createArmouryShell());

  const byId = (id: string) => element.querySelector<HTMLElement>('#' + id)!;
  const nameInput = element.querySelector<HTMLInputElement>('#deck-name')!;
  const library = byId('unit-library');
  const popup = byId('transport-popup');
  const rank = byId('card-rank') as HTMLSelectElement;
  const swap = byId('swap-card') as HTMLSelectElement;
  const emblem = byId('deck-emblem') as HTMLSelectElement;
  const description = byId('deck-description') as HTMLTextAreaElement;
  const button = (id: string) => byId(id) as HTMLButtonElement;
  nameInput.value = 'New Deck';
  button('db-test-btn').hidden = !callbacks.onTestDeck;

  function roster() {
    const entries = getDivisionById(currentDivisionId)?.roster ?? [];
    return new Map(entries.map(entry => [entry.unitId, entry]));
  }

  function getUsedCount(unitId: string): number {
    return deckUnits.filter(du => du.unitId === unitId).length;
  }

  function cost(cards: number[]): number {
    return cards.reduce((sum, i) => sum + deploymentCost(deckUnits[i]!, getUnitById), 0);
  }

  function costLabel(cards: number[]) {
    const credits = cost(cards);
    return Number.isFinite(credits) ? credits + ' cr' : 'Choose transport';
  }

  function draft(): DeckData {
    const division = getDivisionById(currentDivisionId);
    return {
      id: deckId, name: nameInput.value.trim() || 'New Deck', divisionId: currentDivisionId,
      units: deckUnits, groups, emblem: emblem.value, description: description.value.trim(),
      activationPoints: division ? calculateActivationPoints(deckUnits, division, getUnitById) : 0,
    };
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

  function usedSlots(category: UnitCategory) {
    return deckUnits.filter(c => getUnitById(c.unitId)?.category === category).length;
  }

  function renderCategoryTabs(): void {
    const tabs = element.querySelector('#category-tabs')!;
    const costs = getDivisionById(currentDivisionId)?.slotCosts;
    tabs.replaceChildren(...CATEGORIES.map((cat, i) => createEl('button', {
      className: `category-tab ${cat === currentCategory ? 'active' : ''}`.trim(),
      dataset: { category: cat, slots: usedSlots(cat) + '/' + (costs?.[cat]?.length ?? 0) },
      title: LABELS[i] + ' · used / available slots',
      attrs: { 'aria-pressed': String(cat === currentCategory) },
      text: cat,
    })));
  }

  function renderUnitLibrary(): void {
    const available = roster();

    // Only show units available in the current division
    const categoryUnits = UNITS.filter(u => !u.transportCapacity && u.category === currentCategory && available.has(u.id));

    const division = getDivisionById(currentDivisionId);
    const occupied = usedSlots(currentCategory);
    const costs = division?.slotCosts[currentCategory] ?? [];
    const nextAP = costs[occupied];
    library.replaceChildren(...categoryUnits.map((unit) => {
      const availability = available.get(unit.id)!;
      const usedCount = getUsedCount(unit.id);
      const totalAvail = availability.maxCards;
      const remaining = totalAvail - usedCount;
      const primaryWeapon = unit.weapons.length > 0 ? getWeaponById(unit.weapons[0]!.weaponId) : undefined;

      const card = createUnitCard(unit, remaining, totalAvail, primaryWeapon ?? null);
      if (division && requiresTransport(unit)) {
        card.title = 'Choose a transport to add this squad. ' + dismountHint;
        const prices = transportOptions(division, unit.id).map(id => getUnitById(id)!.cost);
        card.querySelector('.unit-card-category')!.append(' · ' + prices.length + (prices.length === 1 ? ' transport' : ' transports'));
        if (prices.length) card.querySelector('.unit-card-cost')!.textContent = String(unit.cost + Math.min(...prices))
          + (Math.max(...prices) > Math.min(...prices) ? '+' : '');
      }
      const stock = card.querySelector('.unit-card-availability')!;
      if (!nextAP && remaining) stock.textContent = 'Swap · ' + currentCategory + ' slots full';
      else if (remaining) stock.append(' · ' + nextAP + ' AP');
      const range = forwardDeployRange(unit);
      if (range) card.querySelector('.unit-card-tags')!.append(createEl('span', { className: 'unit-tag', text: forwardLabel(range) }));
      return card;
    }));
    if (!categoryUnits.length) library.append(div('library-empty', 'This division has no cards in this category.'));
  }

  function renderUnitStats(unit: UnitData | null): void {
    const content = element.querySelector('#stats-content')!;
    button('pin-btn').disabled = !unit;

    if (!unit) {
      content.replaceChildren(createEl('p', { className: 'placeholder',
        text: 'Hover over a unit to see stats. Pin it to compare cards.' }));
      return;
    }

    const compare = (value: (unit: UnitData) => string | number) =>
      (pinnedUnit && pinnedUnit !== unit ? value(pinnedUnit) + ' → ' : '') + value(unit);
    content.replaceChildren(
      createStatRow('Name', unit.name),
      createStatRow('Cost', compare(u => u.cost), true),
      createStatRow('Health', compare(u => u.health)),
      createStatRow('Category', compare(u => u.category)),
      ...(unit.isCommander ? [createStatRow('Commander', 'Yes', true)] : []),
      ...(unit.modelCount ? [createStatRow('Strength', compare(u => u.modelCount ?? 1) + ' models'),
        createStatRow('HP per model', compare(u => u.health / (u.modelCount ?? 1)))] : []),
      createSection('Spotting', [
        createStatRow('Optics', compare(u => u.optics)),
        createStatRow('Sight', compare(u => 'up to ' + getVisionRadiusForOptics(u.optics, DEFAULT_MAP_SIZE) + ' m')),
        createStatRow('Stealth', compare(u => u.stealth)),
        createEl('small', {text: sightHint}),
      ]),
      createSection('Speed', [
        createStatRow('Road', compare(u => u.speed.road) + ' km/h'),
        createStatRow('Off-road', compare(u => u.speed.offRoad) + ' km/h'),
      ]),
      createSection('Armor', [
        createStatRow('Front', compare(u => u.armor.front)),
        createStatRow('Side', compare(u => u.armor.side)),
        createStatRow('Rear', compare(u => u.armor.rear)),
        createStatRow('Top', compare(u => u.armor.top)),
      ]),
      createSection('Equipment', unit.weapons.map(w =>
        createStatRow('', w.count + ' × ' + (getWeaponById(w.weaponId)?.name ?? w.weaponId)))),
    );
  }

  function renderPinnedStats(): void {
    const pinnedEl = byId('pinned-stats');
    pinnedEl.classList.toggle('hidden', !pinnedUnit);
    pinnedEl.textContent = pinnedUnit ? 'Pinned · ' + pinnedUnit.name : '';
    byId('pin-btn').textContent = pinnedUnit ? 'Unpin' : 'Pin';
  }

  function renderDeckStrip(): void {
    const strip = element.querySelector('#deck-strip-units')!;
    const starter = getStarterDeckByDivision(currentDivisionId);
    button('db-starter-btn').hidden = !starter;
    if (deckUnits.length === 0) {
      strip.replaceChildren(createEl('p', {}, starter
        ? [createEl('strong', { text: starter.name }), ' · ', starter.description ?? 'Clone to edit the starter']
        : ['Add units from the library above']));
      return;
    }

    strip.replaceChildren(...deckUnits.map((card, index) => {
      const chip = createDeckChip(card, index);
      chip.classList.toggle('in-category', getUnitById(card.unitId)?.category === currentCategory);
      return chip;
    }));
    strip.scrollTop = 0;
  }

  function updateName() {
    byId('deck-id-label').textContent = emblem.value.split(' ')[0] + ' ' + (nameInput.value || 'NEW DECK').toUpperCase();
    element.querySelector<HTMLElement>('.faction-portrait')!.dataset.sigil = emblem.value.split(' ')[0] ?? '';
  }

  function renderAnalysis() {
    byId('deck-groups').replaceChildren(...groups.map((group, index) => {
      const edit = createEl('button', { className: 'group-summary', attrs: { title: 'Edit group' } },
        [createEl('span', { text: group.name }), createEl('strong', { text: costLabel(group.cards) })]);
      edit.onclick = () => editGroup(index);
      return edit;
    }));
    const add = button('db-groups-btn');
    add.hidden = groups.length >= DECK_LIMITS.groups;
    add.disabled = !deckUnits.length;
    const {squads, personnel, armed} = infantryStrength(deckUnits);
    const ranges = new Map<number, number>();
    let forward = 0, mobile = 0, support = 0;
    for (const {unitId, transportId, quantity} of deckUnits) {
      const unit = getUnitById(unitId)!;
      const mount = transportId ? getUnitById(transportId) : undefined;
      if ((mount ?? unit).speed.road >= 75) mobile += quantity;
      if (['ART', 'AIR', 'HEL'].includes(unit.category)) support += quantity;
      const range = forwardDeployRange(unit);
      if (!range) continue;
      forward += quantity;
      ranges.set(range, (ranges.get(range) ?? 0) + quantity);
    }
    const breakdown = [...ranges].sort(([a], [b]) => a - b).map(([m, n]) => n + ' at +' + m / 1000 + ' km').join(' · ');
    const gaps = [!squads && 'infantry', !forward && 'forward deployment', !support && 'air or artillery support'].filter(Boolean);
    const warning = gaps.length ? 'No ' + gaps.join(', ') : '';
    byId('deck-analysis').replaceChildren(...(deckUnits.length ? [
      div('force-counts', squads + ' squads · ' + personnel + ' infantry', createEl('br'), armed + ' armed carriers',
        createEl('br'), forward + ' forward · ' + mobile + ' fast · ' + support + ' support',
        ...(forward ? [createEl('br'), breakdown] : [])),
      div('force-gaps', warning),
    ] : [div('force-counts', 'Add cards to plan your first wave.')]));
    const history = byId('deck-history');
    history.textContent = '';
    try {
      const stats = JSON.parse(localStorage.getItem('stellarSiege_stats_' + deckId) || 'null');
      if (stats) history.textContent = stats.wins + ' wins · ' + stats.losses + ' losses · ' + stats.draws + ' draws';
    } catch { /* Private browsing may restrict local records. */ }
  }

  const resetTrial = addDeckTrial(element, () => validateDeck(draft(), catalog).deck);

  function renderDeck() {
    resetTrial();
    renderDeckStrip();
    renderCategoryTabs();
    renderUnitLibrary();
    const deck = draft();
    // Preview the standard auto-deployment in an unobstructed deployment area.
    const cards = deckUnits.map(card => {
      const unit = getUnitById(card.unitId)!;
      return { category: unit.category, cost: deploymentCost(card, getUnitById), available: card.quantity };
    });
    const opening = starterGroup(cards, GAME_CONSTANTS.STARTING_CREDITS,
      { minX: 0, maxX: 12, minZ: 0, maxZ: 6 }, () => true);
    byId('total-cost').textContent = costLabel(opening.map(item => item.index));
    byId('unit-count').textContent = String(deckUnits.reduce((sum, u) => sum + u.quantity, 0) - opening.length);
    const { error } = validateDeck(deck, catalog);
    for (const id of ['ap-used', 'ap-display']) {
      const total = byId(id);
      total.textContent = String(deck.activationPoints);
      total.style.color = deck.activationPoints > GAME_CONSTANTS.MAX_ACTIVATION_POINTS ? 'var(--red-glow)' : 'var(--amber)';
    }
    byId('deck-warning').textContent = deckUnits.length ? error ?? '' : '';
    for (const id of ['db-save-btn', 'db-test-btn', 'db-share-btn', 'db-copy-btn', 'trial-run']) button(id).disabled = !!error;
    updateName();
    renderAnalysis();
  }

  function clearDeck() {
    if (STARTER_DECKS.some(d => d.name === nameInput.value)) nameInput.value = 'New Deck';
    if (STARTER_DECKS.some(d => d.description === description.value)) description.value = '';
    deckUnits = [];
    groups = [];
    deckId = newId();
    pinnedUnit = hoveredUnit = null;
    renderPinnedStats();
    renderUnitStats(null);
    renderDeck();
  }

  function addCard(unitId: string, transportId?: string) {
    const available = roster();
    const veterancy = Number(rank.value);
    const entry = available.get(unitId)!;
    const quantity = cardStock(entry, veterancy);
    const card = { unitId, veterancy, quantity, ...(transportId && { transportId }) };
    const index = Number(swap.value || popup.dataset.index);
    if (index >= 0) deckUnits[index] = card;
    else deckUnits.push(card);
    popup.classList.add('hidden');
    renderDeck();
  }

  function selectUnit(unitId: string, index = -1) {
    const unit = getUnitById(unitId);
    const division = getDivisionById(currentDivisionId);
    const entry = division?.roster.find(r => r.unitId === unitId);
    if (!unit || unit.transportCapacity || !division || !entry || (index < 0 && getUsedCount(unitId) >= entry.maxCards)) return;
    rank.replaceChildren(...RANKS.map((_, i) => cardStock(entry, i)).flatMap((stock, level) =>
      stock > 0 ? [new Option(`${RANKS[level]} · ${stock} units`, String(level))] : []));
    rank.value = String(deckUnits[index]?.veterancy ?? 0);
    byId('rank-detail').textContent = rank.length > 1 ? 'Higher ranks trade numbers for speed and faster recovery.' : '';
    popup.dataset.addingUnit = unitId;
    popup.dataset.index = String(index);
    const replace = index < 0 && usedSlots(unit.category) >= division.slotCosts[unit.category].length;
    byId('swap-field').hidden = !replace;
    swap.replaceChildren(...(replace ? deckUnits.flatMap((card, i) =>
      getUnitById(card.unitId)?.category === unit.category
        ? [new Option('#' + (i + 1) + ' · ' + labelCard(card), String(i))] : []) : []));
    const transports = transportOptions(division, unitId).flatMap(id => {
      const carrier = getUnitById(id);
      return requiresTransport(unit) && carrier?.transportCapacity ? [carrier] : [];
    });
    if (requiresTransport(unit) && !transports.length) return showNotification('No compatible transport in this division.');
    if (!replace && index < 0 && rank.length === 1 && !transports.length) return addCard(unitId);
    byId('card-title').textContent = unit.name;
    const renderOptions = () => {
      const target = Number(swap.value || popup.dataset.index);
      const current = deckUnits[target]?.transportId;
      byId('transport-options').replaceChildren(...transports.map(u => createTransportOption(u, unit.cost, u.id === current)));
    };
    swap.onchange = renderOptions;
    renderOptions();
    const heading = byId('card-transport-heading');
    heading.hidden = !transports.length;
    const range = forwardDeployRange(unit);
    heading.textContent = 'Choose a transport · Required' + (range ? ' · ' + forwardLabel(range) + ' with any transport' : '');
    const confirm = button('close-transport-popup');
    confirm.hidden = !!transports.length;
    confirm.textContent = replace ? 'Replace card' : index < 0 ? 'Add card' : 'Apply';
    popup.classList.remove('hidden');
    (replace ? swap : rank).focus();
  }

  function removeUnit(index: number) {
    deckUnits.splice(index, 1);
    for (const group of groups) group.cards = group.cards.filter(i => i !== index).map(i => i > index ? i - 1 : i);
    groups = groups.filter(group => group.cards.length);
    renderDeck();
  }

  function saveDeck() {
    const result = validateDeck(draft(), catalog);
    if (!result.deck) return showNotification(result.error);
    const deck = result.deck;
    const savedDecks = loadSavedDecks().filter(d => d.id !== deck.id);
    try {
      localStorage.setItem('stellarSiege_decks', JSON.stringify([...savedDecks, deck]));
    } catch {
      return showNotification('Cannot save on this device. Share a deck code to keep your changes.');
    }
    callbacks.onSaveDeck(deck);
    showNotification('Saved ' + deck.name);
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

  function loadDeck(deck: DeckData, duplicate = false) {
    const result = validateSavedDeck(deck, catalog);
    const editable = result.deck ?? (!duplicate && editableDraft(deck));
    if (!editable) return showNotification(result.error ?? 'Invalid deck');
    if (!result.deck) showNotification('Review this older roster and fix any warnings before saving.');
    deckId = duplicate ? newId() : editable.id;
    nameInput.value = editable.name;
    description.value = editable.description ?? '';
    emblem.value = editable.emblem ?? emblem.options[0]!.value;
    if (emblem.selectedIndex < 0) emblem.selectedIndex = 0;
    deckUnits = editable.units;
    groups = editable.groups ?? [];
    currentDivisionId = editable.divisionId;
    currentFactionId = getDivisionById(currentDivisionId)!.factionId;
    renderFactionSelect();
    renderDivisionSelect();
    renderDeck();
    byId('load-popup').classList.add('hidden');
  }

  function deleteDeck(deckId: string): void {
    const savedDecks = loadSavedDecks();
    const filtered = savedDecks.filter((d: DeckData) => d.id !== deckId);
    localStorage.setItem('stellarSiege_decks', JSON.stringify(filtered));
    showLoadPopup();
  }

  function editGroup(index = groups.length) {
    const dialog = byId('group-popup');
    const name = byId('group-name') as HTMLInputElement;
    const original = groups[index];
    let cards = original?.cards.slice() ?? [];
    name.value = original?.name ?? 'Group ' + (index + 1);
    const refresh = () => {
      const price = cost(cards);
      const waves = Math.ceil(price / GAME_CONSTANTS.INCOME_PER_WAVE);
      byId('group-budget').textContent = cards.length + '/' + DECK_LIMITS.cardsPerGroup + ' cards · ' +
        (Number.isFinite(price) ? price + ' cr · ' + waves + (waves === 1 ? ' wave' : ' waves') + ' from zero' : 'Choose transport');
      button('save-group').disabled = !cards.length || !name.value.trim();
      for (const item of dialog.querySelectorAll<HTMLButtonElement>('[data-group-card]')) {
        const selected = cards.includes(Number(item.dataset.groupCard));
        item.setAttribute('aria-pressed', String(selected));
        item.disabled = !selected && cards.length >= DECK_LIMITS.cardsPerGroup;
      }
    };
    byId('group-cards').replaceChildren(...deckUnits.map((card, i) => {
      const row = createEl('button', { dataset: { groupCard: String(i) } }, [
        createEl('span', { text: labelCard(card) }), createEl('strong', { text: costLabel([i]) }),
      ]);
      row.onclick = () => {
        cards = cards.includes(i) ? cards.filter(n => n !== i) : [...cards, i];
        refresh();
      };
      return row;
    }));
    name.oninput = refresh;
    const close = () => dialog.classList.add('hidden');
    byId('save-group').onclick = () => {
      groups[index] = { name: name.value.trim(), cards };
      renderDeck();
      close();
    };
    byId('delete-group').hidden = !original;
    byId('delete-group').onclick = () => { groups.splice(index, 1); renderDeck(); close(); };
    byId('close-group').onclick = close;
    refresh();
    dialog.classList.remove('hidden');
    name.select();
  }

  function escHandler(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    const dialog = element.querySelector('.transport-popup:not(.hidden), .load-popup:not(.hidden)');
    if (dialog) dialog.classList.add('hidden');
    else callbacks.onBack();
  }

  byId('db-back-btn').addEventListener('click', callbacks.onBack);
  byId('db-groups-btn').onclick = () => editGroup();
  byId('db-starter-btn').onclick = () => {
    const starter = getStarterDeckByDivision(currentDivisionId);
    if (starter) loadDeck(starter, true);
  };
  byId('db-copy-btn').onclick = () => {
    const deck = draft();
    loadDeck({ ...deck, name: deck.name.slice(0, DECK_LIMITS.name - 5) + ' copy' }, true);
    nameInput.select();
  };
  byId('db-test-btn').onclick = () => {
    const result = validateDeck(draft(), catalog);
    if (result.deck) callbacks.onTestDeck?.(result.deck);
  };
  const code = byId('deck-code') as HTMLTextAreaElement;
  byId('db-share-btn').onclick = () => {
    const deck = validateDeck(draft(), catalog).deck;
    if (!deck) return;
    const bytes = new TextEncoder().encode(JSON.stringify({ ...deck, id: 'shared' }));
    code.value = 'SS1.' + btoa(String.fromCharCode(...bytes));
    byId('code-popup').classList.remove('hidden');
    code.select();
  };
  byId('db-copy-code').onclick = async () => {
    code.select();
    try {
      await navigator.clipboard.writeText(code.value);
      showNotification('Copied deck code');
    } catch { showNotification('Press Ctrl+C to copy the selected code'); }
  };
  byId('close-code').onclick = () => byId('code-popup').classList.add('hidden');
  byId('db-import-btn').onclick = () => {
    const input = byId('import-code') as HTMLTextAreaElement;
    const text = input.value.trim();
    if (!text.startsWith('SS1.')) return showNotification('Enter a Stellar Siege deck code');
    try {
      const bytes = Uint8Array.from(atob(text.slice(4)), c => c.charCodeAt(0));
      loadDeck(JSON.parse(new TextDecoder().decode(bytes)), true);
      input.value = '';
    } catch { showNotification('Invalid deck code'); }
  };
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
  emblem.onchange = updateName;
  byId('category-tabs').addEventListener('click', event => {
    const tab = (event.target as HTMLElement).closest<HTMLElement>('.category-tab');
    if (!tab) return;
    currentCategory = tab.dataset.category as UnitCategory;
    renderCategoryTabs();
    renderDeckStrip();
    renderUnitLibrary();
  });
  bindActivation(library, '.unit-card:not([data-unavailable])', card => selectUnit(card.dataset.unitId!));
  function inspect(event: Event) {
    const card = (event.target as HTMLElement).closest<HTMLElement>('.unit-card');
    if (!card || hoveredUnit?.id === card.dataset.unitId) return;
    hoveredUnit = getUnitById(card.dataset.unitId!) ?? null;
    renderUnitStats(hoveredUnit);
  }
  library.addEventListener('mouseover', inspect);
  library.addEventListener('focusin', inspect);
  byId('pin-btn').addEventListener('click', () => {
    pinnedUnit = pinnedUnit ? null : hoveredUnit;
    renderPinnedStats();
    renderUnitStats(hoveredUnit ?? pinnedUnit);
  });
  byId('deck-strip-units').addEventListener('click', event => {
    const remove = (event.target as HTMLElement).closest<HTMLElement>('.remove-btn');
    if (remove) return removeUnit(Number(remove.dataset.removeIndex));
    const target = (event.target as HTMLElement).closest<HTMLElement>('[data-edit-card]');
    if (target) {
      const index = Number(target.dataset.editCard);
      selectUnit(deckUnits[index]!.unitId, index);
    }
  });
  bindActivation(byId('transport-options'), '.transport-option', option => {
    addCard(popup.dataset.addingUnit!, option.dataset.transportId);
  });
  byId('close-transport-popup').addEventListener('click', () => {
    if (popup.dataset.addingUnit && !button('close-transport-popup').hidden) addCard(popup.dataset.addingUnit);
  });
  byId('cancel-card').onclick = () => popup.classList.add('hidden');
  byId('close-load-popup').addEventListener('click', () => byId('load-popup').classList.add('hidden'));
  bindActivation(byId('saved-decks-list'), '.saved-deck-item, .delete-deck', item => {
    if (item.dataset.deleteDeck) deleteDeck(item.dataset.deleteDeck);
    else {
      const deck = loadSavedDecks().find(d => d.id === item.dataset.deckId);
      if (deck) loadDeck(deck);
    }
  });

  return {
    type: ScreenType.Armoury,
    element,
    onEnter() {
      renderFactionSelect();
      renderDivisionSelect();
      renderDeck();
      renderUnitStats(hoveredUnit);
      document.addEventListener('keydown', escHandler);
    },
    onExit() { resetTrial(); document.removeEventListener('keydown', escHandler); },
  };
}

function loadSavedDecks(): DeckData[] {
  try {
    const entries = JSON.parse(localStorage.getItem('stellarSiege_decks') || '[]');
    return Array.isArray(entries)
      ? entries.filter(d => typeof d?.id === 'string' && Array.isArray(d.units) && d.units.every((unit: unknown) => unit))
      : [];
  } catch {
    return [];
  }
}
