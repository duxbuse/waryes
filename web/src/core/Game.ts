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
import { recordDeckResult } from '../game/DeckRecord';
import { deploymentBudget, deploymentSeed, planDeployment } from '@shared/ai/Deployment';
import { InputManager } from '../game/managers/InputManager';
import { CameraController } from './CameraController';
import { SelectionManager } from '../game/managers/SelectionManager';
import { UnitManager } from '../game/managers/UnitManager';
import { DeploymentManager } from '../game/managers/DeploymentManager';
import { EconomyManager, type TeamScore } from '../game/managers/EconomyManager';
import { ReinforcementManager } from '../game/managers/ReinforcementManager';
import { FogOfWarManager } from '../game/managers/FogOfWarManager';
import { MultiplayerManager, type MultiplayerMatchSetup } from '../game/managers/MultiplayerManager';
import { MultiplayerBattleSync } from '../game/managers/MultiplayerBattleSync';
import { BuildingManager } from '../game/managers/BuildingManager';
import { SimSmokeManager } from '@shared/simulation/SimSmokeManager';
import { DamageNumberManager } from '../game/effects/DamageNumbers';
import { VisualEffectsManager } from '../game/effects/VisualEffects';
import { AudioManager } from '../game/audio/AudioManager';
import { ScreenManager, ScreenType } from './ScreenManager';
import { generateMapAsync } from '../game/map/generateMapAsync';
import type { UrbanCityId } from '@shared/maps/urban/urbanCityProfiles';
import { PathRenderer } from '../game/rendering/PathRenderer';
import { InstancedUnitRenderer } from '../game/rendering/InstancedUnitRenderer';
import { BatchedUnitUIRenderer } from '../game/rendering/BatchedUnitUIRenderer';
import { TacticalIconRenderer } from '../game/rendering/TacticalIconRenderer';
import { LAYERS } from '../game/utils/LayerConstants';
import { GameUIManager, type PauseMenuState, type VictoryScreenStats } from './GameUIManager';
import { DEFAULT_MAP_SIZE, isWideMap } from '@shared/data/mapSizes';
import type { GameMap, DeckData, MapSize, BiomeType, TerrainCell } from '../data/types';
import type { PlayerSlot } from '../screens/SkirmishSetupScreen';
import { STARTER_DECKS } from '../data/starterDecks';
import { getUnitById } from '../data/factions';
import { FrameTimings } from '../game/debug/FrameTimings';
import { BenchmarkManager } from '../game/debug/BenchmarkManager';
import { VectorPool } from '../game/utils/VectorPool';
import { QuaternionPool } from '../game/utils/QuaternionPool';
import { SoundLibrary } from '../game/audio/SoundLibrary';
import { SpatialAudioManager } from '../game/audio/SpatialAudioManager';
import { AUDIO_MANIFEST } from '../data/audioManifest';
import { showConfirmDialog, showNotification } from './UINotifications';
import { GamePhase } from '@shared/core/GamePhase';
import type {
  AuthoritativeMatchResult,
  AuthoritativeStateSnapshot,
  AuthoritativeUnitDestroyed,
} from '@shared/multiplayer/AuthoritativeState';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import { getTravelElevation } from '@shared/simulation/BridgeTravelElevation';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import type { BattleFrame, Commander, SkirmishSetup } from '@shared/simulation/SkirmishSimulation';
import { BattleReplay } from '../game/ui/BattleReplay';
import { LocalBattle } from './LocalBattle';
import { GAME_CONSTANTS } from '@shared/data/types';
import { gameRNG, DeterministicRNG } from '../game/utils/DeterministicRNG';
import { ClientVisualLifecycle } from './ClientVisualLifecycle';
import { resolveFriendTestDeck } from '../data/friendTestDecks';
import { TEXTURE_MANIFEST, type TextureTier } from '../game/textures/textureManifest';
import { getPreferredTextureTier, loadTextureQualitySelection, readBrowserTextureStorageSummary } from '../game/textures/textureSettings';
import { prepareLiveMatchTextures, prepareMatchTextures } from '../game/textures/prepareMatchTextures';
import { createBrowserTextureWarmupService, type TextureWarmupService } from '../game/textures/textureWarmup';
import { countrysideNearPlane, countrysidePixelRatio, updateCountrysideSun } from '../game/map/countryside/lighting';

// Re-export GamePhase so existing imports from '../../core/Game' continue working
export { GamePhase } from '@shared/core/GamePhase';

export class Game {
  private readonly deploymentRng = new DeterministicRNG(0);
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
  public readonly reinforcementManager: ReinforcementManager;
  public readonly fogOfWarManager: FogOfWarManager;
  public readonly multiplayerManager: MultiplayerManager;
  public readonly multiplayerBattleSync: MultiplayerBattleSync;
  public readonly buildingManager: BuildingManager;
  public readonly smokeManager: SimSmokeManager;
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
  private readonly clientVisualLifecycle: ClientVisualLifecycle;

  // Game state
  private _phase: GamePhase = GamePhase.Loading;
  private _isRunning = false;
  private _lastTime = 0;
  private _isPaused = false;
  private isPausedForReconnect = false;
  private debugPanelVisible = false;

  // Last skirmish config (for rematch)
  private readonly replay = new BattleReplay();
  private localBattle: LocalBattle | undefined;
  private readonly commanders = new Map<string, Commander>();
  private lastPlan = '';
  private lastDeck: DeckData | null = null;
  private lastMapSize: MapSize = DEFAULT_MAP_SIZE;
  private lastMapSeed: number = 0;
  private lastBiome: BiomeType | undefined;
  private lastUrbanCity: UrbanCityId | undefined;
  private lastTeam1: PlayerSlot[] = [];
  private lastTeam2: PlayerSlot[] = [];

  // FPS tracking
  private _fpsFrameCount = 0;
  private _fpsLastTime = 0;
  private _currentFps = 0;
  private frameTimings?: FrameTimings | undefined;
  private readonly nextFrame = (time: number) => this.gameLoop(time);

  // Current map
  public currentMap: GameMap | null = null;

  // Pre-orders for setup phase (queued orders that execute when battle starts)
  private readonly preOrders = new Map<string, { type: string; target: THREE.Vector3; targetId?: string }[]>();

  // Ground plane for raycasting
  public readonly groundPlane: THREE.Mesh;

  // Sun light reference for shadow optimization
  private sunLight: THREE.DirectionalLight | null = null;

  // Game stats tracking
  private gameStartTime = 0;
  private unitsDeployed = 0;
  private unitsLost = 0;
  private unitsDestroyed = 0;
  private _shadowUpdateCounter = 0;
  private creditsEarned = 0;
  private creditsSpent = 0;

  constructor(
    canvas: HTMLCanvasElement,
    private readonly textureWarmupService: TextureWarmupService = createBrowserTextureWarmupService(),
    screens = new ScreenManager(),
    multiplayer?: MultiplayerManager,
  ) {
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
    this.scene.background = new THREE.Color(0x211b19);
    this.scene.fog = new THREE.Fog(0x473933, 100, 500);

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
    this.screenManager = screens;
    this.inputManager = new InputManager(this);
    this.selectionManager = new SelectionManager(this);
    this.unitManager = new UnitManager(this);
    this.deploymentManager = new DeploymentManager(this);
    this.economyManager = new EconomyManager(this);
    this.reinforcementManager = new ReinforcementManager(this);
    this.fogOfWarManager = new FogOfWarManager(this);
    this.multiplayerManager = multiplayer ?? new MultiplayerManager(() => gameRNG.next());
    this.multiplayerBattleSync = new MultiplayerBattleSync(this);
    this.buildingManager = new BuildingManager(this);
    this.smokeManager = new SimSmokeManager();
    this.damageNumberManager = new DamageNumberManager(this);
    this.visualEffectsManager = new VisualEffectsManager(this);
    this.soundLibrary = new SoundLibrary();
    this.audioManager = new AudioManager();
    this.spatialAudioManager = new SpatialAudioManager(this.audioListener, this.soundLibrary, () => gameRNG.next());
    this.audioManager.initializeSpatialAudio(this.soundLibrary, this.spatialAudioManager);
    this.uiManager = new GameUIManager();
    const benchmarkRng = new DeterministicRNG(67890);
    this.benchmarkManager = new BenchmarkManager(this, () => benchmarkRng.next());
    this.clientVisualLifecycle = new ClientVisualLifecycle(this, this.scene);
    this.uiManager.createFpsOverlay();
    this.uiManager.setFpsOverlayVisible(false);
    this.pathRenderer = new PathRenderer(this.scene, this);
    this.instancedUnitRenderer = new InstancedUnitRenderer(this, this.scene, TEXTURE_MANIFEST);
    this.instancedUnitRenderer.initialize();
    this.batchedUIRenderer = new BatchedUnitUIRenderer(this);
    this.tacticalIconRenderer = new TacticalIconRenderer(this, this.scene);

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
    // A low furnace-coloured sun with cooler skylight in the long shadows.
    const ambientLight = new THREE.AmbientLight(0x574d49, 0.34);
    this.scene.add(ambientLight);

    this.sunLight = new THREE.DirectionalLight(0xffd8a4, 3.1);
    this.sunLight.position.set(-146, 105, 54);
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
    this.scene.add(this.sunLight.target);

    // Fill light (soft directional from opposite side) - simulates bounce light
    const fillLight = new THREE.DirectionalLight(0x95a2b0, 0.51);
    fillLight.position.set(40, 60, -30);
    fillLight.castShadow = false; // No shadows for fill light (performance)
    this.scene.add(fillLight);

    // Rim/back light for depth and edge definition
    const rimLight = new THREE.DirectionalLight(0xff8844, 0.66);
    rimLight.position.set(20, 20, -80);
    rimLight.castShadow = false; // No shadows for rim light (performance)
    this.scene.add(rimLight);

    // Enhanced hemisphere light for sky/ground ambient occlusion effect
    // Brighter sky, darker ground creates natural ambient occlusion gradient
    const hemiLight = new THREE.HemisphereLight(0xb4b5be, 0x422f25, 0.74);
    this.scene.add(hemiLight);

    // Create FPS overlay
  }

  private updateFps(currentTime: number, interval: number): void {
    if (!this.frameTimings) return;
    this.frameTimings.record(interval);
    this._fpsFrameCount++;

    // Update FPS every 250ms for more responsive display
    if (currentTime - this._fpsLastTime >= 250) {
      this._currentFps = Math.round((this._fpsFrameCount * 1000) / (currentTime - this._fpsLastTime));
      this._fpsFrameCount = 0;
      this._fpsLastTime = currentTime;

      const vectorPoolStats = Game.showPoolStats ? VectorPool.getStats() : undefined;
      const particlePoolStats = Game.showPoolStats ? this.visualEffectsManager.getParticleStats() : undefined;

      this.uiManager.updateFps({
        currentFps: this._currentFps,
        p95FrameMs: this.frameTimings.p95(),
        drawCalls: this.renderer.info.render.calls,
        triangleCount: this.renderer.info.render.triangles,
        showPoolStats: Game.showPoolStats,
        vectorPoolStats,
        particlePoolStats,
      });
    }
  }

  /**
   * Configure rendering settings based on map size for performance
   */
  private configureRenderingForMapSize(mapWidth: number, mapHeight: number): void {
    const mapSize = Math.max(mapWidth, mapHeight);
    const countryside = this.currentMap?.countryside !== undefined;
    this.renderer.setPixelRatio(countryside ? countrysidePixelRatio(window.innerWidth, window.innerHeight, window.devicePixelRatio) : 1);

    // Update camera far plane for large maps
    // Ensure far plane is large enough to see corners of map from high angle
    this.camera.near = 0.1;
    this.camera.far = Math.max(2000, mapSize * 3.0);
    this.camera.updateProjectionMatrix();

    // Update fog for large maps
    const fogNear = Math.max(500, mapSize * 0.5);
    const fogFar = Math.max(2000, mapSize * 2.5);
    this.scene.fog = new THREE.Fog(0x473933, fogNear, fogFar);

    // Update shadow settings based on map size (use stored reference)
    if (this.sunLight) {
      this.sunLight.target.position.set(0, 0, 0);
      this.sunLight.position.set(-146, 105, 54);
      this.sunLight.intensity = countryside ? 2.6 : 3.1;
      this.sunLight.shadow.intensity = 1;
      this.sunLight.castShadow = mapSize <= 5000;
      this.renderer.shadowMap.enabled = countryside || this.sunLight.castShadow;
      if (countryside) {
        this.sunLight.shadow.bias = -0.00024;
        this.sunLight.shadow.normalBias = 0.16;
        this.sunLight.shadow.radius = 1.4;
        this.updateTerrainView();
      } else if (this.sunLight.castShadow) {
        const { shadow } = this.sunLight;
        const small = mapSize <= 500;
        const large = mapSize > 2000;
        const range = small ? 150 : large ? Math.min(180, mapSize * 0.12) : Math.min(160, mapSize * 0.25);
        shadow.camera.left = shadow.camera.bottom = -range;
        shadow.camera.right = shadow.camera.top = range;
        shadow.camera.near = small ? 5 : large ? 10 : 8;
        shadow.camera.far = small ? 400 : large ? Math.min(450, mapSize * 0.35) : Math.min(420, mapSize * 0.45);
        shadow.radius = large ? 1.5 : 2;
        shadow.bias = large ? -0.0008 : -0.0005;
        shadow.normalBias = large ? 0.1 : 0.08;
        shadow.camera.updateProjectionMatrix();
      }
      this.renderer.shadowMap.needsUpdate = true;
    }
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

    this.inputManager.initialize();
    this.selectionManager.initialize();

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

    requestAnimationFrame(this.nextFrame);

    const interval = Math.max(0, currentTime - this._lastTime);
    this._lastTime = currentTime;
    const clampedDelta = Math.min(interval / 1000, 0.1);

    // Match time belongs to the worker or remote host. This loop draws the latest view.
    this.update(clampedDelta);
    this.render();
    this.benchmarkManager.update(interval / 1000);
    this.updateFps(currentTime, interval);
  }

  /**
   * Variable timestep update for visuals
   */
  private update(dt: number): void {
    // Reset vector pool at start of each frame
    VectorPool.reset();

    // Reset quaternion pool at start of each frame
    QuaternionPool.reset();

    if (!this._isPaused && (this._phase === GamePhase.Setup || this._phase === GamePhase.Battle)) {
      this.cameraController.update(dt);
      this.buildingManager.update(); // Update building occupancy indicators (billboard effect)
      this.pathRenderer?.update(dt); // Update path lines as units move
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

    if (!this._isPaused && (this._phase === GamePhase.Setup || this._phase === GamePhase.Battle)) {
      this.inputManager.update(dt);
      this.selectionManager.update(dt);
      this.unitManager.update(dt);
      this.instancedUnitRenderer?.update(dt);
      if (this._phase === GamePhase.Battle) {
        this.fogOfWarManager.update(dt);
        this.damageNumberManager.update(dt);
        this.visualEffectsManager.update(dt);
        this.spatialAudioManager.update();
      }
    }
    this.screenManager.update(dt);
  }

  private render(): void {
    if (this._phase !== GamePhase.Setup && this._phase !== GamePhase.Battle) return;
    // Shadow maps only need updating every ~15 frames (4 Hz at 60 FPS)
    // Sun is static, only unit shadows change - imperceptible at this refresh rate
    this._shadowUpdateCounter++;
    if (this._shadowUpdateCounter >= 15) {
      this.renderer.shadowMap.needsUpdate = true;
      this._shadowUpdateCounter = 0;
    }
    this.updateTerrainView();
    this.mapRenderer?.prepareFrame(this.camera, this.cameraController.height);

    this.renderer.render(this.scene, this.camera);
    this.clientVisualLifecycle.render(this._phase);
  }

  private updateTerrainView(): void {
    const map = this.currentMap;
    if (!map || (!map.countryside && !isWideMap(map.size))) return;
    const height = this.cameraController.height;
    const near = countrysideNearPlane(height);
    if (this.camera.near !== near) {
      this.camera.near = near;
      this.camera.updateProjectionMatrix();
    }
    if (!map.countryside || !this.sunLight) return;
    if (updateCountrysideSun(this.sunLight, this.cameraController.targetLookAt, height,
      this.camera.aspect, (x, z) => getTerrainElevation(map, x, z))) {
      this.renderer.shadowMap.needsUpdate = true;
    }
  }

  private onResize(): void {
    const width = window.innerWidth;
    const height = window.innerHeight;

    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();

    if (this.currentMap?.countryside) {
      this.renderer.setPixelRatio(countrysidePixelRatio(width, height, window.devicePixelRatio));
    }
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

  closeSettings(): void {
    if (this._phase === GamePhase.Setup || this._phase === GamePhase.Battle) {
      this.screenManager.switchTo(ScreenType.Battle);
      this.setPauseState(true);
      return;
    }

    this.screenManager.switchTo(ScreenType.MainMenu);
  }

  /**
   * Toggle debug panel visibility (F3 key)
   */
  toggleDebugPanel(): void {
    this.debugPanelVisible = !this.debugPanelVisible;
    let device: string | undefined;
    if (this.debugPanelVisible) {
      const gl = this.renderer.getContext();
      const info = gl.getExtension('WEBGL_debug_renderer_info');
      if (info) device = gl.getParameter(info.UNMASKED_RENDERER_WEBGL);
    }
    this.uiManager.setDebugPanelVisible(this.debugPanelVisible, device);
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

    // Update UI chrome through the dedicated adapter, while keeping
    // battle-unit-bar visibility in the game layer.
    this.uiManager.updatePhaseUI(phase);
    this.syncPhaseManagedPanels(phase);

    console.log(`Phase changed: ${oldPhase} -> ${phase}`);
  }

  private syncPhaseManagedPanels(phase: GamePhase): void {
    const starter = document.querySelector<HTMLButtonElement>('#starter-group');
    if (starter) {
      starter.hidden = phase !== GamePhase.Setup || this.multiplayerBattleSync.isUsingAuthoritativeSync();
      starter.onclick = starter.hidden ? null : () => {
        if (this._isPaused || this.phase !== GamePhase.Setup) return;
        if (!this.deploymentManager.deployStarterGroup()) {
          showNotification('No affordable units or open deployment spaces.');
          return;
        }
        this.selectionManager.selectAllPlayerUnits();
        starter.hidden = true;
        showNotification('Group selected. Right-click an objective to plan your first move.', 5000);
      };
    }
    // Show unit bar during both Setup and Battle phases.
    if (phase === GamePhase.Setup || phase === GamePhase.Battle) {
      this.deploymentManager.showBattleUnitBar();
      this.deploymentManager.cancelPlacement();
      this.selectionManager.updateUI();
      return;
    }

    this.deploymentManager.hideBattleUnitBar();
  }

  /**
   * Start a skirmish battle with the given configuration
   */
  async startSkirmish(
    deck: DeckData,
    mapSize: MapSize,
    mapSeed: number,
    team1?: PlayerSlot[],
    team2?: PlayerSlot[],
    biome?: BiomeType,
    existingMap?: GameMap,
    preparedTextureTier?: TextureTier,
    urbanCity?: UrbanCityId,
  ): Promise<void> {
    this.multiplayerBattleSync.disableMultiplayer();

    this.deploymentRng.setSeed(deploymentSeed(mapSeed));
    // Save configuration for rematch
    this.lastDeck = deck;
    this.lastMapSize = mapSize;
    this.lastMapSeed = mapSeed;
    this.lastBiome = biome;
    this.lastUrbanCity = urbanCity;
    this.lastTeam1 = team1 ?? [];
    this.lastTeam2 = team2 ?? [];

    const [map, textureTier] = await Promise.all([
      existingMap ?? generateMapAsync(mapSeed, mapSize, biome, urbanCity),
      preparedTextureTier ?? this.prepareBattleTextureTier(),
    ]);
    if (this.currentMap) this.clearBattle();
    this.resetStats();
    await this.prepareBattlefield(map, textureTier, deck, 'player', 'skirmish');
  }

  private async prepareBattlefield(
    map: GameMap, textureTier: TextureTier, deck: DeckData,
    team: 'player' | 'enemy', mode: 'skirmish' | 'multiplayer',
  ): Promise<void> {
    this.currentMap = map;
    this.instancedUnitRenderer?.setTextureTier(textureTier);
    this.clientVisualLifecycle.loadMap(map, textureTier);
    const terrainRelativeCamera = this.configureCameraForMap(map);
    this.configureRenderingForMapSize(map.width, map.height);
    if (isWideMap(map.size) && map.urban) await this.visualEffectsManager.prepareImpactRendering();
    this.groundPlane.visible = false;

    this.economyManager.initialize(map.captureZones);
    const local = mode === 'skirmish';
    this.reinforcementManager.initialize(local ? map.resupplyPoints : map.resupplyPoints.filter(p => p.isActive), team);
    this.buildingManager.initialize(map.buildings);
    const zones = map.deploymentZones.filter(zone => zone.team === team);
    const first = zones[0];
    if (first) {
      this.deploymentManager.initialize(deck, zones);
      const centerZ = (first.minZ + first.maxZ) / 2;
      if (local && map.size === 'small') {
        this.cameraController.setHeight(205);
        this.cameraController.setPosition(0, centerZ * 0.3, true);
      } else {
        if (isWideMap(map.size)) {
          this.cameraController.setHeight(Math.max(240, first.maxZ - first.minZ, (first.maxX - first.minX) / this.camera.aspect));
        }
        this.cameraController.setPosition((first.minX + first.maxX) / 2, centerZ, terrainRelativeCamera);
      }
    }

    if (local) {
      this.commanders.clear();
      this.lastPlan = '';
      this.deployCPUs('enemy', this.lastTeam2);
      this.deployCPUs('player', this.lastTeam1);
    } else {
      this.multiplayerBattleSync.enableAuthoritativeSync(this.getLocalPlayerId());
    }

    this.clientVisualLifecycle.initializeFogOfWar();
    for (const zone of zones) {
      this.fogOfWarManager.revealArea(zone.minX, zone.minZ, zone.maxX, zone.maxZ, team);
    }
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
    mapSelection?: Pick<MultiplayerMatchSetup, 'biome' | 'urbanCity'>,
  ): Promise<void> {
    if (this.currentMap) this.clearBattle();
    this.resetStats();
    this.lastDeck = deck;

    const playerId = this.getLocalPlayerId();
    const lobbyCode = this.multiplayerManager.getCurrentLobby()?.code;
    let pendingSnapshot = initialSnapshot;
    this.multiplayerManager.on('state_snapshot', (snapshot: AuthoritativeStateSnapshot) => {
      if (snapshot.playerId === playerId && snapshot.lobbyCode === lobbyCode &&
          (!pendingSnapshot || snapshot.tick >= pendingSnapshot.tick)) {
        pendingSnapshot = snapshot;
      }
    });

    const [map, textureTier] = await Promise.all([
      generateMapAsync(mapSeed, mapSize, mapSelection?.biome, mapSelection?.urbanCity),
      this.prepareLiveBattleTextureTier(),
    ]);
    await this.prepareBattlefield(map, textureTier, deck, gameTeam, 'multiplayer');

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
        this.unitManager.playDestruction(data.unitId, data);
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

    await this.startMultiplayerBattle(match.mapSeed, match.mapSize, player.deck, player.team, snapshot, match);
  }

  private async prepareBattleTextureTier(): Promise<TextureTier> {
    const preferredTier = await getPreferredTextureTier();
    const { state, notice } = await prepareMatchTextures(preferredTier, this.textureWarmupService);
    if (notice) showNotification(notice, 5000);
    return state.tier;
  }

  private async prepareLiveBattleTextureTier(): Promise<TextureTier> {
    const summary = await readBrowserTextureStorageSummary(loadTextureQualitySelection());
    const { tier, notice } = prepareLiveMatchTextures(summary, this.textureWarmupService);
    if (notice) showNotification(notice, 5000);
    return tier;
  }

  private configureCameraForMap(map: GameMap): boolean {
    const countryside = map.countryside !== undefined;
    const terrainRelative = isWideMap(map.size) || countryside || map.urban?.cityId !== undefined;
    const terrain = terrainRelative ? (x: number, z: number) => getTerrainElevation(map, x, z) : undefined;
    this.cameraController.setBounds(map.width, map.height, terrain, countryside);
    return terrainRelative;
  }

  applyAuthoritativeMatchState(snapshot: AuthoritativeStateSnapshot): void {
    if (snapshot.result) {
      const { winner, score, duration, reason } = snapshot.result;
      const result = winner === null ? null : winner === snapshot.team ? 'player' : 'enemy';
      this.onVictory(result, score, duration, reason);
      return;
    }

    this.uiManager.updateBattleClock(snapshot.publicState.battleSecondsRemaining, snapshot.publicState.overtime);
    if (snapshot.pausedForReconnect !== undefined) this.setReconnectPaused(snapshot.pausedForReconnect);
    if (snapshot.deploymentReady !== undefined && this._phase === GamePhase.Setup) {
      this.uiManager.setWaitingForDeployment(snapshot.deploymentReady);
    }
  }

  private deployCPUs(team: 'player' | 'enemy', slots: PlayerSlot[]): void {
    const zones = this.currentMap?.deploymentZones.filter(zone => zone.team === team);
    if (!zones?.length) return;
    const cpus = slots.filter(slot => slot.type === 'CPU');
    if (!cpus.length && team === 'enemy') cpus.push({type:'CPU', difficulty:'Medium'});

    // Reserve the first allied zone for the human, or just its first slot on single-zone maps.
    const allied = team === 'player';
    const sharedZone = allied && zones.length === 1;
    const available = allied && !sharedZone ? zones.slice(1) : zones;
    cpus.forEach((cpu, index) => {
      const zoneIndex = index % available.length;
      const slot = Math.floor(index / available.length) + Number(sharedZone);
      const total = Math.ceil((cpus.length - zoneIndex) / available.length) + Number(sharedZone);
      const owner = (allied ? 'ally' : 'enemy') + (index + 1);
      this.deployAIUnits(
        this.getAIDeck(cpu.deckId), deploymentBudget[cpu.difficulty], available[zoneIndex]!,
        team, owner, slot, total, cpu.difficulty,
      );
    });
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
    const randomDeck = STARTER_DECKS[Math.floor(this.deploymentRng.next() * STARTER_DECKS.length)];
    if (!randomDeck) {
      throw new Error('No starter decks available');
    }
    return randomDeck;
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
    totalSlots: number,
    difficulty: PlayerSlot['difficulty'] = 'Medium',
  ): void {
    const { commander, units } = planDeployment({
      map: this.currentMap, deck, budget, zone, team, ownerId, slotIndex, totalSlots, difficulty, getUnitById,
      rng: this.deploymentRng,
    });
    this.commanders.set(ownerId, commander);
    for (const { unitType, x, z, cardIndex } of units) {
      this.unitManager.spawnUnit({
        position: new THREE.Vector3(x, this.getElevationAt(x, z), z),
        team, ownerId, unitType, cardIndex,
        transportId: deck.units[cardIndex]?.transportId,
      });
    }
  }

  startBattle(): void {
    if (this._phase !== GamePhase.Setup) return;

    // Hide deployment UI
    this.deploymentManager.cancelPlacement();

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

    if (!this.currentMap || !this.lastDeck) throw new Error('Skirmish is missing deployment data');
    // Each preview is one order. The worker creates the passenger and carrier
    // together and keeps the preview ID on the vehicle for pre-orders.
    const units = this.unitManager.getAllUnits().map(({id, ownerId, team, unitType, passengerTypes, position, returnFireOnly, cardIndex}) =>
      ({id, ownerId, team, unitType: passengerTypes?.[0] ?? unitType, x:position.x, z:position.z, returnFireOnly, ...(cardIndex === undefined ? {} : {cardIndex})}));
    const remaining: Record<string, number> = {};
    const byCard = this.deploymentManager.remainingByCard;
    this.lastDeck.units.forEach((card, i) => {
      remaining[card.unitId] = (remaining[card.unitId] ?? 0) + byCard[i]!;
      this.unitsDeployed += (card.quantity - byCard[i]!) * (card.transportId ? 2 : 1);
    });
    const credits = this.deploymentManager.getCredits();
    this.trackCreditsSpent(GAME_CONSTANTS.STARTING_CREDITS - credits);
    const setup: SkirmishSetup = { map:this.currentMap, units,
      players:[{id:'player', team:'player', credits, remaining, deck:this.lastDeck}, ...this.commanders.values()] };
    const battle = new LocalBattle(setup, frame => this.presentLocalFrame(frame), error => {
      console.error('[Battle] Simulation stopped', error);
      this.returnToMainMenu();
      showNotification('The local simulation stopped. Please restart the match.', 6000);
    });
    this.localBattle = battle;
    this.multiplayerBattleSync.enableLocalAuthority(command => {
      this.replay.order(this.multiplayerBattleSync.getServerTick());
      battle.submit(command);
    });
    this.deploymentManager.applyAuthoritativeInventory(credits, remaining, byCard);
    this.setPhase(GamePhase.Battle);
    this.executePreOrders();
  }

  private presentLocalFrame({ snapshot, events }: BattleFrame): void {
    if (!this.localBattle || this._phase !== GamePhase.Battle) return;
    this.replay.record(snapshot);
    let purchases = 0;
    for (const event of events) {
      if (event.type === 'loss') {
        if (event.ownerId === 'player') this.incrementUnitsLost();
        this.unitManager.playDestruction(event.id, event);
      } else if (event.type === 'purchase') {
        purchases += event.cost;
      } else if (event.type === 'arrival') {
        const arrival = snapshot.visibleUnits.find(unit => unit.id === event.id);
        this.unitsDeployed += 1 + (arrival?.passengerCount ?? 0);
        showNotification('Reinforcement arrived', 1500);
      } else if (event.type === 'impact') {
        const source = this.unitManager.getUnitById(event.sourceId);
        const point = new THREE.Vector3(event.x, event.y, event.z);
        if (source && event.destroyed) {
          if (source.ownerId === 'player') {
            this.unitManager.recordLocalKill(source);
            this.incrementUnitsDestroyed();
          }
        }
        if (event.damage > 0 && !this.cameraController.isTacticalView) {
          this.damageNumberManager.createDamageNumber(point, event.damage);
          if (!event.destroyed) this.visualEffectsManager.spawnCollisionEffect(point, true, 0.5);
        }
      } else if (event.type === 'rejected') {
        showNotification('Order unavailable. Check the destination and selected units.');
      } else if (event.type === 'plan' && this.lastPlan !== event.objective) {
        this.lastPlan = event.objective;
        showNotification('Ally moving to ' + event.objective);
      }
    }
    if (snapshot.reinforcement) {
      const change = snapshot.reinforcement.credits - this.deploymentManager.getCredits();
      this.trackCreditsEarned(Math.max(0, change + purchases));
      this.trackCreditsSpent(purchases);
    }
    this.multiplayerBattleSync.applyStateSnapshot(snapshot);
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
  queuePreOrder(unitId: string, type: string, target: THREE.Vector3, targetId?: string): void {
    if (this._phase !== GamePhase.Setup) return; // Only allow during setup

    // Get unit position for path visualization
    const unit = this.unitManager.getUnitById(unitId);
    if (!unit) return;

    if (!this.preOrders.has(unitId)) {
      this.preOrders.set(unitId, []);
    }

    const orders = this.preOrders.get(unitId)!;
    orders.push({ type, target, ...(targetId !== undefined && { targetId }) });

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
    for (const [id, orders] of this.preOrders) {
      if (this.unitManager.getUnitById(id)?.ownerId !== 'player') continue;
      orders.forEach(({type, target, targetId}, index) => {
        if (type === 'mount' && targetId) {
          this.multiplayerBattleSync.sendMountCommand([id], targetId);
          return;
        }
        if (type === 'garrison' && targetId) {
          this.multiplayerBattleSync.sendBuildingCommand(CommandType.Garrison, [id], targetId);
          return;
        }
        if (type === 'attack' && targetId) {
          this.multiplayerBattleSync.sendAttackCommand([id], targetId, index > 0);
          return;
        }
        const command = type === 'fast' ? CommandType.FastMove : type === 'reverse' ? CommandType.Reverse :
          type === 'attackMove' ? CommandType.AttackMove : CommandType.Move;
        this.multiplayerBattleSync.sendMoveCommand([id],target.x,target.z,index > 0,command);
      });
    }
    this.clearPreOrders();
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
    if (this.lastDeck) recordDeckResult(this.lastDeck.id, winner);

    const isOnline = this.multiplayerBattleSync.isActive();
    this.localBattle?.dispose();
    this.localBattle = undefined;
    const lastTick = this.multiplayerBattleSync.getLatestStateSnapshot()?.tick;
    const simulatedSeconds = lastTick === undefined ? undefined : Math.max(0, lastTick - 1) / 60;
    const gameTime = duration ?? simulatedSeconds ?? (this.gameStartTime ? (performance.now() - this.gameStartTime) / 1000 : 0);

    this.setReconnectPaused(false);
    if (this._isPaused) this.setPauseState(false);
    this.setPhase(GamePhase.Victory);
    if (this.screenManager.getCurrentScreen() === ScreenType.Settings) {
      this.screenManager.switchTo(ScreenType.Battle);
    }

    const minutes = Math.floor(gameTime / 60);
    const seconds = Math.floor(gameTime % 60);
    const timeString = `${minutes.toString().padStart(2, '0')}:${seconds.toString().padStart(2, '0')}`;

    this.uiManager.showVictoryScreen({
      winner,
      blueScore: scores.player,
      redScore: scores.enemy,
      timeString,
      canPlayAgain: !isOnline,
      ...(reason ? { reason } : {}),
      ...(isOnline ? {} : { details: this.getSkirmishVictoryStats() }),
    });

    if (!isOnline && this.currentMap) this.replay.show(this.currentMap);
  }

  private getSkirmishVictoryStats(): VictoryScreenStats {
    const killStats = this.unitManager.getKillStats();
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
    return getTravelElevation(this.currentMap, x, z);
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
  getUnitsAtScreen(screenX: number, screenY: number, purpose: 'selection' | 'order' = 'order'): THREE.Object3D[] {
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
    const hits = raycaster.intersectObjects(unitMeshes, true).map(i => i.object);
    // A displaced shield can select its unit, but must never redirect a ground order.
    if (!hits.length && purpose === 'selection') {
      const marker = this.tacticalIconRenderer?.pickAt(screenX, screenY);
      if (marker) hits.push(marker);
    }
    return hits;
  }

  /**
   * Return to main menu
   */
  returnToMainMenu(): void {
    if (this.multiplayerBattleSync.isActive()) {
      this.multiplayerManager.leaveLobby();
    }
    this.multiplayerBattleSync.disableMultiplayer();
    this.clearBattle();
    this.setPhase(GamePhase.MainMenu);
    this.screenManager.switchTo(ScreenType.MainMenu);
  }

  private clearBattle(): void {
    this.replay.clear();
    this.localBattle?.dispose();
    this.localBattle = undefined;
    this.setReconnectPaused(false);
    this.setPauseState(false);
    this.deploymentManager.dispose();
    this.deploymentManager.hideBattleUnitBar();
    this.clearPreOrders();
    this.pathRenderer?.clearAll();
    this.damageNumberManager.clear();
    this.visualEffectsManager.clear();
    this.smokeManager.clear();
    this.buildingManager.clear();
    this.unitManager.destroyAllUnits();
    this.instancedUnitRenderer?.dispose();
    this.batchedUIRenderer?.clear();

    this.clientVisualLifecycle.dispose();
    Game.showTraversability = false;

    this.currentMap = null;
    this.renderer.setPixelRatio(1);
    this.camera.near = 0.1;
    this.camera.updateProjectionMatrix();
    this.groundPlane.visible = true;

    this.uiManager.hideVictoryScreen();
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
        this.uiManager.hidePauseMenu();
        this.screenManager.switchTo(ScreenType.Settings);
      },
      onSurrender: async () => {
        if (this.multiplayerBattleSync.isActive()) {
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
        if (this.multiplayerBattleSync.isActive()) {
          await this.confirmOnlineForfeit('Leave this match and take a defeat?');
          return;
        }
        const confirmed = await showConfirmDialog('Are you sure you want to quit to main menu?');
        if (confirmed) {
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
      showFpsOverlay: false,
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
        this._fpsLastTime = performance.now();
        this._fpsFrameCount = 0;
        this.frameTimings = enabled ? new FrameTimings() : undefined;
        this.uiManager.setFpsOverlayVisible(enabled);
      },
    });
    this.uiManager.setDebugPanelVisible(this.debugPanelVisible);
  }

  private buildPauseMenuState(): PauseMenuState {
    if (this.multiplayerBattleSync.isActive()) {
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
    this.setPauseState(waiting || this.screenManager.getCurrentScreen() === ScreenType.Settings);
  }

  private setPauseState(paused: boolean): void {
    this._isPaused = paused;
    this.localBattle?.setPaused(paused);

    if (paused && this.screenManager.getCurrentScreen() !== ScreenType.Settings) {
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
          await this.startSkirmish(
            this.lastDeck, this.lastMapSize, this.lastMapSeed, this.lastTeam1, this.lastTeam2,
            this.lastBiome, undefined, undefined, this.lastUrbanCity,
          );
        }
      },
      onMainMenu: () => {
        this.returnToMainMenu();
      },
    });
  }

  /**
   * Setup start battle button
   */
  private setupStartBattleButton(): void {
    this.uiManager.bindStartBattleButton(() => this.requestBattleStart());
  }
}
