import { describe, expect, it } from 'vitest';
import { ConquestPlan } from '@shared/ai/ConquestPlan';
import { planOrders, type PlayerView, type Troop } from '@shared/ai/PlayerAI';
import type { CaptureZone } from '@shared/data/types';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import { getMatchRules } from '@shared/simulation/MatchRules';

function flag(id: string, x: number, pointsPerTick: number, owner: CaptureZone['owner'] = 'neutral'): CaptureZone {
  return { id, name: id, x, z: 0, width: 200, height: 200, owner, pointsPerTick, captureProgress: 0 };
}
const rider: Troop = { id: 'a', ownerId: 'cpu', x: 0, z: 0, speed: 50, armed: true, loaded: true, carrier: true };
function view(zones: CaptureZone[], units: Troop[] = [rider]): PlayerView {
  return { id: 'cpu', team: 'player', difficulty: 'Medium', zones, units, time: 0, secondsLeft: 600,
    score: { player: 0, enemy: 0 }, rules: getMatchRules('xl', { victoryPoints: 1000 }) };
}

describe('conquest strategy', () => {
  it('projects the victory deadline from paying flags and switches immediately when the lead is no longer safe', () => {
    const theirs = flag('A', 2000, 4, 'enemy');
    const ours = flag('B', 0, 6, 'player');
    const game = { ...view([ours, theirs]), score: { player: 850, enemy: 800 } };
    const plan = new ConquestPlan();
    planOrders(game, plan);
    expect(plan.horizon).toBe(100);
    expect(plan.mode).toBe('hold');
    ours.isContested = true;
    planOrders({ ...game, time: 7, secondsLeft: 593 }, plan);
    expect(plan.horizon).toBe(200);
    expect(plan.mode).toBe('urgent');
    theirs.capturingTeam = 'player';
    planOrders({ ...game, time: 14, secondsLeft: 586 }, plan);
    expect(plan.horizon).toBe(586);
  });

  it('prefers more payable ticks over the largest reward and discounts a crowded approach', () => {
    const high = flag('A', 24100, 6), mid = flag('B', 6100, 4), low = flag('C', 3100, 2);
    const game = view([high, mid, low]);
    expect(planOrders(game).objective).toBe(mid);
    const enemies = [mid, mid, mid];
    expect(planOrders({ ...game, enemies }).objective).toBe(low);
    expect(planOrders({ ...game, secondsLeft: 95 }).objective).toBe(low);
  });

  it('will deny imminent scoring even when there is too little time to finish a capture', () => {
    const theirs = flag('A', 550, 1, 'enemy');
    const game = view([flag('B', 600, 6), theirs]);
    const plan = new ConquestPlan();
    expect(planOrders({ ...game, secondsLeft: 10 }, plan).objective).toBe(theirs);
    expect(plan.mode).toBe('urgent');
  });

  it('continues planning when both sides reach the score target together', () => {
    const game = view([flag('A', 0, 3, 'player'), flag('B', 5000, 3, 'enemy')]);
    const plan = new ConquestPlan();
    planOrders({ ...game, score: { player: 1000, enemy: 1000 } }, plan);
    expect(plan.horizon).toBe(600);
  });

  it('cancels a stale order that would take a newly assigned guard away', () => {
    const unit = { ...rider, loaded: false, destination: { x: 2300, z: 0 } };
    const plan = planOrders(view([flag('A', 0, 4)], [unit]));
    expect(plan.orders).toMatchObject([{ type: CommandType.Stop, unitIds: [unit.id] }]);
  });

  it('keeps a group together through small priority shifts and releases it after a capture', () => {
    const a = flag('A', 5000, 4), b = flag('B', -5000, 3);
    const team = ['a','b','c'].map(id => ({ ...rider, id, loaded: false }));
    const game = view([a,b], team);
    const plan = new ConquestPlan();
    const first = planOrders(game, plan);
    expect(first.orders.flatMap(o => o.unitIds)).toHaveLength(3);
    expect(first.orders.every(o => o.targetX === a.x)).toBe(true);
    const driving = team.map(u => ({ ...u, destination: a, x: 500 }));
    b.pointsPerTick = 5;
    const next = planOrders({ ...game, time: 42, units: driving }, plan);
    expect(next.orders).toEqual([]);
    expect(plan.groups.get('A')?.members.size).toBe(3);
    a.owner = 'player';
    const reassigned = planOrders({ ...game, time: 49, units: driving.slice(1) }, plan);
    expect(reassigned.orders.flatMap(o => o.unitIds)).toHaveLength(2);
    expect(reassigned.orders.every(o => o.targetX === b.x)).toBe(true);
    expect(plan.groups.get('B')?.members.size).toBe(2);
    expect(plan.groups.get('A')?.members.size).toBe(0);
  });

  it('abandons a distant delivery when only a close flag can change the result', () => {
    const a = flag('A', 22000, 6), b = flag('B', 1500, 1);
    const game = view([a, b], [{ ...rider, destination: a }]);
    const plan = new ConquestPlan();
    planOrders(game, plan);
    const final = planOrders({ ...game, time: 540, secondsLeft: 60 }, plan);
    expect(final.orders).toMatchObject([{ type: CommandType.Move, unitIds: ['a'], targetX: b.x }]);
  });

  it('accounts for an incoming squad when choosing the next wave and keeps commanders independent', () => {
    const zone = flag('A', 5000, 2);
    const plan = new ConquestPlan();
    const incoming = { ...rider, destination: zone, passengerIds: ['squad'] };
    const first = planOrders(view([zone], [incoming]), plan);
    expect(first.needs).not.toContain('INF');
    expect(plan.groups.get('A')?.members.has('squad')).toBe(true);
    const empty = planOrders(view([zone], []));
    expect(empty.needs).toContain('INF');
    expect(plan.groups.get('A')?.members.has('squad')).toBe(true);
  });

  it('leaves an expired diversion alone when no runner can reach it in time', () => {
    const game = view([flag('A', 2000, 2)]);
    const relay = { x: -1000, z: 0, seconds: 25, phase: 'active' as const };
    const plan = planOrders({ ...game, sideObjective: relay, score: { player: 0, enemy: 10 } });
    expect(plan.orders[0]?.targetX).toBe(2000);
  });

  it('keeps a full group on its task and sends the next arrivals to an unstaffed flag', () => {
    const busy = flag('A', 5000, 4), empty = flag('B', -5000, 3);
    const group = ['a','b','c'].map(id => ({ ...rider, id, loaded: false }));
    const plan = new ConquestPlan();
    planOrders(view([busy, empty], group), plan);
    const force = [...group.map(u => ({ ...u, destination: busy })), { ...rider, id: 'fresh' }];
    const orders = planOrders({ ...view([busy, empty], force), time: 7 }, plan).orders;
    expect(orders).toMatchObject([{ unitIds: ['fresh'], targetX: empty.x }]);
    expect(plan.reviews).toBe(1);
  });

  it('does not restart a support route to the same position at each decision', () => {
    const unit = { ...rider, loaded: false, category: 'ART' as const, range: 5000, destination: { x: 2000, z: 0 } };
    expect(planOrders(view([flag('A', 6000, 3)], [unit])).orders).toEqual([]);
  });

  it('spreads a reserve when one of three fronts already has two incoming columns', () => {
    const full = flag('A', 5000, 4), west = flag('B', -5000, 4), east = flag('C', 6000, 4);
    const inbound = Array.from({length: 6}, (_, i) => ({ ...rider, id: 'driver' + i, destination: full }));
    const fresh = inbound.map((u, i) => ({ ...u, id: 'new' + i, destination: undefined }));
    const plan = new ConquestPlan();
    planOrders(view([full, west, east], inbound), plan);
    planOrders(view([full, west, east], [...inbound, ...fresh, ...fresh.map(u => ({ ...u, id: u.id + 'b' }))]), plan);
    expect([...plan.groups.values()].map(g => g.members.size)).toEqual([6, 6, 6]);
  });

  it('uses each Veteran group’s own travel time when another group is already close to a distant flag', () => {
    const nearby = flag('A', 1000, 4), distant = flag('B', 40000, 6);
    const pieces = [0, 30, 39000].map((x, i) => ({ ...rider, x, id: String(i), loaded: false }));
    const plan = new ConquestPlan();
    planOrders({ ...view([nearby, distant], pieces), secondsLeft: 3600, divisionId: 'vanguard_1st_veteran' }, plan);
    expect([...plan.groups.get('A')!.members]).toEqual(['0', '1']);
    expect([...plan.groups.get('B')!.members]).toEqual(['2']);
  });

  it('sends only units capable of arriving before the predicted loss', () => {
    const theirFlag = flag('A', 900, 3, 'enemy');
    const slow = { ...rider, speed: 10 };
    const fast = { ...rider, id: 'fast', speed: 100 };
    const plan = planOrders({ ...view([theirFlag], [slow, fast]), score: { player: 0, enemy: 991 } });
    expect(plan.orders.flatMap(o => o.unitIds)).toEqual(['fast']);
  });

  it('keeps a reserve when a lone remaining contested objective is already fully staffed', () => {
    const busy = { ...flag('A', 2000, 5), isContested: true };
    const quiet = [1,2,3,4,5].map(i => flag(String(i), -5000*i, 1, 'player'));
    const guards = quiet.map(z => ({ ...rider, id: z.id, loaded: false, canRide: true, x: z.x }));
    const idle = Array.from({length: 30}, (_, i) => ({ ...rider, id: 'spare'+i }));
    const game = view([busy, ...quiet], [...guards, ...idle]);
    const force = planOrders({ ...game, divisionId: 'sdf_7th_mechanized', map: { size: 'xl' } as NonNullable<PlayerView['map']> });
    const incoming = force.orders.filter(o => o.targetX === busy.x).flatMap(o => o.unitIds);
    expect(incoming.length).toBeGreaterThanOrEqual(2);
    expect(incoming.length).toBeLessThan(15);
    const inbound = idle.map(u => ({ ...u, destination: busy }));
    const next = planOrders({ ...game, entries: [{ x: 0, z: 0 }], units: [...guards, ...inbound] });
    expect(next.waveLimit).toBe(0);
  });

  it('bases the wave destination on what the remaining cards can reach', () => {
    const close = flag('A', 1000, 1), far = flag('B', 6000, 6);
    const plan = planOrders({ ...view([far, close], []), entries: [{ x: 0, z: 0 }], secondsLeft: 240,
      entryETA: (meters: number) => meters / 10 + 3 });
    expect(plan.objective).toBe(close);
  });
});
