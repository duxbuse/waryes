import * as THREE from 'three';
import { expect, it, vi } from 'vitest';
import { TacticalZoneLabel } from '../../src/game/rendering/TacticalZoneLabel';

it('keeps the decorative standard out of terrain picking', () => {
  const label = new TacticalZoneLabel({name: 'BRAVO', pointsPerTick: 3});
  const camera = new THREE.PerspectiveCamera();
  camera.position.z = 100;
  camera.updateMatrixWorld();
  const raycaster = new THREE.Raycaster();
  raycaster.setFromCamera(new THREE.Vector2(), camera);
  expect(raycaster.intersectObject(label)).toHaveLength(0);
  label.material.map?.dispose();
  label.material.dispose();
});

it('keeps objective labels readable on zoom and marks a contest without allocating another texture', () => {
  const label = new TacticalZoneLabel({name: 'ALPHA', pointsPerTick: 2, objectiveType: 'supply_cache'});
  const texture = label.material.map!;
  expect(texture.colorSpace).toBe(THREE.SRGBColorSpace);
  expect(label.material.sizeAttenuation).toBe(false);
  expect(label.material.fog).toBe(false);
  const context = (texture.image as HTMLCanvasElement).getContext('2d')!;
  const draw = vi.spyOn(context, 'fillText');
  label.setOwner('player', true);
  expect(draw.mock.calls.map(([text]) => text)).toContain('CONTESTED');
  draw.mockClear();
  label.setOwner('player', false);
  expect(draw.mock.calls.map(([text]) => text)).toEqual(['ALPHA', '+2 pts/4s · +20 once']);
  expect(label.material.map).toBe(texture);
  texture.dispose();
  label.material.dispose();
});
