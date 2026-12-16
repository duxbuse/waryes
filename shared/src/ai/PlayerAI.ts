import { GAME_CONSTANTS, type Building, type CaptureZone, type DeckData, type DeckUnit, type GameMap, type UnitCategory, type UnitData } from '../data/types';
import { deploymentCost } from '../data/deckRules';
import { isWideMap } from '../data/mapSizes';
import { insideCaptureZone, travelMetresPerSecond } from '../simulation/MatchRules';
import { CommandType, type GameCommand } from '../multiplayer/CommandProtocol';
import type { MatchRules } from '../simulation/MatchRules';
import { ConquestPlan, approach, isSupport } from './ConquestPlan';
import { relayTravelTime, type RelayState } from '../simulation/LostTransmission';
import { objectiveCover } from './ObjectiveCover';

export type Difficulty = 'Easy' | 'Medium' | 'Hard';
export type Personality = 'collector' | 'guardian' | 'challenger';
export interface Point { x: number; z: number }
export interface Troop extends Point {
  id: string;
  ownerId: string;
  speed?: number;
  category?: UnitData['category'] | undefined;
  garrison?: Building | null;
  entering?: Building | null;
  canBreach?: boolean;
  canRide?: boolean;
  carrier?: boolean;
  loaded?: boolean;
  passengerSupportRange?: number;
  passengerIds?: readonly string[] | undefined;
  indirect?: boolean;
  armed?: boolean;
  range?: number;
  returnFireOnly?: boolean;
  destination?: Point | undefined;
}
export interface PlayerView {
  id: string;
  team: 'player' | 'enemy';
  difficulty: Difficulty;
  personality?: Personality;
  time?: number;
  secondsLeft?: number;
  rules?: MatchRules;
  score?: { player: number; enemy: number };
  divisionId?: string;
  units: readonly Troop[];
  sideObjective?: (Point & Partial<Pick<RelayState, 'seconds' | 'phase'>>) | undefined;
  rally?: Point | undefined;
  regroup?: boolean;
  buildings?: readonly Building[];
  map?: GameMap;
  enemyGarrisons?: readonly Building[];
  enemies?: readonly Point[];
  home?: readonly CaptureZone[];
  entries?: readonly Point[];
  entryETA?: ((distance: number) => number) | undefined;
  zones: readonly CaptureZone[];
}

// Use the same priorities for opening selection and replacing losses. These
// entries only rank cards already in the player's own deck.
const priorities: Record<string, string[]> = {
  sdf_7th_mechanized: ['sdf_trooper_mech', 'sdf_stormtrooper_mech', 'sdf_trooper', 'sdf_bastion_mbt_hunter', 'sdf_bastion_mbt_rotary'],
  sdf_212th_heavy_armor: ['sdf_bastion_mbt_hunter', 'sdf_bastion_mbt_rotary', 'sdf_stormtrooper_mech'],
  sdf_45th_siege: ['sdf_bastion_mbt_siege', 'sdf_barrage_launcher', 'sdf_stormtrooper', 'sdf_skysweeper'],
  sdf_101st_airborne: ['sdf_stormtrooper_airborne', 'sdf_falcon_gunship_rotary'],
  vanguard_1st_veteran: ['vanguard_infantry_fusion', 'vanguard_iron_walker_assault'],
  vanguard_2nd_battle: ['vanguard_infantry', 'vanguard_infantry_ion', 'vanguard_hunter_tank', 'vanguard_ion_battery'],
  vanguard_8th_assault: ['vanguard_swift_skimmer_fusion', 'vanguard_infantry_fusion', 'vanguard_raven_hunter'],
  vanguard_10th_scout: ['vanguard_recon_sniper', 'vanguard_swift_skimmer_missile', 'vanguard_hunter_tank_laser', 'vanguard_recon_bike', 'vanguard_infantry_recon'],
};

export function divisionPriority(divisionId: string | undefined, unit: string) {
  const list = divisionId ? priorities[divisionId] : undefined;
  const index = list ? list.indexOf(unit) : -1;
  return index < 0 ? (list?.length ?? 0) : index;
}

export function chooseReinforcement<T extends UnitData>(
  affordable: readonly T[],
  active: readonly { unitType: string }[],
  divisionId?: string,
) {
  const counts = new Map<string, number>();
  for (const { unitType } of active) counts.set(unitType, (counts.get(unitType) ?? 0) + 1);
  const towedReserve = (u: T) => Number(divisionId === 'sdf_7th_mechanized' && u.tags.includes('towed'));
  return affordable.filter(unit => unit.weapons.length > 0 && !unit.transportCapacity)
    .sort((a, b) => towedReserve(a) - towedReserve(b)
      || (counts.get(a.id) ?? 0) - (counts.get(b.id) ?? 0)
      || divisionPriority(divisionId, a.id) - divisionPriority(divisionId, b.id))[0];
}

const intervals = { Easy: 720, Medium: 420, Hard: 240 };

/** A mounted squad spends one card at the combined squad and vehicle price. */
export function purchasePool(cards: readonly DeckUnit[], getUnit: (id: string) => UnitData | undefined) {
  const stock: Record<string, number> = {};
  const choices = cards.flatMap((card, cardIndex) => {
    const { unitId, quantity, transportId } = card;
    const unit = getUnit(unitId);
    const cost = deploymentCost(card, getUnit);
    if (!unit || !Number.isFinite(cost)) return [];
    stock[unitId] = (stock[unitId] ?? 0) + quantity;
    if (!unit.weapons.length) return [];
    return [{ ...unit, cardIndex, quantity, transportId, cost }];
  });
  type Pick = typeof choices[number];
  const available = (pick: Pick) => pick.quantity > 0;
  function spend(pick: Pick) {
    pick.quantity--;
    stock[pick.id]!--;
  }
  return { choices, stock, available, spend };
}

export interface WaveContext {
  distance: number;
  limit?: number;
  secondsLeft: number;
  size?: GameMap['size'];
  needs?: readonly UnitCategory[];
  getRange?: (weaponId: string) => number | undefined;
}

function travelProfile(unit: UnitData & { transportId?: string | undefined },
  getUnit: (id: string) => UnitData | undefined, context?: Pick<WaveContext, 'size' | 'getRange'>) {
  const mover = unit.transportId ? getUnit(unit.transportId)! : unit;
  const speed = travelMetresPerSecond(mover.speed.road, context?.size);
  const role = unit.tags.includes('indirect_fire') ? 'ART' : unit.category;
  const reach = role === 'ART' ? supportDistance(context?.getRange?.(unit.weapons[0]!.weaponId) ?? 0) : 0;
  return { role, eta: (distance: number) => distance > reach ? (distance - reach) / speed : 0 };
}

/** Price the first arrival from cards the commander can still buy this wave. */
export function waveETA(deck: DeckData, credits: number, getUnit: (id: string) => UnitData | undefined,
  context: Pick<WaveContext, 'size' | 'getRange'>) {
  const options = purchasePool(deck.units, getUnit).choices
    .filter(u => u.quantity && u.cost <= credits).map(u => travelProfile(u, getUnit, context));
  return (distance: number) => GAME_CONSTANTS.REINFORCEMENT_DELAY_SECONDS +
    Math.min(...options.map(o => o.eta(distance)));
}

/** Reserve stock and money locally as all these orders enter the same simulation tick. */
export function planWave(
  credits: number, remaining: Record<string, number>, getUnit: (id: string) => UnitData | undefined,
  active: readonly { unitType: string }[], divisionId: string | undefined, canSave: boolean, deck?: DeckData,
  context?: WaveContext,
) {
  const cards = deck?.units ?? Object.entries(remaining).map(([unitId, quantity]) => ({ unitId, quantity, veterancy: 0 }));
  const pool = purchasePool(cards, getUnit);
  const needs = [...(context?.needs ?? [])];
  const deadline = context?.secondsLeft ?? Infinity;
  const choices = pool.choices.map(unit => {
    const { role, eta } = travelProfile(unit, getUnit, context);
    return { ...unit, role, travel: eta(context?.distance ?? 0) };
  });
  const deployed = [...active];
  const choose = (options: typeof choices) => {
    const role = needs.find(need => options.some(u => u.role === need));
    return chooseReinforcement(role ? options.filter(u => u.role === role) : options, deployed, divisionId);
  };
  const wave: { id: string; cardIndex?: number }[] = [];
  let firstArrival = Infinity;
  while (credits > 0 && wave.length < (context?.limit ?? Infinity)) {
    const delay = (wave.length + 1) * GAME_CONSTANTS.REINFORCEMENT_DELAY_SECONDS;
    const options = choices.filter(u => pool.available(u) && u.travel + delay < deadline);
    const pick = choose(options);
    if (!pick) break;
    const requested = needs.includes(pick.role);
    if (canSave && pick.cost > credits && (requested || divisionPriority(divisionId, pick.id) === 0)) {
      const wait = Math.ceil((pick.cost - credits) / GAME_CONSTANTS.INCOME_PER_WAVE) * GAME_CONSTANTS.WAVE_SECONDS;
      if (wait + delay + pick.travel < deadline) {
        // Bank the whole payout only if both requested roles can still arrive together.
        if (requested && wave.length === 1 && wait + firstArrival < deadline) return [];
        break;
      }
    }
    const next = pick.cost <= credits ? pick : choose(options.filter(u => u.cost <= credits));
    if (!next) break;
    const filled = needs.indexOf(next.role);
    if (filled >= 0) needs.splice(filled, 1);
    if (!wave.length) firstArrival = delay + next.travel;
    credits -= next.cost;
    pool.spend(next);
    deployed.push({ unitType: next.id });
    wave.push({ id: next.id, ...(deck && { cardIndex: next.cardIndex }) });
  }
  return wave;
}

function distance(a: Point, b: Point) {
  return Math.hypot(a.x - b.x, a.z - b.z);
}

function destination(zone: CaptureZone) {
  return { targetX: zone.objectiveX ?? zone.x, targetZ: zone.objectiveZ ?? zone.z };
}

const supportDistance = (range: number) => range * .8;

/** Use public objectives, friendly troops and only observed enemy garrisons. */
export function planOrders(view: PlayerView, strategy = new ConquestPlan()) {
  const orders: GameCommand[] = [];
  const own = view.units.filter((u) => u.ownerId === view.id);
  const zones = [...view.zones];
  const behind = view.score && view.score[view.team] < view.score[view.team === 'player' ? 'enemy' : 'player'];
  const scout = view.divisionId === 'vanguard_10th_scout';
  const rapid = scout || view.divisionId === 'sdf_101st_airborne';
  const mechanized = view.divisionId === 'sdf_7th_mechanized';
  const heavy = view.divisionId === 'sdf_212th_heavy_armor';
  const assault = view.divisionId === 'vanguard_8th_assault';
  const map = isWideMap(view.map?.size) ? view.map : undefined;
  const command = { tick: 0, playerId: view.id };
  const available = new Set(own.filter(u => !u.garrison && !u.entering && (u.loaded || u.armed !== false)));
  const fightingCarrier = (u: Troop) => mechanized && u.carrier && u.armed;
  const contact = (u: Troop) => {
    const radius = fightingCarrier(u) ? Math.max(850, u.range ?? 0) : rapid ? 1000 : 850;
    return view.enemies?.some(e => distance(u, e) <= radius);
  };
  const contested = (z: CaptureZone) => z.owner !== view.team || z.isContested || z.capturingTeam;
  const columnSize = heavy || assault ? 4 : scout ? 2 : 3;
  strategy.review(view, available, columnSize);
  zones.sort((a, b) => strategy.rank(b) - strategy.rank(a));
  // The 7th leaves a guard on quiet flags. Once two squads are contesting
  // a stalemate, keep their support but send new columns to other fronts.
  const guards = own.filter(s => s.canRide && !isSupport(s));
  const guardAt = (z: CaptureZone) => guards.find(s => insideCaptureZone(z, s.x, s.z));
  const fronts = zones.filter(contested);
  const front = fronts[0] ?? zones[0];
  const relief = mechanized && map ? fronts.filter(z =>
    !z.isContested || guards.filter(s => insideCaptureZone(z, s.x, s.z)).length < 2) : fronts;
  const frontsToReach = relief.length ? relief : fronts;
  const objectives = mechanized && map && fronts.length ? zones.filter(z => {
    if (contested(z)) return frontsToReach.includes(z);
    const squad = guardAt(z);
    return !squad || contact(squad);
  }) : zones;
  const incoming = new Map<CaptureZone, number>();
  const assigned = new Map<Troop, CaptureZone>();
  const usable = ({ building }: { building?: Building }) =>
    !building || (!building.destroyed && !view.enemyGarrisons?.includes(building));
  // Respect the current route across long drives. Release passengers on contact
  // or arrival and let armed carriers cover the last stretch.
  for (const unit of available) {
    if (!unit.loaded) continue;
    const goal = unit.destination;
    const arrived = (z: CaptureZone) => insideCaptureZone(z, unit.x, unit.z);
    // Fast carriers can complete a move and capture between decisions.
    const route = goal ? zones.find(z => (contested(z) || objectives.includes(z)) && insideCaptureZone(z, goal.x, goal.z)) :
      map && objectives.find(z => arrived(z) && objectiveCover(map, z).some(usable) && !guardAt(z));
    const supportGoal = route ?? front;
    const drop = unit.passengerSupportRange && supportGoal
      ? distance(unit, supportGoal) <= supportDistance(unit.passengerSupportRange)
      : route && map && approach(unit, route) <= (rapid ? 150 : 600) && objectiveCover(map, route).some(usable);
    if (!drop && !(route ? arrived(route) : fronts.some(arrived)) && !contact(unit)) {
      if (route && !view.rally && approach(unit, route) < strategy.horizon * (unit.speed || 1)) {
        incoming.set(route, (incoming.get(route) ?? 0) + 1);
        available.delete(unit);
      }
      continue;
    }
    available.delete(unit);
    const order = { ...command, unitIds: [unit.id] };
    orders.push({ ...order, type: CommandType.Unload });
    const target = route ?? objectives[0];
    orders.push(unit.armed && !drop && target && !arrived(target)
      ? { ...order, type: CommandType.AttackMove, ...destination(target) }
      : { ...order, type: CommandType.Stop });
  }
  const buildings = view.buildings ?? [];
  const guard = (b: Building, z: CaptureZone) => (map || z.owner === view.team) && insideCaptureZone(z, b.x, b.z);
  const held = new Map<CaptureZone, Troop>();
  for (const unit of own) {
    const building = unit.garrison ?? unit.entering;
    if (!building) continue;
    const zone = zones.find(z => guard(building, z));
    if (zone) held.set(zone, unit);
    else if (unit.garrison) orders.push({ ...command, type: CommandType.Ungarrison, unitIds: [unit.id] });
    else available.add(unit);
  }
  for (const building of view.enemyGarrisons ?? []) {
    if (available.size < 2) break;
    const support = [...available].find(u => u.canBreach &&
      (u.category === 'AIR' || (isSupport(u) && (!u.range || distance(u, building) <= u.range))));
    if (!support) continue;
    available.delete(support);
    orders.push({ ...command, type: CommandType.Attack, buildingId: String(buildings.indexOf(building)), unitIds: [support.id] });
  }
  if (view.divisionId === 'sdf_101st_airborne') {
    for (const zone of zones) {
      if (!zone.isContested) continue;
      const aircraft = [...available].filter(u => !u.carrier && (u.category === 'HEL' || u.category === 'AIR'))
        .sort((a, b) => distance(a, zone) - distance(b, zone))[0];
      if (!aircraft) break;
      available.delete(aircraft);
      orders.push({ ...command, type: CommandType.AttackMove, unitIds: [aircraft.id], ...destination(zone) });
    }
  }
  // Artillery can support the advance from outside the scoring area.
  if (front) for (const unit of available) {
    if (!isSupport(unit) || !unit.range) continue;
    available.delete(unit);
    assigned.set(unit, front);
    const range = supportDistance(unit.range);
    const separation = distance(unit, front);
    if (separation <= range) {
      if (unit.destination) orders.push({ ...command, type: CommandType.Stop, unitIds: [unit.id] });
    } else {
      const targetX = front.x + (unit.x - front.x) * range / separation;
      const targetZ = front.z + (unit.z - front.z) * range / separation;
      if (!unit.destination || Math.hypot(unit.destination.x - targetX, unit.destination.z - targetZ) > 1)
        orders.push({ ...command, type: CommandType.AttackMove, unitIds: [unit.id], targetX, targetZ });
    }
  }
  // Occupy cover during the approach, even before the flag changes hands.
  for (const z of zones) {
    if (held.has(z) || (!map && (available.size < 4 || z.owner !== view.team))) continue;
    const squad = [...available].filter(u => (u.canRide ?? u.category === 'INF') && !u.carrier &&
      approach(u, z) < (map ? 800 : 300)).sort((a, b) => distance(a, z) - distance(b, z))[0];
    if (!squad) continue;
    const shelters = map ? objectiveCover(map, z) : buildings.filter(b => b.garrisonCapacity && guard(b, z))
      .map(building => ({ x: building.x, z: building.z, building, bonus: 0 }));
    const cover = shelters.filter(usable)
      .sort((a, b) => distance(a, squad) - a.bonus - distance(b, squad) + b.bonus)[0];
    if (!cover) continue;
    available.delete(squad);
    held.set(z, squad);
    assigned.set(squad, z);
    if (cover.building)
      orders.push({ ...command, type: CommandType.Garrison, buildingId: String(buildings.indexOf(cover.building)), unitIds: [squad.id] });
    else if (distance(squad, cover) > 4 && (!squad.destination || distance(squad.destination, cover) > 1))
      orders.push({ ...command, type: CommandType.Move, targetX: cover.x, targetZ: cover.z, unitIds: [squad.id] });
  }
  if (map) {
    // Spotters let the escorts engage first, breaking concealment at close range.
    const spotters = new Set(held.values());
    for (const unit of own) {
      if (!unit.canRide || (!scout && unit.category !== 'REC')) continue;
      const wait = spotters.has(unit) && !view.enemies?.some(e => distance(unit, e) <= Math.max(450, (unit.range ?? 0) * .85));
      if (!!unit.returnFireOnly !== wait)
        orders.push({ ...command, type: CommandType.SetReturnFireOnly, value: wait, unitIds: [unit.id] });
    }
    for (const [zone, squad] of held) {
      if (!mechanized && (!scout || behind) && !contested(zone) && !contact(squad)) continue;
      const escort = [...available].filter(u => u.carrier && u.armed && !u.loaded && distance(u, squad) <= 1400)
        .sort((a, b) => distance(a, squad) - distance(b, squad))[0];
      if (!escort) continue;
      available.delete(escort);
      assigned.set(escort, zone);
      if (distance(escort, squad) > (escort.range ?? 1000) * .8)
        orders.push({ ...command, type: CommandType.AttackMove, targetX: squad.x, targetZ: squad.z, unitIds: [escort.id] });
      else if (escort.destination) orders.push({ ...command, type: CommandType.Stop, unitIds: [escort.id] });
    }
  }
  // Keep one defender at home and at flags the column is leaving behind.
  for (const z of view.zones) {
    if (held.has(z) || (!view.home?.includes(z) && objectives.includes(z))) continue;
    const defender = [...available].find(u => u.canRide && insideCaptureZone(z, u.x, u.z));
    if (defender) {
      available.delete(defender);
      assigned.set(defender, z);
      if (defender.destination) orders.push({ ...command, type: CommandType.Stop, unitIds: [defender.id] });
    } else if (!incoming.has(z) && frontsToReach.includes(z)) {
      const ride = [...available].filter(u => u.loaded).sort((a, b) => distance(a, z) - distance(b, z))[0];
      if (!ride) continue;
      available.delete(ride);
      assigned.set(ride, z);
      orders.push({ ...command, type: fightingCarrier(ride) ? CommandType.AttackMove : CommandType.Move,
        unitIds: [ride.id], ...destination(z) });
    }
  }
  // Keep the vehicle still while a nearby squad boards. Avoid a pickup loop
  // after unloading by walking short approaches and staying on foot in contact.
  const rides = own.filter(u => u.carrier && !u.loaded && (!u.armed || available.has(u)) && !contact(u));
  if (frontsToReach.length) {
    for (const squad of available) {
      if (!squad.canRide || contact(squad) || fronts.some(z => approach(squad, z) < 900)) continue;
      const ride = rides.filter(u => distance(u, squad) <= Math.min(90, (squad.speed ?? 15) * 5))
        .sort((a, b) => distance(a, squad) - distance(b, squad))[0];
      if (!ride) continue;
      rides.splice(rides.indexOf(ride), 1);
      available.delete(ride);
      available.delete(squad);
      orders.push({ ...command, type: CommandType.Stop, unitIds: [ride.id] });
      orders.push({ ...command, type: CommandType.Mount, unitIds: [squad.id], targetUnitId: ride.id });
    }
  }
  // Keep a spare and return at most one isolated, empty truck per decision.
  const trucks = rides.filter(u => !u.armed);
  const surplus = trucks.find(u => !own.some(s => s.canRide && distance(s, u) < 600));
  if (trucks.length > 1 && surplus)
    orders.push({ ...command, type: CommandType.SellTransport, unitIds: [surplus.id] });
  const relay = view.sideObjective;
  if (relay && available.size >= (behind ? 1 : 9)) {
    const eta = (u: Troop) => distance(u, relay) / Math.max(0.1, u.speed ?? 1);
    const runner = [...available].sort((a, b) => eta(a) - eta(b))[0]!;
    if (eta(runner) <= Math.min(strategy.horizon, relayTravelTime(relay))) {
      available.delete(runner);
      if (distance(runner, relay) > 2 && (!runner.destination || distance(runner.destination, relay) > 1))
        orders.push({ ...command, type: CommandType.Move, unitIds: [runner.id], targetX: relay.x, targetZ: relay.z });
    }
  }
  if (view.rally) {
    const { x, z } = view.rally;
    const regroup = [...available].filter(u => distance(view.rally!, u) > 8);
    if (regroup.length) orders.push({ ...command, type: CommandType.Move, unitIds: regroup.map(u => u.id), targetX: x, targetZ: z });
    available.clear();
  }
  // Retake a single flank with a regrouped wave instead of dividing a depleted army.
  if (view.regroup && available.size) {
    const travel = (z: CaptureZone) => [...available].reduce((sum,u) => sum + distance(u,z),0);
    objectives.sort((a,b) => a.pointsPerTick-b.pointsPerTick || travel(a)-travel(b));
  }
  for (const [zone, group] of strategy.assign(view, objectives, available, columnSize, incoming)) {
    const outside: Troop[] = [];
    for (const u of group) {
      assigned.set(u, zone);
      if (u.destination && insideCaptureZone(zone, u.destination.x, u.destination.z)) continue;
      if (!insideCaptureZone(zone, u.x, u.z)) outside.push(u);
      else if (u.destination) orders.push({ ...command, type: CommandType.Stop, unitIds: [u.id] });
    }
    const move = { ...command, ...destination(zone) };
    const drivers = outside.filter(u => u.loaded && !fightingCarrier(u));
    const escorts = outside.filter(u => !u.loaded || fightingCarrier(u));
    // Keep a runner moving even when the rest of the group stops outside the scoring area.
    if (escorts.length && group.length === outside.length && (!mechanized || !outside.some(u => u.loaded))) {
      const travelTime = (u: Troop) =>
        Math.hypot(u.x - move.targetX, u.z - move.targetZ) / Math.max(0.1, u.speed ?? 1);
      escorts.sort((a, b) => travelTime(a) - travelTime(b));
      drivers.push(escorts.shift()!);
    }
    if (drivers.length) orders.push({ ...move, type: CommandType.Move, unitIds: drivers.map(u => u.id) });
    if (escorts.length) orders.push({ ...move, type: CommandType.AttackMove, unitIds: escorts.map(u => u.id) });
  }
  // Reinforcements start at the map edge, often many minutes from the lead
  // scout. Cover closer gaps before sending another wave down the same road.
  strategy.remember(view, own, assigned);
  let objective = objectives[0];
  const room = (z: CaptureZone) => strategy.room(view, z, strategy.groups.get(z.id)!.pieces);
  if (view.entries?.length && !view.regroup) {
    let best = -Infinity;
    for (const z of frontsToReach) {
      const target = { x: z.objectiveX ?? z.x, z: z.objectiveZ ?? z.z };
      const travel = Math.min(...view.entries.map(p => distance(p, target)));
      if (room(z) <= 0) continue;
      const eta = view.entryETA?.(travel) ?? travel / 70;
      const priority = strategy.value(view, z, eta) / (1 + strategy.groups.get(z.id)!.pieces);
      if (priority > best) {
        objective = z;
        best = priority;
      }
    }
  }
  const needs = objective ? strategy.needs(objective, view.divisionId) : [];
  const waveLimit = objective ? Math.max(0, room(objective)) : 0;
  return { orders, needs, waveLimit, nextDecisionTicks: intervals[view.difficulty], objective };
}
