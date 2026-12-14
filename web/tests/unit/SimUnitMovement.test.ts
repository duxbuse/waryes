import { Vector3 } from 'three';
import { describe, expect, it, vi } from 'vitest';
import { simContext, simUnit } from './simContext';
import { SimUnit, UnitCommand } from '@shared/simulation/SimUnit';

const destination = new Vector3(20, 0, 0);
const queuedDestination = new Vector3(24, 0, 0);

function createBlockedRoute() {
  let routeAvailable = true;
  const findPath = vi.fn((_from: Vector3, to: Vector3): Vector3[] | null => {
    if (findPath.mock.calls.length === 1) return [to.clone()];
    if (!routeAvailable) return null;
    return [
      new Vector3(_from.x, 0, 4),
      new Vector3(to.x, 0, 4),
      to.clone(),
    ];
  });
  const context = simContext({
    rng: { next: () => 0 },
    followExactWaypoints: true,
    getElevationAt: (x, z) => x >= 2 && x <= 8 && Math.abs(z) < 2 ? 16 : 0,
    findPath,
    findNearestReachablePosition: () => null,
  });
  const unit = simUnit(context, { speed: 12, rotationSpeed: 6 });
  unit.setFrozen(false);
  return { unit, findPath, setRouteAvailable: (available: boolean) => { routeAvailable = available; } };
}

function advance(unit: SimUnit, ticks: number): void {
  for (let i = 0; i < ticks; i++) unit.fixedUpdate(1 / 60);
}

describe('SimUnit movement recovery', () => {
  it('holds the move order while frozen and acts on it once released', () => {
    const unit = simUnit(simContext());
    expect(unit.isFrozen).toBe(true);
    unit.setMoveCommand(destination);
    advance(unit, 60);
    expect(unit.simPosition).toEqual(new Vector3());
    unit.setFrozen(false);
    expect(unit.isFrozen).toBe(false);
    advance(unit, 60);
    expect(unit.simPosition.x).toBeGreaterThan(0);
  });

  it.each([
    'setMoveCommand',
    'setFastMoveCommand',
    'setAttackMoveCommand',
    'setReverseCommand',
  ] as const)('resumes %s after escaping a blocked leg before starting the queued order', method => {
    const { unit, findPath } = createBlockedRoute();
    unit[method](destination);
    unit.queueMoveCommand(queuedDestination);

    let reachedFirstDestination = false;
    for (let i = 0; i < 720; i++) {
      unit.fixedUpdate(1 / 60);
      if (unit.simPosition.equals(destination)) reachedFirstDestination = true;
      if (unit.getCurrentCommand().target?.equals(queuedDestination)) {
        expect(reachedFirstDestination).toBe(true);
      }
    }

    expect(findPath.mock.calls.filter(([, target]) => target.equals(destination))).toHaveLength(2);
    expect(unit.simPosition).toEqual(queuedDestination);
    expect(unit.getCurrentCommand().type).toBe(UnitCommand.None);
  });

  it('keeps the original order while a route is temporarily unavailable after recovery', () => {
    const { unit, findPath, setRouteAvailable } = createBlockedRoute();
    setRouteAvailable(false);
    unit.setMoveCommand(destination);
    unit.queueMoveCommand(queuedDestination);

    advance(unit, 150);
    expect(unit.getCurrentCommand().target).toEqual(destination);
    expect(unit.getCommandQueue()[0]?.target).toEqual(queuedDestination);
    expect(findPath).toHaveBeenCalledTimes(3);

    setRouteAvailable(true);
    advance(unit, 480);
    expect(unit.simPosition).toEqual(queuedDestination);
    expect(unit.getCurrentCommand().type).toBe(UnitCommand.None);
  });
});
