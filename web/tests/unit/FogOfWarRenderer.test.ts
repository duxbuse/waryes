import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import type { ClientGameContext } from '../../src/core/ClientGameContext';
import { FogOfWarRenderer } from '../../src/game/rendering/FogOfWarRenderer';

const createContext = (): ClientGameContext =>
  ({
    camera: new THREE.PerspectiveCamera(60, 1, 0.1, 1000),
    currentMap: {
      id: 'fog-map',
      seed: 1,
      size: 'small',
      biome: 'plains',
      width: 32,
      height: 32,
      cellSize: 4,
      terrain: [
        [
          { type: 'field', elevation: 0, cover: 'none' },
          { type: 'field', elevation: 1, cover: 'none' },
        ],
        [
          { type: 'field', elevation: 2, cover: 'none' },
          { type: 'field', elevation: 3, cover: 'none' },
        ],
      ],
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
      maxElevation: 3,
    },
    phase: 'MainMenu',
    rng: { next: vi.fn().mockReturnValue(0.5) },
    getElevationAt: vi.fn().mockReturnValue(0),
    getTerrainAt: vi.fn().mockReturnValue(null),
    getWeaponData: vi.fn(),
    getUnitData: vi.fn(),
    getUnitsInRadius: vi.fn().mockReturnValue([]),
    getAllUnits: vi.fn().mockReturnValue([]),
    destroyUnit: vi.fn(),
    findPath: vi.fn().mockReturnValue(null),
    findNearestReachablePosition: vi.fn().mockReturnValue(null),
    findNearestBuilding: vi.fn().mockReturnValue(null),
    hasBuildingCapacity: vi.fn().mockReturnValue(false),
    tryGarrison: vi.fn().mockReturnValue(false),
    ungarrison: vi.fn().mockReturnValue(null),
    spawnDefensiveStructure: vi.fn().mockReturnValue(null),
    tryMount: vi.fn().mockReturnValue(false),
    unloadAll: vi.fn().mockReturnValue([]),
    isPositionOnNavMesh: vi.fn().mockReturnValue(false),
    isFogOfWarEnabled: vi.fn().mockReturnValue(true),
    isPositionVisible: vi.fn().mockReturnValue(true),
    fogOfWarManager: {
      fogDirty: true,
      fogState: new Uint8Array(256),
      clearFogDirty: vi.fn(),
      initialize: vi.fn(),
      setEnabled: vi.fn(),
      forceImmediateUpdate: vi.fn(),
      isEnabled: vi.fn().mockReturnValue(true),
      isUnitVisible: vi.fn().mockReturnValue(true),
    } as never,
  }) as ClientGameContext;

describe('FogOfWarRenderer', () => {
  it('initializes and updates from a narrow client game context', () => {
    const context = createContext();
    const scene = new THREE.Scene();
    const renderer = new FogOfWarRenderer(context, scene);

    renderer.initialize();
    renderer.update();

    expect(scene.children).toHaveLength(1);
    expect(context.getElevationAt).toHaveBeenCalled();
    expect(context.fogOfWarManager.clearFogDirty).toHaveBeenCalledTimes(1);

    renderer.dispose();

    expect(scene.children).toHaveLength(0);
  });
});
