import type { Bridge, GameMap } from '../data/types';
import type { GroundPoint } from './GroundNavigation';

type Section = { x: number; z: number; slope: number; halfWidth: number; deck?: Bridge };

export function hasValleyChannels(map: GameMap | null): boolean {
  return map?.waterBodies?.[0]?.sectionStep !== undefined;
}

/** GroundNavigation splits each leg at column boundaries, so each bank is linear here. */
export function createValleyCrossingCheck(map: GameMap) {
  const columns: Section[][] = Array.from({ length: map.terrain[0]!.length }, () => []);
  for (const { sectionStep, points, width } of map.waterBodies) {
    if (!sectionStep) continue;
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1]!, b = points[i]!;
      const column = Math.round((a.x + map.width / 2) / sectionStep);
      const section: Section = { ...a, slope: (b.z - a.z) / sectionStep, halfWidth: width / 2 };
      const deck = map.bridges.find(bridge => Math.abs(bridge.x - (a.x + b.x) / 2) < 1e-6 &&
        Math.abs(bridge.z - (a.z + b.z) / 2) < 1e-6 && Math.abs(Math.cos(bridge.angle)) < 1e-8);
      if (deck) section.deck = deck;
      columns[column]!.push(section);
    }
  }

  return (from: GroundPoint, to: GroundPoint): boolean => {
    const column = Math.min(columns.length - 1, Math.floor(((from.x + to.x) / 2 + map.width / 2) / map.cellSize));
    for (const section of columns[column]!) {
      const { x, z, slope, halfWidth, deck } = section;
      const a = from.z - z - (from.x - x) * slope;
      const b = to.z - z - (to.x - x) * slope;
      if ((a > halfWidth && b > halfWidth) || (a < -halfWidth && b < -halfWidth)) continue;
      if (!deck) return false;
      // Clip to the wet interval. Its two ends must lie on the same rectangular deck.
      const enter = Math.abs(a) <= halfWidth ? 0 : (Math.sign(a) * halfWidth - a) / (b - a);
      const exit = Math.abs(b) <= halfWidth ? 1 : (Math.sign(b) * halfWidth - a) / (b - a);
      const onDeck = (t: number) =>
        Math.abs(from.x + t * (to.x - from.x) - deck.x) <= deck.width / 2 + 1e-8 &&
        Math.abs(from.z + t * (to.z - from.z) - deck.z) <= deck.length / 2 + 1e-8;
      if (!onDeck(enter) || !onDeck(exit)) return false;
    }
    return true;
  };
}
