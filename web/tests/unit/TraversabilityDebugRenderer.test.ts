import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import type { ClientGameContext } from '../../src/core/ClientGameContext';

vi.mock('@recast-navigation/three', async () => {
  const three = await import('three');

  class MockNavMeshHelper extends three.Object3D {
    constructor() {
      super();
    }
  }

  return {
    NavMeshHelper: MockNavMeshHelper,
  };
});

import { TraversabilityDebugRenderer } from '../../src/game/debug/TraversabilityDebugRenderer';

const createContext = (): ClientGameContext =>
  ({
    camera: new THREE.PerspectiveCamera(60, 1, 0.1, 1000),
    currentMap: null,
    phase: 'MainMenu',
    getElevationAt: vi.fn().mockReturnValue(2),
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
  }) as ClientGameContext;

describe('TraversabilityDebugRenderer', () => {
  it('builds the grid overlay from the narrow client game context when no navmesh exists', () => {
    const context = createContext();
    const scene = new THREE.Scene();
    const renderer = new TraversabilityDebugRenderer(context, scene);

    renderer.build();

    expect(context.navMeshManager.getNavMesh).toHaveBeenCalledTimes(1);
    expect(context.pathfindingManager.getNavGridData).toHaveBeenCalledTimes(1);
    expect(context.getElevationAt).toHaveBeenCalledTimes(4);
    expect(scene.children).toHaveLength(1);

    const mesh = scene.children[0] as THREE.Mesh;
    expect(mesh.name).toBe('traversability-debug');
    expect(mesh.geometry.getAttribute('position').count).toBe(4);
    expect(mesh.geometry.getIndex()?.count).toBe(6);
  });

  it('builds the navmesh overlay path when a navmesh is available', () => {
    const context = createContext();
    context.navMeshManager.getNavMesh = vi.fn().mockReturnValue({} as never);
    const scene = new THREE.Scene();
    const renderer = new TraversabilityDebugRenderer(context, scene);

    renderer.build();

    expect(context.navMeshManager.getNavMesh).toHaveBeenCalledTimes(1);
    expect(context.pathfindingManager.getNavGridData).not.toHaveBeenCalled();
    expect(scene.children).toHaveLength(1);

    const helper = scene.children[0] as THREE.Object3D;
    expect(helper.name).toBe('navmesh-debug');
    expect(helper.children).toHaveLength(1);
    expect(helper.children[0]?.name).toBe('navmesh-debug-wire');
  });
});
