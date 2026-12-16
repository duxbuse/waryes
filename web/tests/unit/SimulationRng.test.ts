import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import type { Building } from '@shared/data/types';
import { SimBuildingManager } from '@shared/simulation/SimBuildingManager';
import { SimTransportManager } from '@shared/simulation/SimTransportManager';
import type { SimUnit } from '@shared/simulation/SimUnit';

const createRng = (...values: number[]) => {
  let index = 0;
  return {
    next: () => values[Math.min(index++, values.length - 1)] ?? 0.5,
  };
};

const createBuilding = (overrides: Partial<Building> = {}): Building => ({
  x: 10,
  z: 20,
  width: 8,
  depth: 6,
  height: 0.2,
  type: 'factory',
  subtype: 'workshop',
  garrisonCapacity: 2,
  defenseBonus: 0.5,
  stealthBonus: 0.5,
  rotation: 0,
  ...overrides,
});

const createSimUnitStub = (overrides: Partial<SimUnit> = {}): SimUnit =>
  ({
    id: 'unit',
    simPosition: new THREE.Vector3(0, 0, 0),
    transportCapacity: 0,
    mountedIn: null,
    team: 'player',
    health: 100,
    setGarrisonedIn: () => {},
    setMountedIn: () => {},
    ...overrides,
  }) as SimUnit;

describe('simulation RNG seams', () => {
  it('uses the injected RNG for building ungarrison exit positions', () => {
    const rng = createRng(0.25);
    const manager = new SimBuildingManager(() => rng.next());
    const building = createBuilding();
    const unit = createSimUnitStub({
      data: { category: 'INF', canBeTransported: true } as SimUnit['data'],
      setGarrisonedIn: () => {},
    });

    manager.initialize([building]);

    expect(manager.tryGarrison(unit, building)).toBe(true);

    const exitPos = manager.ungarrison(unit, building);

    expect(exitPos).not.toBeNull();
    expect(exitPos?.x).toBeCloseTo(10, 5);
    expect(exitPos?.y).toBeCloseTo(0, 5);
    expect(exitPos?.z).toBeCloseTo(30, 5);
  });

  it('uses the injected RNG for transport dismount exit positions', () => {
    const rng = createRng(0.25, 0.5);
    const manager = new SimTransportManager(() => rng.next());
    const transport = createSimUnitStub({
      id: 'transport',
      transportCapacity: 2,
      simPosition: new THREE.Vector3(4, 6, 8),
    });
    const passenger = createSimUnitStub({
      id: 'passenger',
    });

    expect(manager.tryMount(passenger, transport)).toBe(true);

    const exitPos = manager.dismount(passenger, transport);

    expect(exitPos).not.toBeNull();
    expect(exitPos?.x).toBeCloseTo(4, 5);
    expect(exitPos?.y).toBeCloseTo(6, 5);
    expect(exitPos?.z).toBeCloseTo(12, 5);
  });
});
