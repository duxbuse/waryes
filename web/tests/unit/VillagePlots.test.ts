import * as THREE from 'three';
import { expect, it } from 'vitest';
import type { Building, GameMap } from '../../src/data/types';
import { renderVillagePlots } from '../../src/game/map/countryside/villagePlots';
import type { Countryside, SurfaceResources } from '../../src/game/map/countryside/types';

const home = (x: number, z: number): Building => ({
  x, z, width: 8, depth: 10, height: 4, type: 'house', subtype: 'cottage',
  category: 'residential', garrisonCapacity: 4, settlementId: 'village', rotation: 0,
});

function fixture(): { map: GameMap; countryside: Countryside } {
  const buildings = [home(-22, 22), home(22, 22), { ...home(52, -22), settlementId: 'hamlet' }];
  const countryside: Countryside = {
    paddocks: [], fences: [], windbreaks: [],
    farmAccess: { farmsteads: [], gates: [], tracks: [], roadConnections: [] },
    river: [{ z: -80, west: 7, east: 37, stage: 0 }, { z: 80, west: 7, east: 37, stage: 0 }],
  };
  const map: GameMap = {
    seed: 46, width: 160, height: 160, cellSize: 40, size: 'large', biome: 'plains',
    terrain: [], baseElevation: 0, maxElevation: 50, buildings, countryside,
    roads: [{ type: 'highway', width: 12, points: [{ x: -80, z: 0 }, { x: 80, z: 0 }] }],
    settlements: [{
      id: 'village', name: 'Test village', position: { x: 0, z: 0 }, focalPoint: { x: 0, z: 0 },
      size: 'village', layoutType: 'organic', radius: 50, mainAxis: 0, entryPoints: [], streets: [],
      bounds: { minX: -50, maxX: 50, minZ: -50, maxZ: 50 }, buildings: buildings.slice(0, 2),
    }],
    intersections: [], waterBodies: [], bridges: [], captureZones: [], deploymentZones: [],
    resupplyPoints: [], entryPoints: [], terrainFeatures: [],
  };
  return { map, countryside };
}

it('drapes a dry village path from the real street edge to the house frontage', () => {
  const { map, countryside } = fixture();
  const group = new THREE.Group();
  const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
  const groundAt = (x: number, z: number) => x / 7 + z / 6;
  renderVillagePlots(group, map, countryside, groundAt, resources);

  const gardens = group.getObjectByName('countryside-village-gardens') as THREE.Mesh;
  const paths = group.getObjectByName('countryside-village-paths') as THREE.Mesh;
  expect(gardens).toBeInstanceOf(THREE.Mesh);
  expect(paths).toBeInstanceOf(THREE.Mesh);
  expect(resources.materials.has(paths.material as THREE.Material)).toBe(true);
  const positions = paths.geometry.getAttribute('position');
  const xs = [];
  const zs = [];
  for (let i = 0; i < positions.count; i++) {
    const x = positions.getX(i);
    const z = positions.getZ(i);
    const clearance = positions.getY(i) - groundAt(x, z);
    expect(clearance).toBeGreaterThan(0);
    expect(clearance).toBeLessThan(0.22);
    xs.push(x);
    zs.push(z);
  }
  expect(Math.min(...zs)).toBeGreaterThan(5);
  expect(Math.min(...zs)).toBeLessThanOrEqual(6);
  expect(Math.max(...zs)).toBeGreaterThanOrEqual(17);
  expect(Math.max(...xs)).toBeLessThan(-19);
  expect(Math.min(...xs)).toBeGreaterThan(-25);
});
