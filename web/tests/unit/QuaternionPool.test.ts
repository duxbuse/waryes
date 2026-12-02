import { beforeEach, describe, expect, it } from 'vitest';
import { QuaternionPool } from '../../src/game/utils/QuaternionPool';

const identity = [0, 0, 0, 1];

describe('QuaternionPool', () => {
  beforeEach(() => QuaternionPool.reset());

  it('acquires a quaternion at the identity rotation', () => {
    expect(QuaternionPool.acquire().toArray()).toEqual(identity);
  });

  it('keeps simultaneously acquired quaternions independent', () => {
    const first = QuaternionPool.acquire();
    const second = QuaternionPool.acquire();
    first.set(1, 0, 0, 0);

    expect(first).not.toBe(second);
    expect(second.toArray()).toEqual(identity);
  });

  it('reuses the same quaternions in order and clears their previous values after reset', () => {
    const first = QuaternionPool.acquire().set(1, 0, 0, 0);
    const second = QuaternionPool.acquire().set(0, 1, 0, 0);
    QuaternionPool.reset();
    QuaternionPool.reset();

    const reusedFirst = QuaternionPool.acquire();
    const reusedSecond = QuaternionPool.acquire();
    expect(reusedFirst).toBe(first);
    expect(reusedSecond).toBe(second);
    expect(reusedFirst.toArray()).toEqual(identity);
    expect(reusedSecond.toArray()).toEqual(identity);
  });

  it('grows past its initial 200 slots without aliasing outstanding quaternions', () => {
    const acquired = Array.from({ length: 250 }, () => QuaternionPool.acquire());
    expect(new Set(acquired).size).toBe(250);
    expect(acquired.every(quaternion => quaternion.equals(acquired[0]!))).toBe(true);
    expect(acquired[249]?.toArray()).toEqual(identity);
  });

  it('keeps a released quaternion unchanged and unreused until reset', () => {
    const quaternion = QuaternionPool.acquire().set(0, 0, 1, 0);
    QuaternionPool.release(quaternion);

    expect(QuaternionPool.acquire()).not.toBe(quaternion);
    expect(quaternion.toArray()).toEqual([0, 0, 1, 0]);
  });
});
