import { describe, expect, it, vi } from 'vitest';
import { TerrainZoneShader } from '../../src/game/map/TerrainZoneShader';
import { ZoneFillRenderer } from '../../src/game/map/ZoneFillRenderer';

describe('capture zone texture updates', () => {
  it('publishes new fill pixels as the zone fills and skips identical frames', () => {
    const shader = new TerrainZoneShader();
    const publish = vi.spyOn(shader, 'updateFillAtlasSlot');
    const fill = new ZoneFillRenderer(shader);
    const zone = 'center';

    fill.initializeZone(zone, 0, 0, 32, 32);
    const atlas = shader['captureAtlas'];
    const offset = (64 * atlas.image.width + 64) * 4;
    const centerPixel = () => Array.from(atlas.image.data.slice(offset, offset + 4));

    expect(centerPixel()).toEqual([60, 60, 60, 80]);
    publish.mockClear();
    fill.applyAuthoritativeCapture(zone, null);
    expect(publish).not.toHaveBeenCalled();

    fill.applyAuthoritativeCapture(zone, null, 0.1, 'player');
    expect(publish).toHaveBeenCalledTimes(1);
    expect(centerPixel()).toEqual([0, 170, 255, 200]);
    expect(fill.getZoneFillState(zone)?.playerPercent).toBeGreaterThan(0);

    fill.applyAuthoritativeCapture(zone, 'player');
    expect(publish).toHaveBeenCalledTimes(2);
    expect(fill.getZoneFillState(zone)?.playerPercent).toBe(1);
    fill.applyAuthoritativeCapture(zone, 'player');
    expect(publish).toHaveBeenCalledTimes(2);

    fill.applyAuthoritativeCapture(zone, 'enemy');
    expect(centerPixel()).toEqual([255, 68, 68, 200]);
    fill.clearZone(zone);
    expect(centerPixel()).toEqual([60, 60, 60, 80]);
    const emptyVersion = atlas.version;
    fill.clearZone(zone);
    expect(atlas.version).toBe(emptyVersion);
  });

  it('marks the atlas dirty when bytes or their slot change', () => {
    const shader = new TerrainZoneShader();
    const atlas = shader['captureAtlas'];
    const pixels = new Uint8Array(128 * 128 * 4);
    pixels[0] = 1;
    pixels[pixels.length - 1] = 2;

    const initialVersion = atlas.version;
    shader.updateFillAtlasSlot(0, pixels);
    expect(atlas.version).toBe(initialVersion + 1);
    shader.updateFillAtlasSlot(0, pixels.slice());
    expect(atlas.version).toBe(initialVersion + 1);

    shader.updateFillAtlasSlot(1, pixels);
    expect(atlas.version).toBe(initialVersion + 2);
    expect(atlas.image.data[128 * 4]).toBe(1);
    expect(atlas.image.data[(127 * atlas.image.width + 255) * 4 + 3]).toBe(2);

    pixels[0] = 0;
    shader.updateFillAtlasSlot(1, pixels);
    expect(atlas.version).toBe(initialVersion + 3);
    expect(atlas.image.data[128 * 4]).toBe(0);
    expect(atlas.image.data[0]).toBe(1);
  });
});

it('paints normalized snapshot progress over the owner, skips unchanged snapshots, then clears abandoned progress', () => {
  const shader = new TerrainZoneShader();
  const publish = vi.spyOn(shader, 'updateFillAtlasSlot');
  const fill = new ZoneFillRenderer(shader);
  fill.initializeZone('a', 0, 0, 30, 30);
  publish.mockClear();
  fill.applyAuthoritativeCapture('a', 'player', 0.25, 'enemy');
  expect(fill.getZoneFillState('a')).toMatchObject({ playerPercent: 0.75, enemyPercent: 0.25, capturedBy: 'player' });
  fill.applyAuthoritativeCapture('a', 'player', 0.25, 'enemy');
  expect(publish).toHaveBeenCalledTimes(1);
  fill.applyAuthoritativeCapture('a', 'player');
  expect(fill.getZoneFillState('a')).toMatchObject({ playerPercent: 1, enemyPercent: 0 });
  expect(publish).toHaveBeenCalledTimes(2);
});
