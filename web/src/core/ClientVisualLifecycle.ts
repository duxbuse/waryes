import * as THREE from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import type { GameMap } from '../data/types';
import type { ClientGameContext } from './ClientGameContext';
import { MapRenderer } from '../game/map/MapRenderer';
import { MinimapRenderer } from '../game/ui/MinimapRenderer';
import { LOSPreviewRenderer } from '../game/map/LOSPreviewRenderer';
import { FogOfWarRenderer } from '../game/rendering/FogOfWarRenderer';
import { TraversabilityDebugRenderer } from '../game/debug/TraversabilityDebugRenderer';
import { TEXTURE_MANIFEST, type TextureTier } from '../game/textures/textureManifest';

export interface ClientVisualLifecycleFactories {
  createMapRenderer(scene: THREE.Scene, biome: GameMap['biome'], textureTier: TextureTier): MapRenderer;
  createMinimapRenderer(game: ClientGameContext): MinimapRenderer;
  createLOSPreviewRenderer(game: ClientGameContext): LOSPreviewRenderer;
  createFogOfWarRenderer(game: ClientGameContext, scene: THREE.Scene): FogOfWarRenderer;
  createTraversabilityDebugRenderer(game: ClientGameContext, scene: THREE.Scene): TraversabilityDebugRenderer;
}

const defaultFactories: ClientVisualLifecycleFactories = {
  createMapRenderer: (scene, biome, textureTier) => new MapRenderer(scene, biome, TEXTURE_MANIFEST, textureTier),
  createMinimapRenderer: (game) => new MinimapRenderer(game),
  createLOSPreviewRenderer: (game) => new LOSPreviewRenderer(game),
  createFogOfWarRenderer: (game, scene) => new FogOfWarRenderer(game, scene),
  createTraversabilityDebugRenderer: (game, scene) => new TraversabilityDebugRenderer(game, scene),
};

export class ClientVisualLifecycle {
  private readonly factories: ClientVisualLifecycleFactories;
  private mapRenderer: MapRenderer | null = null;
  private minimapRenderer: MinimapRenderer | null = null;
  private losPreviewRenderer: LOSPreviewRenderer | null = null;
  private fogOfWarRenderer: FogOfWarRenderer | null = null;
  private traversabilityRenderer: TraversabilityDebugRenderer | null = null;
  private minimapRenderCounter = 0;

  constructor(
    private readonly game: ClientGameContext,
    private readonly scene: THREE.Scene,
    factories: Partial<ClientVisualLifecycleFactories> = {},
  ) {
    this.factories = { ...defaultFactories, ...factories };
    this.minimapRenderer = this.factories.createMinimapRenderer(game);
    this.losPreviewRenderer = this.factories.createLOSPreviewRenderer(game);
  }

  get map(): MapRenderer | null {
    return this.mapRenderer;
  }

  get minimap(): MinimapRenderer | null {
    return this.minimapRenderer;
  }

  get losPreview(): LOSPreviewRenderer | null {
    return this.losPreviewRenderer;
  }

  get fogOfWar(): FogOfWarRenderer | null {
    return this.fogOfWarRenderer;
  }

  get traversability(): TraversabilityDebugRenderer | null {
    return this.traversabilityRenderer;
  }

  loadMap(map: GameMap, textureTier: TextureTier = 'low'): void {
    this.mapRenderer?.dispose();
    this.disposeFogOfWarRenderer();

    this.mapRenderer = this.factories.createMapRenderer(this.scene, map.biome, textureTier);
    this.mapRenderer.render(map);

    this.losPreviewRenderer?.setTerrainZoneShader(this.mapRenderer.getTerrainZoneShader());
    this.minimapRenderer?.setMap(map);
    this.traversabilityRenderer?.build();
  }

  clearMap(): void {
    this.mapRenderer?.clear();
    this.mapRenderer?.dispose();
    this.mapRenderer = null;
    this.disposeFogOfWarRenderer();
    this.losPreviewRenderer?.hide();
    this.minimapRenderer?.clearMap();
    this.minimapRenderCounter = 0;
  }

  setDeploymentZonesVisible(visible: boolean): void {
    this.mapRenderer?.setDeploymentZonesVisible(visible);
  }

  initializeFogOfWar(): void {
    this.game.fogOfWarManager.initialize();
    this.ensureFogOfWarRenderer();
    this.game.fogOfWarManager.forceImmediateUpdate();
  }

  setFogOfWarEnabled(enabled: boolean): void {
    this.game.fogOfWarManager.setEnabled(enabled);

    if (!enabled) {
      this.disposeFogOfWarRenderer();
      return;
    }

    if (!this.game.currentMap) {
      return;
    }

    this.ensureFogOfWarRenderer();
    this.game.fogOfWarManager.forceImmediateUpdate();
  }

  setTraversabilityEnabled(enabled: boolean): void {
    if (enabled) {
      if (!this.traversabilityRenderer) {
        this.traversabilityRenderer = this.factories.createTraversabilityDebugRenderer(this.game, this.scene);
      }
      this.traversabilityRenderer.build();
      return;
    }

    this.traversabilityRenderer?.dispose();
    this.traversabilityRenderer = null;
  }

  update(dt: number, phase: GamePhase, isPaused: boolean): void {
    if (!isPaused && (phase === GamePhase.Setup || phase === GamePhase.Battle)) {
      this.mapRenderer?.update(dt);
      this.fogOfWarRenderer?.update(dt);
    }
  }

  render(phase: GamePhase): void {
    this.minimapRenderCounter++;
    if (this.minimapRenderCounter < 3) {
      return;
    }

    this.minimapRenderCounter = 0;
    if (phase === GamePhase.Setup || phase === GamePhase.Battle) {
      this.minimapRenderer?.render();
    }
  }

  dispose(): void {
    this.clearMap();
    this.traversabilityRenderer?.dispose();
    this.traversabilityRenderer = null;
  }

  private ensureFogOfWarRenderer(): void {
    // Setup and battle share the same terrain height texture and landscape.
    if (!this.fogOfWarRenderer) {
      this.fogOfWarRenderer = this.factories.createFogOfWarRenderer(this.game, this.scene);
      this.fogOfWarRenderer.initialize();
    }
  }

  private disposeFogOfWarRenderer(): void {
    this.fogOfWarRenderer?.dispose();
    this.fogOfWarRenderer = null;
  }
}
