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
    currentMap: null,
    phase: GamePhase.MainMenu,
    getElevationAt: vi.fn().mockReturnValue(0),
  }) as ClientGameContext;

describe('ClientVisualLifecycle', () => {
  it.each([
    createMap('small'),
    { ...createMap('countryside'), countryside: {} } as GameMap,
    { ...createMap('urban', 'cities'), urban: { blocks: [] } },
  ])('renders $id maps without a client navigation manager', map => {
    const context = createContext();
    const renderer = { render: vi.fn(), getTerrainZoneShader: vi.fn() };
    const lifecycle = new ClientVisualLifecycle(context, new THREE.Scene(), {
      createMapRenderer: () => renderer as never,
      createMinimapRenderer: () => ({ setMap: vi.fn() }) as never,
      createLOSPreviewRenderer: () => ({ setTerrainZoneShader: vi.fn() }) as never,
    });

    lifecycle.loadMap(map);
    expect(renderer.render).toHaveBeenCalledWith(map);
  });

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

    const scene = new THREE.Scene();
    const lifecycle = new ClientVisualLifecycle(context, scene, factories);

    lifecycle.loadMap(mapA);
    context.currentMap = mapA;
    lifecycle.initializeFogOfWar();
    lifecycle.initializeFogOfWar(); // Starting battle resets vision on the same terrain.
    expect(fog.initialize).toHaveBeenCalledTimes(1);
    expect(context.fogOfWarManager.initialize).toHaveBeenCalledTimes(2);
    lifecycle.loadMap(mapB, 'high');
    context.currentMap = mapB;
    lifecycle.initializeFogOfWar();
    expect(fog.dispose).toHaveBeenCalledTimes(1);
    expect(fog.initialize).toHaveBeenCalledTimes(2);

    expect(factories.createMapRenderer).toHaveBeenCalledTimes(2);
    expect(factories.createMapRenderer).toHaveBeenLastCalledWith(scene, mapB.biome, 'high');
    expect(mapRenderers[0]?.render).toHaveBeenCalledWith(mapA);
    expect(mapRenderers[0]?.dispose).toHaveBeenCalledTimes(1);
    expect(mapRenderers[1]?.render).toHaveBeenCalledWith(mapB);
    expect(minimap.setMap).toHaveBeenCalledWith(mapB);
    expect(los.setTerrainZoneShader).toHaveBeenCalledWith({ shader: true });
  });

  it('delegates deployment zone visibility to the active map renderer', () => {
    const context = createContext();
    const map = createMap('map-a');
    const mapRenderer = {
      render: vi.fn(),
      dispose: vi.fn(),
      clear: vi.fn(),
      update: vi.fn(),
      getTerrainZoneShader: vi.fn().mockReturnValue(null),
      setDeploymentZonesVisible: vi.fn(),
    };
    const lifecycle = new ClientVisualLifecycle(context, new THREE.Scene(), {
      createMapRenderer: vi.fn(() => mapRenderer as never),
      createMinimapRenderer: vi.fn(() => ({
        setMap: vi.fn(),
        render: vi.fn(),
        clearMap: vi.fn(),
      } as never)),
      createLOSPreviewRenderer: vi.fn(() => ({
        setTerrainZoneShader: vi.fn(),
        hide: vi.fn(),
      } as never)),
      createFogOfWarRenderer: vi.fn(() => ({
        initialize: vi.fn(),
        dispose: vi.fn(),
        update: vi.fn(),
        setVisible: vi.fn(),
        setCaptureZones: vi.fn(),
        updateCaptureZoneOwner: vi.fn(),
      } as never)),
      createTraversabilityDebugRenderer: vi.fn(() => ({
        build: vi.fn(),
        dispose: vi.fn(),
      } as never)),
    });

    lifecycle.loadMap(map);
    lifecycle.setDeploymentZonesVisible(false);

    expect(mapRenderer.setDeploymentZonesVisible).toHaveBeenCalledWith(false);
  });

  it('disposes the previous map before rendering the next one and tears down the active map before fog and debug overlays', () => {
    const context = createContext();
    const mapA = createMap('map-a');
    const mapB = createMap('map-b', 'forest');
    const order: string[] = [];
    const makeMapRenderer = (label: string) => ({
      render: vi.fn(() => order.push(`${label}.render`)),
      dispose: vi.fn(() => order.push(`${label}.dispose`)),
      clear: vi.fn(() => order.push(`${label}.clear`)),
      update: vi.fn(),
      getTerrainZoneShader: vi.fn().mockReturnValue({ label }),
      setDeploymentZonesVisible: vi.fn(),
    });
    const firstMapRenderer = makeMapRenderer('map-a');
    const secondMapRenderer = makeMapRenderer('map-b');
    const minimap = {
      setMap: vi.fn((map: GameMap) => order.push(`minimap.set:${map.id}`)),
      render: vi.fn(),
      clearMap: vi.fn(() => order.push('minimap.clear')),
    };
    const los = {
      setTerrainZoneShader: vi.fn(() => order.push('los.shader')),
      hide: vi.fn(() => order.push('los.hide')),
    };
    const fog = {
      initialize: vi.fn(() => order.push('fog.initialize')),
      dispose: vi.fn(() => order.push('fog.dispose')),
      update: vi.fn(),
      setVisible: vi.fn(),
      setCaptureZones: vi.fn(),
      updateCaptureZoneOwner: vi.fn(),
    };
    const traversability = {
      build: vi.fn(() => order.push('traversability.build')),
      dispose: vi.fn(() => order.push('traversability.dispose')),
    };
    const lifecycle = new ClientVisualLifecycle(context, new THREE.Scene(), {
      createMapRenderer: vi.fn()
        .mockReturnValueOnce(firstMapRenderer as never)
        .mockReturnValueOnce(secondMapRenderer as never),
      createMinimapRenderer: vi.fn(() => minimap as never),
      createLOSPreviewRenderer: vi.fn(() => los as never),
      createFogOfWarRenderer: vi.fn(() => fog as never),
      createTraversabilityDebugRenderer: vi.fn(() => traversability as never),
    });

    lifecycle.loadMap(mapA);
    lifecycle.loadMap(mapB);
    context.currentMap = mapB;
    lifecycle.initializeFogOfWar();
    lifecycle.setTraversabilityEnabled(true);
    lifecycle.dispose();

    expect(order.indexOf('map-a.dispose')).toBeLessThan(order.indexOf('map-b.render'));
    expect(order.indexOf('map-b.clear')).toBeLessThan(order.indexOf('map-b.dispose'));
    expect(order.indexOf('map-b.dispose')).toBeLessThan(order.indexOf('fog.dispose'));
    expect(order.indexOf('fog.dispose')).toBeLessThan(order.indexOf('traversability.dispose'));
    expect(order).toContain('los.hide');
    expect(order).toContain('minimap.clear');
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
