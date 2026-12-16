import * as THREE from 'three';
import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { GamePhase } from '@shared/core/GamePhase';
import type { ClientGameContext } from '../../src/core/ClientGameContext';
import { MinimapRenderer } from '../../src/game/ui/MinimapRenderer';
import { drawSkirmishMap } from '../../src/screens/drawSkirmishMap';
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
    issueMoveCommand: ReturnType<typeof vi.fn>;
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
    issueMoveCommand: vi.fn(),
    getAllUnits: vi.fn().mockReturnValue([]),
  },
  fogOfWarManager: {
    initialize: vi.fn(),
    setEnabled: vi.fn(),
    forceImmediateUpdate: vi.fn(),
    isEnabled: vi.fn().mockReturnValue(false),
    isUnitVisible: vi.fn().mockReturnValue(true),
  },
  smokeManager: {
    blocksLOS: vi.fn().mockReturnValue(false),
  },
} as unknown as TestContext);

const createCanvasContextStub = () => ({
  canvas: { width: 840, height: 840 },
  createImageData: vi.fn((width: number, height: number) => ({ data: new Uint8ClampedArray(width * height * 4), width, height })),
  putImageData: vi.fn(),
  fillText: vi.fn(),
  strokeText: vi.fn(),
  rotate: vi.fn(),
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
  it('keeps settlement names clear of objective labels and projects section widths along Z', () => {
    const ctx = createCanvasContextStub();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => ctx as never);
    const map = { ...createMap(), size: 'xl', width: 100000, height: 100000, cellSize: 100000,
      waterBodies: [{ type: 'river', width: 12500, sectionStep: 25000, points: [{ x: -25000, z: -25000 }, { x: 0, z: 0 }] }],
      captureZones: [{ id: 'zone_A', x: 0, z: 0, width: 100, height: 100, pointsPerTick: 2 }],
      settlements: [
        { name: 'Lowton', size: 'town', position: { x: 25000, z: -10000 } },
        { name: 'Hidden', size: 'town', position: { x: 0, z: 0 } },
      ],
    } as unknown as GameMap;
    drawSkirmishMap(ctx as unknown as CanvasRenderingContext2D, map);
    expect(ctx.fillText.mock.calls.map(([name]) => name)).toEqual(['Lowton', 'A', '2']);
    expect(ctx.lineTo.mock.calls).toContainEqual([420, 372]);
    expect(ctx.lineTo.mock.calls).toContainEqual([420, 468]);
  });

  it('keeps the scored rectangle centred on its terrain and the marker on its flag', () => {
    const ctx = createCanvasContextStub();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => ctx as never);
    const map: GameMap = {
      ...createMap(), size: 'xl', width: 100000, height: 100000, cellSize: 100000,
      captureZones: [{
        id: 'zone_A', name: 'Alpha', x: 0, z: 0, objectiveX: 5000, objectiveZ: -3000,
        width: 20000, height: 12000, owner: 'neutral', captureProgress: 0, pointsPerTick: 3,
      }],
    };
    const renderer = new MinimapRenderer(createContext());
    renderer.setMap(map);
    renderer.render();
    expect(ctx.fillRect.mock.calls).toContainEqual([40, 44, 20, 12]);
    expect(ctx.arc.mock.calls.some(([x, y]) => x === 55 && y === 47)).toBe(true);
  });

  it.each(['preview', 'minimap'])('shades the actual slopes, woods, river and roads once on the wide %s', surface => {
    const ctx = createCanvasContextStub();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => ctx as never);
    const map: GameMap = {
      ...createMap(), size: 'xl', width: 100000, height: 100000, cellSize: 20000,
      terrain: Array.from({ length: 5 }, (_, row) => [0, 5, 10, 5, 0].map(elevation => ({
        elevation, type: row === 0 ? 'forest' : 'field', cover: 'none',
      }))),
      waterBodies: [{ id: 'river', type: 'river', width: 30, points: [{ x: -25000, z: -25000 }, { x: -25000, z: 25000 }] }],
      roads: [{ type: 'highway', width: 12, points: [
        { x: 25000, z: -25000 }, { x: 25000, z: 0 }, { x: 25000, z: 25000 },
      ] }],
    };
    if (surface === 'preview') drawSkirmishMap(ctx as unknown as CanvasRenderingContext2D, map);
    else {
      const renderer = new MinimapRenderer(createContext());
      renderer.setMap(map);
      renderer.render();
      renderer.render();
    }
    expect(ctx.putImageData).toHaveBeenCalledOnce();
    const { data, width } = ctx.putImageData.mock.calls[0]![0] as ImageData;
    const brightness = (x: number, y: number) => data[4 * (y * width + x)]!;
    expect(brightness(1, 2)).toBeGreaterThan(brightness(3, 2));
    expect(brightness(1, 0)).toBeLessThan(brightness(1, 2));
    const [near, far] = surface === 'preview' ? [228, 612] : [25, 75];
    expect(ctx.lineTo.mock.calls).toContainEqual([near, far]);
    expect(ctx.lineTo.mock.calls).toContainEqual([far, far]);
    expect(ctx.lineTo.mock.calls).not.toContainEqual([far, (near+far)/2]);
  });

  it('jumps directly to distant terrain on a large board', () => {
    const context = createContext();
    const renderer = new MinimapRenderer(context);
    renderer.setMap({ ...createMap(), width: 15_000, height: 15_000, size: 'xxl' });
    document.getElementById('minimap-canvas')!.dispatchEvent(
      new MouseEvent('click', { clientX: 140, clientY: 10 }),
    );
    expect(context.cameraController.setPosition).toHaveBeenCalledWith(6000, -6000, true);
  });

  it('ignores clicks in the margins outside the playable map', () => {
    const context = createContext();
    const renderer = new MinimapRenderer(context);
    context.selectionManager.getSelectedUnits.mockReturnValue([{}]);
    renderer.setMap({ ...createMap(), width: 125_000, height: 125_000, size: 'xxl' });
    const canvas = document.getElementById('minimap-canvas')!;
    for (const type of ['click', 'contextmenu']) canvas.dispatchEvent(new MouseEvent(type, { clientX: 180, clientY: 50 }));
    expect(context.cameraController.setPosition).not.toHaveBeenCalled();
    expect(context.unitManager.issueMoveCommand).not.toHaveBeenCalled();
  });

  it('renders adjacent chart cells on whole pixel boundaries without seams', () => {
    const ctx = createCanvasContextStub();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => ctx as never);
    const renderer = new MinimapRenderer(createContext());
    const map = createMap();
    map.width = map.height = 300;
    map.terrain[0]!.push(map.terrain[0]![0]!);
    renderer.setMap(map);
    renderer.render();
    expect(ctx.fillRect.mock.calls).toContainEqual([0,0,3,3]);
    expect(ctx.fillRect.mock.calls).toContainEqual([3,0,4,3]);
  });

  it('keeps clicks and orders accurate when the tactical display scales down to fit a short screen', () => {
    const context = createContext();
    const canvas = document.getElementById('minimap-canvas')!;
    vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue(new DOMRect(12, 8, 100, 50));
    context.selectionManager.getSelectedUnits.mockReturnValue([{ setMoveCommand: vi.fn() }]);
    const renderer = new MinimapRenderer(context);
    renderer.setMap(createMap());
    canvas.dispatchEvent(new MouseEvent('click', { clientX: 62, clientY: 33 }));
    canvas.dispatchEvent(new MouseEvent('contextmenu', { clientX: 62, clientY: 33 }));
    expect(context.cameraController.setPosition).toHaveBeenCalledWith(0, 0);
    expect(context.unitManager.issueMoveCommand).toHaveBeenCalledWith(expect.any(Array), new THREE.Vector3(), false);
  });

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

    expect(context.unitManager.issueMoveCommand).toHaveBeenCalledWith([selectedUnit], expect.any(THREE.Vector3), false);
    const target = context.unitManager.issueMoveCommand.mock.calls[0]?.[1] as THREE.Vector3;
    expect(target.x).toBe(0);
    expect(target.z).toBe(0);
  });
});
