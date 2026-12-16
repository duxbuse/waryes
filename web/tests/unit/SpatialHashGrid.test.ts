import { Vector3 } from 'three';
import { expect, it } from 'vitest';
import { SpatialHashGrid } from '@shared/utils/SpatialHashGrid';

const unit = (id: string, x: number, z: number) => ({ id, position: new Vector3(x, 0, z) });

it('visits cells in X then Z order and preserves insertion order within a cell', () => {
  const grid = new SpatialHashGrid(10);
  const units = [unit('east', 10, 0), unit('first', 2, 1), unit('west', -0.5, 1),
    unit('second', 0, 0), unit('south', 0, -10), unit('outside', 9, 9)];
  for (const u of units) grid.insert(u);
  grid.update(units[1]!);
  expect(grid.queryRadius(new Vector3(), 10).map(u => u.id)).toEqual(['west', 'south', 'first', 'second', 'east']);
});

it('reclaims the last occupied cell on movement and removal, including cell zero', () => {
  const grid = new SpatialHashGrid(50);
  const moving = unit('moving', 0, 0), parked = unit('parked', 1, 1);
  grid.insert(moving);
  grid.insert(parked);
  for (let i = 1; i <= 2000; i++) {
    moving.position.x = -50 * i;
    grid.update(moving);
  }
  expect(grid['cells'].size).toBe(2);
  expect(grid.queryRadius(new Vector3(), 5)).toEqual([parked]);
  grid.remove(parked);
  grid.remove(moving);
  expect(grid['cells'].size).toBe(0);
});

it('keeps distant cells distinct even when their low bits match', () => {
  const grid = new SpatialHashGrid(1);
  const points = [0, -32768, 32768, 65536, -(2 ** 32), 2 ** 32];
  const units = points.flatMap(x => points.map(z => unit(`${x},${z}`, x, z)));
  for (const u of units) grid.insert(u);
  expect(grid['cells'].size).toBe(units.length);
  for (const u of units) expect(grid.queryRadius(u.position, 0)).toEqual([u]);
});
