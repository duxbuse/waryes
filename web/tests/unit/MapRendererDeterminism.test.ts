import * as THREE from 'three';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { MapRenderer } from '../../src/game/map/MapRenderer';
import type { GameMap } from '../../src/data/types';

function createMap(seed: number): GameMap {
  return {
    id: `map-${seed}`,
    seed,
    size: 'small',
    biome: 'cities',
    width: 32,
    height: 32,
    cellSize: 16,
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
    captureZones: [
      {
        id: 'zone-1',
        name: 'Alpha',
        x: 0,
        z: 0,
        width: 8,
        height: 8,
        pointsPerTick: 1,
        owner: 'neutral',
        captureProgress: 0,
        objectiveType: 'city_district',
        visualVariant: 1,
        objectiveX: 0,
        objectiveZ: 0,
      },
    ],
    deploymentZones: [],
    entryPoints: [],
    resupplyPoints: [],
    waterBodies: [],
    bridges: [],
    terrainFeatures: [],
    baseElevation: 0,
    maxElevation: 0,
  } as GameMap;
}

function summarize(object: THREE.Object3D): unknown {
  return {
    name: object.name,
    position: object.position.toArray().map((value) => Number(value.toFixed(4))),
    rotation: object.rotation.toArray().slice(0, 3).map((value) => Number(value.toFixed(4))),
    visible: object.visible,
    children: object.children.map((child) => summarize(child)),
  };
}

function createCanvasContextStub() {
  return {
    createImageData: (width: number, height: number) => ({
      data: new Uint8ClampedArray(width * height * 4),
      width,
      height,
    }),
    putImageData: vi.fn(),
    clearRect: vi.fn(),
    strokeText: vi.fn(),
    fillText: vi.fn(),
    beginPath: vi.fn(),
    moveTo: vi.fn(),
    lineTo: vi.fn(),
    closePath: vi.fn(),
    stroke: vi.fn(),
    fill: vi.fn(),
    measureText: vi.fn(() => ({ width: 0 })),
    setTransform: vi.fn(),
  } as const;
}

beforeAll(() => {
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => createCanvasContextStub() as never);
});

afterAll(() => {
  vi.restoreAllMocks();
});

describe('MapRenderer deterministic decorations', () => {
  it('renders the same city district objective tree for the same map seed', () => {
    const mapA = createMap(12345);
    const mapB = createMap(12345);

    const rendererA = new MapRenderer(new THREE.Scene(), 'cities');
    const rendererB = new MapRenderer(new THREE.Scene(), 'cities');

    rendererA.render(mapA);
    rendererB.render(mapB);

    const objectiveA = rendererA.getMapGroup().getObjectByName('objective-city_district');
    const objectiveB = rendererB.getMapGroup().getObjectByName('objective-city_district');

    expect(objectiveA).toBeTruthy();
    expect(objectiveB).toBeTruthy();
    expect(summarize(objectiveA!)).toEqual(summarize(objectiveB!));

    rendererA.dispose();
    rendererB.dispose();
  });
});
