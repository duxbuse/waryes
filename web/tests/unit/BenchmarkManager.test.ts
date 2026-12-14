import { describe, expect, it, vi } from 'vitest';
import * as THREE from 'three';
import { BenchmarkManager } from '../../src/game/debug/BenchmarkManager';
import type { Game } from '../../src/core/Game';

function createBenchmarkGame() {
  const spawnUnit = vi.fn();

  return {
    getElevationAt: vi.fn((x: number, z: number) => x + z),
    unitManager: {
      spawnUnit,
    },
  } as unknown as Game & {
    getElevationAt: (x: number, z: number) => number;
    unitManager: {
      spawnUnit: typeof spawnUnit;
    };
  };
}

describe('BenchmarkManager', () => {
  it('spawns the same benchmark setup for a fixed random source', () => {
    const rngValues = [
      0.1, 0.2, 0.8,
      0.4, 0.6, 0.1,
      0.9, 0.3, 0.5,
      0.7, 0.8, 0.2,
      0.05, 0.95, 0.45,
      0.15, 0.25, 0.35,
    ];
    const createRng = () => {
      let index = 0;
      return vi.fn(() => {
        const value = rngValues[index % rngValues.length]!;
        index++;
        return value;
      });
    };

    const originalRandom = vi.spyOn(Math, 'random').mockImplementation(() => {
      throw new Error('ambient random should not be used');
    });

    const firstGame = createBenchmarkGame();
    const firstRng = createRng();
    const firstManager = new BenchmarkManager(firstGame, firstRng);
    (firstManager as unknown as { spawnBenchmarkUnits: () => void }).spawnBenchmarkUnits();

    const secondGame = createBenchmarkGame();
    const secondRng = createRng();
    const secondManager = new BenchmarkManager(secondGame, secondRng);
    (secondManager as unknown as { spawnBenchmarkUnits: () => void }).spawnBenchmarkUnits();

    expect(originalRandom).not.toHaveBeenCalled();
    expect(firstRng).toHaveBeenCalledTimes(300);
    expect(secondRng).toHaveBeenCalledTimes(300);
    expect(firstGame.unitManager.spawnUnit.mock.calls).toEqual(
      secondGame.unitManager.spawnUnit.mock.calls
    );

    const firstSpawn = firstGame.unitManager.spawnUnit.mock.calls[0]?.[0];
    expect(firstSpawn).toMatchObject({
      position: expect.any(THREE.Vector3),
      team: 'player',
      ownerId: 'player',
    });

    const spawnedUnitTypes = firstGame.unitManager.spawnUnit.mock.calls.map((call) => call[0].unitType);
    expect(spawnedUnitTypes).toContain('vanguard_hunter_tank');
    expect(spawnedUnitTypes).toContain('vanguard_infantry');
  });
});

it('times real display intervals only after the simulation worker has produced a frame', () => {
  const game = createBenchmarkGame();
  let tick = 0;
  Object.assign(game,{ multiplayerBattleSync: { getServerTick: () => tick } });
  const benchmark = new BenchmarkManager(game, () => 0.5);
  Object.assign(benchmark, {running:true});
  benchmark.update(2);
  tick=1;
  for (let i=0;i<19;i++) benchmark.update(0.05);
  benchmark.update(0.25);
  const result=benchmark.getResults();
  expect(result.totalFrames).toBe(20);
  expect(result.p95FrameMs).toBeCloseTo(50);
  expect(result.avgFps).toBeCloseTo(20 / 1.2);
});

it('can close the benchmark report without an inline script', () => {
  const manager = new BenchmarkManager(createBenchmarkGame(), () => 0.5);
  manager.stopBenchmark();
  const close = [...document.querySelectorAll('button')].find(button => button.textContent === 'Close')!;
  expect(close.hasAttribute('onclick')).toBe(false);
  close.click();
  expect(close.isConnected).toBe(false);
});
