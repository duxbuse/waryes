import { expect, test } from 'bun:test';
import type { CountrysidePaddock } from '@shared/data/types';
import { generateCountrysideMap } from '@shared/maps/countryside/generateCountrysideMap';

function hectares({ points }: CountrysidePaddock): number {
  let twiceArea = 0;
  for (const [index, start] of points.entries()) {
    const end = points[(index + 1) % points.length]!;
    twiceArea += start.x * end.z - end.x * start.z;
  }
  return Math.abs(twiceArea) / 20_000;
}

test('surveys a mix of smaller enclosures and broad fields with clipped boundaries', () => {
  for (const seed of [22, 44, 46, 103, 363647294]) {
    const countryside = generateCountrysideMap(seed).countryside!;
    const { paddocks, farmAccess } = countryside;
    const areas = paddocks.map(hectares).sort((a, b) => a - b);
    const lower = areas[Math.floor(areas.length * 0.15)]!;
    const upper = areas[Math.floor(areas.length * 0.85)]!;

    expect(lower, `seed ${seed} has smaller fields`).toBeLessThan(19);
    expect(upper / lower, `seed ${seed} varies parcel area`).toBeGreaterThan(1.9);
    expect(paddocks.filter(({ points }) => points.length !== 4).length, `seed ${seed} has clipped boundaries`).toBeGreaterThan(2);
    expect(new Set(farmAccess.gates.flatMap(({ fields }) => fields)).size, `seed ${seed} has access to each field`).toBe(paddocks.length);
  }
});
