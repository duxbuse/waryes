import { GamePhase } from '@shared/core/GamePhase';
import type { Game } from './Game';
import { InputManager } from '../game/managers/InputManager';
import { SelectionManager } from '../game/managers/SelectionManager';
import { UnitManager } from '../game/managers/UnitManager';
import { DeploymentManager } from '../game/managers/DeploymentManager';
import { EconomyManager } from '../game/managers/EconomyManager';
import { CombatManager } from '../game/managers/CombatManager';
import { AIManager } from '../game/managers/AIManager';
import { ReinforcementManager } from '../game/managers/ReinforcementManager';
import { FogOfWarManager } from '../game/managers/FogOfWarManager';
import { MultiplayerManager } from '../game/managers/MultiplayerManager';
import { MultiplayerBattleSync } from '../game/managers/MultiplayerBattleSync';
import { BuildingManager } from '../game/managers/BuildingManager';
import { TransportManager, type TransportManagerDependencies } from '../game/managers/TransportManager';
import { SmokeManager } from '../game/managers/SmokeManager';
import { PathfindingManager } from '../game/managers/PathfindingManager';
import { NavMeshManager } from '../game/navigation/NavMeshManager';
import { DamageNumberManager } from '../game/effects/DamageNumbers';
import { VisualEffectsManager } from '../game/effects/VisualEffects';
import { AudioManager } from '../game/audio/AudioManager';
import { ScreenManager } from './ScreenManager';
import { BenchmarkManager } from '../game/debug/BenchmarkManager';
import { SoundLibrary } from '../game/audio/SoundLibrary';
import { SpatialAudioManager } from '../game/audio/SpatialAudioManager';

export interface RuntimeManager {
  initialize?: () => void;
  update?: (dt: number) => void;
  fixedUpdate?: (dt: number) => void;
}

export interface SlowFrameSample {
  fixedIterations: number;
  fixedMs: number;
  updateMs: number;
  renderMs: number;
  totalMs: number;
}

export interface BattleRuntimeConfig {
  phase: GamePhase;
  isPaused?: boolean;
  fixedManagers?: RuntimeManager[];
  setupManagers?: RuntimeManager[];
  variableManagers?: RuntimeManager[];
  alwaysManagers?: RuntimeManager[];
  render?: () => void;
  now?: () => number;
  onSlowFrame?: (sample: SlowFrameSample) => void;
  fixedTimestepSeconds?: number;
  slowFrameThresholdMs?: number;
  game?: Game;
}

export interface BattleRuntimeGraph {
  inputManager: InputManager;
  selectionManager: SelectionManager;
  unitManager: UnitManager;
  deploymentManager: DeploymentManager;
  economyManager: EconomyManager;
  combatManager: CombatManager;
  aiManager: AIManager;
  reinforcementManager: ReinforcementManager;
  fogOfWarManager: FogOfWarManager;
  multiplayerManager: MultiplayerManager;
  multiplayerBattleSync: MultiplayerBattleSync;
  buildingManager: BuildingManager;
  transportManager: TransportManager;
  smokeManager: SmokeManager;
  pathfindingManager: PathfindingManager;
  navMeshManager: NavMeshManager;
  damageNumberManager: DamageNumberManager;
  visualEffectsManager: VisualEffectsManager;
  audioManager: AudioManager;
  soundLibrary: SoundLibrary;
  spatialAudioManager: SpatialAudioManager;
  screenManager: ScreenManager;
  benchmarkManager: BenchmarkManager;
}

export interface BattleRuntimeFactoryOverrides {
  inputManager?: (game: Game) => InputManager;
  selectionManager?: (game: Game) => SelectionManager;
  unitManager?: (game: Game) => UnitManager;
  deploymentManager?: (game: Game) => DeploymentManager;
  economyManager?: (game: Game) => EconomyManager;
  combatManager?: (game: Game) => CombatManager;
  aiManager?: (game: Game) => AIManager;
  reinforcementManager?: (game: Game) => ReinforcementManager;
  fogOfWarManager?: (game: Game) => FogOfWarManager;
  multiplayerManager?: (game: Game) => MultiplayerManager;
  multiplayerBattleSync?: (game: Game) => MultiplayerBattleSync;
  buildingManager?: (game: Game) => BuildingManager;
  transportManager?: (dependencies: TransportManagerDependencies) => TransportManager;
  smokeManager?: (game: Game) => SmokeManager;
  pathfindingManager?: (game: Game) => PathfindingManager;
  navMeshManager?: (game: Game) => NavMeshManager;
  damageNumberManager?: (game: Game) => DamageNumberManager;
  visualEffectsManager?: (game: Game) => VisualEffectsManager;
  audioManager?: () => AudioManager;
  soundLibrary?: () => SoundLibrary;
  spatialAudioManager?: (game: Game, soundLibrary: SoundLibrary) => SpatialAudioManager;
  screenManager?: () => ScreenManager;
  benchmarkManager?: (game: Game) => BenchmarkManager;
}

export class BattleRuntime {
  private accumulatorSeconds = 0;
  private readonly fixedTimestepSeconds: number;
  private readonly slowFrameThresholdMs: number;

  constructor(private readonly config: BattleRuntimeConfig) {
    this.fixedTimestepSeconds = config.fixedTimestepSeconds ?? 1 / 60;
    this.slowFrameThresholdMs = config.slowFrameThresholdMs ?? 20;
  }

  public createManagers(overrides: BattleRuntimeFactoryOverrides = {}): BattleRuntimeGraph {
    const game = this.config.game;
    if (!game) {
      throw new Error('BattleRuntime requires a game host to create managers');
    }

    const soundLibrary = overrides.soundLibrary?.() ?? new SoundLibrary();
    const audioManager = overrides.audioManager?.() ?? new AudioManager();

    const graph: BattleRuntimeGraph = {
      inputManager: overrides.inputManager?.(game) ?? new InputManager(game),
      selectionManager: overrides.selectionManager?.(game) ?? new SelectionManager(game),
      unitManager: overrides.unitManager?.(game) ?? new UnitManager(game),
      deploymentManager: overrides.deploymentManager?.(game) ?? new DeploymentManager(game),
      economyManager: overrides.economyManager?.(game) ?? new EconomyManager(game),
      combatManager: overrides.combatManager?.(game) ?? new CombatManager(game),
      aiManager: overrides.aiManager?.(game) ?? new AIManager(game),
      reinforcementManager: overrides.reinforcementManager?.(game) ?? new ReinforcementManager(game),
      fogOfWarManager: overrides.fogOfWarManager?.(game) ?? new FogOfWarManager(game),
      multiplayerManager: overrides.multiplayerManager?.(game)
        ?? new MultiplayerManager(game, () => game.getSimContext().rng.next()),
      multiplayerBattleSync: overrides.multiplayerBattleSync?.(game) ?? new MultiplayerBattleSync(game),
      buildingManager: overrides.buildingManager?.(game) ?? new BuildingManager(game),
      transportManager: overrides.transportManager?.({
        unitManager: game.unitManager,
        rng: () => game.getSimContext().rng.next(),
      })
        ?? new TransportManager({
          unitManager: game.unitManager,
          rng: () => game.getSimContext().rng.next(),
        }),
      smokeManager: overrides.smokeManager?.(game) ?? new SmokeManager(game),
      pathfindingManager: overrides.pathfindingManager?.(game) ?? new PathfindingManager(game),
      navMeshManager: overrides.navMeshManager?.(game) ?? new NavMeshManager(game),
      damageNumberManager: overrides.damageNumberManager?.(game) ?? new DamageNumberManager(game),
      visualEffectsManager: overrides.visualEffectsManager?.(game) ?? new VisualEffectsManager(game),
      audioManager,
      soundLibrary,
      spatialAudioManager: overrides.spatialAudioManager?.(game, soundLibrary)
        ?? new SpatialAudioManager(
          game.audioListener,
          soundLibrary,
          game.camera,
          () => game.getSimContext().rng.next()
        ),
      screenManager: overrides.screenManager?.() ?? new ScreenManager(),
      benchmarkManager: overrides.benchmarkManager?.(game) ?? new BenchmarkManager(
        game,
        () => game.getSimContext().rng.next()
      ),
    };

    graph.audioManager.initializeSpatialAudio(graph.soundLibrary, graph.spatialAudioManager);
    graph.navMeshManager.initWasm().catch(err => {
      console.warn('[BattleRuntime] NavMesh WASM init failed, falling back to grid A*:', err);
    });

    return graph;
  }

  public initializeManagers(graph: BattleRuntimeGraph, onVictory: (winner: 'player' | 'enemy') => void): void {
    graph.inputManager.initialize();
    graph.selectionManager.initialize();
    graph.unitManager.initialize();
    graph.combatManager.initialize();
    graph.visualEffectsManager.initialize();
    graph.economyManager.setVictoryCallback(onVictory);
  }

  public setPhase(phase: GamePhase): void {
    this.config.phase = phase;
  }

  public setPaused(isPaused: boolean): void {
    this.config.isPaused = isPaused;
  }

  public fixedUpdateManagers(graph: BattleRuntimeGraph, dt: number): void {
    if (this.config.isPaused || this.config.phase !== GamePhase.Battle
      || graph.multiplayerBattleSync.isUsingAuthoritativeSync()) {
      return;
    }

    this.resetFrameBudgets(graph);
    graph.unitManager.fixedUpdate(dt);
    graph.combatManager.processCombat(dt);
  }

  public updateManagers(graph: BattleRuntimeGraph, dt: number): void {
    if (!this.config.isPaused && (this.config.phase === GamePhase.Setup || this.config.phase === GamePhase.Battle)) {
      graph.inputManager.update(dt);
      graph.selectionManager.update(dt);
      graph.unitManager.update(dt);
    }

    if (!this.config.isPaused && this.config.phase === GamePhase.Battle) {
      const authoritative = graph.multiplayerBattleSync.isUsingAuthoritativeSync();
      if (!authoritative) {
        graph.economyManager.update(dt);
        graph.combatManager.update(dt);
        graph.aiManager.update(dt);
        graph.reinforcementManager.update(dt);
      }
      graph.fogOfWarManager.update(dt);
      graph.multiplayerBattleSync.update(dt);
      if (!authoritative) {
        graph.transportManager.update(dt);
        graph.smokeManager.update(dt);
      }
      graph.damageNumberManager.update(dt);
      graph.visualEffectsManager.update(dt);
      graph.spatialAudioManager.update();
    }
  }

  public resetFrameBudgets(graph: BattleRuntimeGraph): void {
    graph.pathfindingManager.resetFrameBudget();
    graph.navMeshManager.resetFrameBudget();
  }

  public tick(deltaMs: number): void {
    const frameStart = this.now();
    const deltaSeconds = Math.min(deltaMs / 1000, 0.1);

    const fixedStart = this.now();
    const fixedIterations = this.runFixedUpdates(deltaSeconds);
    const fixedMs = this.now() - fixedStart;

    const updateStart = this.now();
    this.runVariableUpdates(deltaSeconds);
    const updateMs = this.now() - updateStart;

    const renderStart = this.now();
    this.config.render?.();
    const renderMs = this.now() - renderStart;

    const totalMs = this.now() - frameStart;
    if (totalMs > this.slowFrameThresholdMs && this.config.phase === GamePhase.Battle) {
      this.config.onSlowFrame?.({
        fixedIterations,
        fixedMs,
        updateMs,
        renderMs,
        totalMs,
      });
    }
  }

  private runFixedUpdates(deltaSeconds: number): number {
    if (this.config.isPaused || this.config.phase !== GamePhase.Battle) {
      return 0;
    }

    this.accumulatorSeconds += deltaSeconds;
    let iterations = 0;

    while (this.accumulatorSeconds >= this.fixedTimestepSeconds) {
      for (const manager of this.config.fixedManagers ?? []) {
        manager.fixedUpdate?.(this.fixedTimestepSeconds);
      }
      this.accumulatorSeconds -= this.fixedTimestepSeconds;
      iterations++;
    }

    return iterations;
  }

  private runVariableUpdates(deltaSeconds: number): void {
    if (this.config.isPaused) {
      this.updateManagersForList(this.config.alwaysManagers, deltaSeconds);
      return;
    }

    if (this.config.phase === GamePhase.Setup) {
      this.updateManagersForList(this.config.setupManagers, deltaSeconds);
    }

    if (this.config.phase === GamePhase.Battle) {
      this.updateManagersForList(this.config.variableManagers, deltaSeconds);
    }

    this.updateManagersForList(this.config.alwaysManagers, deltaSeconds);
  }

  private updateManagersForList(managers: RuntimeManager[] | undefined, deltaSeconds: number): void {
    for (const manager of managers ?? []) {
      manager.update?.(deltaSeconds);
    }
  }

  private now(): number {
    return this.config.now?.() ?? performance.now();
  }
}
