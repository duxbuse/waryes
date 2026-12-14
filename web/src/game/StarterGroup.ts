import type { DeploymentZone } from '../data/types';

interface Card {
  category: string;
  cost: number;
  available: number;
}

/** Plan without mutating inventory. The deployment manager pays through ordinary placement. */
export function starterGroup(
  cards: readonly Card[],
  credits: number,
  zone: Pick<DeploymentZone, 'minX' | 'maxX' | 'minZ' | 'maxZ'>,
  isOpen: (x: number, z: number) => boolean,
) {
  const stock = cards.map((card) => card.available);
  const plan: { index: number; x: number; z: number }[] = [];
  const spots: { x: number; z: number }[] = [];
  const dx = (zone.maxX - zone.minX) / 12;
  const dz = (zone.maxZ - zone.minZ) / 6;
  for (const row of [3, 2, 4, 1, 5]) {
    for (const column of [6, 5, 7, 4, 8, 3, 9, 2, 10, 1, 11]) {
      const x = zone.minX + column * dx;
      const z = zone.minZ + row * dz;
      if (isOpen(x, z)) spots.push({ x, z });
    }
  }
  for (const category of ['INF', 'TNK', 'REC', 'INF', 'AA', 'TNK', 'INF', 'ART', '', '', '', '']) {
    if (!spots.length || plan.length === 8) break;
    const index = cards.findIndex(
      (card, i) => stock[i]! > 0 && card.cost <= credits && (!category || category === card.category),
    );
    if (index === -1) continue;
    plan.push({ index, ...spots.shift()! });
    credits -= cards[index]!.cost;
    stock[index]!--;
  }
  return plan;
}
