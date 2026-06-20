import { describe, expect, it, vi } from 'vitest';
import { GamePhase } from '@shared/core/GamePhase';
import { BattleRuntime, type BattleRuntimeFactoryOverrides, type BattleRuntimeGraph, type RuntimeManager } from '../../src/core/BattleRuntime';

const manager = (name: string, calls: string[]): RuntimeManager => ({
  fixedUpdate: vi.fn(() => calls.push(`${name}.fixed`)),
  update: vi.fn(() => calls.push(`${name}.update`)),
});

describe('BattleRuntime', () => {
  it('creates the manager graph through runtime factories and initializes the core managers', () => {
    const calls: string[] = [];
    const makeManager = (name: string): RuntimeManager => ({
      initialize: vi.fn(() => calls.push(`${name}.initialize`)),
      update: vi.fn(() => calls.push(`${name}.update`)),
      fixedUpdate: vi.fn(() => calls.push(`${name}.fixed`)),
    });

    const initializeSpatialAudio = vi.fn();
    const factories: BattleRuntimeFactoryOverrides = {
      inputManager: vi.fn(() => makeManager('input')) as BattleRuntimeFactoryOverrides['inputManager'],
      selectionManager: vi.fn(() => makeManager('selection')) as BattleRuntimeFactoryOverrides['selectionManager'],
      unitManager: vi.fn(() => makeManager('unit')) as BattleRuntimeFactoryOverrides['unitManager'],
      deploymentManager: vi.fn(() => makeManager('deployment')) as BattleRuntimeFactoryOverrides['deploymentManager'],
      economyManager: vi.fn(() => ({
        ...makeManager('economy'),
        setVictoryCallback: vi.fn(),
      })) as BattleRuntimeFactoryOverrides['economyManager'],
      combatManager: vi.fn(() => makeManager('combat')) as BattleRuntimeFactoryOverrides['combatManager'],
      aiManager: vi.fn(() => makeManager('ai')) as BattleRuntimeFactoryOverrides['aiManager'],
      reinforcementManager: vi.fn(() => makeManager('reinforcement')) as BattleRuntimeFactoryOverrides['reinforcementManager'],
      fogOfWarManager: vi.fn(() => makeManager('fog')) as BattleRuntimeFactoryOverrides['fogOfWarManager'],
      multiplayerManager: vi.fn(() => makeManager('multiplayer')) as BattleRuntimeFactoryOverrides['multiplayerManager'],
      multiplayerBattleSync: vi.fn(() => makeManager('multiplayerSync')) as BattleRuntimeFactoryOverrides['multiplayerBattleSync'],
      buildingManager: vi.fn(() => makeManager('building')) as BattleRuntimeFactoryOverrides['buildingManager'],
      transportManager: vi.fn(() => makeManager('transport')) as BattleRuntimeFactoryOverrides['transportManager'],
      smokeManager: vi.fn(() => makeManager('smoke')) as BattleRuntimeFactoryOverrides['smokeManager'],
      pathfindingManager: vi.fn(() => ({ ...makeManager('pathfinding'), resetFrameBudget: vi.fn() })) as BattleRuntimeFactoryOverrides['pathfindingManager'],
      navMeshManager: vi.fn(() => ({ ...makeManager('navmesh'), resetFrameBudget: vi.fn(), initWasm: vi.fn().mockResolvedValue(undefined) })) as BattleRuntimeFactoryOverrides['navMeshManager'],
      damageNumberManager: vi.fn(() => makeManager('damage')) as BattleRuntimeFactoryOverrides['damageNumberManager'],
      visualEffectsManager: vi.fn(() => makeManager('visualEffects')) as BattleRuntimeFactoryOverrides['visualEffectsManager'],
      audioManager: vi.fn(() => ({ initializeSpatialAudio })) as BattleRuntimeFactoryOverrides['audioManager'],
      soundLibrary: vi.fn(() => ({ preloadSounds: vi.fn(), getCachedSoundCount: vi.fn().mockReturnValue(0) })) as BattleRuntimeFactoryOverrides['soundLibrary'],
      spatialAudioManager: vi.fn(() => ({ update: vi.fn() })) as BattleRuntimeFactoryOverrides['spatialAudioManager'],
      screenManager: vi.fn(() => ({ update: vi.fn() })) as BattleRuntimeFactoryOverrides['screenManager'],
      benchmarkManager: vi.fn(() => ({ update: vi.fn() })) as BattleRuntimeFactoryOverrides['benchmarkManager'],
    };

    const runtime = new BattleRuntime({
      phase: GamePhase.MainMenu,
      game: {} as never,
    });

    const graph = runtime.createManagers(factories) as BattleRuntimeGraph;
    runtime.initializeManagers(graph, vi.fn());

    expect(factories.inputManager).toHaveBeenCalledTimes(1);
    expect(factories.selectionManager).toHaveBeenCalledTimes(1);
    expect(factories.unitManager).toHaveBeenCalledTimes(1);
    expect(initializeSpatialAudio).toHaveBeenCalledTimes(1);
    expect(calls).toEqual([
      'input.initialize',
      'selection.initialize',
      'unit.initialize',
      'combat.initialize',
      'visualEffects.initialize',
    ]);
  });

  it('runs fixed timestep managers before variable managers during battle frames', () => {
    const calls: string[] = [];
    const runtime = new BattleRuntime({
      phase: GamePhase.Battle,
      fixedManagers: [manager('unit', calls), manager('combat', calls)],
      variableManagers: [manager('economy', calls), manager('visuals', calls)],
      render: () => calls.push('render'),
    });

    runtime.tick(1000 / 60);

    expect(calls).toEqual([
      'unit.fixed',
      'combat.fixed',
      'economy.update',
      'visuals.update',
      'render',
    ]);
  });

  it('runs setup managers without battle fixed or battle variable managers during setup frames', () => {
    const calls: string[] = [];
    const runtime = new BattleRuntime({
      phase: GamePhase.Setup,
      fixedManagers: [manager('unit', calls)],
      setupManagers: [manager('deployment', calls)],
      variableManagers: [manager('economy', calls)],
      alwaysManagers: [manager('screen', calls)],
      render: () => calls.push('render'),
    });

    runtime.tick(1000 / 60);

    expect(calls).toEqual([
      'deployment.update',
      'screen.update',
      'render',
    ]);
  });

  it('skips phase-gated managers while paused but still updates always managers and renders', () => {
    const calls: string[] = [];
    const runtime = new BattleRuntime({
      phase: GamePhase.Battle,
      isPaused: true,
      fixedManagers: [manager('unit', calls)],
      variableManagers: [manager('economy', calls)],
      alwaysManagers: [manager('screen', calls)],
      render: () => calls.push('render'),
    });

    runtime.tick(1000 / 60);

    expect(calls).toEqual([
      'screen.update',
      'render',
    ]);
  });

  it('reports slow battle frames with timing breakdowns', () => {
    const onSlowFrame = vi.fn();
    const nowValues = [0, 1, 4, 5, 18, 19, 28, 29];
    const runtime = new BattleRuntime({
      phase: GamePhase.Battle,
      fixedManagers: [manager('unit', [])],
      variableManagers: [manager('economy', [])],
      render: vi.fn(),
      now: () => nowValues.shift() ?? 29,
      onSlowFrame,
      slowFrameThresholdMs: 20,
    });

    runtime.tick(1000 / 60);

    expect(onSlowFrame).toHaveBeenCalledWith({
      fixedIterations: 1,
      fixedMs: 3,
      updateMs: 13,
      renderMs: 9,
      totalMs: 29,
    });
  });
});
