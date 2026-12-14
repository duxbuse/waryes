import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { generateUrbanMap } from '@shared/maps/generation/generateUrbanMap';
import { MapRenderer } from '../../src/game/map/MapRenderer';

describe('large urban map transforms', () => {
  it('reuses city transforms across renders and refreshes them when the scene moves', () => {
    const scene = new THREE.Scene();
    const renderer = new MapRenderer(scene, 'cities');
    const map = generateUrbanMap(46, 'small');
    map.size = 'large';
    map.buildings = map.buildings.slice(0, 1);
    try {
      renderer.render(map);
      const root = renderer.getMapGroup();
      const building = root.getObjectByName('urban-building')!;
      expect(building).toBeDefined();
      const initialX = building.matrixWorld.elements[12]!;
      const update = vi.spyOn(building, 'updateMatrixWorld');

      scene.updateMatrixWorld(true);
      scene.updateMatrixWorld(true);
      expect(update).not.toHaveBeenCalled();

      scene.position.x = 36;
      scene.updateMatrixWorld(true);
      expect(update).toHaveBeenCalledOnce();
      expect(building.matrixWorld.elements[12]).toBeCloseTo(initialX + 36);

      scene.updateMatrixWorld(true);
      expect(update).toHaveBeenCalledOnce();
    } finally {
      renderer.dispose();
    }
  });

  it('updates later children and rubble without traversing static building transforms', () => {
    const scene = new THREE.Scene();
    const renderer = new MapRenderer(scene, 'cities');
    const map = generateUrbanMap(46, 'small');
    map.size = 'large';
    map.buildings = map.buildings.slice(0, 1);
    try {
      renderer.render(map);
      const root = renderer.getMapGroup();
      const building = root.getObjectByName('urban-building')!;
      const update = vi.spyOn(building, 'updateMatrixWorld');
      const later = new THREE.Group();
      const nested = new THREE.Group();
      later.position.x = 4;
      nested.position.x = 5;
      root.add(later);
      building.add(nested);

      scene.updateMatrixWorld(true);
      expect(update).not.toHaveBeenCalled();
      expect(later.matrixWorld.elements[12]).toBeCloseTo(4);
      expect(nested.matrixWorld.elements[12]).toBeCloseTo(nested.position.clone().applyMatrix4(building.matrixWorld).x);

      later.position.x = 7;
      nested.position.x = 9;
      scene.updateMatrixWorld(true);
      expect(later.matrixWorld.elements[12]).toBeCloseTo(7);
      expect(nested.matrixWorld.elements[12]).toBeCloseTo(nested.position.clone().applyMatrix4(building.matrixWorld).x);

      renderer.showDestroyedBuilding(map.buildings[0]!);
      scene.updateMatrixWorld(true);
      const rubble = root.getObjectByName('urban-building-rubble')!;
      expect(rubble).toBeDefined();
      expect(rubble.matrixWorld.elements[12]).toBeCloseTo(rubble.position.x);
      expect(rubble.matrixWorld.elements[14]).toBeCloseTo(rubble.position.z);
      expect(root.getObjectByName('urban-building')).toBeUndefined();
    } finally {
      renderer.dispose();
    }
  });
});
