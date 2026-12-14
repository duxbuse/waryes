import { describe, expect, it } from 'vitest';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import { SkirmishSimulation, type SkirmishSetup } from '@shared/simulation/SkirmishSimulation';
import { getUnitById, getWeaponById } from '@shared/data/gameData';
import { planOrders } from '@shared/ai/PlayerAI';

function setup(): SkirmishSetup {
  const map = new MapGenerator(42, 'small').generate();
  const units = (['player', 'enemy'] as const).map((team, i) => {
    const zone = map.deploymentZones.find((z) => z.team === team)!;
    return {
      team,
      ownerId: i ? 'enemy1' : 'player',
      id: 'unit_' + (i + 1),
      unitType: 'sdf_trooper',
      x: (zone.minX + zone.maxX) / 2,
      z: (zone.minZ + zone.maxZ) / 2,
    };
  });
  return {
    map,
    units,
    players: [
      { id: 'player', team: 'player', credits: 1480, remaining: { sdf_trooper: 9 } },
      { id: 'enemy1', team: 'enemy', credits: 5, remaining: {}, difficulty: 'Easy' },
    ],
  };
}

describe('skirmish authority', () => {
  it('restores an injured formation at its own supply arrow and reports recovery to its owner', () => {
    const initial = setup();
    const supply = initial.map.resupplyPoints.find(p => p.team === 'player' && p.isActive)!;
    const sim = new SkirmishSimulation(initial, { getUnitById, getWeaponById });
    const unit = sim.game.getAllUnits('player')[0]!;
    unit.simPosition.set(supply.x, 0, supply.z);
    unit.applyAuthoritativeVitals(unit.maxHealth / 2, 100);
    const snapshot = () => sim.snapshot().visibleUnits.find(u => u.id === unit.id)!;
    sim.step(239);
    expect(snapshot()).toMatchObject({ health: unit.maxHealth / 2, resupplying: true });
    expect(unit.firepower).toBe(0.5);
    sim.step(1);
    expect(snapshot().health).toBeCloseTo(unit.maxHealth * 0.6);
    expect(unit.firepower).toBe(5 / 8);
    sim.step(240);
    expect(snapshot().health).toBe(unit.maxHealth);
    expect(snapshot().resupplying).toBeFalsy();
    expect(unit.firepower).toBe(1);
    sim.game.dispose();
  });

  it('carries deployed units and wallet across the worker boundary and replays the same command stream', () => {
    const initial = setup();
    const run = () => {
      const sim = new SkirmishSimulation(structuredClone(initial), { getUnitById, getWeaponById });
      const first = sim.snapshot();
      expect(first.reinforcement).toEqual({ credits: 1480, remainingByUnitType: { sdf_trooper: 9 } });
      expect(first.visibleUnits.find((u) => u.id === 'unit_1')?.ownerId).toBe('player');
      const move = {
        type: CommandType.Move,
        tick: 2,
        unitIds: ['unit_1'],
        playerId: 'player',
        targetX: 0,
        targetZ: 0,
      };
      expect(sim.submit({ ...move, unitIds: ['unit_2'] })).toBe(false);
      expect(sim.submit(move)).toBe(true);
      sim.step(250);
      const snapshot = sim.snapshot();
      expect(snapshot.reinforcement?.credits).toBeGreaterThan(1480);
      expect(snapshot.visibleUnits[0]!.z).not.toBe(first.visibleUnits[0]!.z);
      return snapshot;
    };
    expect(run()).toEqual(run());
  });

  it('plans for each owner separately, with a difficulty-specific response interval', () => {
    const initial = setup();
    const own = initial.units[1]!;
    const input = {
      ...initial.players[1]!,
      units: [own, { ...own, id: 'ally', ownerId: 'enemy2' }],
      zones: initial.map.captureZones,
    };
    const easy = planOrders({ ...input, difficulty: 'Easy' });
    const hard = planOrders({ ...input, difficulty: 'Hard' });
    expect(easy.orders.flatMap((o) => o.unitIds)).toEqual(['unit_2']);
    expect(hard.nextDecisionTicks).toBeLessThan(easy.nextDecisionTicks);
  });
});
it('gives each zone a runner and will keep trying when a team is locked out', () => {
  const initial = setup();
  const units = Array.from({ length: 8 }, (_, i) => ({ ...initial.units[1]!, id: String(i) }));
  const plan = planOrders({
    id: 'enemy1',
    team: 'enemy',
    difficulty: 'Medium',
    units,
    zones: initial.map.captureZones.map((z) => ({ ...z, owner: 'player' })),
  });
  expect(plan.orders.filter((o) => o.type === CommandType.Move)).toHaveLength(3);
  expect(new Set(plan.orders.flatMap((o) => o.unitIds)).size).toBe(8);
});

it('records accepted local purchases even when a payout lands in the same frame', () => {
  const initial = setup();
  const simulation = new SkirmishSimulation(initial, { getUnitById, getWeaponById }, true);
  const point = initial.map.resupplyPoints.find((r) => r.team === 'player')!;
  const order = {
    type: CommandType.QueueReinforcement,
    tick: 1,
    unitIds: [point.id],
    playerId: 'player',
    unitType: 'sdf_trooper',
  };
  expect(simulation.submit(order)).toBe(true);
  expect(simulation.submit({ ...order, unitType: 'not-in-deck' })).toBe(false);
  simulation.step(245);
  const { events, snapshot } = simulation.frame();
  expect(events.filter((e) => e.type === 'purchase')).toEqual([{ type: 'purchase', cost: 20 }]);
  expect(snapshot.reinforcement?.credits).toBe(1470);
  expect(simulation.frame().events).toEqual([]);
});

it('pressures the leading player on Hard while preserving one runner in each assigned group', () => {
  const initial = setup();
  const [a, b] = initial.map.captureZones;
  const zones = [
    { ...a!, owner: 'player' as const, pointsPerTick: 2 },
    { ...b!, owner: 'neutral' as const, pointsPerTick: 4 },
  ];
  const input = { id: 'enemy1', team: 'enemy' as const, difficulty: 'Hard' as const, units: initial.units, zones };
  expect(planOrders({ ...input, score: { player: 100, enemy: 0 } }).objective?.id).toBe(a!.id);
  expect(planOrders({ ...input, score: { player: 0, enemy: 100 } }).objective?.id).toBe(b!.id);
});

it('scales fog on a small board so a starter unit cannot cover half the map', () => {
  const match = new SkirmishSimulation(setup(), { getUnitById, getWeaponById });
  const scout = match.game.getAllUnits('player')[0]!;
  expect(Math.sqrt(scout.visionRangeSquared)).toBeLessThanOrEqual(60);
  expect(Math.sqrt(scout.visionRangeSquared)).toBeGreaterThanOrEqual(20);
});

it('uses the listed travel speed in kilometres per hour on a small board', () => {
  const sim = new SkirmishSimulation(setup(), { getUnitById, getWeaponById });
  const unit = sim.game.getAllUnits('player')[0]!;
  expect(unit.speed * 3.6).toBeCloseTo(getUnitById(unit.unitType)!.speed.road);
});
