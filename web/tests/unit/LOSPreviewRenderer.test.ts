import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import type { ClientGameContext } from '../../src/core/ClientGameContext';
import { LOSPreviewRenderer } from '../../src/game/map/LOSPreviewRenderer';

const createContext = (): ClientGameContext =>
  ({
    camera: new THREE.PerspectiveCamera(60, 1, 0.1, 1000),
    currentMap: {
      id: 'los-map',
      seed: 1,
      size: 'small',
      biome: 'plains',
      width: 16,
      height: 16,
      cellSize: 4,
      terrain: [
        [
          { type: 'field', elevation: 0, cover: 'none' },
          { type: 'field', elevation: 0, cover: 'none' },
        ],
        [
          { type: 'field', elevation: 0, cover: 'none' },
          { type: 'field', elevation: 0, cover: 'none' },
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
      maxElevation: 0,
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
      initialize: vi.fn(),
      setEnabled: vi.fn(),
      forceImmediateUpdate: vi.fn(),
      isEnabled: vi.fn().mockReturnValue(true),
      isUnitVisible: vi.fn().mockReturnValue(true),
    } as never,
    smokeManager: {
      blocksLOS: vi.fn().mockReturnValue(false),
    } as never,
  }) as ClientGameContext;

describe('LOSPreviewRenderer', () => {
  it('uses the narrow client game context to render and clear LOS preview state', () => {
    const context = createContext();
    const shader = {
      setLOS: vi.fn(),
      setLOSRings: vi.fn(),
    };
    const renderer = new LOSPreviewRenderer(context);
    renderer.setTerrainZoneShader(shader as never);

    renderer.show(new THREE.Vector3(10, 0, 20), null);
    renderer.hide();

    expect(context.smokeManager.blocksLOS).toHaveBeenCalled();
    expect(shader.setLOS).toHaveBeenCalledWith(true, 10, 20, 60, expect.any(Uint8Array));
    expect(shader.setLOSRings.mock.calls[0]![0].map((ring: {radius: number}) => ring.radius)).toEqual([20, 30, 40, 50, 60]);
    expect(shader.setLOS).toHaveBeenCalledWith(false);
  });
});
