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
      gridCellSize: 2,
      gridWidth: 16,
      gridHeight: 16,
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
  it('keeps unexplored ground legible on strategic maps without changing visibility data', () => {
    const context = createContext();
    context.currentMap!.size = 'xl';
    const scene = new THREE.Scene();
    const renderer = new FogOfWarRenderer(context, scene);
    renderer.initialize();
    const plane = scene.children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
    expect(plane.material.uniforms.maxFogOpacity!.value).toBeLessThanOrEqual(0.34);
    expect(context.fogOfWarManager.fogState!.every(pixel => pixel === 0)).toBe(true);
    renderer.dispose();
  });

  it('initializes and updates from a narrow client game context', () => {
    const context = createContext();
    const scene = new THREE.Scene();
    const renderer = new FogOfWarRenderer(context, scene);

    renderer.initialize();
    renderer.update();

    expect(scene.children).toHaveLength(1);
    const plane = scene.children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
    expect(plane.material.uniforms.maxFogOpacity!.value).toBeLessThan(0.7);
    expect(context.getElevationAt).toHaveBeenCalled();
    expect(context.fogOfWarManager.clearFogDirty).toHaveBeenCalledTimes(1);

    renderer.dispose();

    expect(scene.children).toHaveLength(0);
  });

  it('uploads one merged region and retains the full fog image for reinitialization', () => {
    const context = createContext();
    const scene = new THREE.Scene();
    const renderer = new FogOfWarRenderer(context, scene);
    const manager = context.fogOfWarManager;
    const fogState = manager.fogState!;
    fogState[2] = 128;
    renderer.initialize();
    renderer.update();

    const plane = scene.children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
    const texture = plane.material.uniforms.fogTexture!.value as THREE.DataTexture;
    const gpuTexture = {};
    const gl = {
      TEXTURE_2D: 3553,
      UNPACK_FLIP_Y_WEBGL: 37440,
      UNPACK_PREMULTIPLY_ALPHA_WEBGL: 37441,
      UNPACK_ALIGNMENT: 3317,
      UNPACK_ROW_LENGTH: 3314,
      RED: 6403,
      UNSIGNED_BYTE: 5121,
      pixelStorei: vi.fn(),
      texSubImage2D: vi.fn(),
    };
    const glRenderer = {
      getContext: () => gl,
      properties: { get: vi.fn(() => ({ __webglTexture: gpuTexture })) },
      state: { bindTexture: vi.fn(), unbindTexture: vi.fn() },
    };
    const draw = () => plane.onBeforeRender(glRenderer as unknown as THREE.WebGLRenderer,
      scene, context.camera, plane.geometry, plane.material, new THREE.Group());

    draw();
    expect(gl.texSubImage2D).not.toHaveBeenCalled();
    texture.onUpdate();
    const initialVersion = texture.version;

    fogState[14 * 16 + 13] = 129;
    Object.assign(manager, { fogDirtyBounds: { minX: 13, minZ: 14, maxX: 14, maxZ: 15 } });
    renderer.update();
    fogState[15 * 16 + 15] = 255;
    Object.assign(manager, { fogDirtyBounds: { minX: 15, minZ: 15, maxX: 16, maxZ: 16 } });
    renderer.update();

    expect(texture.version).toBe(initialVersion);
    draw();
    draw();
    expect(gl.texSubImage2D).toHaveBeenCalledTimes(1);
    expect(gl.texSubImage2D).toHaveBeenCalledWith(
      gl.TEXTURE_2D, 0, 13, 14, 3, 2, gl.RED, gl.UNSIGNED_BYTE, texture.image.data, 14 * 16 + 13,
    );
    expect(glRenderer.state.bindTexture).toHaveBeenCalledWith(gl.TEXTURE_2D, gpuTexture);
    expect(glRenderer.state.unbindTexture).toHaveBeenCalledTimes(1);
    expect(gl.pixelStorei).toHaveBeenCalledWith(gl.UNPACK_ROW_LENGTH, 16);
    expect(gl.pixelStorei).toHaveBeenLastCalledWith(gl.UNPACK_ROW_LENGTH, 0);
    expect(texture.image.data).toEqual(fogState);
    expect(texture.unpackAlignment).toBe(1);

    fogState[2] = 0;
    Object.assign(manager, { fogDirtyBounds: null });
    renderer.update();
    draw();
    expect(gl.texSubImage2D).toHaveBeenCalledTimes(1);
    expect(texture.version).toBe(initialVersion + 1);
    expect(texture.image.data).toEqual(fogState);
  });
});

it('shows the twelfth objective and bounds extra fog slots', () => {
  const scene = new THREE.Scene();
  const renderer = new FogOfWarRenderer(createContext(), scene);
  renderer.initialize();
  try {
    renderer.setCaptureZones(Array.from({ length: 15 }, (_, x) => ({ x, z: 0, width: 10, height: 10 })));
    renderer.updateCaptureZoneOwner(11, true);
    const plane = scene.children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
    expect(plane.material.uniforms.numCaptureZones!.value).toBe(12);
    expect(plane.material.uniforms.captureZoneCaptured!.value[11]).toBe(1);
  } finally {
    renderer.dispose();
  }
});

it('extends the biome past the boundary with opaque, deterministic scenery and releases the texture', () => {
  const scene = new THREE.Scene();
  const renderer = new FogOfWarRenderer(createContext(), scene);
  const backdrop = () => {
    const plane = scene.children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
    return plane.material.uniforms.landscape!.value as THREE.DataTexture;
  };
  renderer.initialize();
  try {
    const texture = backdrop();
    const dispose = vi.spyOn(texture, 'dispose');
    expect(texture.wrapS).toBe(THREE.RepeatWrapping);
    const data = texture.image.data as Uint8Array;
    expect(data.every((v, i) => i % 4 !== 3 || v === 255)).toBe(true);
    expect(new Set(data.filter((_, i) => i % 4 === 0)).size).toBeGreaterThan(5);
    renderer.initialize();
    expect(dispose).toHaveBeenCalledOnce();
    expect((backdrop().image.data as Uint8Array).every((v, i) => data[i] === v)).toBe(true);
  } finally {
    renderer.dispose();
  }
});

it('keeps the fog and landscape edge aligned with the current frame while the camera pans', () => {
  const context = createContext();
  const scene = new THREE.Scene();
  const renderer = new FogOfWarRenderer(context, scene);
  renderer.initialize();
  try {
    context.camera.position.set(-56, 20, 42);
    renderer.update();
    const plane = scene.children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
    const rendered = plane.material.uniforms.inverseViewProjection!.value as THREE.Matrix4;
    context.camera.updateMatrixWorld(true);
    const expected = new THREE.Matrix4().multiplyMatrices(context.camera.projectionMatrix, context.camera.matrixWorldInverse).invert();
    expect(rendered.equals(expected)).toBe(true);
  } finally {
    renderer.dispose();
  }
});
