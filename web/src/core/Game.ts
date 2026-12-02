/**
 * Game - Main game class that orchestrates all systems
 *
 * This is the central hub that manages:
 * - Three.js renderer and scene
 * - Game loop (update/render)
 * - All game managers
 * - Game state and phases
 * - Screen management
 */

import * as THREE from 'three';
import { InputManager } from '../game/managers/InputManager';
import { CameraController } from './CameraController';
import { SelectionManager } from '../game/managers/SelectionManager';
import { UnitManager } from '../game/managers/UnitManager';
import { DeploymentManager } from '../game/managers/DeploymentManager';
import { EconomyManager, type TeamScore } from '../game/managers/EconomyManager';
import { CombatManager } from '../game/managers/CombatManager';
import { AIManager } from '../game/managers/AIManager';
import { ReinforcementManager } from '../game/managers/ReinforcementManager';
import { FogOfWarManager } from '../game/managers/FogOfWarManager';
import { MultiplayerManager, type MultiplayerMatchSetup } from '../game/managers/MultiplayerManager';
import { MultiplayerBattleSync } from '../game/managers/MultiplayerBattleSync';
import { BuildingManager } from '../game/managers/BuildingManager';
import { TransportManager } from '../game/managers/TransportManager';
import { SmokeManager } from '../game/managers/SmokeManager';
import { PathfindingManager } from '../game/managers/PathfindingManager';
import { NavMeshManager } from '../game/navigation/NavMeshManager';
import { DamageNumberManager } from '../game/effects/DamageNumbers';
import { VisualEffectsManager } from '../game/effects/VisualEffects';
import { AudioManager } from '../game/audio/AudioManager';
import { ScreenManager, ScreenType } from './ScreenManager';
import { generateMapAsync } from '../game/map/generateMapAsync';
import { PathRenderer } from '../game/rendering/PathRenderer';
import { InstancedUnitRenderer } from '../game/rendering/InstancedUnitRenderer';
import { BatchedUnitUIRenderer } from '../game/rendering/BatchedUnitUIRenderer';
import { TacticalIconRenderer } from '../game/rendering/TacticalIconRenderer';
import { LAYERS } from '../game/utils/LayerConstants';
import { BattleRuntime } from './BattleRuntime';
import { GameUIManager, type PauseMenuState, type VictoryScreenStats } from './GameUIManager';
import type { GameMap, DeckData, MapSize, BiomeType, TerrainCell, EntryPoint } from '../data/types';
import type { PlayerSlot } from '../screens/SkirmishSetupScreen';
import { STARTER_DECKS } from '../data/starterDecks';
import { getUnitById } from '../data/factions';
import { BenchmarkManager } from '../game/debug/BenchmarkManager';
import { VectorPool } from '../game/utils/VectorPool';
import { QuaternionPool } from '../game/utils/QuaternionPool';
import { SoundLibrary } from '../game/audio/SoundLibrary';
import { SpatialAudioManager } from '../game/audio/SpatialAudioManager';
import { TypedEventBus } from '../game/events/TypedEventBus';
import type { EconomyEventMap } from '../game/events/EconomyEvents';
import type { CombatEventMap } from '../game/events/CombatEvents';
import { AUDIO_MANIFEST } from '../data/audioManifest';
import { showConfirmDialog, showNotification } from './UINotifications';
import { GamePhase } from '@shared/core/GamePhase';
import type { SimGameContext } from '@shared/core/SimGameContext';
import type {
  AuthoritativeMatchResult,
  AuthoritativeStateSnapshot,
  AuthoritativeUnitDestroyed,
} from '@shared/multiplayer/AuthoritativeState';
import type { SimUnit } from '@shared/simulation/SimUnit';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import { getWeaponById as getWeaponByIdLookup } from '../data/factions';
import { gameRNG } from '../game/utils/DeterministicRNG';
import { ClientVisualLifecycle } from './ClientVisualLifecycle';
import { resolveFriendTestDeck } from '../data/friendTestDecks';

// Re-export GamePhase so existing imports from '../../core/Game' continue working
export { GamePhase } from '@shared/core/GamePhase';

export class Game {
  // Debug flags
  public static verbose = false; // Enable verbose logging (AI profiling, detailed logs)
  public static showPoolStats = false; // Show object pool statistics in FPS overlay
  public static showTraversability = false; // Show navGrid traversability overlay
  // Three.js core
  public readonly renderer: THREE.WebGLRenderer;
  public readonly scene: THREE.Scene;
  public readonly camera: THREE.PerspectiveCamera;

  // Controllers & Managers
  public readonly cameraController: CameraController;
  public readonly inputManager: InputManager;
  public readonly selectionManager: SelectionManager;
  public readonly unitManager: UnitManager;
  public readonly deploymentManager: DeploymentManager;
  public readonly economyManager: EconomyManager;
  public readonly combatManager: CombatManager;
  public readonly aiManager: AIManager;
  public readonly reinforcementManager: ReinforcementManager;
  public readonly fogOfWarManager: FogOfWarManager;
  public readonly multiplayerManager: MultiplayerManager;
  public readonly multiplayerBattleSync: MultiplayerBattleSync;
  public readonly buildingManager: BuildingManager;
  public readonly transportManager: TransportManager;
  public readonly smokeManager: SmokeManager;
  public readonly pathfindingManager: PathfindingManager;
  public readonly navMeshManager: NavMeshManager;
  public readonly damageNumberManager: DamageNumberManager;
  public readonly visualEffectsManager: VisualEffectsManager;
  public readonly audioManager: AudioManager;
  public readonly soundLibrary: SoundLibrary;
  public readonly audioListener: THREE.AudioListener;
  public readonly spatialAudioManager: SpatialAudioManager;
  public readonly screenManager: ScreenManager;
  private readonly uiManager: GameUIManager;
  public pathRenderer: PathRenderer | null = null;
  public instancedUnitRenderer: InstancedUnitRenderer | null = null;
  public batchedUIRenderer: BatchedUnitUIRenderer | null = null;
  public tacticalIconRenderer: TacticalIconRenderer | null = null;
  public benchmarkManager: BenchmarkManager;
  private readonly battleRuntime: BattleRuntime;
  private readonly battleRuntimeGraph: ReturnType<BattleRuntime['createManagers']>;
  private readonly clientVisualLifecycle: ClientVisualLifecycle;

  // Game state
  private _phase: GamePhase = GamePhase.Loading;
  private _isRunning = false;
  private _lastTime = 0;
  private _isPaused = false;
  private isPausedForReconnect = false;
  private debugPanelVisible = false;

  // Last skirmish config (for rematch)
  private lastDeck: DeckData | null = null;
  private lastMapSize: MapSize = 'medium';
  private lastMapSeed: number = 0;
  private lastTeam1: PlayerSlot[] = [];
  private lastTeam2: PlayerSlot[] = [];

  // Fixed timestep for game logic
  private readonly FIXED_TIMESTEP = 1 / 60; // 60 Hz
  private _accumulator = 0;

  // FPS tracking
  private _fpsFrameCount = 0;
  private _fpsLastTime = 0;
  private _currentFps = 0;
  private _lastFrameTime = 0; // For measuring true frame-to-frame time

  // Current map
  public currentMap: GameMap | null = null;

  // Pre-orders for setup phase (queued orders that execute when battle starts)
  private preOrders: Map<string, { type: string; target: THREE.Vector3; targetUnit?: any }[]> = new Map();

  // Ground plane for raycasting
  public readonly groundPlane: THREE.Mesh;

  // Sun light reference for shadow optimization
  private sunLight: THREE.DirectionalLight | null = null;

  // Victory callback
  private onVictoryCallback: ((winner: 'player' | 'enemy') => void) | null = null;

  // Typed combat events for manager-to-manager communication
  public readonly combatEvents = new TypedEventBus<CombatEventMap>();

  // Typed economy events for manager-to-manager communication
  public readonly economyEvents = new TypedEventBus<EconomyEventMap>();

  // Game stats tracking
  private gameStartTime = 0;
  private unitsDeployed = 0;
  private unitsLost = 0;
  private unitsDestroyed = 0;
  private _shadowUpdateCounter = 0;
  private creditsEarned = 0;
  private creditsSpent = 0;

  constructor(canvas: HTMLCanvasElement) {
    // Initialize Three.js renderer
    this.renderer = new THREE.WebGLRenderer({
      canvas,
      antialias: true,
      alpha: false,
      stencil: true, // Required for capture circle overlap prevention
      powerPreference: 'high-performance', // Request discrete GPU
    });
    this.renderer.setSize(window.innerWidth, window.innerHeight);
    this.renderer.setPixelRatio(1); // Fixed 1x — saves 2.25x fill rate vs 1.5x on HiDPI displays
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap; // PCF cheaper than PCFSoft, smooth enough at RTS camera distance
    // Shadow maps are static (sun doesn't move) - only update periodically, not every frame
    this.renderer.shadowMap.autoUpdate = false;
    this.renderer.shadowMap.needsUpdate = true;

    // Create scene
    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x1a1a2e);
    this.scene.fog = new THREE.Fog(0x1a1a2e, 100, 500);

    // Create camera
    this.camera = new THREE.PerspectiveCamera(
      60,
      window.innerWidth / window.innerHeight,
      0.1,
      1000
    );
    this.camera.position.set(0, 150, 150);
    this.camera.lookAt(0, 0, 0);

    // OPTIMIZATION: Configure camera to render DEFAULT and RENDER_ONLY layers
    // RAYCAST_ONLY layer is invisible (used for selection hit-testing only)
    this.camera.layers.enable(LAYERS.DEFAULT);
    this.camera.layers.enable(LAYERS.RENDER_ONLY);
    this.camera.layers.disable(LAYERS.RAYCAST_ONLY);

    // Create AudioListener and attach to camera for spatial audio
    this.audioListener = new THREE.AudioListener();
    this.camera.add(this.audioListener);

    // Create ground plane (will be replaced by map terrain)
    const groundGeometry = new THREE.PlaneGeometry(500, 500, 50, 50);
    const groundMaterial = new THREE.MeshStandardMaterial({
      color: 0x2d4a3e,
      roughness: 0.9,
      metalness: 0.1,
    });
    this.groundPlane = new THREE.Mesh(groundGeometry, groundMaterial);
    this.groundPlane.rotation.x = -Math.PI / 2;
    this.groundPlane.receiveShadow = true;
    this.groundPlane.name = 'ground';
    this.scene.add(this.groundPlane);

    // Initialize runtime-owned managers
    this.cameraController = new CameraController(this.camera, canvas);
    this.battleRuntime = new BattleRuntime({
      game: this,
      phase: this._phase,
    });
    this.battleRuntimeGraph = this.battleRuntime.createManagers();
    this.inputManager = this.battleRuntimeGraph.inputManager;
    this.selectionManager = this.battleRuntimeGraph.selectionManager;
    this.unitManager = this.battleRuntimeGraph.unitManager;
    this.deploymentManager = this.battleRuntimeGraph.deploymentManager;
    this.economyManager = this.battleRuntimeGraph.economyManager;
    this.combatManager = this.battleRuntimeGraph.combatManager;
    this.aiManager = this.battleRuntimeGraph.aiManager;
    this.reinforcementManager = this.battleRuntimeGraph.reinforcementManager;
    this.fogOfWarManager = this.battleRuntimeGraph.fogOfWarManager;
    this.multiplayerManager = this.battleRuntimeGraph.multiplayerManager;
    this.multiplayerBattleSync = this.battleRuntimeGraph.multiplayerBattleSync;
    this.buildingManager = this.battleRuntimeGraph.buildingManager;
    this.transportManager = this.battleRuntimeGraph.transportManager;
    this.smokeManager = this.battleRuntimeGraph.smokeManager;
    this.pathfindingManager = this.battleRuntimeGraph.pathfindingManager;
    this.navMeshManager = this.battleRuntimeGraph.navMeshManager;
    this.damageNumberManager = this.battleRuntimeGraph.damageNumberManager;
    this.visualEffectsManager = this.battleRuntimeGraph.visualEffectsManager;
    this.audioManager = this.battleRuntimeGraph.audioManager;
    this.soundLibrary = this.battleRuntimeGraph.soundLibrary;
    this.spatialAudioManager = this.battleRuntimeGraph.spatialAudioManager;
    this.screenManager = this.battleRuntimeGraph.screenManager;
    this.uiManager = new GameUIManager();
    this.benchmarkManager = this.battleRuntimeGraph.benchmarkManager;
    this.clientVisualLifecycle = new ClientVisualLifecycle(this, this.scene);
    this.uiManager.createFpsOverlay();
    this.pathRenderer = new PathRenderer(this.scene, this);
    this.instancedUnitRenderer = new InstancedUnitRenderer(this, this.scene);
    this.instancedUnitRenderer.initialize();
    this.batchedUIRenderer = new BatchedUnitUIRenderer(this, this.scene);
    this.batchedUIRenderer.initialize();
    this.tacticalIconRenderer = new TacticalIconRenderer(this, this.scene);
    this.tacticalIconRenderer.initialize();

    // Setup lighting
    this.setupLighting();

    // Handle window resize
    window.addEventListener('resize', this.onResize.bind(this));
  }

  get mapRenderer() {
    return this.clientVisualLifecycle.map;
  }

  get minimapRenderer() {
    return this.clientVisualLifecycle.minimap;
  }

  get losPreviewRenderer() {
    return this.clientVisualLifecycle.losPreview;
  }

  get fogOfWarRenderer() {
    return this.clientVisualLifecycle.fogOfWar;
  }

  private setupLighting(): void {
    // ENHANCED LIGHTING SETUP
    // Reduced ambient light to create darker shadows (simulates ambient occlusion)
    const ambientLight = new THREE.AmbientLight(0x303050, 0.3);
    this.scene.add(ambientLight);

    // Main directional light (sun) - increased intensity for better contrast
    this.sunLight = new THREE.DirectionalLight(0xfff4e6, 1.4);
    this.sunLight.position.set(60, 120, 40); // Higher angle for more dramatic shadows
    this.sunLight.castShadow = true;

    // Shadow quality - 2048 provides good quality while maintaining 60 FPS
    this.sunLight.shadow.mapSize.width = 2048;
    this.sunLight.shadow.mapSize.height = 2048;

    // Optimized shadow camera bounds - wider coverage area for better shadow rendering
    this.sunLight.shadow.camera.near = 5;  // Closer near plane for better precision
    this.sunLight.shadow.camera.far = 400; // Extended far plane for larger shadow distance
    this.sunLight.shadow.camera.left = -150;
    this.sunLight.shadow.camera.right = 150;
    this.sunLight.shadow.camera.top = 150;
    this.sunLight.shadow.camera.bottom = -150;

    // Shadow bias values tuned to prevent shadow acne with terrain normal maps
    this.sunLight.shadow.bias = -0.0005;
    this.sunLight.shadow.normalBias = 0.08; // Must exceed normalScale-induced perturbation

    // PCF shadow radius for even softer, more realistic shadows
    this.sunLight.shadow.radius = 2.0;

    this.scene.add(this.sunLight);

    // Fill light (soft directional from opposite side) - simulates bounce light
    const fillLight = new THREE.DirectionalLight(0x8899dd, 0.4);
    fillLight.position.set(-40, 60, -30);
    fillLight.castShadow = false; // No shadows for fill light (performance)
    this.scene.add(fillLight);

    // Rim/back light for depth and edge definition
    const rimLight = new THREE.DirectionalLight(0xccddff, 0.3);
    rimLight.position.set(-20, 40, 80);
    rimLight.castShadow = false; // No shadows for rim light (performance)
    this.scene.add(rimLight);

    // Enhanced hemisphere light for sky/ground ambient occlusion effect
    // Brighter sky, darker ground creates natural ambient occlusion gradient
    const hemiLight = new THREE.HemisphereLight(0x9999cc, 0x2a2a1a, 0.5);
    this.scene.add(hemiLight);

    // Create FPS overlay
  }

  private updateFps(currentTime: number): void {
    this._fpsFrameCount++;

    // Update FPS every 250ms for more responsive display
    if (currentTime - this._fpsLastTime >= 250) {
      this._currentFps = Math.round((this._fpsFrameCount * 1000) / (currentTime - this._fpsLastTime));
      this._fpsFrameCount = 0;
      this._fpsLastTime = currentTime;

      const vectorPoolStats = Game.showPoolStats ? VectorPool.getStats() : undefined;
      const projectilePoolStats = Game.showPoolStats ? this.combatManager.getProjectilePoolStats() : undefined;

      this.uiManager.updateFps({
        currentFps: this._currentFps,
        drawCalls: this.renderer.info.render.calls,
        triangleCount: this.renderer.info.render.triangles,
        showPoolStats: Game.showPoolStats,
        vectorPoolStats,
        projectilePoolStats,
      });
    }
  }

  /**
   * Configure rendering settings based on map size for performance
   */
  private configureRenderingForMapSize(mapWidth: number, mapHeight: number): void {
    const mapSize = Math.max(mapWidth, mapHeight);

    // Update camera far plane for large maps
    // Ensure far plane is large enough to see corners of map from high angle
    this.camera.far = Math.max(2000, mapSize * 3.0);
    this.camera.updateProjectionMatrix();

    // Update fog for large maps
    const fogNear = Math.max(500, mapSize * 0.5);
    const fogFar = Math.max(2000, mapSize * 2.5);
    this.scene.fog = new THREE.Fog(0x1a1a2e, fogNear, fogFar);

    // Update shadow settings based on map size (use stored reference)
    if (this.sunLight) {
      // For large maps, adjust shadow quality and coverage for performance
      if (mapSize > 5000) {
        // Very large maps - disable shadows entirely for performance
        this.sunLight.castShadow = false;
        this.renderer.shadowMap.enabled = false;
      } else if (mapSize > 2000) {
        // Large maps - reduced shadow quality but still smooth with PCFSoft
        this.sunLight.shadow.mapSize.width = 2048;  // Maintain reasonable quality
        this.sunLight.shadow.mapSize.height = 2048;
        this.renderer.shadowMap.type = THREE.PCFShadowMap; // PCF cheaper than PCFSoft
        this.sunLight.shadow.radius = 1.5; // Slightly reduced radius for performance

        const shadowRange = Math.min(180, mapSize * 0.12);
        this.sunLight.shadow.camera.left = -shadowRange;
        this.sunLight.shadow.camera.right = shadowRange;
        this.sunLight.shadow.camera.top = shadowRange;
        this.sunLight.shadow.camera.bottom = -shadowRange;
        this.sunLight.shadow.camera.near = 10;
        this.sunLight.shadow.camera.far = Math.min(450, mapSize * 0.35);

        // Bias tuned for terrain normal map perturbation at lower shadow resolution
        this.sunLight.shadow.bias = -0.0008;
        this.sunLight.shadow.normalBias = 0.1;

        this.sunLight.shadow.camera.updateProjectionMatrix();
      } else if (mapSize > 500) {
        // Medium maps - optimized for 60 FPS with good quality
        this.sunLight.shadow.mapSize.width = 2048;
        this.sunLight.shadow.mapSize.height = 2048;
        this.sunLight.shadow.radius = 2.0; // Full soft shadow quality

        const shadowRange = Math.min(160, mapSize * 0.25);
        this.sunLight.shadow.camera.left = -shadowRange;
        this.sunLight.shadow.camera.right = shadowRange;
        this.sunLight.shadow.camera.top = shadowRange;
        this.sunLight.shadow.camera.bottom = -shadowRange;
        this.sunLight.shadow.camera.near = 8;
        this.sunLight.shadow.camera.far = Math.min(420, mapSize * 0.45);

        this.sunLight.shadow.camera.updateProjectionMatrix();
      }
      // Small maps (<= 500) keep default high-quality settings (4096x4096, radius 2.0)
    }
  }

  async loadAssets(): Promise<void> {
    // TODO: Load models, textures, and unit data
    // For now, just simulate loading time
    await new Promise(resolve => setTimeout(resolve, 100));
  }

  async initialize(): Promise<void> {
    // Preload audio files
    console.log('[Game] Preloading audio files...');
    const soundManifest: Record<string, string> = {};
    for (const sound of AUDIO_MANIFEST) {
      if (sound.filePath) {
        soundManifest[sound.id] = sound.filePath;
      }
    }
    await this.soundLibrary.preloadSounds(soundManifest);
    const cachedCount = this.soundLibrary.getCachedSoundCount();
    console.log(`[Game] Audio preloading complete: ${cachedCount}/${AUDIO_MANIFEST.length} sounds loaded`);

    // Initialize runtime-owned managers
    this.battleRuntime.initializeManagers(this.battleRuntimeGraph, this.onVictory.bind(this));

    this.setupEconomyEventHandlers();

    // Wire up pause menu buttons
    this.setupPauseMenu();

    // Wire up debug panel controls
    this.setupDebugPanel();

    // Wire up victory screen buttons
    this.setupVictoryScreen();

    // Wire up start battle button
    this.setupStartBattleButton();

    // Set initial phase - go to main menu
    this.setPhase(GamePhase.MainMenu);
  }

  start(): void {
    if (this._isRunning) return;
    this._isRunning = true;
    this._lastTime = performance.now();
    this.gameLoop(this._lastTime);
  }

  stop(): void {
    this._isRunning = false;
  }

  private gameLoop(currentTime: number): void {
    if (!this._isRunning) return;

    requestAnimationFrame(this.gameLoop.bind(this));

    // Measure true frame-to-frame time (includes GPU wait)
    const trueFrameTime = this._lastFrameTime > 0 ? currentTime - this._lastFrameTime : 0;
    this._lastFrameTime = currentTime;

    const deltaTime = (currentTime - this._lastTime) / 1000;
    this._lastTime = currentTime;

    // Clamp delta time to prevent spiral of death
    const clampedDelta = Math.min(deltaTime, 0.1);

    // Fixed timestep update for game logic
    this._accumulator += clampedDelta;
    const fixedStart = performance.now();
    let fixedIterations = 0;
    while (this._accumulator >= this.FIXED_TIMESTEP) {
      this.fixedUpdate(this.FIXED_TIMESTEP);
      this._accumulator -= this.FIXED_TIMESTEP;
      fixedIterations++;
    }
    const fixedEnd = performance.now();
    const fixedTime = fixedEnd - fixedStart;

    // Variable update for visual interpolation
    const updateStart = performance.now();
    this.update(clampedDelta);
    const updateEnd = performance.now();
    const updateTime = updateEnd - updateStart;

    // Render
    const renderStart = performance.now();
    this.render();
    const renderEnd = performance.now();
    const renderTime = renderEnd - renderStart;

    // Calculate our measured time vs true frame time
    const measuredTime = renderEnd - fixedStart;
    const unmeasuredTime = trueFrameTime - measuredTime;
    const diagnosticsRng = this.getSimContext().rng;

    // Log breakdown if frame is slow (sample 5% to avoid spam)
    if (trueFrameTime > 20 && this._phase === GamePhase.Battle && diagnosticsRng.next() < 0.05) {
      const trueFps = trueFrameTime > 0 ? 1000 / trueFrameTime : 0;
      console.warn(`[PERF] True frame time: ${trueFrameTime.toFixed(1)}ms (${trueFps.toFixed(1)} FPS)`);
      console.log(`  FixedUpdate (${fixedIterations}x): ${fixedTime.toFixed(1)}ms`);
      console.log(`  Update: ${updateTime.toFixed(1)}ms`);
      console.log(`  Render (CPU): ${renderTime.toFixed(1)}ms`);
      console.log(`  Measured total: ${measuredTime.toFixed(1)}ms`);
      console.log(`  Unmeasured (GPU wait + overhead): ${unmeasuredTime.toFixed(1)}ms`);
    }

    // Update FPS display
    this.updateFps(currentTime);
  }

  /**
   * Fixed timestep update for game logic
   */
  private fixedUpdate(dt: number): void {
    this.battleRuntime.fixedUpdateManagers(this.battleRuntimeGraph, dt);
  }

  /**
   * Variable timestep update for visuals
   */
  private update(dt: number): void {
    const frameStart = performance.now();
    const diagnosticsRng = this.getSimContext().rng;

    // Reset vector pool at start of each frame
    VectorPool.reset();

    // Reset quaternion pool at start of each frame
    QuaternionPool.reset();

    if (!this._isPaused && (this._phase === GamePhase.Setup || this._phase === GamePhase.Battle)) {
      this.cameraController.update(dt);
      this.buildingManager.update(); // Update building occupancy indicators (billboard effect)
      this.pathRenderer?.update(dt); // Update path lines as units move
      this.instancedUnitRenderer?.update(); // Update instanced unit rendering
      this.batchedUIRenderer?.update(); // Update batched UI rendering (health/morale bars)
      this.tacticalIconRenderer?.update(); // Update tactical icon rendering

      // Update LOS preview if active
      if (this.inputManager.isLOSPreviewActive) {
        const mousePos = this.inputManager.mousePosition;
        const worldPos = this.screenToWorld(mousePos.x, mousePos.y);
        if (worldPos) {
          const selectedUnits = this.selectionManager.getSelectedUnits();
          const unit = selectedUnits.length > 0 ? (selectedUnits[0] ?? null) : null;
          this.losPreviewRenderer?.show(worldPos, unit);
        }
      } else {
        this.losPreviewRenderer?.hide();
      }
    }

    this.clientVisualLifecycle.update(dt, this._phase, this._isPaused);

    this.battleRuntime.updateManagers(this.battleRuntimeGraph, dt);

    this.screenManager.update(dt);
    this.benchmarkManager.update(dt);

    const frameEnd = performance.now();
    const frameTime = frameEnd - frameStart;

    // Log slow frames (>16.67ms = <60 FPS), sample 30% to get more data
    const isRelevantPhase = this._phase === GamePhase.Battle || this._phase === GamePhase.Setup;
    if (frameTime > 16.67 && isRelevantPhase && diagnosticsRng.next() < 0.3) {
      console.warn(`[PERF] Slow frame: ${frameTime.toFixed(1)}ms (FPS: ${(1000/frameTime).toFixed(1)})`);
      console.log('  BattleRuntime now owns manager lifecycle timings');
    }
  }

  private render(): void {
    // Shadow maps only need updating every ~15 frames (4 Hz at 60 FPS)
    // Sun is static, only unit shadows change - imperceptible at this refresh rate
    this._shadowUpdateCounter++;
    if (this._shadowUpdateCounter >= 15) {
      this.renderer.shadowMap.needsUpdate = true;
      this._shadowUpdateCounter = 0;
    }

    this.renderer.render(this.scene, this.camera);
    this.clientVisualLifecycle.render(this._phase);
  }

  private onResize(): void {
    const width = window.innerWidth;
    const height = window.innerHeight;

    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();

    this.renderer.setSize(width, height);
  }

  // Pause management
  get isPaused(): boolean {
    return this._isPaused;
  }

  togglePause(): void {
    if (this.isPausedForReconnect || (this._phase !== GamePhase.Setup && this._phase !== GamePhase.Battle)) {
      return; // Only allow pause during gameplay
    }

    this.setPauseState(!this._isPaused);

    console.log(`Game ${this._isPaused ? 'paused' : 'resumed'}`);
  }

  /**
   * Toggle debug panel visibility (F3 key)
   */
  toggleDebugPanel(): void {
    this.debugPanelVisible = !this.debugPanelVisible;
    this.uiManager.setDebugPanelVisible(this.debugPanelVisible);
  }

  // Phase management
  get phase(): GamePhase {
    return this._phase;
  }

  /** Get local player ID (for credits, commands, etc.) */
  getLocalPlayerId(): string {
    return this.multiplayerManager.getPlayerId();
  }

  setPhase(phase: GamePhase): void {
    const oldPhase = this._phase;
    this._phase = phase;
    this.battleRuntime.setPhase(phase);

    // Update UI chrome through the dedicated adapter, while keeping
    // battle-unit-bar visibility in the game layer.
    this.uiManager.updatePhaseUI(phase);
    this.syncPhaseManagedPanels(phase);

    console.log(`Phase changed: ${oldPhase} -> ${phase}`);
  }

  private syncPhaseManagedPanels(phase: GamePhase): void {
    // Show unit bar during both Setup and Battle phases.
    if (phase === GamePhase.Setup || phase === GamePhase.Battle) {
      this.deploymentManager.showBattleUnitBar();
      // Hide the right-side deployment panel - we only use the top bar now.
      this.deploymentManager.hide();
      return;
    }

    this.deploymentManager.hideBattleUnitBar();
  }

  /**
   * Start a skirmish battle with the given configuration
   */
  async startSkirmish(deck: DeckData, mapSize: MapSize, mapSeed: number, team1?: PlayerSlot[], team2?: PlayerSlot[], biome?: BiomeType, existingMap?: GameMap): Promise<void> {
    this.multiplayerBattleSync.disableMultiplayer();

    // Save configuration for rematch
    this.lastDeck = deck;
    this.lastMapSize = mapSize;
    this.lastMapSeed = mapSeed;
    this.lastTeam1 = team1 ?? [];
    this.lastTeam2 = team2 ?? [];

    // Reset stats for new game
    this.resetStats();

    // Use existing map if provided, otherwise generate new one in worker
    if (existingMap) {
      this.currentMap = existingMap;
    } else {
      this.currentMap = await generateMapAsync(mapSeed, mapSize, biome);
    }

    this.clientVisualLifecycle.loadMap(this.currentMap);

    // Set camera bounds based on map size
    this.cameraController.setBounds(this.currentMap.width, this.currentMap.height);

    // Configure rendering for map size
    this.configureRenderingForMapSize(this.currentMap.width, this.currentMap.height);

    // Hide ground plane (map terrain replaces it)
    this.groundPlane.visible = false;

    // Initialize economy with capture zones
    this.economyManager.initialize(this.currentMap.captureZones);

    // Initialize reinforcement manager with resupply points converted to entry points
    // Convert resupply points to entry point format for spawning
    const entryPointsFromResupply: EntryPoint[] = this.currentMap.resupplyPoints.map((rp) => ({
      id: rp.id,
      team: rp.team,
      x: rp.x,
      z: rp.z,
      type: 'secondary' as const, // Medium spawn rate
      spawnRate: 3, // 3 seconds between spawns (reasonable for mid-battle reinforcements)
      queue: [], // Start with empty queue
      rallyPoint: null, // No rally point initially
    }));
    this.reinforcementManager.initialize(entryPointsFromResupply);

    // Initialize building manager with map buildings
    this.buildingManager.initialize(this.currentMap.buildings);

    // Find player deployment zones
    const playerZones = this.currentMap.deploymentZones.filter(z => z.team === 'player');
    if (playerZones.length > 0) {
      this.deploymentManager.initialize(deck, playerZones);
    }

    // Position camera at first player deployment zone
    const firstPlayerZone = playerZones[0];
    if (firstPlayerZone) {
      const centerX = (firstPlayerZone.minX + firstPlayerZone.maxX) / 2;
      const centerZ = (firstPlayerZone.minZ + firstPlayerZone.maxZ) / 2;
      this.cameraController.setPosition(centerX, centerZ);
    }

    // Initialize AI manager
    this.aiManager.initialize('medium');

    // Spawn AI units for enemy team
    this.spawnEnemyUnits();

    // Spawn ally CPU units (teammates that share vision with player)
    this.spawnAllyAIUnits();

    // Initialize fog of war during deployment so map starts black
    this.clientVisualLifecycle.initializeFogOfWar();

    // Reveal player deployment zones (not unit-based vision, just the zone rectangles)
    const playerDeployZones = this.currentMap.deploymentZones.filter(z => z.team === 'player');
    for (const zone of playerDeployZones) {
      this.fogOfWarManager.revealArea(zone.minX, zone.minZ, zone.maxX, zone.maxZ, 'player');
    }

    // Enter setup phase
    this.setPhase(GamePhase.Setup);
    this.screenManager.switchTo(ScreenType.Battle);
  }

  /**
   * Start a multiplayer battle with server-authoritative sync.
   * Similar to startSkirmish but doesn't spawn AI units (server handles all simulation).
   */
  async startMultiplayerBattle(
    mapSeed: number,
    mapSize: MapSize,
    deck: DeckData,
    gameTeam: 'player' | 'enemy',
    initialSnapshot?: AuthoritativeStateSnapshot,
  ): Promise<void> {
    this.resetStats();

    const playerId = this.getLocalPlayerId();
    const lobbyCode = this.multiplayerManager.getCurrentLobby()?.code;
    let pendingSnapshot = initialSnapshot;
    this.multiplayerManager.on('state_snapshot', (snapshot: AuthoritativeStateSnapshot) => {
      if (snapshot.playerId === playerId && snapshot.lobbyCode === lobbyCode &&
          (!pendingSnapshot || snapshot.tick >= pendingSnapshot.tick)) {
        pendingSnapshot = snapshot;
      }
    });

    // Generate map deterministically from seed (must match server) in worker
    this.currentMap = await generateMapAsync(mapSeed, mapSize);

    this.clientVisualLifecycle.loadMap(this.currentMap);

    // Camera setup
    this.cameraController.setBounds(this.currentMap.width, this.currentMap.height);
    this.configureRenderingForMapSize(this.currentMap.width, this.currentMap.height);
    this.groundPlane.visible = false;

    // Initialize economy with capture zones
    this.economyManager.initialize(this.currentMap.captureZones);

    // Initialize reinforcement manager
    const entryPointsFromResupply: EntryPoint[] = this.currentMap.resupplyPoints.filter((rp) => rp.isActive).map((rp) => ({
      id: rp.id,
      team: rp.team,
      x: rp.x,
      z: rp.z,
      type: 'secondary' as const,
      spawnRate: 3,
      queue: [],
      rallyPoint: null,
    }));
    this.reinforcementManager.initialize(entryPointsFromResupply, gameTeam);

    // Initialize building manager
    this.buildingManager.initialize(this.currentMap.buildings);

    const deployZones = this.currentMap.deploymentZones.filter(z => z.team === gameTeam);

    if (deployZones.length > 0) {
      this.deploymentManager.initialize(deck, deployZones);
    }

    // Position camera at first deployment zone
    const firstZone = deployZones[0];
    if (firstZone) {
      const centerX = (firstZone.minX + firstZone.maxX) / 2;
      const centerZ = (firstZone.minZ + firstZone.maxZ) / 2;
      this.cameraController.setPosition(centerX, centerZ);
    }

    // Initialize fog of war
    this.clientVisualLifecycle.initializeFogOfWar();

    // Reveal player deployment zones
    for (const zone of deployZones) {
      this.fogOfWarManager.revealArea(zone.minX, zone.minZ, zone.maxX, zone.maxZ, gameTeam);
    }

    this.setPhase(GamePhase.Setup);
    this.screenManager.switchTo(ScreenType.Battle);
    this.multiplayerBattleSync.enableAuthoritativeSync(playerId);

    // Listen for server phase changes
    this.multiplayerManager.on('phase_change', (phase: string) => {
      if (phase === 'battle' && this._phase === GamePhase.Setup) {
        this.startBattle();
      }
    });

    // Listen for game events (victory, etc.)
    this.multiplayerManager.on('game_event', (eventType: string, data: Partial<AuthoritativeMatchResult> | AuthoritativeUnitDestroyed) => {
      if (!this.multiplayerBattleSync.isUsingAuthoritativeSync()) return;

      if ((eventType === 'victory' || eventType === 'game_ended') && 'winner' in data && data.winner !== undefined) {
        const result = data.winner === null ? null : data.winner === gameTeam ? 'player' : 'enemy';
        this.onVictory(result, data.score, data.duration, data.reason);
      } else if (eventType === 'pause_for_reconnect') {
        this.setReconnectPaused(true);
      } else if (eventType === 'reconnect_resumed') {
        this.setReconnectPaused(false);
      } else if (eventType === 'unit_destroyed' && 'x' in data) {
        this.visualEffectsManager.createDestructionEffect(new THREE.Vector3(data.x, data.y, data.z));
      }
    });

    if (pendingSnapshot) this.multiplayerBattleSync.applyStateSnapshot(pendingSnapshot);

    console.log(`[Game] Multiplayer battle started (seed: ${mapSeed}, size: ${mapSize}, team: ${gameTeam})`);
  }

  async restoreMultiplayerBattle(match: MultiplayerMatchSetup, snapshot: AuthoritativeStateSnapshot): Promise<void> {
    const playerId = this.getLocalPlayerId();
    const player = match.players.find(candidate => candidate.id === playerId);
    if (!player || snapshot.lobbyCode !== match.lobbyCode || snapshot.playerId !== playerId || snapshot.team !== player.team) {
      throw new Error('The multiplayer match could not be restored.');
    }

    await this.startMultiplayerBattle(match.mapSeed, match.mapSize, player.deck, player.team, snapshot);
  }

  applyAuthoritativeMatchState(snapshot: AuthoritativeStateSnapshot): void {
    if (snapshot.result) {
      const { winner, score, duration, reason } = snapshot.result;
      const result = winner === null ? null : winner === snapshot.team ? 'player' : 'enemy';
      this.onVictory(result, score, duration, reason);
      return;
    }

    this.uiManager.updateBattleClock(snapshot.publicState.battleSecondsRemaining);
    if (snapshot.pausedForReconnect !== undefined) this.setReconnectPaused(snapshot.pausedForReconnect);
    if (snapshot.deploymentReady !== undefined && this._phase === GamePhase.Setup) {
      this.uiManager.setWaitingForDeployment(snapshot.deploymentReady);
    }
  }

  private spawnEnemyUnits(): void {
    if (!this.currentMap) return;

    const enemyZones = this.currentMap.deploymentZones.filter(z => z.team === 'enemy');
    if (enemyZones.length === 0) return;

    // Get enemy CPU players from team2
    const enemyCPUs = this.lastTeam2.filter(slot => slot.type === 'CPU');

    if (enemyCPUs.length === 0) {
      // Fallback: spawn default enemy units if no CPUs configured
      const fallbackZone = enemyZones[0]!;
      const defaultUnits = ['vanguard_infantry', 'vanguard_infantry', 'vanguard_hunter_tank'];
      defaultUnits.forEach((unitType, i) => {
        const x = fallbackZone.minX + (fallbackZone.maxX - fallbackZone.minX) * (0.3 + 0.2 * i);
        const z = (fallbackZone.minZ + fallbackZone.maxZ) / 2;
        const y = this.getElevationAt(x, z);
        this.unitManager.spawnUnit({
          position: new THREE.Vector3(x, y, z),
          team: 'enemy',
          ownerId: 'enemy',
          unitType,
        });
      });
      return;
    }

    // Distribute CPUs across all available enemy deployment zones
    // Collect all deck unit types for AIManager reinforcement pool
    const allDeckUnitTypes: string[] = [];

    enemyCPUs.forEach((cpu, cpuIndex) => {
      const zone = enemyZones[cpuIndex % enemyZones.length]!;
      const cpusInThisZone = enemyCPUs.filter((_, i) => i % enemyZones.length === cpuIndex % enemyZones.length).length;
      const slotInZone = Math.floor(cpuIndex / enemyZones.length);
      const deck = this.getAIDeck(cpu.deckId);
      const budget = this.getBudgetForDifficulty(cpu.difficulty);

      this.deployAIUnits(
        deck,
        budget,
        zone,
        'enemy',
        `enemy${cpuIndex + 1}`,
        slotInZone,
        cpusInThisZone
      );

      // Collect all unit type IDs from this CPU's deck for reinforcement availability
      for (const deckUnit of deck.units) {
        allDeckUnitTypes.push(deckUnit.unitId);
      }
    });

    // Pass full deck roster to AIManager so it can reinforce with any unit type, not just deployed ones
    if (allDeckUnitTypes.length > 0) {
      this.aiManager.setDeckData('enemy', allDeckUnitTypes);
    }
  }

  private spawnAllyAIUnits(): void {
    if (!this.currentMap) return;

    const playerZones = this.currentMap.deploymentZones.filter(z => z.team === 'player');
    if (playerZones.length === 0) return;

    // Get ally CPU players from team1 (exclude human player)
    const allyCPUs = this.lastTeam1.filter(slot => slot.type === 'CPU');

    if (allyCPUs.length === 0) {
      return; // No ally CPUs to spawn
    }

    // Collect all deck unit types for AIManager reinforcement pool
    const allAllyDeckUnitTypes: string[] = [];

    // Distribute ally CPUs across all available player deployment zones
    // Human player gets zone 0 (slot 0), ally CPUs prefer other zones first
    if (playerZones.length > 1) {
      // Multiple zones: assign ally CPUs to non-human zones first, then overflow
      const allyZones = playerZones.slice(1); // Zones without the human player
      allyCPUs.forEach((cpu, cpuIndex) => {
        const zone = allyZones[cpuIndex % allyZones.length]!;
        const cpusInThisZone = allyCPUs.filter((_, i) => i % allyZones.length === cpuIndex % allyZones.length).length;
        const slotInZone = Math.floor(cpuIndex / allyZones.length);
        const deck = this.getAIDeck(cpu.deckId);
        const budget = this.getBudgetForDifficulty(cpu.difficulty);

        this.deployAIUnits(
          deck,
          budget,
          zone,
          'player',
          `ally${cpuIndex + 1}`,
          slotInZone,
          cpusInThisZone
        );

        for (const deckUnit of deck.units) {
          allAllyDeckUnitTypes.push(deckUnit.unitId);
        }
      });
    } else {
      // Single zone: share with human player (human is slot 0)
      allyCPUs.forEach((cpu, cpuIndex) => {
        const deck = this.getAIDeck(cpu.deckId);
        const budget = this.getBudgetForDifficulty(cpu.difficulty);

        this.deployAIUnits(
          deck,
          budget,
          playerZones[0]!,
          'player',
          `ally${cpuIndex + 1}`,
          cpuIndex + 1,
          allyCPUs.length + 1
        );

        for (const deckUnit of deck.units) {
          allAllyDeckUnitTypes.push(deckUnit.unitId);
        }
      });
    }

    // Pass full ally deck roster to AIManager for reinforcement availability
    if (allAllyDeckUnitTypes.length > 0) {
      this.aiManager.setDeckData('player', allAllyDeckUnitTypes);
    }
  }

  /**
   * Get a deck for AI player - uses specified deck or random starter deck
   */
  private getAIDeck(deckId?: string): DeckData {
    if (deckId) {
      const deck = STARTER_DECKS.find(d => d.id === deckId);
      if (deck) return deck;
    }
    // Return random starter deck (guaranteed to exist)
    const rng = this.getSimContext().rng;
    const randomDeck = STARTER_DECKS[Math.floor(rng.next() * STARTER_DECKS.length)];
    if (!randomDeck) {
      throw new Error('No starter decks available');
    }
    return randomDeck;
  }

  /**
   * Get deployment budget based on difficulty
   */
  private getBudgetForDifficulty(difficulty: string): number {
    switch (difficulty) {
      case 'Easy': return 600;
      case 'Medium': return 800;
      case 'Hard': return 1000;
      default: return 800;
    }
  }

  /**
   * Deploy AI units from a deck with strategic selection and positioning
   */
  private deployAIUnits(
    deck: DeckData,
    budget: number,
    zone: { minX: number; maxX: number; minZ: number; maxZ: number },
    team: 'player' | 'enemy',
    ownerId: string,
    slotIndex: number,
    totalSlots: number
  ): void {
    let remaining = budget;

    // Calculate this AI's area within the deployment zone
    const zoneWidth = zone.maxX - zone.minX;
    const zoneDepth = zone.maxZ - zone.minZ;
    const slotWidth = zoneWidth / totalSlots;
    const slotStartX = zone.minX + slotIndex * slotWidth;
    const slotEndX = slotStartX + slotWidth;
    const slotCenterX = (slotStartX + slotEndX) / 2;

    // Determine front/back based on team (player at low Z, enemy at high Z)
    const frontZ = team === 'player' ? zone.maxZ : zone.minZ;
    const backZ = team === 'player' ? zone.minZ : zone.maxZ;

    // Categorize available units by role
    const unitsByCategory: { [key: string]: { unitId: string; cost: number }[] } & {
      INF: { unitId: string; cost: number }[];
      TNK: { unitId: string; cost: number }[];
      REC: { unitId: string; cost: number }[];
      ART: { unitId: string; cost: number }[];
      AA: { unitId: string; cost: number }[];
      HEL: { unitId: string; cost: number }[];
      AIR: { unitId: string; cost: number }[];
      LOG: { unitId: string; cost: number }[];
    } = {
      INF: [], TNK: [], REC: [], ART: [], AA: [], HEL: [], AIR: [], LOG: []
    };

    for (const deckUnit of deck.units) {
      const unitData = getUnitById(deckUnit.unitId);
      if (!unitData) continue;
      const category = unitData.category || 'INF';
      if (!unitsByCategory[category]) unitsByCategory[category] = [];
      unitsByCategory[category].push({ unitId: deckUnit.unitId, cost: unitData.cost });
    }

    const deployed: { unitId: string; x: number; z: number }[] = [];
    const rng = this.getSimContext().rng;
    const jitter = (base: number, range: number) => base + (rng.next() - 0.5) * range;

    // 1. Deploy 2-3 infantry at front line
    const infToSpawn = Math.min(3, unitsByCategory.INF.length);
    for (let i = 0; i < infToSpawn && unitsByCategory.INF.length > 0; i++) {
      const inf = unitsByCategory.INF.shift()!;
      if (remaining < inf.cost) continue;
      remaining -= inf.cost;
      const spreadX = slotWidth * 0.7;
      const x = jitter(slotCenterX + (i - 1) * (spreadX / 3), 3);
      const z = jitter(frontZ - (team === 'player' ? zoneDepth * 0.2 : -zoneDepth * 0.2), 5);
      deployed.push({ unitId: inf.unitId, x, z });
    }

    // 2. Deploy recon on flanks
    for (const rec of unitsByCategory.REC.slice(0, 2)) {
      if (remaining < rec.cost) continue;
      remaining -= rec.cost;
      const side = deployed.length % 2 === 0 ? 1 : -1;
      const x = jitter(slotCenterX + side * (slotWidth * 0.35), 3);
      const z = jitter(frontZ - (team === 'player' ? zoneDepth * 0.1 : -zoneDepth * 0.1), 5);
      deployed.push({ unitId: rec.unitId, x, z });
    }

    // 3. Deploy tanks in center for fire support
    for (const tank of unitsByCategory.TNK.slice(0, 2)) {
      if (remaining < tank.cost) continue;
      remaining -= tank.cost;
      const x = jitter(slotCenterX + (deployed.length % 2 === 0 ? -1 : 1) * (slotWidth * 0.15), 5);
      const z = jitter((frontZ + backZ) / 2, 8);
      deployed.push({ unitId: tank.unitId, x, z });
    }

    // 4. Deploy artillery in the back
    for (const art of unitsByCategory.ART.slice(0, 2)) {
      if (remaining < art.cost) continue;
      remaining -= art.cost;
      const x = jitter(slotCenterX + (deployed.length % 2 === 0 ? -1 : 1) * (slotWidth * 0.25), 5);
      const z = jitter(backZ + (team === 'player' ? zoneDepth * 0.15 : -zoneDepth * 0.15), 5);
      deployed.push({ unitId: art.unitId, x, z });
    }

    // 5. Deploy AA in mid-back
    for (const aa of unitsByCategory.AA.slice(0, 1)) {
      if (remaining < aa.cost) continue;
      remaining -= aa.cost;
      const x = jitter(slotCenterX, 8);
      const z = jitter(backZ + (team === 'player' ? zoneDepth * 0.25 : -zoneDepth * 0.25), 5);
      deployed.push({ unitId: aa.unitId, x, z });
    }

    // 6. Deploy helicopters
    for (const hel of unitsByCategory.HEL.slice(0, 1)) {
      if (remaining < hel.cost) continue;
      remaining -= hel.cost;
      const x = jitter(slotCenterX, 15);
      const z = jitter(backZ + (team === 'player' ? zoneDepth * 0.1 : -zoneDepth * 0.1), 10);
      deployed.push({ unitId: hel.unitId, x, z });
    }

    // 7. Spend remaining budget on more units
    const remainingUnits = [...unitsByCategory.INF, ...unitsByCategory.TNK.slice(2), ...unitsByCategory.REC.slice(2), ...unitsByCategory.LOG];
    for (const unit of remainingUnits) {
      if (remaining < unit.cost) continue;
      remaining -= unit.cost;
      const x = jitter(slotCenterX, slotWidth * 0.4);
      const z = jitter((frontZ + backZ) / 2, zoneDepth * 0.3);
      deployed.push({ unitId: unit.unitId, x, z });
    }

    // Spawn all deployed units
    for (const unit of deployed) {
      const clampedX = Math.max(zone.minX + 5, Math.min(zone.maxX - 5, unit.x));
      const clampedZ = Math.max(zone.minZ + 5, Math.min(zone.maxZ - 5, unit.z));
      const y = this.getElevationAt(clampedX, clampedZ);
      this.unitManager.spawnUnit({
        position: new THREE.Vector3(clampedX, y, clampedZ),
        team,
        ownerId,
        unitType: unit.unitId,
      });
    }

    console.log(`AI ${ownerId} deployed ${deployed.length} units from "${deck.name}" (${budget - remaining}/${budget} credits)`);
  }

  startBattle(): void {
    if (this._phase !== GamePhase.Setup) return;

    // Hide deployment UI
    this.deploymentManager.hide();

    // Hide deployment zone boundaries on the map (no longer needed in battle)
    this.clientVisualLifecycle.setDeploymentZonesVisible(false);

    // Record battle start time
    this.gameStartTime = performance.now();

    // Re-initialize fog of war for battle (clears deployment-only vision)
    this.clientVisualLifecycle.initializeFogOfWar();

    if (this.multiplayerBattleSync.isUsingAuthoritativeSync()) {
      this.setPhase(GamePhase.Battle);
      return;
    }

    // Initialize pathfinding
    this.pathfindingManager.initialize();

    // Start battle and unfreeze units FIRST (before executing pre-orders)
    console.log('[Game] Starting battle...');
    this.setPhase(GamePhase.Battle);
    this.unitManager.unfreezeAll();
    console.log('[Game] Battle started, units unfrozen');

    // Reset pathfinding budget to allow all pre-orders to pathfind at battle start
    // Without this, only MAX_PATHFINDING_PER_FRAME (5) units can pathfind in one frame
    this.pathfindingManager.resetFrameBudget();
    console.log('[Game] Pathfinding budget reset for pre-order execution');

    // NOW execute all pre-orders (units must be unfrozen to accept commands properly)
    this.executePreOrders();

    // Clear pre-order path visualizations (dashed lines)
    this.pathRenderer?.clearAllPreOrderPaths();

    // Initialize AI strategy and queue initial movements
    // This ensures AI units have orders ready and begin moving immediately
    this.aiManager.initializeBattle();
  }

  requestBattleStart(): void {
    if (this._phase !== GamePhase.Setup || this._isPaused) return;

    if (this.multiplayerBattleSync.isUsingAuthoritativeSync()) {
      if (!this.multiplayerBattleSync.getLatestStateSnapshot()?.deploymentReady) this.multiplayerManager.sendDeploymentReady();
      return;
    }

    this.startBattle();
  }

  /**
   * Queue a pre-order for a unit during setup phase
   */
  queuePreOrder(unitId: string, type: string, target: THREE.Vector3, targetUnit?: any): void {
    if (this._phase !== GamePhase.Setup) return; // Only allow during setup

    // Get unit position for path visualization
    const unit = this.unitManager.getUnitById(unitId);
    if (!unit) return;

    if (!this.preOrders.has(unitId)) {
      this.preOrders.set(unitId, []);
    }

    const orders = this.preOrders.get(unitId)!;
    orders.push({ type, target, targetUnit });

    // Show pre-order path (dashed line)
    if (this.pathRenderer) {
      // Get the start position (last order target or unit position)
      const startPos = orders.length > 1
        ? orders[orders.length - 2]!.target
        : unit.position.clone();

      this.pathRenderer.showPreOrderPath(unit, startPos, target, type);
    }

    console.log(`[Game] Pre-order queued for unit ${unit.name} (${unitId}), type: ${type}, total orders: ${orders.length}`);
  }

  /**
   * Execute all queued pre-orders when battle starts
   */
  private executePreOrders(): void {
    const allUnits = this.unitManager.getAllUnits();

    console.log(`[Game] executePreOrders: ${this.preOrders.size} units have pre-orders, ${allUnits.length} total units`);

    let executedCount = 0;
    this.preOrders.forEach((orders, unitId) => {
      const unit = allUnits.find(u => u.id === unitId);
      if (!unit) {
        console.warn(`[Game] executePreOrders: unit ${unitId} not found in allUnits!`);
        return;
      }

      console.log(`[Game] Executing ${orders.length} orders for unit ${unit.name} (${unitId})`);

      // Reset pathfinding budget before each unit's orders
      // This is a one-time operation at battle start, so bypassing the frame limit is acceptable
      // Normal gameplay maintains the 5-per-frame limit for 60 FPS performance
      this.pathfindingManager.resetFrameBudget();

      // Execute each order
      orders.forEach((order, orderIndex) => {
        console.log(`  [${orderIndex}] Executing ${order.type} order for ${unit.name}, target: (${order.target.x.toFixed(1)}, ${order.target.z.toFixed(1)})`);
        switch (order.type) {
          case 'move':
            unit.setMoveCommand(order.target);
            break;
          case 'fast':
            unit.setFastMoveCommand(order.target);
            break;
          case 'reverse':
            unit.setReverseCommand(order.target);
            break;
          case 'attack':
            if (order.targetUnit) {
              unit.setAttackCommand(order.targetUnit);
            }
            break;
          case 'attackMove':
            unit.setAttackMoveCommand(order.target);
            break;
        }
        executedCount++;
      });

      console.log(`Executed ${orders.length} pre-orders for unit ${unitId}`);
    });

    console.log(`[Game] executePreOrders complete: executed ${executedCount} total orders`);

    // Clear pre-orders after execution
    this.preOrders.clear();
  }

  /**
   * Clear all pre-orders (e.g., when restarting setup)
   */
  clearPreOrders(): void {
    this.preOrders.clear();
    // Clear pre-order path visualizations
    this.pathRenderer?.clearAllPreOrderPaths();
  }

  private onVictory(
    winner: AuthoritativeMatchResult['winner'], scores: TeamScore = this.economyManager.getScore(),
    duration?: number, reason?: AuthoritativeMatchResult['reason'],
  ): void {
    if (this._phase === GamePhase.Victory) return;

    this.setReconnectPaused(false);
    if (this._isPaused) this.setPauseState(false);
    this.setPhase(GamePhase.Victory);

    const gameTime = duration ?? (performance.now() - this.gameStartTime) / 1000;
    const minutes = Math.floor(gameTime / 60);
    const seconds = Math.floor(gameTime % 60);
    const timeString = `${minutes.toString().padStart(2, '0')}:${seconds.toString().padStart(2, '0')}`;

    const isOnline = this.multiplayerBattleSync.isUsingAuthoritativeSync();

    this.uiManager.showVictoryScreen({
      winner,
      blueScore: scores.player,
      redScore: scores.enemy,
      timeString,
      canPlayAgain: !isOnline,
      ...(reason ? { reason } : {}),
      ...(isOnline ? {} : { details: this.getSkirmishVictoryStats() }),
    });

    if (winner) this.onVictoryCallback?.(winner);
  }

  private getSkirmishVictoryStats(): VictoryScreenStats {
    const killStats = this.unitManager.getKillStats('player');
    return {
      unitsDeployed: this.unitsDeployed,
      unitsLost: this.unitsLost,
      unitsDestroyed: this.unitsDestroyed,
      creditsEarned: this.creditsEarned,
      creditsSpent: this.creditsSpent,
      heroOfMatch: killStats.heroOfMatch
        ? { name: killStats.heroOfMatch.name, kills: killStats.heroOfMatch.kills }
        : null,
      mostCostEffective: killStats.mostCostEffective
        ? { name: killStats.mostCostEffective.name, ratio: killStats.mostCostEffective.ratio }
        : null,
      topKillers: killStats.topKillers.map(unit => ({ name: unit.name, kills: unit.kills })),
    };
  }

  /**
   * Raycast from screen coordinates to world position
   */
  screenToWorld(screenX: number, screenY: number): THREE.Vector3 | null {
    const raycaster = new THREE.Raycaster();
    // No layer restriction for terrain raycasting - we want to hit everything
    const mouse = new THREE.Vector2(
      (screenX / window.innerWidth) * 2 - 1,
      -(screenY / window.innerHeight) * 2 + 1
    );

    raycaster.setFromCamera(mouse, this.camera);

    // Check map terrain first
    if (this.mapRenderer) {
      const mapGroup = this.mapRenderer.getMapGroup();
      const intersects = raycaster.intersectObject(mapGroup, true);
      if (intersects.length > 0) {
        return intersects[0]!.point;
      }
    }

    // Fall back to ground plane
    const intersects = raycaster.intersectObject(this.groundPlane);
    if (intersects.length > 0) {
      return intersects[0]!.point;
    }

    return null;
  }

  /**
   * Get elevation at a specific world position
   */
  public getElevationAt(x: number, z: number): number {
    return getTerrainElevation(this.currentMap, x, z);
  }

  /**
   * Get terrain cell at a specific world position
   */
  public getTerrainAt(x: number, z: number): TerrainCell | null {
    if (!this.currentMap) return null;

    const map = this.currentMap;
    const halfWidth = map.width / 2;
    const halfHeight = map.height / 2;

    // Convert world coords to grid coords
    const gridX = Math.floor((x + halfWidth) / map.cellSize);
    const gridZ = Math.floor((z + halfHeight) / map.cellSize);

    // Bounds check
    if (!map.terrain || map.terrain.length === 0) return null;
    const rows = map.terrain.length;
    const cols = map.terrain[0]?.length || 0;

    if (gridZ < 0 || gridZ >= rows || gridX < 0 || gridX >= cols) {
      return null;
    }

    return map.terrain[gridZ]?.[gridX] || null;
  }

  /**
   * Raycast to find units at screen position
   */
  getUnitsAtScreen(screenX: number, screenY: number): THREE.Object3D[] {
    const raycaster = new THREE.Raycaster();
    // OPTIMIZATION: Only test RAYCAST_ONLY layer for unit selection
    // Unit bodyMeshes are on RAYCAST_ONLY layer (invisible but clickable)
    // InstancedUnitRenderer handles actual rendering on RENDER_ONLY layer
    raycaster.layers.set(LAYERS.RAYCAST_ONLY);
    const mouse = new THREE.Vector2(
      (screenX / window.innerWidth) * 2 - 1,
      -(screenY / window.innerHeight) * 2 + 1
    );

    raycaster.setFromCamera(mouse, this.camera);

    const unitMeshes = this.unitManager.getAllUnitMeshes();
    return raycaster.intersectObjects(unitMeshes, true).map(i => i.object);
  }

  /**
   * Return to main menu
   */
  returnToMainMenu(): void {
    // Clean up current game state
    if (this.multiplayerBattleSync.isUsingAuthoritativeSync()) {
      this.multiplayerManager.leaveLobby();
    }
    this.multiplayerBattleSync.disableMultiplayer();
    this.setReconnectPaused(false);
    this._isPaused = false;
    this.battleRuntime.setPaused(false);
    this.unitManager.destroyAllUnits();
    this.aiManager.clear();

    this.clientVisualLifecycle.dispose();
    Game.showTraversability = false;

    // Clean up visual effects
    this.visualEffectsManager.dispose();

    this.currentMap = null;
    this.groundPlane.visible = true;

    // Hide victory screen through the UI adapter
    this.uiManager.hideVictoryScreen();
    this.uiManager.hidePauseMenu();

    this.setPhase(GamePhase.MainMenu);
    this.screenManager.switchTo(ScreenType.MainMenu);
  }

  /**
   * Reset stats for a new game
   */
  private resetStats(): void {
    this.gameStartTime = 0;
    this.unitsDeployed = 0;
    this.unitsLost = 0;
    this.unitsDestroyed = 0;
    this.creditsEarned = 0;
    this.creditsSpent = 0;
  }

  /**
   * Increment units deployed counter
   */
  incrementUnitsDeployed(): void {
    this.unitsDeployed++;
  }

  /**
   * Increment units lost counter
   */
  incrementUnitsLost(): void {
    this.unitsLost++;
  }

  /**
   * Increment units destroyed counter
   */
  incrementUnitsDestroyed(): void {
    this.unitsDestroyed++;
  }

  /**
   * Track credits spent
   */
  trackCreditsSpent(amount: number): void {
    this.creditsSpent += amount;
  }

  /**
   * Track credits earned
   */
  trackCreditsEarned(amount: number): void {
    this.creditsEarned += amount;
  }

  /**
   * Setup pause menu event handlers
   */
  private setupPauseMenu(): void {
    this.uiManager.bindPauseMenu({
      onResume: () => {
        this.togglePause();
      },
      onSettings: () => {
        this.togglePause();
        this.screenManager.switchTo(ScreenType.Settings);
      },
      onSurrender: async () => {
        if (this.multiplayerBattleSync.isUsingAuthoritativeSync()) {
          await this.confirmOnlineForfeit('Surrender this match and take a defeat?');
          return;
        }
        const confirmed = await showConfirmDialog('Are you sure you want to surrender?');
        if (confirmed) {
          this.togglePause();
          this.onVictory('enemy');
        }
      },
      onQuit: async () => {
        if (this.multiplayerBattleSync.isUsingAuthoritativeSync()) {
          await this.confirmOnlineForfeit('Leave this match and take a defeat?');
          return;
        }
        const confirmed = await showConfirmDialog('Are you sure you want to quit to main menu?');
        if (confirmed) {
          this._isPaused = false;
          this.battleRuntime.setPaused(false);
          this.returnToMainMenu();
        }
      },
    });
  }

  private async confirmOnlineForfeit(message: string): Promise<void> {
    if (!await showConfirmDialog(message) || this._phase === GamePhase.Victory) return;
    if (!this.multiplayerManager.sendForfeit()) {
      showNotification('Unable to reach the match server. Try again once you reconnect.');
    }
  }

  /**
   * Setup runtime debug controls
   */
  private setupDebugPanel(): void {
    this.uiManager.createDebugPanel({
      fogOfWarEnabled: this.fogOfWarManager.isEnabled(),
      showPoolStats: Game.showPoolStats,
      verboseLogging: Game.verbose,
      showTraversability: Game.showTraversability,
      showFpsOverlay: true,
      onFogOfWarToggle: (enabled) => {
        this.clientVisualLifecycle.setFogOfWarEnabled(enabled);
      },
      onPoolStatsToggle: (enabled) => {
        Game.showPoolStats = enabled;
      },
      onVerboseToggle: (enabled) => {
        Game.verbose = enabled;
      },
      onTraversabilityToggle: (enabled) => {
        Game.showTraversability = enabled;
        this.clientVisualLifecycle.setTraversabilityEnabled(enabled);
      },
      onFpsOverlayToggle: (enabled) => {
        this.uiManager.setFpsOverlayVisible(enabled);
      },
    });
    this.uiManager.setDebugPanelVisible(this.debugPanelVisible);
  }

  private buildPauseMenuState(): PauseMenuState {
    if (this.multiplayerBattleSync.isUsingAuthoritativeSync()) {
      const players = this.multiplayerManager.getCurrentLobby()?.players ?? [];
      const localPlayerId = this.getLocalPlayerId();
      const buildTeam = (team: 'team1' | 'team2') => players.filter(player => player.team === team).map(player => ({
        name: player.name,
        deckName: resolveFriendTestDeck(player.deckId)?.name ?? 'Random Deck',
        ...(player.id === localPlayerId ? { badge: 'YOU' } : {}),
      }));
      return { team1Players: buildTeam('team1'), team2Players: buildTeam('team2') };
    }

    const getDeckName = (slot: PlayerSlot): string => {
      if (!slot.deckId) return 'Random Deck';

      return resolveFriendTestDeck(slot.deckId)?.name ?? 'Random Deck';
    };

    const team1Players: { name: string; deckName: string; badge?: string }[] = [
      { name: 'Player', deckName: this.lastDeck?.name ?? 'Random Deck', badge: 'YOU' },
    ];

    let allyIndex = 0;
    for (const slot of this.lastTeam1) {
      if (slot.type === 'CPU') {
        team1Players.push({
          name: `CPU ${allyIndex + 1} (${slot.difficulty})`,
          deckName: getDeckName(slot),
        });
        allyIndex++;
      }
    }

    const team2Players: { name: string; deckName: string; badge?: string }[] = [];
    let enemyIndex = 0;
    for (const slot of this.lastTeam2) {
      if (slot.type === 'CPU') {
        team2Players.push({
          name: `CPU ${enemyIndex + 1} (${slot.difficulty})`,
          deckName: getDeckName(slot),
        });
        enemyIndex++;
      }
    }

    return { team1Players, team2Players };
  }

  private setReconnectPaused(waiting: boolean): void {
    if (waiting === this.isPausedForReconnect) return;

    this.isPausedForReconnect = waiting;
    this.uiManager.setReconnectWaiting(waiting);
    this.setPauseState(waiting);
  }

  private setPauseState(paused: boolean): void {
    this._isPaused = paused;
    this.battleRuntime.setPaused(paused);

    if (paused) {
      this.uiManager.showPauseMenu(this.buildPauseMenuState());
    } else {
      this.uiManager.hidePauseMenu();
    }
  }

  /**
   * Setup victory screen event handlers
   */
  private setupVictoryScreen(): void {
    this.uiManager.bindVictoryScreen({
      onPlayAgain: async () => {
        this.uiManager.hideVictoryScreen();

        if (this.lastDeck) {
          await this.startSkirmish(this.lastDeck, this.lastMapSize, this.lastMapSeed, this.lastTeam1, this.lastTeam2);
        }
      },
      onMainMenu: () => {
        this.returnToMainMenu();
      },
    });
  }

  /**
   * Route typed economy events to the visible client systems that still own
   * presentation concerns such as audio and fog updates.
   */
  private setupEconomyEventHandlers(): void {
    this.economyEvents.on('zoneCaptured', ({ zoneId, capturedBy }) => {
      const captureZones = this.economyManager.getCaptureZones();
      const zoneIndex = captureZones.findIndex(zone => zone.id === zoneId);
      if (zoneIndex < 0) return;

      this.audioManager.playSound('zone_capture');
      if (!this.multiplayerBattleSync.isUsingAuthoritativeSync()) {
        this.fogOfWarRenderer?.updateCaptureZoneOwner(zoneIndex, capturedBy === 'player');
      }
    });
  }

  /**
   * Setup start battle button
   */
  private setupStartBattleButton(): void {
    this.uiManager.bindStartBattleButton(() => this.requestBattleStart());
  }

  /**
   * Returns a SimGameContext adapter that bridges the client Game to the shared
   * simulation interfaces. Used by SimUnit to access game services without
   * depending on client-specific types.
   */
  private _simContext: SimGameContext | null = null;

  getSimContext(): SimGameContext {
    if (this._simContext) return this._simContext;

    const game = this;
    this._simContext = {
      get currentMap() { return game.currentMap; },
      get phase() { return game._phase; },
      set phase(p) { game._phase = p; },
      rng: gameRNG,

      getElevationAt: (x, z) => game.getElevationAt(x, z),
      getTerrainAt: (x, z) => game.getTerrainAt(x, z),

      getWeaponData: (id) => getWeaponByIdLookup(id),
      getUnitData: (id) => getUnitById(id),

      getUnitsInRadius: (position, radius, team?) => {
        return game.unitManager.getUnitsInRadiusSim(position, radius, team);
      },
      getAllUnits: (team) => {
        return game.unitManager.getAllSimUnits(team);
      },
      destroyUnit: (simUnit: SimUnit) => {
        game.unitManager.destroyUnitBySim(simUnit);
      },

      findPath: (from, to) => {
        // Prefer navmesh pathfinding, fall back to grid A*
        if (game.navMeshManager.isReady) {
          const navPath = game.navMeshManager.findPath(from, to);
          if (navPath) return navPath;
        }
        return game.pathfindingManager.findPath(from, to);
      },
      findNearestReachablePosition: (from, to, maxRadius) => {
        if (game.navMeshManager.isReady) {
          const navPos = game.navMeshManager.findNearestReachablePosition(from, to, maxRadius);
          if (navPos) return navPos;
        }
        return game.pathfindingManager.findNearestReachablePosition(from, to, maxRadius);
      },

      findNearestBuilding: (position, radius) =>
        game.buildingManager.findNearestBuilding(position, radius),
      hasBuildingCapacity: (building) =>
        game.buildingManager.hasCapacity(building),
      tryGarrison: (simUnit: SimUnit, building) => {
        const unit = game.unitManager.findUnitBySim(simUnit);
        if (!unit) return false;
        return game.buildingManager.tryGarrison(unit, building);
      },
      ungarrison: (simUnit: SimUnit, building) => {
        const unit = game.unitManager.findUnitBySim(simUnit);
        if (!unit) return null;
        return game.buildingManager.ungarrison(unit, building);
      },
      spawnDefensiveStructure: (simUnit: SimUnit) => {
        const unit = game.unitManager.findUnitBySim(simUnit);
        if (!unit) return null;
        return game.buildingManager.spawnDefensiveStructure(unit);
      },

      tryMount: (passenger: SimUnit, transport: SimUnit) => {
        const passengerUnit = game.unitManager.findUnitBySim(passenger);
        const transportUnit = game.unitManager.findUnitBySim(transport);
        if (!passengerUnit || !transportUnit) return false;
        return game.transportManager.tryMount(passengerUnit, transportUnit);
      },
      unloadAll: (transport: SimUnit) => {
        const transportUnit = game.unitManager.findUnitBySim(transport);
        if (!transportUnit) return [];
        return game.transportManager.unloadAll(transportUnit).map(u => u.sim);
      },

      isPositionOnNavMesh: (x, z) => game.navMeshManager.isPositionOnNavMesh(x, z),

      isFogOfWarEnabled: () => game.fogOfWarManager.isEnabled(),
      isPositionVisible: (x, z) => game.fogOfWarManager.isVisible(x, z),
    };

    return this._simContext;
  }

}
