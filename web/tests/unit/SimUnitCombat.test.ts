import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { GamePhase } from '@shared/core/GamePhase';
import { SimUnit, type SimUnitConfig } from '@shared/simulation/SimUnit';
import type { SimGameContext } from '@shared/core/SimGameContext';
import type { UnitData, WeaponData } from '@shared/data/types';

const createWeaponData = (): WeaponData => ({
  id: 'test_rifle',
  name: 'Test Rifle',
  damage: 20,
  rateOfFire: 60,
  range: 100,
  accuracy: 0.8,
  penetration: 10,
  suppression: 4,
  isAntiAir: false,
  canTargetGround: true,
});

const createUnitData = (overrides: Partial<UnitData> = {}): UnitData => ({
  id: 'test_unit',
  name: 'Test Unit',
  cost: 100,
  category: 'INF',
  tags: [],
  health: 100,
  speed: {
    road: 6,
    offRoad: 6,
    rotation: 3,
  },
  armor: {
    front: 12,
    side: 5,
    rear: 3,
    top: 0,
  },
  optics: 'Normal',
  stealth: 'None',
  isCommander: false,
  commanderAuraRadius: 0,
  transportCapacity: 0,
  canBeTransported: false,
  transportSize: 1,
  weapons: [
    {
      weaponId: 'test_rifle',
      count: 1,
      turretMounted: false,
      maxAmmo: 99,
    },
  ],
  veterancyBonus: 0,
  ...overrides,
});

const createContext = (rng: { next(): number }): SimGameContext =>
  ({
    currentMap: null,
    phase: GamePhase.Battle,
    rng,
    getElevationAt: vi.fn().mockReturnValue(0),
    getTerrainAt: vi.fn().mockReturnValue(null),
    getWeaponData: vi.fn((id: string) => (id === 'test_rifle' ? createWeaponData() : undefined)),
    getUnitData: vi.fn(),
    getUnitsInRadius: vi.fn().mockReturnValue([]),
    getAllUnits: vi.fn().mockReturnValue([]),
    destroyUnit: vi.fn(),
    findPath: vi.fn((_from: THREE.Vector3, to: THREE.Vector3) => [to.clone()]),
    findNearestReachablePosition: vi.fn((_from: THREE.Vector3, to: THREE.Vector3) => to.clone()),
    findNearestBuilding: vi.fn().mockReturnValue(null),
    hasBuildingCapacity: vi.fn().mockReturnValue(false),
    tryGarrison: vi.fn().mockReturnValue(false),
    ungarrison: vi.fn().mockReturnValue(null),
    spawnDefensiveStructure: vi.fn().mockReturnValue(null),
    tryMount: vi.fn().mockReturnValue(false),
    unloadAll: vi.fn().mockReturnValue([]),
    isPositionOnNavMesh: vi.fn().mockReturnValue(true),
    isFogOfWarEnabled: vi.fn().mockReturnValue(false),
    isPositionVisible: vi.fn().mockReturnValue(true),
  }) as unknown as SimGameContext;

const createSimUnit = (
  config: SimUnitConfig,
  context: SimGameContext
) => new SimUnit(config, context);

function createCombatant(team: 'player' | 'enemy', x: number, context: SimGameContext): SimUnit {
  return createSimUnit({
    id: team,
    name: team,
    unitType: 'test_unit',
    team,
    ownerId: team,
    position: new THREE.Vector3(x, 0, 0),
    maxHealth: 100,
    speed: 6,
    rotationSpeed: 3,
    unitData: createUnitData({ armor: { front: 0, side: 0, rear: 0, top: 0 } }),
  }, context);
}

describe('SimUnit combat resolution', () => {
  it('uses the shared combat path for a deterministic attack', () => {
    const rngValues = [0.25, 0.25, 0.1, 0.9, 0.05];
    const rng = {
      next: vi.fn(() => rngValues.shift() ?? 0.5),
    };
    const context = createContext(rng);

    const attacker = createSimUnit(
      {
        id: 'attacker',
        name: 'Attacker',
        unitType: 'test_unit',
        team: 'player',
        ownerId: 'player',
        position: new THREE.Vector3(0, 0, 0),
        maxHealth: 100,
        speed: 6,
        rotationSpeed: 3,
        unitData: createUnitData(),
      },
      context
    );
    const target = createSimUnit(
      {
        id: 'target',
        name: 'Target',
        unitType: 'test_unit',
        team: 'enemy',
        ownerId: 'enemy',
        position: new THREE.Vector3(10, 0, 0),
        maxHealth: 100,
        speed: 6,
        rotationSpeed: 3,
        unitData: createUnitData({
          armor: {
            front: 12,
            side: 5,
            rear: 3,
            top: 0,
          },
        }),
      },
      context
    );

    attacker.setFrozen(false);
    attacker.setAttackCommand(target);

    attacker.fixedUpdate(1);

    expect(target.health).toBe(42);
    expect(attacker.getWeaponDamageDealt(0)).toBe(58);
  });

  it('engages on attack-move only while a target is visible and then keeps following the route', () => {
    const context = createContext({ next: () => 0.2 });
    const canAutoEngage = vi.fn().mockReturnValue(false);
    Object.assign(context, { canAutoEngage });
    const attacker = createCombatant('player', 0, context);
    const target = createCombatant('enemy', 10, context);
    vi.mocked(context.getAllUnits).mockReturnValue([target]);

    attacker.setFrozen(false);
    attacker.setAttackMoveCommand(new THREE.Vector3(30, 0, 0));
    attacker.fixedUpdate(0.1);
    const approachX = attacker.simPosition.x;
    expect(approachX).toBeGreaterThan(0);
    expect(target.health).toBe(100);

    canAutoEngage.mockReturnValue(true);
    attacker.fixedUpdate(0.1);
    expect(target.health).toBeLessThan(100);
    expect(attacker.getCurrentCommand().type).toBe('attackMove');

    canAutoEngage.mockReturnValue(false);
    attacker.fixedUpdate(0.1);
    expect(attacker.simPosition.x).toBeGreaterThan(approachX);
  });

  it('returns fire at the visible attacker without dropping an active move order', () => {
    const context = createContext({ next: () => 0.2 });
    Object.assign(context, { canAutoEngage: () => true });
    const attacker = createCombatant('enemy', 10, context);
    const defender = createCombatant('player', 0, context);
    attacker.setFrozen(false);
    defender.setFrozen(false);
    defender.setReturnFireOnly(true);
    defender.setMoveCommand(new THREE.Vector3(-30, 0, 0));
    defender.fixedUpdate(0.1);
    expect(attacker.health).toBe(100);

    attacker.setAttackCommand(defender);
    attacker.fixedUpdate(0.1);
    expect(defender.health).toBeLessThan(100);
    defender.fixedUpdate(0.1);
    expect(attacker.health).toBeLessThan(100);
    expect(defender.getCurrentCommand().type).toBe('move');
  });

  it('ignores damage until spawn protection expires', () => {
    const unit = createCombatant('player', 0, createContext({ next: () => 0.5 }));
    unit.setSpawnProtection(5);
    unit.decrementSpawnProtection(4);
    unit.takeDamage(50);
    expect(unit.hasSpawnProtection).toBe(true);
    expect(unit.health).toBe(100);

    unit.decrementSpawnProtection(1);
    unit.takeDamage(50);
    expect(unit.hasSpawnProtection).toBe(false);
    expect(unit.health).toBe(50);
  });

  it('routes the unit and clears its move when accumulated morale loss reaches zero', () => {
    const unit = createCombatant('player', 0, createContext({ next: () => 0.5 }));
    unit.setMoveCommand(new THREE.Vector3(30, 0, 0));

    unit.suppressMorale(60);
    expect(unit.morale).toBe(40);
    expect(unit.isRouting).toBe(false);
    expect(unit.getCurrentCommand().type).toBe('move');

    unit.suppressMorale(50);
    expect(unit.morale).toBe(0);
    expect(unit.isRouting).toBe(true);
    expect(unit.getCurrentCommand().type).toBe('none');
  });

  it('caps suppression, then restores firing as suppression falls', () => {
    const unit = createCombatant('player', 0, createContext({ next: () => 0.5 }));
    expect(unit.suppression).toBe(0);
    unit.addSuppression(30);
    expect(unit.suppression).toBe(30);

    unit.addSuppression(100);
    expect(unit.suppression).toBe(100);
    expect(unit.canFire()).toBe(false);

    unit.recoverSuppression(30);
    expect(unit.suppression).toBe(70);
    expect(unit.canFire()).toBe(true);

    unit.recoverSuppression(100);
    expect(unit.suppression).toBe(0);
  });

  it('tracks kills and promotes the unit at each veterancy threshold', () => {
    const unit = createCombatant('player', 0, createContext({ next: () => 0.5 }));
    expect(unit.kills).toBe(0);
    expect(unit.veterancy).toBe(0);

    unit.addKill();
    unit.addKill();
    expect(unit.kills).toBe(2);
    expect(unit.veterancy).toBe(0);

    unit.addKill();
    expect(unit.kills).toBe(3);
    expect(unit.veterancy).toBe(1);

    for (let kills = 3; kills < 6; kills++) unit.addKill();
    expect(unit.kills).toBe(6);
    expect(unit.veterancy).toBe(1);

    unit.addKill();
    expect(unit.kills).toBe(7);
    expect(unit.veterancy).toBe(2);
  });
});
