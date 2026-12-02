import { describe, expect, it, vi } from 'vitest';
import * as THREE from 'three';
import type { UnitData } from '@shared/data/types';
import { AuthoritativeGame } from '../../../server/game/AuthoritativeGame';
import { GamePhase } from '@shared/core/GamePhase';
import type { SimUnit } from '@shared/simulation/SimUnit';

const { ownershipManagerMock, ownershipManagerCtor } = vi.hoisted(() => {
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

  return { ownershipManagerMock, ownershipManagerCtor };
});

vi.mock('@shared/simulation/SimUnitOwnershipManager', () => ({
  SimUnitOwnershipManager: ownershipManagerCtor,
}));

vi.mock('../../../server/game/ServerDataLoader', () => ({
  getUnitById: vi.fn(),
  getWeaponById: vi.fn(),
}));

const createUnitData = (id: string): UnitData =>
  ({
    id,
    name: id,
    cost: 100,
    category: 'INF',
    tags: [],
    health: 100,
    speed: {
      road: 6,
      offRoad: 4,
      rotation: 3,
    },
    armor: {
      front: 1,
      side: 1,
      rear: 1,
      top: 0,
    },
    optics: 'Normal',
    stealth: 'None',
    isCommander: false,
    commanderAuraRadius: 0,
    transportCapacity: 0,
    canBeTransported: false,
    transportSize: 1,
    weapons: [],
    veterancyBonus: 0,
  }) as UnitData;

describe('AuthoritativeGame ownership delegation', () => {
  it('routes unit registration, lookup, radius queries, and destruction through the shared ownership manager', () => {
    const broadcasts: object[] = [];
    const game = new AuthoritativeGame({
      mapSeed: 12345,
      mapSize: 'small',
      broadcast: message => {
        broadcasts.push(message);
      },
    });

    ownershipManagerMock.getAllUnits.mockReturnValue([]);
    ownershipManagerMock.getUnitsInRadius.mockReturnValue([]);

    const unit = game.spawnUnit({
      id: 'unit_1',
      name: 'Test Infantry',
      unitType: 'test_infantry',
      team: 'player',
      ownerId: 'player',
      position: new THREE.Vector3(10, 0, 10),
      maxHealth: 100,
      speed: 4,
      rotationSpeed: 3,
      unitData: createUnitData('test_infantry'),
    });

    expect(ownershipManagerMock.registerUnit).toHaveBeenCalledWith(unit);
    expect(game.getUnitCount()).toBe(0);
    expect(game.getAllUnits('player')).toEqual([]);
    expect(game.getUnitsInRadius(new THREE.Vector3(10, 0, 10), 25, 'player')).toEqual([]);
    expect(ownershipManagerMock.getAllUnits).toHaveBeenCalledWith('player');
    expect(ownershipManagerMock.getUnitsInRadius).toHaveBeenCalledWith(
      expect.any(THREE.Vector3),
      25,
      'player',
    );

    ownershipManagerMock.getUnitById.mockReturnValue(unit);
    game.destroyUnit(unit);

    expect(ownershipManagerMock.getUnitById).toHaveBeenCalledWith(unit.id);
    expect(ownershipManagerMock.unregisterUnit).toHaveBeenCalledWith(unit);
    expect(game.getPhase()).toBe(GamePhase.Loading);
    expect(broadcasts).toEqual([]);
  });
});
