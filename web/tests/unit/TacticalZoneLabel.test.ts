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
  expect(draw.mock.calls.map(([text]) => text)).toEqual(['ALPHA', '+2 VP/4s']);
  draw.mockClear();
  label.setCompact(true);
  label.setCompact(true);
  expect(label.center.y).toBeLessThan(0);
  expect(draw.mock.calls.map(([text]) => text)).toEqual(['A +2']);
  draw.mockClear();
  label.setOwner('enemy', true);
  expect(draw.mock.calls.map(([text]) => text)).toEqual(['A !']);
  label.setCompact(false);
  expect(draw.mock.calls.map(([text]) => text)).toContain('CONTESTED');
  expect(label.material.map).toBe(texture);
  texture.dispose();
  label.material.dispose();
});

it.each([['Museum Court', 'MUC'], ['Mill Court', 'MIC'], ['West Market', 'WEM'], ['West Works', 'WEW']])(
  'distinguishes %s from other city squares in the overview', (name, short) => {
    const label = new TacticalZoneLabel({ name, pointsPerTick: 2 });
    const texture = label.material.map!;
    const draw = vi.spyOn((texture.image as HTMLCanvasElement).getContext('2d')!, 'fillText');
    label.setCompact(true);
    label.setOwner('enemy', true);
    expect(draw.mock.calls.map(([text]) => text)).toEqual([short + ' +2', short + ' !']);
    texture.dispose();
    label.material.dispose();
  },
);

it('keeps the chart letter when zooming away from a named island', () => {
  const site = { id: 'zone_A', name: 'Ash Isle', pointsPerTick: 3 };
  const label = new TacticalZoneLabel(site);
  const texture = label.material.map!;
  const draw = vi.spyOn((texture.image as HTMLCanvasElement).getContext('2d')!, 'fillText');
  label.setCompact(true);
  expect(draw.mock.calls[0]![0]).toBe('A +3');
  texture.dispose();
  label.material.dispose();
});

it('shows the actual payout in full and compact views', () => {
  const label = new TacticalZoneLabel({ name: 'Alpha', pointsPerTick: 6 });
  const texture = label.material.map!;
  const draw = vi.spyOn((texture.image as HTMLCanvasElement).getContext('2d')!, 'fillText');
  label.setCompact(true);
  label.setCompact(false);
  expect(draw.mock.calls.map(([text]) => text)).toEqual(['A +6', 'ALPHA', '+6 VP/4s']);
  texture.dispose();
  label.material.dispose();
});

it('leaves the relay instructions independent of objective payouts', () => {
  const label = new TacticalZoneLabel({ name: 'Relay', pointsPerTick: 0 }, 'HOLD 15s');
  const texture = label.material.map!;
  const draw = vi.spyOn((texture.image as HTMLCanvasElement).getContext('2d')!, 'fillText');
  label.setOwner('player', false);
  expect(draw.mock.calls.map(([text]) => text)).toEqual(['RELAY', 'HOLD 15s']);
  texture.dispose();
  label.material.dispose();
});
