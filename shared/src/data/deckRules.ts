import { DECK_LIMITS, GAME_CONSTANTS, type DeckData, type DeckUnit, type DivisionData,
  type DivisionRosterEntry, type UnitCategory, type UnitData } from './types';

interface Catalog {
  getDivisionById(id: string): DivisionData | undefined;
  getUnitById(id: string): UnitData | undefined;
}

export function cardStock(entry: DivisionRosterEntry, veterancy: number): number {
  const tier = (['trained', 'veteran', 'elite'] as const)[veterancy];
  return tier ? entry.availability[tier] : 0;
}

/** The INF tab also contains vehicles, and foot teams can occupy other tabs. */
export function requiresTransport(unit: UnitData | null | undefined): boolean {
  return !!unit?.canBeTransported && !unit.transportCapacity;
}

export function deploymentCost(card: DeckUnit, getUnitById: Catalog['getUnitById']): number {
  const unit = getUnitById(card.unitId);
  if (!unit || unit.transportCapacity || requiresTransport(unit) !== !!card.transportId) return Infinity;
  if (!card.transportId) return unit.cost;
  const mount = getUnitById(card.transportId);
  return mount?.transportCapacity ? unit.cost + mount.cost : Infinity;
}

/** Each division defines the mounts for each of its squads. */
export function transportOptions(division: DivisionData, unitId: string): readonly string[] {
  return division.roster.find(entry => entry.unitId === unitId)?.transportOptions ?? [];
}

function priceCards(units: readonly DeckUnit[], division: DivisionData, getUnitById: Catalog['getUnitById']) {
  const slots = new Map<UnitCategory, number>();
  let points = 0;
  let overflow: UnitCategory | undefined;
  for (const card of units) {
    const unit = getUnitById(card.unitId);
    if (!unit) return { points: Infinity, overflow };
    const costs = division.slotCosts[unit.category];
    const index = slots.get(unit.category) ?? 0;
    if (index >= costs.length) overflow = unit.category;
    points += costs[index] ?? costs.at(-1) ?? Infinity;
    slots.set(unit.category, index + 1);
  }
  return { points, overflow };
}

export function calculateActivationPoints(units: readonly DeckUnit[], division: DivisionData, getUnitById: Catalog['getUnitById']) {
  return priceCards(units, division, getUnitById).points;
}

type Validation = { deck: DeckData; error?: never } | { deck?: never; error: string };

function label(value: unknown, limit: number): value is string {
  return typeof value === 'string' && value.length <= limit && value.trim().length > 0;
}

/** Rebuild from whitelisted fields so the same legal deck loads in every runtime. */
export function validateDeck(value: unknown, data: Catalog): Validation {
  const input = value as DeckData;
  if (!label(input?.id, 128) || !label(input.name, DECK_LIMITS.name)) return { error: 'Invalid deck ID or name' };
  const division = data.getDivisionById(input.divisionId);
  if (!division) return { error: 'Unknown division' };
  const max = GAME_CONSTANTS.MAX_ACTIVATION_POINTS;
  if (!Array.isArray(input.units) || input.units.length < 1 || input.units.length > max)
    return { error: 'Invalid deck size' };
  const units: DeckUnit[] = [];
  const used = new Map<string, number>();
  for (const card of input.units) {
    const entry = division.roster.find(r => r.unitId === card?.unitId);
    const unit = entry && data.getUnitById(entry.unitId);
    if (!entry || !unit || unit.transportCapacity) return { error: 'Card outside division roster' };
    const { unitId, quantity, veterancy, transportId } = card;
    const count = (used.get(unitId) ?? 0) + 1;
    if (count > entry.maxCards) return { error: 'Too many cards for ' + unit.name };
    if (!Number.isInteger(veterancy) || !Number.isInteger(quantity) || quantity < 1 || !(quantity <= cardStock(entry, veterancy)))
      return { error: 'Invalid stock or veterancy for ' + unit.name };
    if (requiresTransport(unit) && !transportId) return { error: 'Choose a transport for ' + unit.name };
    if (transportId != null && (!requiresTransport(unit) || !transportOptions(division, unitId).includes(transportId)
        || !(data.getUnitById(transportId)?.transportCapacity ?? 0)))
      return { error: 'Invalid transport for ' + unit.name };
    used.set(unitId, count);
    units.push({ unitId, quantity, veterancy, ...(transportId && { transportId }) });
  }
  const { points: activationPoints, overflow } = priceCards(units, division, data.getUnitById);
  if (activationPoints > max) return { error: 'Deck exceeds ' + max + ' activation points' };
  if (overflow) return { error: overflow + ' slots full' };
  const deck: DeckData = { id: input.id, name: input.name.trim(), divisionId: division.id, units, activationPoints };
  for (const key of ['description', 'emblem'] as const) {
    const text = input[key];
    if (text === undefined) continue;
    if (typeof text !== 'string' || text.length > DECK_LIMITS[key]) return { error: 'Invalid deck ' + key };
    deck[key] = text;
  }
  if (input.groups !== undefined) {
    if (!Array.isArray(input.groups) || input.groups.length > DECK_LIMITS.groups) return { error: 'Invalid deployment groups' };
    deck.groups = [];
    for (const group of input.groups) {
      if (!label(group?.name, DECK_LIMITS.groupName) || !Array.isArray(group.cards)
          || !group.cards.length || group.cards.length > DECK_LIMITS.cardsPerGroup
          || new Set(group.cards).size !== group.cards.length || group.cards.some(i => !Number.isInteger(i) || !units[i]))
        return { error: 'Invalid deployment group' };
      deck.groups.push({ name: group.name.trim(), cards: [...group.cards] });
    }
  }
  return { deck };
}

/** Older saves stored extra rows for the same mounts. Only collapse exact matches. */
export function validateSavedDeck(value: unknown, data: Catalog): Validation {
  const input = value as DeckData;
  if (!Array.isArray(input?.units) || input.units.length > GAME_CONSTANTS.MAX_ACTIVATION_POINTS
      || !input.units.some(card => data.getUnitById(card?.unitId)?.transportCapacity))
    return validateDeck(input, data);
  const error = 'Review transports in the Armoury';
  const units: DeckUnit[] = [];
  const balance = new Map<string, number>();
  const indices: number[] = [];
  for (const card of input.units) {
    if (!Number.isInteger(card?.quantity) || card.quantity < 1) return { error };
    if (data.getUnitById(card.unitId)?.transportCapacity) {
      if (card.transportId != null) return { error };
      balance.set(card.unitId, (balance.get(card.unitId) ?? 0) + card.quantity);
      indices.push(-1);
    } else {
      if (card.transportId) balance.set(card.transportId, (balance.get(card.transportId) ?? 0) - card.quantity);
      indices.push(units.length);
      units.push(card);
    }
  }
  if ([...balance.values()].some(count => count !== 0)) return { error };
  const groups = Array.isArray(input.groups) ? input.groups.map(g => ({
    name: g?.name, cards: Array.isArray(g?.cards) ? g.cards.map(i => Number.isInteger(i) ? indices[i] : -1) : [],
  })) : input.groups;
  return validateDeck({ ...input, units, groups }, data);
}
