import type { GameMap } from '../../data/types';

// Preserve the 10 km scenery budget. Scale spacing and batch extents, never model dimensions.
export function sceneryScale(map: Pick<GameMap, 'width' | 'height'>): number {
  return Math.max(1, Math.max(map.width, map.height) / 10_000);
}
