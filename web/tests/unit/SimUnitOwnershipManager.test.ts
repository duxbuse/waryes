import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { SimUnitOwnershipManager } from '@shared/simulation/SimUnitOwnershipManager';
import type { SimUnit } from '@shared/simulation/SimUnit';

const createSimUnit = (id: string, team: 'player' | 'enemy', x: number, z: number): SimUnit =>
  ({
    id,
    name: id,
    unitType: 'test',
    team,
    ownerId: team,
    maxHealth: 100,
    speed: 5,
    rotationSpeed: 3,
    cost: 100,
    transportCapacity: 0,
    simPosition: new THREE.Vector3(x, 0, z),
    position: new THREE.Vector3(x, 0, z),
    isAllied: () => false,
  } as unknown as SimUnit);

describe('SimUnitOwnershipManager', () => {
  it('registers, looks up, queries, and unregisters units through one shared index', () => {
    const manager = new SimUnitOwnershipManager();
    const playerUnit = createSimUnit('player-1', 'player', 0, 0);
    const enemyUnit = createSimUnit('enemy-1', 'enemy', 12, 0);
    const farEnemy = createSimUnit('enemy-2', 'enemy', 120, 0);

    manager.registerUnit(playerUnit);
    manager.registerUnit(enemyUnit);
    manager.registerUnit(farEnemy);

    expect(manager.getUnitById('player-1')).toBe(playerUnit);
    expect(manager.findUnitBySim(enemyUnit)).toBe(enemyUnit);
    expect(manager.getAllUnits('player')).toEqual([playerUnit]);
    expect(manager.getAllUnits('enemy')).toEqual([enemyUnit, farEnemy]);
    expect(manager.getUnitsInRadius(new THREE.Vector3(0, 0, 0), 20, 'enemy')).toEqual([enemyUnit]);

    manager.unregisterUnit(enemyUnit);

    expect(manager.getUnitById('enemy-1')).toBeNull();
    expect(manager.getAllUnits('enemy')).toEqual([farEnemy]);
    expect(manager.getUnitsInRadius(new THREE.Vector3(0, 0, 0), 20)).toEqual([playerUnit]);
  });
});
