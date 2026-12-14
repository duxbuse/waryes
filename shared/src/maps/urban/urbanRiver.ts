import type { UrbanRiver } from '../../data/types';

export function sampleUrbanRiver(river: UrbanRiver, x: number): { north: number; south: number } | undefined {
  const { sections } = river;
  const first = sections[0];
  const last = sections.at(-1);
  if (!first || !last || x < first.x || x > last.x) return undefined;

  let left = 0;
  let right = sections.length - 1;
  while (right - left > 1) {
    const middle = Math.floor((left + right) / 2);
    if (sections[middle]!.x <= x) left = middle;
    else right = middle;
  }
  const a = sections[left]!;
  const b = sections[right]!;
  const fraction = a.x === b.x ? 0 : (x - a.x) / (b.x - a.x);
  return {
    north: a.north + (b.north - a.north) * fraction,
    south: a.south + (b.south - a.south) * fraction,
  };
}

export function isUrbanRiverPoint(river: UrbanRiver, x: number, z: number): boolean {
  const banks = sampleUrbanRiver(river, x);
  return banks !== undefined && z >= banks.north && z <= banks.south;
}
