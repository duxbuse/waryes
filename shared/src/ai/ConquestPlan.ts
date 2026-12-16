import { GAME_CONSTANTS, type CaptureZone, type UnitCategory } from '../data/types';
import { insideCaptureZone, paysOut } from '../simulation/MatchRules';
import type { PlayerView, Point, Troop } from './PlayerAI';

export function approach(unit: Point, zone: CaptureZone) {
  return Math.hypot(Math.max(0, Math.abs(unit.x - zone.x) - zone.width / 2),
    Math.max(0, Math.abs(unit.z - zone.z) - zone.height / 2));
}

export const isSupport = (unit: Troop) => unit.indirect ?? unit.category === 'ART';

interface Group {
  members: Set<string>;
  task: 'claim' | 'defend' | 'retake';
  priority: number;
  capacity: number;
  roles: Set<UnitCategory>;
  pieces: number;
}

type Mode = 'expand' | 'hold' | 'recover' | 'urgent';

/** One commander in one battle. Never hold mutable capture-zone objects between decisions. */
export class ConquestPlan {
  mode: Mode = 'expand';
  horizon = 0;
  reviews = 0;
  private nextReview = 0;
  readonly groups = new Map<string, Group>();

  review(view: PlayerView, available: ReadonlySet<Troop>, columnSize: number) {
    const now = view.time ?? 0;
    const left = view.secondsLeft ?? 6000;
    const tick = view.rules?.tickSeconds ?? GAME_CONSTANTS.TICK_DURATION;
    const threshold = view.rules?.victoryPoints ?? Infinity;
    const opponent = view.team === 'player' ? 'enemy' : 'player';
    const own = view.score?.[view.team] ?? 0, other = view.score?.[opponent] ?? 0;
    let income = 0, rival = 0;
    for (const z of view.zones) {
      if (!paysOut(z)) continue;
      if (z.owner === view.team) income += z.pointsPerTick;
      else rival += z.pointsPerTick;
    }
    const deadline = (score: number, rate: number) => rate ? Math.max(1, Math.ceil((threshold - score) / rate)) : Infinity;
    let ticks = Math.min(deadline(own, income), deadline(other, rival));
    // A tied score at the threshold never ends conquest.
    if (Number.isFinite(ticks) && own + ticks * income === other + ticks * rival)
      ticks = income === rival ? Infinity : ticks + 1;
    this.horizon = Math.min(left, ticks * tick);
    const lead = own - other + (view.secondsLeft === undefined ? 0 : Math.floor(this.horizon / tick) * (income - rival));
    const mode: Mode = lead < 0 ? (this.horizon <= 240 ? 'urgent' : 'recover') :
      lead > 0 && income >= rival && !view.zones.some(z => z.owner === 'neutral') ? 'hold' : 'expand';
    const task = (z: CaptureZone) => z.owner === view.team ? 'defend' : z.owner === 'neutral' ? 'claim' : 'retake';
    if (now < this.nextReview && this.mode === mode &&
        view.zones.every(z => this.groups.get(z.id)?.task === task(z))) return;
    this.mode = mode;
    this.reviews++;
    this.nextReview = now + 35;

    for (const zone of view.zones) {
      let eta = Infinity;
      for (const u of available) if (u.speed && !isSupport(u))
        eta = Math.min(eta, approach(u, zone) / u.speed);
      const priority = this.value(view, zone, Number.isFinite(eta) ? eta : 0);
      const members = this.groups.get(zone.id)?.members ?? new Set<string>();
      const opposition = view.enemies?.filter(e => approach(e, zone) < 800).length ?? 0;
      const capacity = columnSize + Math.min(columnSize, opposition);
      this.groups.set(zone.id, { members, priority, capacity, pieces: 0, task: task(zone), roles: new Set() });
    }
  }

  rank(zone: CaptureZone) {
    return this.groups.get(zone.id)?.priority ?? 0;
  }

  /** Keep enough free pieces to respond elsewhere when only one flag is open. */
  room(view: PlayerView, zone: CaptureZone, committed: number) {
    const share = Math.ceil(view.units.length / view.zones.length);
    const capacity = this.groups.get(zone.id)!.capacity;
    return Math.max(capacity, share) + capacity - committed;
  }

  /** Keep viable assignments across planning cycles, even when two columns pass each other. */
  assign(view: PlayerView, objectives: CaptureZone[], available: Set<Troop>, columnSize: number,
    incoming: ReadonlyMap<CaptureZone, number>) {
    const teams = new Map<CaptureZone, Troop[]>();
    const best = objectives[0];
    if (!best) return teams;
    const mechanized = view.divisionId === 'sdf_7th_mechanized';
    const add = (z: CaptureZone, u: Troop) => {
      if (!teams.has(z)) teams.set(z, []);
      teams.get(z)!.push(u);
      available.delete(u);
    };
    const sizeAt = (z: CaptureZone) => (teams.get(z)?.length ?? 0) + (incoming.get(z) ?? 0);
    const eta = (u: Troop, z: CaptureZone) => approach(u, z) / (u.speed || 1);
    if (!view.regroup) for (const z of view.zones) {
      const group = this.groups.get(z.id)!;
      if (group.task === 'defend' && paysOut(z)) continue;
      for (const u of available) {
        if (!group.members.has(u.id) || eta(u, z) >= this.horizon) continue;
        const committed = u.destination && insideCaptureZone(z, u.destination.x, u.destination.z);
        if (committed || approach(u, z) === 0 || group.priority >= this.rank(best) * .6) add(z, u);
      }
    }
    // Each committed column reduces the marginal value of sending another.
    const demand = (z: CaptureZone) => {
      const size = sizeAt(z);
      return this.rank(z) / (1 + size / this.groups.get(z.id)!.capacity) ** 2;
    };
    const choices = new Set(view.regroup ? [best] : objectives);
    // Veterans hold local strongpoints. One fast arrival should not draw a
    // whole dispersed column away from the flag each part can defend.
    if (view.divisionId === 'vanguard_1st_veteran' && !view.regroup) {
      for (const unit of available) {
        let target: CaptureZone | undefined;
        let highest = 0;
        for (const z of choices) {
          const travel = eta(unit, z);
          if (travel >= this.horizon || this.room(view, z, sizeAt(z)) <= 0) continue;
          const weight = demand(z) / (1 + travel / GAME_CONSTANTS.WAVE_SECONDS) ** 2;
          if (weight > highest) { highest = weight; target = z; }
        }
        if (target) add(target, unit);
      }
      return teams;
    }
    while (available.size && choices.size) {
      const z = [...choices].reduce((a,b) => demand(a) >= demand(b) ? a : b);
      const size = Math.min(columnSize, this.room(view, z, sizeAt(z)));
      const cost = (u: Troop) => u.destination && insideCaptureZone(z, u.destination.x, u.destination.z)
        ? -1 : eta(u, z);
      const nearest = [...available].filter(u => eta(u, z) < this.horizon).sort((a, b) => cost(a) - cost(b));
      if (!nearest.length || size <= 0) {
        choices.delete(z);
        continue;
      }
      const pair = mechanized ? nearest.filter(u => u.loaded && u.armed).slice(0, 2) : [];
      for (const u of [...pair, ...nearest.filter(u => !pair.includes(u))].slice(0, size)) add(z, u);
    }
    return teams;
  }

  /** Refresh membership from live pieces, including passengers who may dismount between decisions. */
  remember(view: PlayerView, own: Troop[], assigned: Map<Troop, CaptureZone>) {
    for (const group of this.groups.values()) {
      group.pieces = 0;
      group.members.clear();
      group.roles.clear();
    }
    for (const u of own) {
      const point = u.destination ?? u;
      const z = assigned.get(u) ?? view.zones.find(z => insideCaptureZone(z, point.x, point.z));
      if (!z) continue;
      const group = this.groups.get(z.id)!;
      group.pieces++;
      group.members.add(u.id);
      for (const id of u.passengerIds ?? []) group.members.add(id);
      if (isSupport(u) || u.passengerSupportRange) group.roles.add('ART');
      else if (u.loaded || u.canRide) group.roles.add('INF');
      if (u.category && !u.carrier && !isSupport(u)) group.roles.add(u.category);
    }
  }

  needs(zone: CaptureZone, division?: string) {
    const group = this.groups.get(zone.id)!;
    const roles: UnitCategory[] = ['INF'];
    if (division === 'sdf_45th_siege') roles.push('ART');
    else if (division === 'sdf_212th_heavy_armor') roles.unshift('TNK');
    else if (division === 'sdf_101st_airborne') roles.push('HEL');
    else if (division === 'vanguard_10th_scout') roles.unshift('REC');
    else roles.push('REC');
    return roles.filter(role => !group.roles.has(role));
  }

  /** Relative expected score swing. Entering a paying enemy flag denies it immediately. */
  value(view: PlayerView, zone: CaptureZone, eta: number) {
    const controlled = zone.owner === view.team;
    const enemy = !controlled && zone.owner !== 'neutral';
    const disputed = zone.isContested || zone.capturingTeam;
    const paying = paysOut(zone);
    const risk = view.enemies?.filter(e => approach(e, zone) < 800).length ?? 0;
    const remaining = Math.max(0, this.horizon - eta);
    const earn = Math.max(0, remaining - (controlled ? 0 : view.rules?.captureSeconds ?? 3));
    const deny = enemy && paying ? remaining : 0;
    const urgency = this.mode === 'urgent' || this.mode === 'recover';
    let value = zone.pointsPerTick * (earn + deny * (urgency ? 1 : .55));
    if (enemy && urgency && view.difficulty === 'Hard') value *= 1.2;
    if (controlled && paying && !risk) value *= this.mode === 'hold' ? .65 : .35;
    if (view.personality === 'collector' && zone.owner === 'neutral' ||
        view.personality === 'guardian' && controlled ||
        view.personality === 'challenger' && enemy) value *= 1.25;
    switch (view.divisionId) {
      case 'vanguard_10th_scout':
        if (!view.map) value /= zone.pointsPerTick ** 2;
        if (!urgency && disputed) value *= .15;
        break;
      case 'sdf_101st_airborne': if (zone.owner === 'neutral') value *= 1.6; break;
      case 'sdf_7th_mechanized': if (controlled && disputed) value *= 1.4; break;
      case 'vanguard_1st_veteran': if (controlled && !urgency) value *= 1.8; break;
      case 'vanguard_2nd_battle': if (disputed) value *= 1.3; break;
      case 'vanguard_8th_assault': if (disputed) value *= 1.8; break;
      case 'sdf_212th_heavy_armor': if (enemy) value *= 1.4; break;
      case 'sdf_45th_siege': if (controlled && disputed) value *= 1.5; break;
    }
    const riskWeight = this.mode === 'urgent' ? .12 : view.divisionId === 'vanguard_1st_veteran' ? .65 : .35;
    return value / ((1 + risk * riskWeight) * (1 + eta / 240));
  }
}
