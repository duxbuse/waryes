import { Vector3 } from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import type { SimGameContext } from '@shared/core/SimGameContext';
import type { UnitData } from '@shared/data/types';
import { SimUnit, type SimUnitConfig } from '@shared/simulation/SimUnit';

export function simContext(overrides: Partial<SimGameContext> = {}): SimGameContext {
  return {
    currentMap: null,
    phase: GamePhase.Battle,
    rng: { next: () => 0.5 },
    getElevationAt: () => 0,
    getTerrainAt: () => null,
    getWeaponData: () => undefined,
    getUnitData: () => undefined,
    getUnitsInRadius: () => [],
    getAllUnits: () => [],
    destroyUnit: () => {},
    findPath: (_, to) => [to.clone()],
    findNearestReachablePosition: (_, to) => to.clone(),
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
    ...overrides,
  };
}

export function unitData(overrides: Partial<UnitData>): UnitData {
  return {
    id: 'test_unit', name: 'Test Unit', category: 'INF', cost: 100, health: 100, tags: [],
    speed: { road: 6, offRoad: 6, rotation: 3 },
    armor: { front: 0, side: 0, rear: 0, top: 0 },
    optics: 'Normal', stealth: 'None', isCommander: false, commanderAuraRadius: 0,
    transportCapacity: 0, canBeTransported: false, transportSize: 1, veterancyBonus: 0,
    weapons: [], ...overrides,
  };
}

export function simUnit(context: SimGameContext, overrides: Partial<SimUnitConfig> = {}) {
  return new SimUnit({
    id: 'unit-1', team: 'player', name: 'Test Unit', unitType: 'test_unit',
    position: new Vector3(), maxHealth: 100, speed: 6, rotationSpeed: 3,
    ...overrides,
  }, context);
}
