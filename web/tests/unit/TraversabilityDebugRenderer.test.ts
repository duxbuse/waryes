import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import type { GameMap } from '../../src/data/types';
import { TraversabilityDebugRenderer } from '../../src/game/debug/TraversabilityDebugRenderer';

function createContext() {
  const currentMap = {
    size: 'small', width: 8, height: 4, cellSize: 4,
    terrain: [[{ type: 'field' }, { type: 'water' }]],
    waterBodies: [{ type: 'pond' }], bridges: [], buildings: [], captureZones: [],
  } as GameMap;
  return { currentMap, getElevationAt: vi.fn(() => 2) };
}

describe('TraversabilityDebugRenderer', () => {
  it('shows passable land in green and blocked water in red using the shared terrain grid', () => {
    const context = createContext();
    const scene = new THREE.Scene();
    new TraversabilityDebugRenderer(context, scene).build();

    expect(scene.children).toHaveLength(1);
    const mesh = scene.children[0] as THREE.Mesh;
    expect(mesh.name).toBe('traversability-debug');
    const positions = mesh.geometry.getAttribute('position');
    expect(positions.count).toBe(8);
    expect(positions.getY(0)).toBeCloseTo(2.3);
    expect(mesh.geometry.getIndex()?.count).toBe(12);
    const colors = mesh.geometry.getAttribute('color');
    expect(colors.getY(0)).toBeGreaterThan(colors.getX(0));
    expect(colors.getX(4)).toBeGreaterThan(colors.getY(4));
  });

  it('releases its mesh and material when a map is unloaded', () => {
    const context = createContext();
    const scene = new THREE.Scene();
    const renderer = new TraversabilityDebugRenderer(context, scene);
    renderer.build();
    const mesh = scene.children[0] as THREE.Mesh;
    const geometryDispose = vi.spyOn(mesh.geometry, 'dispose');
    const materialDispose = vi.spyOn(mesh.material as THREE.Material, 'dispose');

    Object.assign(context, { currentMap: null });
    renderer.build();
    renderer.dispose();

    expect(scene.children).toHaveLength(0);
    expect(geometryDispose).toHaveBeenCalledTimes(1);
    expect(materialDispose).toHaveBeenCalledTimes(1);
  });
});
