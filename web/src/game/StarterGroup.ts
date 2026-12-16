import { GAME_CONSTANTS, type DeploymentZone } from '../data/types';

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
  group?: readonly number[],
  opening: readonly number[] = [],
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
  if (group) {
    if (spots.length < group.length || group.some(i => !stock[i]) ||
      group.reduce((sum,i) => sum+cards[i]!.cost,0) > credits) return [];
    return group.map((index,i) => ({index,...spots[i]!}));
  }
  // Keep half a wave for manual picks on a fresh start. Rotate cards within each role.
  credits = Math.min(credits, GAME_CONSTANTS.STARTING_CREDITS - GAME_CONSTANTS.INCOME_PER_WAVE / 2);
  const roles = ['INF', 'TNK', 'REC', 'INF', 'AA', 'TNK', 'INF', 'ART', 'HEL', 'AIR'];
  const pool = cards.map((_, i) => i).filter(i => stock[i]! > 0);
  const take = (slot: number) => {
    const index = pool.splice(slot, 1)[0]!;
    plan.push({ index, ...spots[plan.length]! });
    credits -= cards[index]!.cost;
    if (--stock[index]! > 0) pool.push(index);
  };
  // Manual purchases may have used part of the opening. Fill only what still fits.
  for (const index of opening) {
    if (plan.length === spots.length) break;
    const slot = pool.indexOf(index);
    if (slot < 0 || cards[index]!.cost > credits) continue;
    take(slot);
    const role = roles.indexOf(cards[index]!.category);
    if (role >= 0) roles.push(...roles.splice(role, 1));
  }
  while (roles.length && plan.length < spots.length) {
    const role = roles.shift()!;
    const next = pool.findIndex(i => cards[i]!.category === role && cards[i]!.cost <= credits);
    if (next === -1) continue;
    take(next);
    roles.push(role);
  }
  return plan;
}
