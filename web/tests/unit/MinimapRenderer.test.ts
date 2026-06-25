import * as THREE from 'three';
import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { GamePhase } from '@shared/core/GamePhase';
import type { ClientGameContext } from '../../src/core/ClientGameContext';
import { MinimapRenderer } from '../../src/game/ui/MinimapRenderer';
import type { GameMap } from '../../src/data/types';

type TestContext = ClientGameContext & {
  cameraController: {
    setPosition: ReturnType<typeof vi.fn>;
    targetLookAt: THREE.Vector3;
    setBounds: ReturnType<typeof vi.fn>;
    update: ReturnType<typeof vi.fn>;
  };
  selectionManager: {
    getSelectedUnits: ReturnType<typeof vi.fn>;
  };
  unitManager: {
    getAllUnits: ReturnType<typeof vi.fn>;
  };
};

const createMap = (): GameMap =>
  ({
    id: 'minimap-map',
    seed: 1,
    size: 'small',
    biome: 'plains',
    width: 100,
    height: 100,
    cellSize: 10,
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

const createContext = (): TestContext => ({
  camera: new THREE.PerspectiveCamera(60, 2, 0.1, 1000),
  currentMap: null,
  phase: GamePhase.Setup,
  getElevationAt: vi.fn().mockReturnValue(0),
  cameraController: {
    setPosition: vi.fn(),
    targetLookAt: new THREE.Vector3(),
    setBounds: vi.fn(),
    update: vi.fn(),
  },
  selectionManager: {
    getSelectedUnits: vi.fn().mockReturnValue([]),
  },
  unitManager: {
    getAllUnits: vi.fn().mockReturnValue([]),
  },
  fogOfWarManager: {
    initialize: vi.fn(),
    setEnabled: vi.fn(),
    forceImmediateUpdate: vi.fn(),
    isEnabled: vi.fn().mockReturnValue(false),
    isUnitVisible: vi.fn().mockReturnValue(true),
  } as never,
  smokeManager: {
    blocksLOS: vi.fn().mockReturnValue(false),
  } as never,
});

const createCanvasContextStub = () => ({
  fillRect: vi.fn(),
  strokeRect: vi.fn(),
  beginPath: vi.fn(),
  arc: vi.fn(),
  fill: vi.fn(),
  stroke: vi.fn(),
  save: vi.fn(),
  restore: vi.fn(),
  translate: vi.fn(),
  drawImage: vi.fn(),
  closePath: vi.fn(),
  moveTo: vi.fn(),
  lineTo: vi.fn(),
  clearRect: vi.fn(),
  measureText: vi.fn(() => ({ width: 0 })),
  setTransform: vi.fn(),
});

beforeEach(() => {
  document.body.innerHTML = '<canvas id="minimap-canvas" width="200" height="100"></canvas>';
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => createCanvasContextStub() as never);
});

afterEach(() => {
  vi.restoreAllMocks();
  document.body.innerHTML = '';
});

describe('MinimapRenderer', () => {
  it('uses the narrow client game context to move the camera from a minimap click', () => {
    const context = createContext();
    const renderer = new MinimapRenderer(context);

    renderer.setMap(createMap());
    document.getElementById('minimap-canvas')!.dispatchEvent(
      new MouseEvent('click', { bubbles: true, clientX: 100, clientY: 50 }),
    );

    expect(context.cameraController.setPosition).toHaveBeenCalledWith(0, 0);
  });

  it('uses the narrow client game context to issue move orders from a minimap right click', () => {
    const context = createContext();
    const selectedUnit = {
      setMoveCommand: vi.fn(),
    };
    context.selectionManager.getSelectedUnits.mockReturnValue([selectedUnit]);

    const renderer = new MinimapRenderer(context);

    renderer.setMap(createMap());
    document.getElementById('minimap-canvas')!.dispatchEvent(
      new MouseEvent('contextmenu', { bubbles: true, clientX: 100, clientY: 50 }),
    );

    expect(selectedUnit.setMoveCommand).toHaveBeenCalledTimes(1);
    const target = selectedUnit.setMoveCommand.mock.calls[0]?.[0] as THREE.Vector3;
    expect(target.x).toBe(0);
    expect(target.z).toBe(0);
  });
});
