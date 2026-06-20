import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { TransportManager } from '../../src/game/managers/TransportManager';

type SimUnitStub = {
  id: string;
  transportCapacity: number;
  mountedIn: SimUnitStub | null;
  simPosition: THREE.Vector3;
  setMountedIn: (transport: SimUnitStub | null) => void;
};

type UnitStub = {
  id: string;
  name: string;
  position: THREE.Vector3;
  mesh: THREE.Group;
  sim: SimUnitStub;
  mountedIn: SimUnitStub | null;
  transportCapacity: number;
};

const createSimUnit = (id: string, transportCapacity = 0): SimUnitStub => {
  const simPosition = new THREE.Vector3();
  const simUnit: SimUnitStub = {
    id,
    transportCapacity,
    mountedIn: null,
    simPosition,
    setMountedIn(transport) {
      simUnit.mountedIn = transport;
    },
  };

  return simUnit;
};

const createUnit = (id: string, transportCapacity = 0): UnitStub => {
  const sim = createSimUnit(id, transportCapacity);
  return {
    id,
    name: id,
    position: sim.simPosition,
    mesh: new THREE.Group(),
    sim,
    mountedIn: null,
    transportCapacity,
  };
};

describe('TransportManager', () => {
  it('uses a narrow unitManager capability for passenger and transport lookups', () => {
    const transport = createUnit('transport', 2);
    const passenger = createUnit('passenger');

    const unitManager = {
      findUnitBySim: vi.fn((simUnit: SimUnitStub) => {
        if (simUnit.id === transport.id) return transport;
        if (simUnit.id === passenger.id) return passenger;
        return null;
      }),
    };

    const manager = new TransportManager({ unitManager } as never);

    expect(manager.tryMount(passenger as never, transport as never)).toBe(true);
    expect(manager.getPassengers(transport as never)).toEqual([passenger]);
    expect(manager.getTransport(passenger as never)).toBe(transport);
    expect(unitManager.findUnitBySim).toHaveBeenCalledWith(passenger.sim);
    expect(unitManager.findUnitBySim).toHaveBeenCalledWith(transport.sim);
  });
});
