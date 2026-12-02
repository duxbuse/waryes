/**
 * Unit tests for the Unit class
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import * as THREE from 'three';
import { Unit, type UnitConfig } from '../../src/game/units/Unit';
import type { Game } from '../../src/core/Game';

// Minimal SimGameContext mock for SimUnit construction and updates
const createMockSimContext = () => ({
  currentMap: null,
  phase: 'battle' as const,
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

// Expose simContext for assertions in tests
let currentSimContext: ReturnType<typeof createMockSimContext>;

// Mock the Game class with all required managers
const createMockGame = () => {
  currentSimContext = createMockSimContext();
  return {
    unitManager: {
      destroyUnit: vi.fn(),
      getAllUnits: vi.fn().mockReturnValue([]),
      getUnitsInRadius: vi.fn().mockReturnValue([]),
    },
    selectionManager: {
      removeFromSelection: vi.fn(),
    },
    scene: {
      add: vi.fn(),
      remove: vi.fn(),
    },
    pathfindingManager: {
      findPath: vi.fn((_from: THREE.Vector3, to: THREE.Vector3) => [to.clone()]),
      findNearestReachablePosition: vi.fn((_from: THREE.Vector3, to: THREE.Vector3) => to.clone()),
    },
    getElevationAt: vi.fn().mockReturnValue(0),
    getSimContext: () => currentSimContext,
  } as unknown as Game;
};

let mockGame: Game;

const createTestUnit = (overrides: Partial<UnitConfig> = {}): Unit => {
  const config: UnitConfig = {
    id: 'test_unit_1',
    name: 'Test Unit',
    unitType: 'infantry',
    team: 'player',
    position: new THREE.Vector3(0, 0, 0),
    maxHealth: 100,
    speed: 5,
    rotationSpeed: 3,
    ...overrides,
  };
  return new Unit(config, mockGame);
};

describe('Unit', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockGame = createMockGame();
  });

  describe('initialization', () => {
    it('should create a unit with correct properties', () => {
      const unit = createTestUnit({
        id: 'unit_1',
        name: 'Infantry Squad',
        unitType: 'infantry',
        team: 'player',
        maxHealth: 50,
      });

      expect(unit.id).toBe('unit_1');
      expect(unit.name).toBe('Infantry Squad');
      expect(unit.unitType).toBe('infantry');
      expect(unit.team).toBe('player');
      expect(unit.health).toBe(50);
      expect(unit.maxHealth).toBe(50);
    });

    it('should initialize selection ring timing from the simulation RNG capability', () => {
      currentSimContext.rng = { next: () => 0.25 };

      const unit = createTestUnit({
        id: 'rng_unit',
        name: 'RNG Unit',
      });

      expect((unit as unknown as { selectionRingTime: number }).selectionRingTime).toBeCloseTo(
        Math.PI / 2,
        12
      );
    });

    it('should start at full health', () => {
      const unit = createTestUnit({ maxHealth: 100 });
      expect(unit.health).toBe(100);
    });

    it('should start at full morale', () => {
      const unit = createTestUnit();
      expect(unit.morale).toBe(100);
    });

    it('should start frozen', () => {
      const unit = createTestUnit();
      expect(unit.isFrozen).toBe(true);
    });

    it('should start unselected', () => {
      const unit = createTestUnit();
      expect(unit.isSelected).toBe(false);
    });
  });

  describe('health', () => {
    it('should take damage correctly', () => {
      const unit = createTestUnit({ maxHealth: 100 });
      unit.takeDamage(30);
      expect(unit.health).toBe(70);
      unit.takeDamage(20);
      expect(unit.health).toBe(50);
    });

    it('should not go below 0 health', () => {
      const unit = createTestUnit({ maxHealth: 100 });
      unit.takeDamage(150);
      expect(unit.health).toBe(0);
    });

    it('should heal correctly', () => {
      const unit = createTestUnit({ maxHealth: 100 });
      unit.takeDamage(50);
      unit.heal(20);
      expect(unit.health).toBe(70);
    });

    it('should not heal above max health', () => {
      const unit = createTestUnit({ maxHealth: 100 });
      unit.takeDamage(80);
      unit.heal(50);
      expect(unit.health).toBe(70);
      unit.heal(50);
      expect(unit.health).toBe(100);
    });

    it('should trigger death when health reaches 0', () => {
      const unit = createTestUnit({ maxHealth: 50 });
      unit.takeDamage(50);
      // Death now goes through SimGameContext.destroyUnit (SimUnit → context)
      expect(currentSimContext.destroyUnit).toHaveBeenCalled();
    });
  });

  describe('morale', () => {
    it('should suppress morale correctly', () => {
      const unit = createTestUnit();
      unit.suppressMorale(30);
      expect(unit.morale).toBe(70);
    });

    it('should not go below 0 morale', () => {
      const unit = createTestUnit();
      unit.suppressMorale(150);
      expect(unit.morale).toBe(0);
    });
  });

  describe('selection', () => {
    it('should toggle selection state', () => {
      const unit = createTestUnit();
      expect(unit.isSelected).toBe(false);

      unit.setSelected(true);
      expect(unit.isSelected).toBe(true);

      unit.setSelected(false);
      expect(unit.isSelected).toBe(false);
    });
  });

  describe('frozen state', () => {
    it('should toggle frozen state', () => {
      const unit = createTestUnit();
      expect(unit.isFrozen).toBe(true);

      unit.setFrozen(false);
      expect(unit.isFrozen).toBe(false);

      unit.setFrozen(true);
      expect(unit.isFrozen).toBe(true);
    });

    it('should not process movement when frozen', () => {
      const unit = createTestUnit();
      const startPos = unit.position.clone();

      unit.setMoveCommand(new THREE.Vector3(100, 0, 100));
      unit.fixedUpdate(1); // Should be ignored while frozen

      expect(unit.position.x).toBe(startPos.x);
      expect(unit.position.z).toBe(startPos.z);
    });
  });

  describe('movement', () => {
    it('should move towards target when not frozen', () => {
      const unit = createTestUnit({
        position: new THREE.Vector3(0, 0, 0),
        speed: 10,
      });

      // Mock pathfinding to return a direct path to target
      (mockGame.pathfindingManager.findPath as ReturnType<typeof vi.fn>).mockReturnValue([
        new THREE.Vector3(100, 0, 0),
      ]);

      unit.setFrozen(false);
      unit.setMoveCommand(new THREE.Vector3(100, 0, 0));
      unit.fixedUpdate(1); // Move for 1 second

      // Should have moved towards target
      expect(unit.position.x).toBeGreaterThan(0);
    });
  });

  describe('position', () => {
    it('should return correct position', () => {
      const unit = createTestUnit({
        position: new THREE.Vector3(10, 0, 20),
      });

      expect(unit.position.x).toBe(10);
      expect(unit.position.y).toBe(0);
      expect(unit.position.z).toBe(20);
      expect(unit.mesh).toBeInstanceOf(THREE.Group);
      expect(unit.mesh.position).toEqual(unit.position);
    });
  });

  it('starts at the veterancy assigned during deployment', () => {
    const unit = createTestUnit({ veterancy: 1 });

    expect(unit.veterancy).toBe(1);
  });

  it('provides fallback armor when the unit has no catalog data', () => {
    const unit = createTestUnit();

    expect(unit.getArmor('front')).toBe(1);
    expect(unit.getArmor('side')).toBe(1);
    expect(unit.getArmor('rear')).toBe(1);
    expect(unit.getArmor('top')).toBe(0);
  });

  it('keeps units without weapons unable to fire', () => {
    const unit = createTestUnit();

    expect(unit.getWeapons()).toEqual([]);
    expect(unit.getMaxWeaponRange()).toBe(20);
    expect(unit.canFire()).toBe(false);
  });

  it('distinguishes player, allied, and enemy ownership and colors', () => {
    const player = createTestUnit({ id: 'player-unit' });
    const ally = createTestUnit({ id: 'ally-unit', ownerId: 'ally1' });
    const enemy = createTestUnit({ id: 'enemy-unit', team: 'enemy' });

    expect(player.isPlayerOwned()).toBe(true);
    expect(player.isAllied()).toBe(false);
    expect(player.getUnitColor()).toBe(0x4a9eff);

    expect(ally.isPlayerOwned()).toBe(false);
    expect(ally.isAllied()).toBe(true);
    expect(ally.getUnitColor()).toBe(0x4aff4a);

    expect(enemy.isPlayerOwned()).toBe(false);
    expect(enemy.isAllied()).toBe(false);
    expect(enemy.getUnitColor()).toBe(0xff4a4a);
  });
});
