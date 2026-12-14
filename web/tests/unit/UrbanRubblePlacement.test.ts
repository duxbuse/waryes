import * as THREE from 'three';
import { expect, it } from 'vitest';
import { generateUrbanMap } from '@shared/maps/generation/generateUrbanMap';
import { MapRenderer } from '../../src/game/map/MapRenderer';
import { renderUrbanBuildings } from '../../src/game/map/urban/renderUrbanBuildings';

it('samples the terrain only once for each shared rubble vertex', () => {
  const map = generateUrbanMap(46, 'small');
  const building = map.buildings[0]!;
  map.buildings = [building];
  const parent = new THREE.Group();
  const resources = {
    materials: new Set<THREE.Material>(),
    textures: new Set<THREE.Texture>(),
  };
  const terrainSamples: string[] = [];
  const destroy = renderUrbanBuildings(parent, map, (x, z) => {
    terrainSamples.push(`${x},${z}`);
    return x * 0.01 + z * 0.02;
  }, 'high', resources);

  try {
    terrainSamples.length = 0;
    destroy!(building);
    expect(terrainSamples.length).toBeGreaterThan(0);
    expect(terrainSamples.length).toBe(new Set(terrainSamples).size);
  } finally {
    parent.traverse(object => {
      if (object instanceof THREE.Mesh) object.geometry.dispose();
    });
    resources.materials.forEach(material => material.dispose());
    resources.textures.forEach(texture => texture.dispose());
  }
});

it('spreads overview rubble work across frames and finishes it when zooming in', () => {
  const map = generateUrbanMap(46, 'small');
  map.size = 'large';
  map.buildings = map.buildings.slice(0, 6);
  expect(map.buildings).toHaveLength(6);
  const renderer = new MapRenderer(new THREE.Scene(), 'cities', undefined, 'high');
  const camera = new THREE.PerspectiveCamera();

  const rubbleIndices = () => renderer.getMapGroup().getObjectsByProperty('name', 'urban-building-rubble')
    .reduce((count, object) => count + (object as THREE.Mesh).geometry.drawRange.count, 0);

  try {
    renderer.render(map);
    camera.position.y = 6020;
    renderer.prepareFrame(camera);
    map.buildings.forEach(building => renderer.showDestroyedBuilding(building));
    expect(renderer.getMapGroup().getObjectByName('urban-building')).toBeUndefined();
    expect(rubbleIndices()).toBe(0);
    camera.position.y = 4750;
    renderer.prepareFrame(camera);
    expect(rubbleIndices()).toBe(4 * 228 * 3);
    camera.position.y = 60;
    renderer.prepareFrame(camera);
    expect(rubbleIndices()).toBe(6 * 228 * 3);

    renderer.render(map);
    camera.position.y = 6020;
    renderer.prepareFrame(camera);
    renderer.showDestroyedBuilding(map.buildings[0]!);
    renderer.render(map);
    renderer.prepareFrame(camera);
    expect(rubbleIndices()).toBe(0);
  } finally {
    renderer.dispose();
  }
});
