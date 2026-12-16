import { describe, expect, it } from 'vitest';
import { findGridPath, gridToWorld, worldToGrid } from '@shared/simulation/GridPathfinding';

describe('GridPathfinding', () => {
  it('round-trips world and grid coordinates', () => {
    const grid = worldToGrid(0, 0, 20, 20, 4);
    expect(grid).toEqual({ x: 2, z: 2 });
    expect(gridToWorld(grid.x, grid.z, 20, 20, 4)).toEqual({ x: 0, z: 0 });
  });

  it('finds a path around blocked cells', () => {
    const navGrid = [
      [1, 1, 1, 1, 1],
      [1, 1, Infinity, 1, 1],
      [1, 1, Infinity, 1, 1],
      [1, 1, Infinity, 1, 1],
      [1, 1, 1, 1, 1],
    ];

    const path = findGridPath({
      navGrid,
      start: { x: 0, z: 0 },
      goal: { x: 4, z: 4 },
    });

    expect(path).not.toBeNull();
    expect(path?.[0]).toEqual({ x: 0, z: 0 });
    expect(path?.at(-1)).toEqual({ x: 4, z: 4 });
    expect(path?.every(step => navGrid[step.z]?.[step.x] !== Infinity)).toBe(true);
  });

  it('returns null when the start or goal is blocked', () => {
    const navGrid = [
      [Infinity, 1],
      [1, 1],
    ];

    expect(findGridPath({
      navGrid,
      start: { x: 0, z: 0 },
      goal: { x: 1, z: 1 },
    })).toBeNull();
  });

  it('keeps the cheapest queued route first after repeated removals', () => {
    const path = findGridPath({
      navGrid: [
        [1, 1, Infinity, 1, 1],
        [1, 1, 1, 1, 1],
        [1, 1, 1, 1, 1],
        [1, 1, Infinity, Infinity, 1],
        [1, Infinity, 1, 1, 1],
      ],
      start: { x: 0, z: 0 },
      goal: { x: 4, z: 4 },
    });
    // Three diagonal and two axial steps around the barricade.
    expect(path).toHaveLength(6);
  });
});
