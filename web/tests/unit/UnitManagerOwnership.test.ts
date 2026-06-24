import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { GamePhase } from '../../src/core/Game';
import { UnitManager } from '../../src/game/managers/UnitManager';
import type { Game } from '../../src/core/Game';
import type { SimUnit } from '@shared/simulation/SimUnit';

const { ownershipManagerMock, ownershipManagerCtor, unitCtor } = vi.hoisted(() => {
  const ownershipManagerMock = {
    registerUnit: vi.fn(),
    unregisterUnit: vi.fn(),
    updateUnit: vi.fn(),
    getUnitById: vi.fn(),
    findUnitBySim: vi.fn(),
    getAllUnits: vi.fn(() => [] as SimUnit[]),
    getUnitsInRadius: vi.fn(() => [] as SimUnit[]),
    clear: vi.fn(),
  };

  const ownershipManagerCtor = vi.fn(() => ownershipManagerMock);

  const unitCtor = vi.fn((config: {
    id: string;
    name: string;
    unitType: string;
    team: 'player' | 'enemy';
    ownerId?: string;
    position: THREE.Vector3;
  }) => {
    const simUnit = {
      id: config.id,
      name: config.name,
      unitType: config.unitType,
      team: config.team,
      ownerId: config.ownerId ?? config.team,
      position: config.position.clone(),
      simPosition: config.position.clone(),
      isAllied: () => false,
    } as unknown as SimUnit;

    return {
      id: config.id,
      name: config.name,
      unitType: config.unitType,
      team: config.team,
      ownerId: config.ownerId ?? config.team,
      position: config.position.clone(),
      mesh: new THREE.Object3D(),
      sim: simUnit,
      setFrozen: vi.fn(),
      dispose: vi.fn(),
    };
  });

  return { ownershipManagerMock, ownershipManagerCtor, unitCtor };
});

vi.mock('@shared/simulation/SimUnitOwnershipManager', () => ({
  SimUnitOwnershipManager: ownershipManagerCtor,
}));

vi.mock('../../src/game/units/Unit', () => ({
  Unit: unitCtor,
}));

const createGame = (): Game =>
  ({
    phase: GamePhase.Setup,
    scene: {
      add: vi.fn(),
      remove: vi.fn(),
    },
    selectionManager: {
      removeFromSelection: vi.fn(),
      clearSelection: vi.fn(),
    },
    instancedUnitRenderer: {
      registerUnit: vi.fn(),
      unregisterUnit: vi.fn(),
    },
    batchedUIRenderer: {
      registerUnit: vi.fn(),
      unregisterUnit: vi.fn(),
    },
    tacticalIconRenderer: {
      registerUnit: vi.fn(),
      unregisterUnit: vi.fn(),
    },
    incrementUnitsLost: vi.fn(),
    incrementUnitsDestroyed: vi.fn(),
  }) as unknown as Game;

describe('UnitManager ownership boundary', () => {
  it('routes client unit registration, lookup, destruction, and radius queries through the shared simulation index', () => {
    const game = createGame();
    const unitManager = new UnitManager(game);

    const spawnedUnit = unitManager.spawnUnit({
      position: new THREE.Vector3(12, 0, 18),
      team: 'player',
      ownerId: 'player',
      unitType: 'test_infantry',
      name: 'Test Infantry',
    });

    ownershipManagerMock.getAllUnits.mockReturnValue([spawnedUnit.sim]);
    ownershipManagerMock.getUnitsInRadius.mockReturnValue([spawnedUnit.sim]);

    expect(ownershipManagerCtor).toHaveBeenCalledWith(50);
    expect(ownershipManagerMock.registerUnit).toHaveBeenCalledWith(spawnedUnit.sim);
    expect(unitManager.getUnitById(spawnedUnit.id)).toBe(spawnedUnit);
    expect(unitManager.findUnitBySim(spawnedUnit.sim)).toBe(spawnedUnit);
    expect(unitManager.getAllUnits('player')).toEqual([spawnedUnit]);
    expect(unitManager.getUnitsInRadius(new THREE.Vector3(0, 0, 0), 20, 'player')).toEqual([spawnedUnit]);
    expect(ownershipManagerMock.getAllUnits).toHaveBeenCalledWith('player');
    expect(ownershipManagerMock.getUnitsInRadius).toHaveBeenCalledWith(
      expect.any(THREE.Vector3),
      20,
      'player',
    );

    unitManager.destroyUnit(spawnedUnit);

    expect(ownershipManagerMock.unregisterUnit).toHaveBeenCalledWith(spawnedUnit.sim);
    expect(game.selectionManager.removeFromSelection).toHaveBeenCalledWith(spawnedUnit);
    expect(game.scene.remove).toHaveBeenCalledWith(spawnedUnit.mesh);
    expect(spawnedUnit.dispose).toHaveBeenCalledTimes(1);
  });
});
