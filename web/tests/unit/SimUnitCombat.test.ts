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
});
