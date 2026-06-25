import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { GamePhase } from '@shared/core/GamePhase';
import { ClientVisualLifecycle } from '../../src/core/ClientVisualLifecycle';
import type { ClientGameContext } from '../../src/core/ClientGameContext';
import type { GameMap } from '../../src/data/types';

const createMap = (id: string, biome: GameMap['biome'] = 'plains'): GameMap =>
  ({
    id,
    seed: 1,
    size: 'small',
    biome,
    width: 128,
    height: 128,
    cellSize: 4,
    terrain: [[{ type: 'field', elevation: 0, cover: 'none' }]],
    roads: [],
    intersections: [],
    buildings: [],
    settlements: [],
    captureZones: [],
    deploymentZones: [],
    entryPoints: [],
    resupplyPoints: [],
    waterBodies: [],
    bridges: [],
    terrainFeatures: [],
    baseElevation: 0,
    maxElevation: 0,
  }) as GameMap;

const createContext = (): ClientGameContext =>
  ({
    camera: new THREE.PerspectiveCamera(),
    cameraController: {
      setPosition: vi.fn(),
      targetLookAt: new THREE.Vector3(),
      setBounds: vi.fn(),
      update: vi.fn(),
    } as never,
    selectionManager: {
      getSelectedUnits: vi.fn().mockReturnValue([]),
    } as never,
    unitManager: {
      getAllUnits: vi.fn().mockReturnValue([]),
    } as never,
    fogOfWarManager: {
      initialize: vi.fn(),
      setEnabled: vi.fn(),
      forceImmediateUpdate: vi.fn(),
      isEnabled: vi.fn().mockReturnValue(true),
      isUnitVisible: vi.fn().mockReturnValue(true),
    } as never,
    smokeManager: {
      blocksLOS: vi.fn().mockReturnValue(false),
    } as never,
    navMeshManager: {
      generateFromScene: vi.fn(),
      getNavMesh: vi.fn().mockReturnValue(null),
    } as never,
    pathfindingManager: {
      getNavGridData: vi.fn().mockReturnValue({
        navGrid: [[1]],
        gridWidth: 1,
        gridHeight: 1,
        gridSize: 4,
        mapWidth: 4,
        mapHeight: 4,
      }),
    } as never,
    currentMap: null,
    phase: GamePhase.MainMenu,
    getElevationAt: vi.fn().mockReturnValue(0),
  }) as ClientGameContext;

describe('ClientVisualLifecycle', () => {
  it('owns map, minimap, and LOS wiring when a map is loaded', () => {
    const context = createContext();
    const mapA = createMap('map-a');
    const mapB = createMap('map-b', 'forest');
    const mapRenderers: Array<{
      render: ReturnType<typeof vi.fn>;
      dispose: ReturnType<typeof vi.fn>;
      clear: ReturnType<typeof vi.fn>;
      update: ReturnType<typeof vi.fn>;
      getTerrainZoneShader: ReturnType<typeof vi.fn>;
      setDeploymentZonesVisible: ReturnType<typeof vi.fn>;
    }> = [];
    const minimap = {
      setMap: vi.fn(),
      render: vi.fn(),
      clearMap: vi.fn(),
    };
    const los = {
      setTerrainZoneShader: vi.fn(),
      hide: vi.fn(),
    };
    const fog = {
      initialize: vi.fn(),
      dispose: vi.fn(),
      update: vi.fn(),
      setVisible: vi.fn(),
      setCaptureZones: vi.fn(),
      updateCaptureZoneOwner: vi.fn(),
    };
    const traversability = {
      build: vi.fn(),
      dispose: vi.fn(),
    };
    const factories = {
      createMapRenderer: vi.fn(() => {
        const renderer = {
          render: vi.fn(),
          dispose: vi.fn(),
          clear: vi.fn(),
          update: vi.fn(),
          getTerrainZoneShader: vi.fn().mockReturnValue({ shader: true }),
          setDeploymentZonesVisible: vi.fn(),
        };
        mapRenderers.push(renderer);
        return renderer as never;
      }),
      createMinimapRenderer: vi.fn(() => minimap as never),
      createLOSPreviewRenderer: vi.fn(() => los as never),
      createFogOfWarRenderer: vi.fn(() => fog as never),
      createTraversabilityDebugRenderer: vi.fn(() => traversability as never),
    };

    const lifecycle = new ClientVisualLifecycle(context, new THREE.Scene(), factories);

    lifecycle.loadMap(mapA);
    lifecycle.loadMap(mapB);

    expect(factories.createMapRenderer).toHaveBeenCalledTimes(2);
    expect(mapRenderers[0]?.render).toHaveBeenCalledWith(mapA);
    expect(mapRenderers[0]?.dispose).toHaveBeenCalledTimes(1);
    expect(mapRenderers[1]?.render).toHaveBeenCalledWith(mapB);
    expect(minimap.setMap).toHaveBeenCalledWith(mapB);
    expect(los.setTerrainZoneShader).toHaveBeenCalledWith({ shader: true });
    expect(context.navMeshManager.generateFromScene).toHaveBeenCalledTimes(2);
  });

  it('owns fog and debug overlay teardown through explicit lifecycle methods', () => {
    const context = createContext();
    context.currentMap = createMap('fog-map');
    const fog = {
      initialize: vi.fn(),
      dispose: vi.fn(),
      update: vi.fn(),
      setVisible: vi.fn(),
      setCaptureZones: vi.fn(),
      updateCaptureZoneOwner: vi.fn(),
    };
    const traversability = {
      build: vi.fn(),
      dispose: vi.fn(),
    };
    const minimap = {
      setMap: vi.fn(),
      render: vi.fn(),
      clearMap: vi.fn(),
    };
    const los = {
      setTerrainZoneShader: vi.fn(),
      hide: vi.fn(),
    };
    const lifecycle = new ClientVisualLifecycle(context, new THREE.Scene(), {
      createMinimapRenderer: vi.fn(() => minimap as never),
      createLOSPreviewRenderer: vi.fn(() => los as never),
      createFogOfWarRenderer: vi.fn(() => fog as never),
      createTraversabilityDebugRenderer: vi.fn(() => traversability as never),
    });

    lifecycle.setFogOfWarEnabled(true);
    lifecycle.setFogOfWarEnabled(false);
    lifecycle.setTraversabilityEnabled(true);
    lifecycle.setTraversabilityEnabled(false);
    lifecycle.dispose();

    expect(context.fogOfWarManager.setEnabled).toHaveBeenCalledWith(true);
    expect(context.fogOfWarManager.setEnabled).toHaveBeenCalledWith(false);
    expect(fog.initialize).toHaveBeenCalled();
    expect(fog.dispose).toHaveBeenCalled();
    expect(traversability.build).toHaveBeenCalled();
    expect(traversability.dispose).toHaveBeenCalled();
  });
});
