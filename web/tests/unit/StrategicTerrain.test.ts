import * as THREE from 'three';
import { expect, it, vi } from 'vitest';
import { MapRenderer } from '../../src/game/map/MapRenderer';
import { TacticalZoneLabel } from '../../src/game/rendering/TacticalZoneLabel';
import { tacticalInks } from '../../src/game/rendering/tacticalPalette';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import { flatRenderMap } from './flatRenderMap';

it('keeps the objective separate from the contest area and draws all perimeters over roads, water and trees in one batch', () => {
  const map = flatRenderMap('plains', 8, 100_000, 400);
  map.size = 'xl';
  map.waterBodies.push({ id: 'channel', type: 'river', width: 480, sectionStep: 400,
    points: Array.from({ length: 11 }, (_, i) => ({ x: i * 400 - 2000, z: 0 })) });
  map.terrain[124]![127]!.elevation = map.maxElevation = 120;
  map.captureZones.push(
    { id: 'zone_A', name: 'Ash Ford', x: 0, z: 0, width: 3000, height: 1400, objectiveX: -920, objectiveZ: 500,
      objectiveType: 'radio_tower', pointsPerTick: 3, owner: 'enemy', captureProgress: 100 },
    { id: 'zone_B', name: 'Black Pass', x: 2600, z: 2000, width: 580, height: 1930,
      pointsPerTick: 1, owner: 'neutral', captureProgress: 0 },
  );
  const renderer = new MapRenderer(new THREE.Scene(), map.biome);
  try {
    renderer.render(map);
    const root = renderer.getMapGroup();
    const zone = root.getObjectByName('capture-zone-zone_A')!;
    const label = zone.children.find(c => c instanceof TacticalZoneLabel)!;
    expect([label.position.x, label.position.z]).toEqual([-920, 500]);
    const paint = vi.spyOn((label.material.map!.image as HTMLCanvasElement).getContext('2d')!, 'fillText');
    label.setCompact(true);
    label.setCompact(false);
    expect(paint.mock.calls.map(([text]) => text)).toEqual(['A +3', 'ASH FORD', '+3 VP/4s']);
    expect(renderer.getZoneFillState('zone_A')?.capturedBy).toBe('enemy');
    const overlay = root.getObjectByName('capture-areas') as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
    const pos = overlay.geometry.getAttribute('position');
    const area = overlay.geometry.getAttribute('area');
    expect(pos.count).toBeLessThan(1200);
    const bounds = map.captureZones.map(() => new THREE.Box2());
    for (let i = 0; i < pos.count; i++) {
      const slot = area.getZ(i);
      const x = pos.getX(i), z = pos.getZ(i);
      bounds[slot]!.expandByPoint(new THREE.Vector2(x, z));
      expect(pos.getY(i)).toBeCloseTo(getTerrainElevation(map, x, z));
    }
    expect(bounds[0]).toEqual(new THREE.Box2(new THREE.Vector2(-1500, -700), new THREE.Vector2(1500, 700)));
    expect(bounds[1]).toEqual(new THREE.Box2(new THREE.Vector2(2310, 1035), new THREE.Vector2(2890, 2965)));
    expect(overlay.material.depthTest).toBe(false);
    expect(overlay.renderOrder).toBeGreaterThan(root.getObjectByName('overview-roads')!.renderOrder);
    expect(overlay.renderOrder).toBeLessThan(label.renderOrder);
    expect(new THREE.Raycaster(new THREE.Vector3(0, 100, 0), new THREE.Vector3(0, -1, 0)).intersectObject(overlay)).toHaveLength(0);
    const uniforms = overlay.material.uniforms;
    const border = () => '#' + new THREE.Color().fromArray(uniforms.captureZoneBorderColors!.value).getHexString(THREE.LinearSRGBColorSpace);
    expect(border()).toEqual(tacticalInks.enemy);
    renderer.updateAuthoritativeCaptureZone('zone_A', 'player', 0.4, true, 'enemy');
    expect(border()).toEqual(tacticalInks.player);
    expect(uniforms.captureZoneContested!.value[0]).toBe(1);
    const camera = new THREE.PerspectiveCamera();
    renderer.prepareFrame(camera, 80_000);
    expect(overlay.visible).toBe(true);
    expect(zone.children.filter(c => c.visible)).toEqual([label]);
    renderer.prepareFrame(camera, 125);
    expect(zone.children.find(c => c.userData.isFlag)!.visible).toBe(true);
  } finally { renderer.dispose(); }
});

it('follows the short dry ramps at each end of a bridge without raising the whole road', () => {
  const map = flatRenderMap('rainforest', 18, 100_000, 400);
  map.size = 'xl';
  map.waterBodies.push({ id: 'river', type: 'river', width: 1200, sectionStep: 400,
    points: [{ x: -200, z: 0 }, { x: 200, z: 0 }] });
  map.roads.push({ id: 'span', type: 'highway', width: 16, points: [{ x: 0, z: -1200 }, { x: 0, z: 1200 }] });
  map.bridges.push({ id: 'bridge', roadId: 'span', width: 22, length: 1296, angle: Math.PI / 2,
    x: 0, z: 0, deckElevations: [3, 3] });
  const renderer = new MapRenderer(new THREE.Scene(), map.biome);
  try {
    renderer.render(map);
    const group = renderer.getMapGroup();
    for (const side of [-1, 1]) {
      const height = (distance: number, name = 'highway-road-mesh') => {
        const ray = new THREE.Raycaster(new THREE.Vector3(0, 10, side * (648 + distance)), new THREE.Vector3(0, -1, 0));
        return ray.intersectObject(group.getObjectByName(name)!)[0]!.point.y;
      };
      expect(height(0)).toBeCloseTo(2.96);
      expect(height(6)).toBeCloseTo(1.95);
      expect(height(12)).toBeCloseTo(0.45);
      expect(height(55)).toBeCloseTo(0.45);
      expect(height(6, 'merged-centerlines')).toBeCloseTo(2.05);
    }
  } finally {
    renderer.dispose();
  }
});

it('keeps movement, asphalt, its paint and structures on the same ridged ground', () => {
  const map = flatRenderMap('plains', 92, 100_000, 400);
  map.size = 'xl';
  map.waterBodies.push({ id: 'north', type: 'river', width: 1500, sectionStep: 400,
    points: [{ x: -400, z: -3000 }, { x: 0, z: -3000 }] });
  map.terrain[125]![126]!.elevation = 120;
  map.terrain[126]![125]!.elevation = 120;
  map.maxElevation = 120;
  map.roads.push({ id: 'climb', type: 'highway', width: 12, points: [{ x: 36, z: 200 }, { x: 356, z: 200 }] });
  map.buildings.push({ id: 'hut', x: 95, z: 120, width: 5, depth: 5, height: 4,
    category: 'residential', type: 'house' } as typeof map.buildings[number]);
  const renderer = new MapRenderer(new THREE.Scene(), map.biome);
  try {
    renderer.render(map);
    expect(getTerrainElevation(map, 200, 200)).toBeCloseTo(120);
    const group = renderer.getMapGroup();
    for (const x of [96, 180, 200, 240, 320]) {
      const ray = new THREE.Raycaster(new THREE.Vector3(x, 250, 200), new THREE.Vector3(0, -1, 0));
      const top = (name: string) => ray.intersectObject(group.getObjectByName(name)!)[0]!.point.y;
      const h = getTerrainElevation(map, x, 200);
      expect(top('highway-road-mesh')).toBeCloseTo(h + 0.45, 2);
      expect(top('merged-centerlines')).toBeCloseTo(h + 0.55, 2);
    }
    const house = group.getObjectByName('buildings')!;
    let base: number | undefined;
    house.traverse(o => { if (o.userData.building === map.buildings[0]) base = o.getWorldPosition(new THREE.Vector3()).y; });
    expect(base).toBeCloseTo(getTerrainElevation(map, 95, 120), 2);
    const yard = group.getObjectByName('settlement-ground') as THREE.Mesh;
    const points = yard.geometry.getAttribute('position');
    for (let i = 0; i < points.count; i++) {
      expect(points.getY(i)).toBeCloseTo(getTerrainElevation(map, points.getX(i), points.getZ(i)) + 0.08, 2);
    }
    const cast = yard.geometry.getAttribute('shadowProfile');
    expect(cast.getZ(0)).toBe(1);
    renderer.showDestroyedBuilding(map.buildings[0]!);
    expect(cast.getZ(0)).toBe(0);
  } finally {
    renderer.dispose();
  }
});

it('shades both sides of a ridge and preserves forest cover in one small texture on the playable mesh', () => {
  const map = flatRenderMap('cities', 42, 100_000, 10_000);
  map.size = 'xl';
  map.urban = { blocks: [] };
  map.maxElevation = 3000;
  for (const row of map.terrain) {
    row[4]!.elevation = 1500;
    row[5]!.elevation = 3000;
    row[6]!.elevation = 1500;
    row[8]!.type = 'forest';
  }
  const renderer = new MapRenderer(new THREE.Scene(), map.biome);
  renderer.render(map);
  const ground = renderer.getMapGroup().getObjectByName('terrain-chunk-0-0') as THREE.Mesh;
  const geometry = ground.geometry;
  const close = ground.material;
  const camera = new THREE.PerspectiveCamera();
  camera.position.y = 85_000;
  renderer.prepareFrame(camera);
  expect(ground.geometry).toBe(geometry);
  expect(ground.material).toBeInstanceOf(THREE.MeshBasicMaterial);
  const relief = (ground.material as THREE.MeshBasicMaterial).map as THREE.DataTexture;
  expect(relief.image).toMatchObject({ width: 10, height: 10 });
  const pixel = (x: number, channel: number) => relief.image.data[4 * (50 + x) + channel]!;
  expect(pixel(5, 0)).toBeGreaterThan(pixel(4, 0));
  expect(pixel(4, 1)).toBeGreaterThan(pixel(6, 1) + 70);
  expect(pixel(8, 2)).toBeGreaterThan(pixel(9, 2) + 100);
  const dispose = vi.spyOn(relief, 'dispose');
  camera.position.y = 30;
  renderer.prepareFrame(camera);
  expect(ground.material).toBe(close);
  renderer.dispose();
  expect(dispose).toHaveBeenCalledOnce();
});

it('renders x-sampled river channels at their surveyed banks with fixed cost per section', () => {
  const map = flatRenderMap('cities', 42, 100_000, 10_000);
  map.size = 'xl';
  map.urban = { blocks: [] };
  const points = [{ x: -50_000, z: 0 }, { x: 0, z: 16_000 }, { x: 50_000, z: -5000 }];
  const river = { id: 'channel', type: 'river' as const, width: 2000, sectionStep: 50_000, points };
  map.waterBodies.push(river);
  map.waterBodies.push({ ...river, id: 'branch', points: points.map(p => ({ ...p, z: p.z + 1000 })) });
  map.bridges.push({ id: 'island', width: 24, length: 2400, angle: Math.PI / 2, x: 0, z: 16_000, deckElevations: [3, 3] });
  const renderer = new MapRenderer(new THREE.Scene(), map.biome);
  try {
    renderer.render(map);
    const water = renderer.getMapGroup().getObjectByName('river-channel') as THREE.Mesh;
    const material = water.material as THREE.ShaderMaterial;
    expect(material.polygonOffset).toBe(false);
    expect(material.uniforms.bankWidth!.value).toBe(18);
    const vertices = water.geometry.getAttribute('position');
    expect(vertices.count).toBe(points.length * 5);
    // The southern edge is inside the second channel, not a visible beach.
    const shore = water.geometry.getAttribute('shoreDistance');
    expect(shore.getX(0)).toBe(1000);
    expect(shore.getX(4)).toBe(0);
    points.forEach(({ x, z }, i) => {
      expect(vertices.getX(i * 5)).toBe(x);
      expect(vertices.getZ(i * 5)).toBe(z + 1000);
      expect(vertices.getZ(i * 5 + 4)).toBe(z - 1000);
    });
    const camera = new THREE.PerspectiveCamera();
    camera.position.y = 87_000;
    renderer.prepareFrame(camera);
    const routes = renderer.getMapGroup().getObjectByName('overview-roads') as THREE.Mesh;
    expect(routes.visible).toBe(true);
    routes.geometry.computeBoundingBox();
    expect(routes.geometry.boundingBox!.min.z).toBe(14_800);
    expect(routes.geometry.boundingBox!.max.z).toBe(17_200);
    expect(routes.renderOrder).toBeGreaterThan(water.renderOrder);
  } finally {
    renderer.dispose();
  }
});
