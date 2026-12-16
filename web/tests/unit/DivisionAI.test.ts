import { describe, expect, it } from 'vitest';
import { deploymentBudget, planDeployment } from '@shared/ai/Deployment';
import { planOrders, chooseReinforcement, planWave } from '@shared/ai/PlayerAI';
import { STARTER_DECKS } from '@shared/data/starterDecks';
import { getUnitById } from '@shared/data/gameData';
import { DeterministicRNG } from '@shared/utils/DeterministicRNG';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import { generateCountrysideMap } from '@shared/maps/countryside/generateCountrysideMap';
import { deploymentBounds, insideDeployment } from '@shared/simulation/DeploymentZone';
import type { Building, CaptureZone, GameMap } from '@shared/data/types';

const zone = { minX: -85, maxX: 85, minZ: 105, maxZ: 145 };
function opening(divisionId: string, difficulty: keyof typeof deploymentBudget = 'Medium') {
  const deck = STARTER_DECKS.find(deck => deck.divisionId === divisionId)!;
  const args = { deck, budget: deploymentBudget[difficulty], difficulty, getUnitById, team: 'enemy' as const,
    ownerId: 'enemy1', zone, slotIndex: 0, totalSlots: 1, rng: new DeterministicRNG(42) };
  return planDeployment(args);
}

describe('CPU deck play', () => {
  it.each(STARTER_DECKS)('$name spends only its own cards and credits, without empty transports', deck => {
    for (const difficulty of ['Easy', 'Medium', 'Hard'] as const) {
      const { commander, units } = opening(deck.divisionId, difficulty);
      const stock: Record<string, number> = {};
      for (const card of deck.units) stock[card.unitId] = (stock[card.unitId] ?? 0) + card.quantity;
      let cost = 0;
      for (const { unitType, x, z, cardIndex } of units) {
        const data = getUnitById(unitType)!;
        expect(data.weapons.length, unitType).toBeGreaterThan(0);
        const card = deck.units[cardIndex]!;
        expect(card.unitId).toBe(unitType);
        expect(stock[unitType]).toBeGreaterThan(0);
        stock[unitType]!--;
        cost += data.cost + (card.transportId ? getUnitById(card.transportId)!.cost : 0);
        expect(x).toBeGreaterThanOrEqual(zone.minX);
        expect(x).toBeLessThanOrEqual(zone.maxX);
        expect(z).toBeGreaterThanOrEqual(Math.max(0, zone.minZ - (data.forwardDeploy ?? 0)));
        expect(z).toBeLessThanOrEqual(zone.maxZ);
      }
      expect(commander.remaining).toEqual(stock);
      expect(units.map(u => u.cardIndex)).toEqual(expect.arrayContaining(deck.groups![0]!.cards));
      expect(commander.credits).toBeGreaterThanOrEqual(0);
      expect(commander.credits + cost).toBe(deploymentBudget[difficulty]);
    }
  });

  it('advances the same skimmer by 0, 2 or 3 km for different squads on either side', () => {
    const deck = STARTER_DECKS.find(deck => deck.divisionId === 'vanguard_10th_scout')!;
    expect(deploymentBudget.Medium).toBe(1500);
    for (const team of ['enemy', 'player'] as const) {
      const sign = team === 'enemy' ? 1 : -1;
      const { units } = planDeployment({
        team, deck, ownerId: team, difficulty: 'Medium', budget: deploymentBudget.Medium, getUnitById,
        zone: { ...zone, minZ: sign * 42_000 - 2000, maxZ: sign * 42_000 + 2000 },
        slotIndex: 0, totalSlots: 1, rng: new DeterministicRNG(6),
      });
      const depth = (id: string) => {
        const unit = units.find(u => u.unitType === id)!;
        expect(deck.units[unit.cardIndex]!.transportId).toBe('vanguard_scout_skimmer');
        return sign * unit.z;
      };
      expect(depth('vanguard_jetpack_squad')).toBeGreaterThanOrEqual(40_000);
      expect(depth('vanguard_recon')).toBe(38_000);
      expect(depth('vanguard_recon_sniper')).toBe(37_000);
      expect(units.find(u => u.unitType === 'vanguard_swift_skimmer_auto')?.z).toBe(sign * 39_000);
    }
  });

  it('advances west and east deployments toward the valley rather than along its sides', () => {
    const map = generateCountrysideMap(46);
    const deck = STARTER_DECKS.find(d => d.divisionId === 'sdf_101st_airborne')!;
    for (const zone of map.deploymentZones) {
      const { team } = zone;
      const airborne = getUnitById('sdf_stormtrooper_airborne')!;
      const bounds = deploymentBounds(zone, airborne, map);
      expect(bounds).toMatchObject({ minZ: zone.minZ, maxZ: zone.maxZ });
      const { units } = planDeployment({
        team, deck, map, zone, ownerId: team, difficulty: 'Medium', budget: deploymentBudget.Medium,
        getUnitById, slotIndex: 0, totalSlots: 1, rng: new DeterministicRNG(6),
      });
      const advanced = units.filter(u => team === 'player' ? u.x > zone.maxX : u.x < zone.minX);
      expect(advanced.map(u => u.unitType)).toContain(airborne.id);
      for (const u of units) expect(insideDeployment(map, zone, getUnitById(u.unitType)!, u.x, u.z)).toBe(true);
      const { x, z } = advanced[0]!;
      expect(insideDeployment(map, zone, getUnitById('sdf_trooper')!, x, z)).toBe(false);
      const onObjective = { ...map, captureZones: [{ ...map.captureZones[0]!, x, z }] };
      expect(insideDeployment(onObjective, zone, airborne, x, z)).toBe(false);
    }
  });

  it('opens with mechanized infantry, specialist armour and fast scouts in the corresponding divisions', () => {
    const picks = (division: string) => opening(division).units.map(u => u.unitType);
    const mech = opening('sdf_7th_mechanized');
    const carriers = mech.units.map(u => mech.commander.deck!.units[u.cardIndex]?.transportId);
    expect(carriers.filter(id => id === 'sdf_centurion_apc').length).toBeGreaterThanOrEqual(3);
    expect(picks('sdf_212th_heavy_armor')).toContain('sdf_bastion_mbt_hunter');
    expect(picks('vanguard_10th_scout')).toContain('vanguard_recon_bike');
    expect(picks('vanguard_8th_assault')).toContain('vanguard_swift_skimmer_fusion');
    expect(picks('sdf_101st_airborne').filter(id => getUnitById(id)?.category === 'HEL').length).toBeGreaterThan(1);
  });

  it('provides the siege batteries with two mounted escorts and forward scouts', () => {
    const { commander, units } = opening('sdf_45th_siege');
    const escorts = units.filter(u => commander.deck!.units[u.cardIndex]?.transportId === 'sdf_centurion_apc');
    expect(escorts.length).toBeGreaterThanOrEqual(2);
    expect(units.filter(u => getUnitById(u.unitType)!.category === 'ART')).toHaveLength(2);
    expect(units.filter(u => getUnitById(u.unitType)!.forwardDeploy).length).toBeGreaterThanOrEqual(3);
  });

  it('restores missing specialties from affordable stock without buying empty transports', () => {
    const truck = getUnitById('sdf_transport_truck')!;
    const scout = getUnitById('sdf_scout_walker')!;
    const specialist = getUnitById('sdf_bastion_mbt_hunter')!;
    const available = [truck, scout, specialist];
    expect(chooseReinforcement(available, [], 'sdf_7th_mechanized')).toBe(specialist);
    expect(chooseReinforcement(available, [{ unitType: specialist.id }], 'sdf_7th_mechanized')).toBe(scout);
    expect(chooseReinforcement([truck, getUnitById('sdf_centurion_apc')!], [], 'sdf_7th_mechanized')).toBeUndefined();
  });

  it('sends the quickest arrival to an empty objective and gives the rest a supporting order', () => {
    const zone = { x: 0, z: 0, objectiveX: 2, objectiveZ: 1, width: 5, height: 5, owner: 'neutral', pointsPerTick: 3 } as CaptureZone;
    const { orders } = planOrders({
      team: 'enemy', id: 'cpu', difficulty: 'Medium', zones: [zone],
      units: [{ ownerId: 'cpu', id: 'slow', x: 5, z: 0, speed: 1 }, { ownerId: 'cpu', id: 'fast', x: 10, z: 0, speed: 12 }],
    });
    expect(orders[0]).toMatchObject({ type: CommandType.Move, unitIds: ['fast'], targetX: 2, targetZ: 1 });
    expect(orders[1]).toMatchObject({ type: CommandType.AttackMove, unitIds: ['slow'] });
  });

  it('pays for the carrier once per squad and leaves assigned vehicles out of independent orders', () => {
    const stock = { sdf_trooper: 2 };
    const deck = { ...STARTER_DECKS[0]!, units: [
      { unitId: 'sdf_trooper', transportId: 'sdf_centurion_apc', quantity: 2, veterancy: 0 },
    ] };
    const cost = getUnitById('sdf_trooper')!.cost + getUnitById('sdf_centurion_apc')!.cost;
    const wave = (credits: number) => planWave(credits, stock, getUnitById, [], deck.divisionId, false, deck);
    expect(wave(cost - 1)).toEqual([]);
    expect(wave(3 * cost)).toEqual(Array(2).fill({ id: 'sdf_trooper', cardIndex: 0 }));
    expect(stock.sdf_trooper).toBe(2);
    expect(deck.units[0]!.quantity).toBe(2);
    expect(planWave(cost, stock, getUnitById, [], deck.divisionId, false)).toEqual([]);
  });

  it('banks credits for a specialist when safe and buys cheaper relief when pressed', () => {
    const heavy = { sdf_scout_walker: 5, sdf_bastion_mbt_hunter: 1 };
    expect(planWave(120, heavy, getUnitById, [], 'sdf_212th_heavy_armor', true)).toEqual([]);
    expect(planWave(120, heavy, getUnitById, [], 'sdf_212th_heavy_armor', false)).toHaveLength(4);
  });

  it('replaces the Scout screen before sending more bikes when a spotter is already in play', () => {
    const stock = { vanguard_recon_bike: 3, vanguard_swift_skimmer_missile: 3 };
    const active = [{ unitType: 'vanguard_recon_sniper' }];
    expect(planWave(65, stock, getUnitById, active, 'vanguard_10th_scout', false))
      .toEqual([{ id: 'vanguard_swift_skimmer_missile' }]);
  });

  const allies = Array.from({ length: 8 }, (_, i) => ({
    id: String(i), ownerId: 'cpu', category: i === 0 ? 'INF' as const : 'REC' as const,
    x: 15 + i, z: 0, speed: i + 1,
  }));
  const center = { id: 'B', x: 0, z: 0, width: 10, height: 10, owner: 'neutral', pointsPerTick: 3 } as CaptureZone;
  const flank = { ...center, id: 'C', x: 80, pointsPerTick: 2 };
  const cpu = { team: 'enemy' as const, id: 'cpu', difficulty: 'Medium' as const, zones: [center, flank], units: allies };
  const building = { x: 10, z: 0, garrisonCapacity: 2 } as Building;
  const carrier = { id: 'ifv', ownerId: 'cpu', x: 2000, z: 0, speed: 70, carrier: true, armed: true, loaded: true };

  it('keeps mounted squads on their route, then unloads and supports them on contact', () => {
    const route = { ...carrier, destination: center };
    const setup = { ...cpu, units: [route], zones: [center, { ...flank, pointsPerTick: 5 }] };
    expect(planOrders(setup).orders.some(o => o.targetX === flank.x || o.type === CommandType.Unload)).toBe(false);
    expect(planOrders({ ...setup, enemies: [{ x: 1600, z: 0 }] }).orders).toMatchObject([
      { type: CommandType.Unload, unitIds: ['ifv'] },
      { type: CommandType.AttackMove, unitIds: ['ifv'], targetX: 0 },
    ]);
  });

  it('finishes delivery after a runner captures the flag, then remounts to leave a safe flag', () => {
    const zones = [{ ...center, owner: 'enemy' as const }, { ...flank, x: 12000 }];
    const approaching = { ...carrier, destination: center };
    expect(planOrders({ ...cpu, units: [approaching], zones }).orders).toEqual([]);
    expect(planOrders({ ...cpu, units: [{ ...approaching, x: 0 }], zones }).orders[0]?.type).toBe(CommandType.Unload);
    const remounted = { ...carrier, x: 0 };
    expect(planOrders({ ...cpu, units: [remounted], zones }).orders).toMatchObject([
      { type: CommandType.Move, unitIds: ['ifv'], targetX: 12000 },
    ]);
  });

  it('takes a nearby flag before crossing 45 km to a higher value site', () => {
    const near = { ...flank, x: 6000 };
    const far = { ...center, x: 47000 };
    const plan = planOrders({ ...cpu, units: [carrier], divisionId: 'sdf_7th_mechanized', zones: [far, near] });
    expect(plan.objective).toBe(near);
  });

  it('redirects the mechanized pair once infantry have secured their destination', () => {
    const home = { ...center, owner: 'enemy' as const };
    const next = { ...flank, x: 45_000, owner: 'player' as const };
    const guard = { ...allies[0]!, x: 0, canRide: true };
    const units = [guard, { ...carrier, destination: home }, { ...carrier, id: 'wing' }];
    const setup = { ...cpu, divisionId: 'sdf_7th_mechanized', units, zones: [home, next],
      map: { ...map, size: 'xl' as const, width: 100_000, height: 100_000, cellSize: 1000 } };
    const plan = planOrders(setup);
    expect(plan.orders).toMatchObject([{ type: CommandType.AttackMove, unitIds: ['ifv', 'wing'], targetX: next.x }]);
    expect(plan.objective).toBe(next);
    expect(planOrders({ ...setup, units: units.slice(1) }).objective).toBe(home);
    expect(planOrders({ ...setup, enemies: [{ x: 300, z: 0 }] }).objective).toBe(home);
  });

  it('sends relief to a disputed flag, then opens another route once two squads are there', () => {
    const busy = { ...site, pointsPerTick: 6, owner: 'enemy' as const, isContested: true };
    const next = { ...flank, x: 12_000, owner: 'player' as const };
    const guards = ['first', 'second'].map(id => ({ ...allies[0]!, id, x: 0, canRide: true }));
    const plan = (count: number) => planOrders({ ...cpu, divisionId: 'sdf_7th_mechanized', map,
      entries: [{ x: 0, z: 0 }], zones: [busy, next], units: [...guards.slice(0, count), carrier] });
    expect(plan(1).objective).toBe(busy);
    expect(plan(2).objective).toBe(next);
    expect(plan(2).orders.find(o => o.unitIds.includes('ifv'))?.targetX).toBe(next.x);
  });

  it('keeps a dismounted squad paired with a nearby escort when the flag becomes quiet', () => {
    const safe = { ...site, owner: 'enemy' as const };
    const guard = { ...allies[0]!, x: 50, z: 50, canRide: true };
    const escort = { ...carrier, loaded: false, x: 500, range: 1200, destination: flank };
    const plan = planOrders({ ...cpu, divisionId: 'sdf_7th_mechanized', map,
      zones: [safe, { ...flank, x: 12_000 }], units: [guard, escort] });
    expect(plan.orders).toMatchObject([{ type: CommandType.Stop, unitIds: ['ifv'] }]);
  });

  it('sends the siege reserve beyond a secured home flag on a 100 km board', () => {
    const home = { ...flank, pointsPerTick: 1, owner: 'enemy' as const };
    const next = { ...center, x: 40_000, owner: 'player' as const };
    const plan = planOrders({ ...cpu, units: [carrier], divisionId: 'sdf_45th_siege',
      map: { size: 'xl', width: 100_000 } as GameMap, zones: [home, next] });
    expect(plan.objective).toBe(next);
  });

  it('sends the next wave to an exposed flank while a pair of IFVs is still a long drive from the centre', () => {
    const route = { ...carrier, x: 18000, destination: center };
    const units = [{ ...route, id: 'lead' }, { ...route, id: 'wing' }, { ...allies[0]!, x: 50 }];
    const near = { ...flank, x: 33000, pointsPerTick: 1 };
    const plan = planOrders({ ...cpu, units, zones: [center, near], entries: [{ x: 41000, z: 0 }] });
    expect(plan.objective).toBe(near);
    expect(plan.orders.flatMap(o => o.unitIds)).toEqual([allies[0]!.id]);
  });

  it.each(['sdf_45th_siege', 'sdf_212th_heavy_armor'])('%s secures its home points before pushing out', divisionId => {
    const home = [{ ...center, pointsPerTick: 1 }, { ...flank, pointsPerTick: 1 }];
    const zones = [...home, { ...center, x: 4000 }];
    const units = [carrier, { ...carrier, id: 'wing' }, ...allies.slice(1)];
    const plan = planOrders({ ...cpu, home, zones, divisionId, units });
    const orders = plan.orders.filter(o => o.unitIds.includes('ifv') || o.unitIds.includes('wing'));
    expect(orders.map(o => o.targetX).sort()).toEqual([0, 80]);
    const guard = { ...allies[0]!, x: 0, canRide: true };
    const held = [{ ...home[0]!, owner: 'enemy' as const }];
    const defence = planOrders({ ...cpu, units: [guard, ...units], home: held, divisionId, zones: [...held, zones[2]!] });
    expect(defence.orders.some(o => o.unitIds.includes(guard.id))).toBe(false);
  });

  it('holds supporting artillery back and brings only distant support within range', () => {
    const support = { ...allies[1]!, category: 'ART' as const, range: 3500, x: 1200 };
    const offsite = { ...support, x: 7500, id: 'far' };
    const units = [support, offsite, ...allies.slice(2)];
    const { orders } = planOrders({ ...cpu, zones: [center], units, divisionId: 'sdf_45th_siege' });
    expect(orders.some(o => o.unitIds.includes(support.id))).toBe(false);
    const movement = orders.find(o => o.unitIds.includes('far'));
    expect(movement?.type).toBe(CommandType.AttackMove);
    expect(movement?.targetX).toBeGreaterThan(2000);
    expect(movement?.targetX).toBeLessThan(support.range);
    const battery = { ...offsite, x: 30000, z: 0, range: 20000 };
    const siege = planOrders({ ...cpu, zones: [center], units: [battery, ...allies], divisionId: 'sdf_45th_siege' });
    expect(siege.orders.find(o => o.unitIds.includes('far'))?.targetX).toBeCloseTo(16000);
  });

  it('drops a mounted mortar squad in support range and leaves it there', () => {
    const truck = { ...carrier, armed: false, passengerSupportRange: 5000, destination: center };
    const view = { ...cpu, zones: [center], divisionId: 'sdf_45th_siege' };
    expect(planOrders({ ...view, units: [{ ...truck, x: 7000 }] }).orders).toEqual([]);
    const drop = planOrders({ ...view, units: [{ ...truck, x: 4000 }] });
    expect(drop.orders.map(o => o.type)).toEqual([CommandType.Unload, CommandType.Stop]);
    const team = { ...allies[0]!, x: 4000, z: 0, canRide: true, category: 'INF' as const, indirect: true, range: 5000 };
    expect(planOrders({ ...view, units: [team, { ...truck, x: 4000, loaded: false }] }).orders).toEqual([]);
  });

  it('unloads a truck inside the flag and parks it until a squad needs a ride', () => {
    const truck = { ...carrier, armed: false, x: 1 };
    expect(planOrders({ ...cpu, units: [truck] }).orders.map(o => o.type)).toEqual([CommandType.Unload, CommandType.Stop]);
    const idle = { ...truck, loaded: false };
    expect(planOrders({ ...cpu, units: [idle] }).orders).toEqual([]);
    const squad = { ...allies[0]!, canRide: true, speed: 15, x: 5 };
    const setup = { ...cpu, units: [idle, squad], zones: [{ ...center, x: 2000 }] };
    expect(planOrders(setup).orders).toMatchObject([
      { type: CommandType.Stop, unitIds: ['ifv'] },
      { type: CommandType.Mount, unitIds: ['0'], targetUnitId: 'ifv' },
    ]);
    expect(planOrders({ ...setup, enemies: [{ x: 20, z: 0 }] }).orders.some(o => o.type === CommandType.Mount)).toBe(false);
  });

  it('commits two loaded fighting vehicles to the same mechanized push', () => {
    const units = [carrier, { ...carrier, id: 'wing' }, ...allies.slice(0, 4)];
    const { orders } = planOrders({ ...cpu, units, divisionId: 'sdf_7th_mechanized' });
    const assigned = (id: string) => orders.find(o => o.unitIds.includes(id))?.targetX;
    expect([assigned('ifv'), assigned('wing')]).toEqual([center.x, center.x]);
    expect(orders.filter(o => o.targetX === center.x && o.type === CommandType.AttackMove)
      .flatMap(o => o.unitIds)).toHaveLength(3);
  });

  it('dismounts a mechanized squad when its carrier engages a shared contact on the route', () => {
    const drive = { ...carrier, range: 1200, destination: center };
    const plan = planOrders({ ...cpu, divisionId: 'sdf_7th_mechanized', units: [drive],
      enemies: [{ x: 900, z: 0 }] });
    expect(plan.orders.map(o => o.type)).toEqual([CommandType.Unload, CommandType.AttackMove]);
  });

  it('keeps mechanized escorts on active routes when their columns pass one another', () => {
    const west = { ...center, x: -10_000 };
    const east = { ...flank, x: 10_000 };
    const units = allies.slice(0, 6).map((u, i) => ({ ...u, speed: 70,
      x: i < 3 ? 10 : -10, destination: i < 3 ? west : east }));
    const plan = planOrders({ ...cpu, units, zones: [west, east], divisionId: 'sdf_7th_mechanized' });
    for (const order of plan.orders) for (const id of order.unitIds)
      expect(order.targetX).toBe(units[Number(id)]!.destination.x);
  });

  it('replaces mobile support before spending a mechanized wave on towed reserves', () => {
    const stock = { sdf_field_gun_bombast: 2, sdf_tremor_cannon: 1 };
    const active = [{ unitType: 'sdf_tremor_cannon' }];
    expect(planWave(100, stock, getUnitById, active, 'sdf_7th_mechanized', false)[0]?.id).toBe('sdf_tremor_cannon');
  });

  it('keeps a second squad on foot after dropping it near the edge of a wide zone', () => {
    const zone = { ...center, width: 2400 };
    const guard = { ...allies[0]!, x: 0, canRide: true, garrison: { ...building, x: 0 } };
    const squad = { ...allies[0]!, id: 'second', speed: 15, x: 1600, canRide: true };
    const units = [guard, squad, { ...carrier, x: 1610, loaded: false }];
    const { orders } = planOrders({ ...cpu, map, units, zones: [zone], divisionId: 'sdf_7th_mechanized' });
    expect(orders.find(o => o.unitIds.includes('second'))).toMatchObject({ type: CommandType.AttackMove, targetX: 0 });
  });

  it('returns a surplus truck and keeps the nearby pickup and all fighting vehicles', () => {
    const truck = { ...carrier, armed: false, loaded: false };
    const units = [
      { ...truck, id: 'spare' }, { ...truck, x: 10, id: 'pickup' }, { ...carrier, loaded: false },
      { ...allies[0]!, canRide: true },
    ];
    const { orders } = planOrders({ ...cpu, units });
    expect(orders.filter(o => o.type === CommandType.SellTransport)).toMatchObject([{ unitIds: ['spare'] }]);
  });

  it('lets dismounted scouts use nearby cover and keeps their carriers out of buildings', () => {
    const zones = [{ ...center, width: 20, owner: 'enemy' as const }, flank];
    const units = [{ ...carrier, category: 'INF' as const, x: 10, loaded: false, canRide: false },
      ...allies.slice(1).map(u => ({ ...u, canRide: true }))];
    const { orders } = planOrders({ ...cpu, zones, units, buildings: [building], divisionId: 'vanguard_10th_scout' });
    expect(orders.filter(o => o.type === CommandType.Garrison)).toMatchObject([{ unitIds: ['1'], buildingId: '0' }]);
  });

  const site = { ...center, width: 300, height: 300 };
  const map = {
    size: 'large', width: 10000, height: 10000, cellSize: 100, captureZones: [site], buildings: [],
    terrain: Array.from({ length: 100 }, (_, row) => Array.from({ length: 100 }, (_, col) =>
      ({ type: row === 50 && col === 50 ? 'forest' : 'field', cover: 'none', elevation: 0 }))),
  } as unknown as GameMap;
  const ambush = { ...cpu, map, zones: [site], divisionId: 'vanguard_10th_scout' };
  const scout = { ...allies[1]!, id: 'spotter', canRide: true, x: 640, speed: 18 };
  const escort = { ...carrier, x: 650, loaded: false, range: 1200 };
  it('sends scouts to the valuable open flank on wide maps and avoids a disputed flag while ahead', () => {
    const outpost = { ...flank, pointsPerTick: 1 };
    const isolated = { ...site, x: 1200, pointsPerTick: 3 };
    const choose = (isContested: boolean) => planOrders({
      ...ambush, score: { player: 30, enemy: 50 }, zones: [outpost, { ...isolated, isContested }],
    }).objective;
    expect(choose(false)?.id).toBe(isolated.id);
    expect(choose(true)).toBe(outpost);
  });

  it('keeps a jump squad with its support when sending the 8th toward a contested zone', () => {
    const zones = [{ ...site, isContested: true, x: 1200 }, { ...flank, owner: 'player' as const, x: 2200 }];
    const plan = planOrders({ ...cpu, divisionId: 'vanguard_8th_assault', map, zones, units: allies.slice(0, 4) });
    expect(plan.objective).toBe(zones[0]);
    expect(plan.orders.filter(o => o.targetX === 1200).flatMap(o => o.unitIds)).toHaveLength(4);
  });
  it('drops scouts before the flag, sends them into forest cover and keeps their escort behind', () => {
    const far = { ...escort, loaded: true, destination: site };
    expect(planOrders({ ...ambush, units: [far] }).orders).toEqual([]);
    const drive = planOrders({ ...ambush, units: [{ ...far, x: 275 }] });
    expect(drive.orders.map(o => o.type)).toEqual([CommandType.Unload, CommandType.Stop]);
    const { orders } = planOrders({ ...ambush, units: [scout, escort] });
    expect(orders).toContainEqual(expect.objectContaining({
      type: CommandType.Move, unitIds: ['spotter'], targetX: 50, targetZ: 50,
    }));
    expect(orders).toContainEqual(expect.objectContaining({ type: CommandType.SetReturnFireOnly, value: true }));
    expect(orders.some(o => o.unitIds.includes('ifv'))).toBe(false);
    const hidden = { ...scout, x: 50, z: 50, returnFireOnly: true, range: 2500 };
    const contact = planOrders({ ...ambush, units: [hidden, escort], enemies: [{ x: 1900, z: 50 }] });
    expect(contact.orders).toContainEqual(expect.objectContaining({ type: CommandType.SetReturnFireOnly, value: false }));
  });

  it('returns escorts to a contested front when a scout garrison is safe and the team is trailing', () => {
    const home = { ...site, owner: 'enemy' as const };
    const rival = { ...flank, x: 3500, owner: 'player' as const };
    const units = [{ ...scout, x: 50, z: 50 }, escort];
    const { orders } = planOrders({ ...ambush, zones: [home, rival], units, score: { player: 500, enemy: 300 } });
    expect(orders.find(o => o.unitIds.includes(escort.id))?.targetX).toBe(rival.x);
  });
  it('drops at a friendly flag if a fast drive ended between decisions and leaves its guard in place', () => {
    const zones = [{ ...site, owner: 'enemy' as const }, { ...flank, x: 3000 }];
    const parked = { ...escort, x: 0 };
    const arrival = { ...parked, loaded: true };
    const run = (units: Parameters<typeof planOrders>[0]['units']) => planOrders({ ...ambush, zones, units }).orders;
    expect(run([arrival])[0]?.type).toBe(CommandType.Unload);
    const guard = { ...scout, x: 5 };
    expect(run([parked, guard]).some(o => o.type === CommandType.Mount)).toBe(false);
    expect(run([arrival, guard]).some(o => o.type === CommandType.Unload)).toBe(false);
  });
  it('sends airborne gunships to support contested flags while their transports deliver squads', () => {
    const units = [{ ...allies[1]!, category: 'HEL' as const, armed: true }, carrier];
    const disputed = { ...flank, x: 5000, isContested: true };
    const { orders } = planOrders({ ...ambush, divisionId: 'sdf_101st_airborne', units, zones: [site, disputed] });
    expect(orders).toContainEqual(expect.objectContaining({ type: CommandType.AttackMove, targetX: 5000, unitIds: ['1'] }));
  });

  it('garrisons an accessible building before ownership changes, then finds cover if it falls', () => {
    const house = { ...building, width: 10, depth: 10, x: 100, stealthBonus: .5 };
    const zones = [{ ...site }];
    const setup = { ...ambush, map: { ...map, buildings: [house] }, zones, buildings: [house] };
    const order = planOrders({ ...setup, units: [scout] });
    expect(order.orders).toContainEqual(expect.objectContaining({ type: CommandType.Garrison, buildingId: '0' }));
    const guarding = planOrders({ ...setup, units: [{ ...scout, garrison: house }] });
    expect(guarding.orders.some(o => o.type === CommandType.Ungarrison)).toBe(false);
    house.destroyed = true;
    expect(planOrders({ ...setup, units: [scout] }).orders.find(o => o.type === CommandType.Move)?.targetX).toBe(50);
  });

  it('prefers the centre for Siege and the flanks for Scouts, sending one runner to a recovery event', () => {
    expect(planOrders({ ...cpu, divisionId: 'sdf_45th_siege' }).objective).toBe(center);
    expect(planOrders({ ...cpu, divisionId: 'vanguard_10th_scout' }).objective).toBe(flank);
    const plan = planOrders({ ...cpu, score: { player: 50, enemy: 0 }, sideObjective: { x: 111, z: -11 } });
    expect(plan.orders.filter(o => o.targetX === 111)).toMatchObject([{ type: CommandType.Move, unitIds: ['7'] }]);
  });

  it('guards a held point with one squad and leaves a lost position', () => {
    const zones = [{ ...center, width: 20, owner: 'enemy' as const }, flank];
    const plan = planOrders({ ...cpu, zones, buildings: [building] });
    expect(plan.orders.filter(o => o.unitIds.includes('0'))).toMatchObject([
      { type: CommandType.Garrison, buildingId: '0' },
    ]);
    const lost = planOrders({ ...cpu, buildings: [building], units: [{ ...allies[0]!, garrison: building }] });
    expect(lost.orders).toMatchObject([{ type: CommandType.Ungarrison, unitIds: ['0'] }]);
  });

  it('defends from inside a long capture area even when an outside building is nearer the middle', () => {
    const zones = [{ ...center, height: 200, owner: 'enemy' as const }];
    const plan = planOrders({ ...cpu, zones, buildings: [building, { ...building, x: 3, z: 70 }] });
    expect(plan.orders.find(o => o.type === CommandType.Garrison)?.buildingId).toBe('1');
  });

  it('only commits specialists to a visible enemy garrison', () => {
    const setup = { ...cpu, buildings: [building], units: [{ ...allies[0]!, category: 'ART' as const, canBreach: true }, ...allies.slice(1)] };
    expect(planOrders(setup).orders.some(o => o.type === CommandType.Attack)).toBe(false);
    const plan = planOrders({ ...setup, enemyGarrisons: [building] });
    expect(plan.orders.filter(o => o.unitIds.includes('0'))).toMatchObject([{ type: CommandType.Attack, buildingId: '0' }]);
  });
});
