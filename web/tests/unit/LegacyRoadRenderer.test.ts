import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import type { Bridge, GameMap, Road } from '../../src/data/types';
import { MapRenderer } from '../../src/game/map/MapRenderer';
import { flatRenderMap } from './flatRenderMap';

function mapWithRoads(roads: Road[]): GameMap {
  return { ...flatRenderMap('mesa', 5, 120, 4), roads };
}

function positions(renderer: MapRenderer, name: string) {
  const mesh = renderer.getMapGroup().getObjectByName(name) as THREE.Mesh;
  return mesh.geometry.getAttribute('position');
}

function maxHeight(points: THREE.BufferAttribute | THREE.InterleavedBufferAttribute) {
  return Math.max(...Array.from({ length: points.count }, (_, i) => points.getY(i)));
}

describe('Legacy paved road surfaces', () => {
  it('keeps an unsurveyed deck above the shoulder of a sloping bank', () => {
    const map = mapWithRoads([]);
    map.bridges.push({ id: 'span', x: 0, z: 0, angle: 0, width: 12, length: 40 });
    map.terrain[16]![11]!.elevation = 1; // x = -16, z = 4, just inside the left approach
    const renderer = new MapRenderer(new THREE.Scene(), 'mesa');
    try {
      renderer.render(map);
      const group = renderer.getMapGroup();
      group.updateMatrixWorld();
      const ray = new THREE.Raycaster(new THREE.Vector3(-16, 10, 4), new THREE.Vector3(0, -1, 0));
      const deck = ray.intersectObject(group.getObjectByName('merged-bridge-decks')!)[0]!;
      expect(deck.point.y).toBeGreaterThan(1);
    } finally { renderer.dispose(); }
  });

  it.each(['explicit', 'geometric'])('keeps unrelated roads and intersections on the ground under an elevated deck with %s ownership', ownership => {
    const upper: Road = { id: 'upper', width: 10, type: 'highway', points: [-50, -20, 0, 20, 50].map(x => ({ x, z: 0 })) };
    const lower: Road = { id: 'lower', width: 8, type: 'town', points: [-50, -20, 0, 20, 50].map(z => ({ x: 0, z })) };
    const branch: Road = { id: 'branch', width: 8, type: 'town', points: [{ x: -50, z: -5 }, { x: 0, z: -5 }] };
    const map = mapWithRoads([upper, lower, branch]);
    const bridge: Bridge = { id: 'bridge', x: 0, z: 0, angle: 0, width: 12, length: 54, elevation: 18, deckElevations: [18, 18] };
    if (ownership === 'explicit') bridge.roadId = upper.id!;
    map.bridges.push(bridge);
    map.intersections.push({ id: 'branch-crossing', x: 0, z: -5, roadIds: [lower.id!, branch.id!], type: 'T' });

    const renderer = new MapRenderer(new THREE.Scene(), 'mesa');
    try {
      renderer.render(map);
      expect(maxHeight(positions(renderer, 'town-road-mesh'))).toBeLessThan(1);
      const junction = renderer.getMapGroup().getObjectByName('intersections')!.children[0] as THREE.Mesh;
      expect(maxHeight(junction.geometry.getAttribute('position'))).toBeLessThan(1);
      expect(maxHeight(positions(renderer, 'merged-bridge-decks'))).toBeCloseTo(18);
    } finally {
      renderer.dispose();
    }
  });

  it('keeps lane markings disconnected across a water gap without a bridge', () => {
    const road: Road = { id: 'river-road', width: 8, type: 'town', points: [-40, -20, 0, 20, 40].map(x => ({ x, z: 0 })) };
    const map = mapWithRoads([road]);
    map.terrain.forEach(row => row.forEach((cell, col) => { if (col >= 14 && col < 17) cell.type = 'river'; }));
    const renderer = new MapRenderer(new THREE.Scene(), 'mesa');
    try {
      renderer.render(map);
      const marking = renderer.getMapGroup().getObjectByName('merged-centerlines') as THREE.Mesh;
      const points = marking.geometry.getAttribute('position');
      const indices = marking.geometry.getIndex()!;
      expect(indices.count).toBeGreaterThanOrEqual(12);
      for (let i = 0; i < indices.count; i += 3) {
        const xs = [points.getX(indices.getX(i)), points.getX(indices.getX(i + 1)), points.getX(indices.getX(i + 2))];
        expect(Math.min(...xs) < -4 && Math.max(...xs) > 8).toBe(false);
      }

      map.bridges.push({ id: 'river-bridge', roadId: 'river-road', x: 0, z: 0,
        angle: 0, width: 10, length: 44, elevation: 20, deckElevations: [4, 7] });
      renderer.render(map);
      const bridgeMarks = positions(renderer, 'merged-centerlines');
      const middle = Array.from({ length: bridgeMarks.count }, (_, i) => i).find(i => bridgeMarks.getX(i) === 0)!;
      expect(bridgeMarks.getY(middle)).toBeCloseTo(5.6);
    } finally {
      renderer.dispose();
    }
  });
});

it('measures distance to each bank and lake shore for shallow water shading', () => {
  const map = mapWithRoads([]);
  map.waterBodies = [
    { id: 'channel', type: 'river', width: 10, points: [{ x: -50, z: 0 }, { x: 50, z: 0 }] },
    { id: 'pool', type: 'lake', width: 16, points: [{ x: -8, z: 30 }, { x: 0, z: 38 }, { x: 8, z: 30 }, { x: 0, z: 22 }] },
  ];
  const renderer = new MapRenderer(new THREE.Scene(), 'mesa');
  try {
    renderer.render(map);
    const river = renderer.getMapGroup().getObjectByName('river-channel') as THREE.Mesh;
    const lake = renderer.getMapGroup().getObjectByName('lake-pool') as THREE.Mesh;
    const shore = river.geometry.getAttribute('shoreDistance');
    expect(shore.getX(0)).toBe(0);
    expect(shore.getX(2)).toBeCloseTo(5);
    expect(shore.getX(4)).toBe(0);
    const rim = lake.geometry.getAttribute('shoreDistance');
    expect(rim.getX(0)).toBeCloseTo(8);
    expect(rim.getX(1)).toBe(0);
    expect((river.material as THREE.ShaderMaterial).uniforms.showShallows!.value).toBe(true);
  } finally {
    renderer.dispose();
  }
});

it.each([true, false])('clips paint on both sides of a long crossing (declared=%s)', declared => {
  const map = mapWithRoads([
    { id: 'east-west', type: 'town', width: 8, points: [{ x: -50, z: 0 }, { x: 50, z: 0 }] },
    { id: 'north-south', type: 'highway', width: 12, points: [{ x: 0, z: -50 }, { x: 0, z: 50 }] },
  ]);
  if (declared) map.intersections.push({ id: 'x', x: 0, z: 0, roadIds: ['east-west', 'north-south'], type: 'cross' });
  const renderer = new MapRenderer(new THREE.Scene(), 'mesa');
  try {
    renderer.render(map);
    const group = renderer.getMapGroup();
    const paint = group.getObjectByName('merged-centerlines') as THREE.Mesh;
    expect(paint).toBeDefined();
    const geometry = paint.geometry;
    const points = geometry.getAttribute('position');
    const indices = geometry.getIndex()!;
    expect(indices.count).toBeGreaterThanOrEqual(24);
    for (let i = 0; i < indices.count; i += 3) {
      const verts = [0, 1, 2].map(offset => indices.getX(i + offset));
      expect([points.getX.bind(points), points.getZ.bind(points)].some(axis =>
        verts.every(vertex => axis(vertex) > 6) || verts.every(vertex => axis(vertex) < -6))).toBe(true);
    }
    expect(group.getObjectByName('intersections')!.children).toHaveLength(1);
  } finally {
    renderer.dispose();
  }
});

it('keeps an elevated river surface from painting over a shallow bridge deck', () => {
  const map = mapWithRoads([]);
  map.waterBodies = [{ id: 'channel', type: 'river', width: 10, points: [{ x: -50, z: 0 }, { x: 50, z: 0 }] }];
  map.bridges = [{ id: 'crossing', x: 0, z: 0, angle: Math.PI / 2, width: 10, length: 18, elevation: 0.2 }];
  const renderer = new MapRenderer(new THREE.Scene(), 'mesa');
  try {
    renderer.render(map);
    const deck = renderer.getMapGroup().getObjectByName('merged-bridge-decks') as THREE.Mesh<THREE.BufferGeometry, THREE.Material>;
    const water = renderer.getMapGroup().getObjectByName('river-channel') as THREE.Mesh<THREE.BufferGeometry, THREE.Material>;
    expect(deck.material.stencilWrite).toBe(true);
    expect(deck.material.stencilZPass).toBe(THREE.ReplaceStencilOp);
    expect(water.material.stencilFunc).toBe(THREE.NotEqualStencilFunc);
    expect(deck.material.stencilRef).toEqual(water.material.stencilRef);
  } finally {
    renderer.dispose();
  }
});
