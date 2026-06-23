import { describe, it, expect, beforeEach, vi } from 'vitest';
import * as THREE from 'three';
import { GamePhase } from '../../src/core/Game';
import { CombatManager } from '../../src/game/managers/CombatManager';
import { UnitManager } from '../../src/game/managers/UnitManager';
import { TypedEventBus } from '../../src/game/events/TypedEventBus';
import type { Game } from '../../src/core/Game';

vi.mock('../../src/data/factions', () => ({
  getWeaponById: vi.fn((id: string) => {
    if (id !== 'test_rifle') return undefined;

    return {
      id: 'test_rifle',
      name: 'Test Rifle',
      damage: 25,
      rateOfFire: 60,
      range: 100,
      accuracy: 1,
      penetration: 10,
      suppression: 5,
      isAntiAir: false,
      canTargetGround: true,
    };
  }),
}));

const createMockGame = () => {
  const rng = {
    next: vi.fn()
      .mockReturnValueOnce(0)
      .mockReturnValueOnce(0.75)
      .mockReturnValueOnce(0.05),
  };

  return {
    scene: { add: vi.fn(), remove: vi.fn() },
    unitManager: {
      getAllUnits: vi.fn().mockReturnValue([]),
      getUnitsInRadius: vi.fn().mockReturnValue([]),
    },
    buildingManager: { findNearestBuilding: vi.fn().mockReturnValue(null) },
    fogOfWarManager: { isUnitVisibleToTeam: vi.fn().mockReturnValue(true) },
    getElevationAt: vi.fn().mockReturnValue(0),
    getTerrainAt: vi.fn().mockReturnValue(null),
    getSimContext: () => ({ rng }),
    visualEffectsManager: {
      createMuzzleFlash: vi.fn(),
      createExplosion: vi.fn(),
    },
    audioManager: {
      playWeaponSound: vi.fn(),
      playImpactSound: vi.fn(),
    },
    minimapRenderer: {
      createCombatIndicator: vi.fn(),
    },
    damageNumberManager: {
      createDamageNumber: vi.fn(),
    },
    combatEvents: {
      emit: vi.fn(),
    },
  } as unknown as Game;
};

const createUnitStub = (overrides: Partial<Record<string, unknown>> = {}) => ({
  team: 'player',
  name: 'Stub Unit',
  morale: 100,
  position: new THREE.Vector3(0, 0, 0),
  mesh: new THREE.Object3D(),
  isGarrisoned: false,
  garrisonedBuilding: null,
  addWeaponDamage: vi.fn(),
  takeDamage: vi.fn(),
  suppressMorale: vi.fn(),
  getArmor: () => 0,
  ...overrides,
});

describe('CombatManager events', () => {
  let game: Game;
  let combatManager: CombatManager;

  beforeEach(() => {
    vi.clearAllMocks();
    game = createMockGame();
    combatManager = new CombatManager(game);
    combatManager.initialize();
  });

  it('publishes typed combat events when a projectile resolves', () => {
    const attacker = createUnitStub({
      name: 'Attacker',
      team: 'player',
    });

    let target: ReturnType<typeof createUnitStub>;
    target = createUnitStub({
      name: 'Target',
      team: 'enemy',
      position: new THREE.Vector3(10, 0, 0),
      category: 'INF',
      health: 100,
      getArmor: () => 0,
      takeDamage: vi.fn((amount: number) => {
        const unit = target as { health: number };
        unit.health = Math.max(0, unit.health - amount);
      }),
      suppressMorale: vi.fn(),
    });

    combatManager.fireWeapon(
      attacker as never,
      target as never,
      'test_rifle',
      0
    );
    combatManager.update(1);

    expect(game.combatEvents.emit).toHaveBeenCalledWith(
      'attackRecorded',
      expect.objectContaining({
        attacker,
        target,
        weaponId: 'test_rifle',
        weaponIndex: 0,
      })
    );

    expect(game.combatEvents.emit).toHaveBeenCalledWith(
      'damageResolved',
      expect.objectContaining({
        attacker,
        target,
        damage: expect.any(Number),
      })
    );
  });

  it('credits kills when the combat event bus records an attack', () => {
    const combatEvents = new TypedEventBus<{
      attackRecorded: {
        attacker: any;
        target: any;
        weaponId: string;
        weaponIndex: number;
      };
      damageResolved: {
        attacker: any;
        target: any;
        damage: number;
        criticalHit: boolean;
        penetrated: boolean;
      };
    }>();

    const createSimContext = () => ({
      currentMap: null,
      phase: GamePhase.Setup,
      rng: { next: () => 0.5 },
      getElevationAt: () => 0,
      getTerrainAt: () => null,
      getWeaponData: () => undefined,
      getUnitData: () => undefined,
      getUnitsInRadius: () => [],
      getAllUnits: () => [],
      destroyUnit: vi.fn(),
      findPath: vi.fn((_from: THREE.Vector3, to: THREE.Vector3) => [to.clone()]),
      findNearestReachablePosition: vi.fn((_from: THREE.Vector3, to: THREE.Vector3) => to.clone()),
      findNearestBuilding: () => null,
      hasBuildingCapacity: () => false,
      tryGarrison: () => false,
      ungarrison: () => null,
      spawnDefensiveStructure: () => null,
      tryMount: () => false,
      unloadAll: () => [],
      isPositionOnNavMesh: () => true,
      isFogOfWarEnabled: () => false,
      isPositionVisible: () => true,
    });

    const gameStub = {
      combatEvents,
      currentMap: null,
      phase: GamePhase.Setup,
      scene: { add: vi.fn(), remove: vi.fn() },
      selectionManager: { removeFromSelection: vi.fn() },
      instancedUnitRenderer: { registerUnit: vi.fn(), unregisterUnit: vi.fn() },
      batchedUIRenderer: { registerUnit: vi.fn(), unregisterUnit: vi.fn() },
      tacticalIconRenderer: { registerUnit: vi.fn(), unregisterUnit: vi.fn() },
      transportManager: {
        isTransport: vi.fn().mockReturnValue(false),
        onTransportDestroyed: vi.fn(),
        dismount: vi.fn(),
      },
      buildingManager: {
        ungarrison: vi.fn(),
      },
      incrementUnitsLost: vi.fn(),
      incrementUnitsDestroyed: vi.fn(),
      getElevationAt: vi.fn().mockReturnValue(0),
      getTerrainAt: vi.fn().mockReturnValue(null),
      getSimContext: createSimContext,
    } as unknown as Game;

    const unitManager = new UnitManager(gameStub);
    (gameStub as unknown as { unitManager: UnitManager }).unitManager = unitManager;

    const attacker = unitManager.spawnUnit({
      position: new THREE.Vector3(0, 0, 0),
      team: 'player',
      ownerId: 'player',
      unitType: 'test_rifleman',
      name: 'Attacker',
    });
    const target = unitManager.spawnUnit({
      position: new THREE.Vector3(10, 0, 0),
      team: 'enemy',
      ownerId: 'enemy',
      unitType: 'test_target',
      name: 'Target',
    });

    combatEvents.emit('attackRecorded', {
      attacker,
      target,
      weaponId: 'test_rifle',
      weaponIndex: 0,
    });

    unitManager.destroyUnit(target);

    expect(attacker.kills).toBe(1);
  });
});
