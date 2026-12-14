import { expect, test } from 'bun:test';
import { buildCountrysideMap } from '@shared/maps/countryside/buildCountrysideMap.mjs';

function centerOf(points: { x: number; z: number }[]) {
  return points.reduce(({ x, z }, point) => ({
    x: x + point.x / points.length,
    z: z + point.z / points.length,
  }), { x: 0, z: 0 });
}

test('surveyed farm districts retain a repeatable mix of cultivated and grassy paddocks', () => {
  const { countryside } = buildCountrysideMap(46);
  const uses = countryside.paddocks.map(({ landUse }) => landUse);
  expect(new Set(uses)).toEqual(new Set(['pasture', 'hay', 'cereal', 'tilled']));
  expect(uses).toEqual(buildCountrysideMap(46).countryside.paddocks.map(({ landUse }) => landUse));
  expect(uses.filter(use => use === 'cereal').length).toBeGreaterThan(6);

  for (const { field } of countryside.farmAccess.farmsteads) {
    expect(uses[field]).toBe('pasture');
  }

  const closest = countryside.paddocks.map(paddock => {
    const { x, z } = centerOf(paddock.points);
    const section = countryside.river.reduce((nearest, next) =>
      Math.abs(next.z - z) < Math.abs(nearest.z - z) ? next : nearest);
    return { landUse: paddock.landUse, bankDistance: Math.max(section.west - x, x - section.east) };
  }).sort((a, b) => a.bankDistance - b.bankDistance)[0];
  expect(closest?.landUse).toBe('hay');
});
