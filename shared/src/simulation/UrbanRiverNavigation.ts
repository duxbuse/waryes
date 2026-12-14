import type { GameMap, UrbanRiver } from '../data/types';
import { isUrbanRiverPoint } from '../maps/urban/urbanRiver';
import { bridgeDeckTolerance, bridgeLocalPosition, getBridgeTravelProfiles, type BridgeTravelProfile } from './BridgeTravelElevation';
import type { GroundPoint } from './GroundNavigation';

type Interval = { start: number; end: number };

// Restrict a segment's parameter range to the part where a linear expression is nonnegative.
function clip(interval: Interval, from: number, to: number): boolean {
  if (from < 0 && to < 0) return false;
  if (from < 0) interval.start = Math.max(interval.start, from / (from - to));
  if (to < 0) interval.end = Math.min(interval.end, from / (from - to));
  return interval.start <= interval.end;
}

function clipToDeck(bridge: BridgeTravelProfile, from: GroundPoint, to: GroundPoint): Interval | undefined {
  const a = bridgeLocalPosition(bridge, from.x, from.z);
  const b = bridgeLocalPosition(bridge, to.x, to.z);
  const halfLength = bridge.length / 2 + bridgeDeckTolerance;
  const halfWidth = bridge.width / 2 + bridgeDeckTolerance;
  const interval = { start: 0, end: 1 };
  if (clip(interval, halfLength + a.along, halfLength + b.along) && clip(interval, halfLength - a.along, halfLength - b.along)
    && clip(interval, halfWidth + a.across, halfWidth + b.across) && clip(interval, halfWidth - a.across, halfWidth - b.across)) {
    return interval;
  }
  return undefined;
}

function withinDecks(wet: Interval, decks: Interval[]): boolean {
  let position = wet.start;
  for (const deck of decks) {
    if (deck.start > position) break;
    if (deck.end >= wet.end) return true;
    position = Math.max(position, deck.end);
  }
  return false;
}

const riverAccess = new WeakMap<GameMap, ReturnType<typeof createUrbanRiverAccess>>();

export function getUrbanRiverAccess(map: GameMap | null) {
  if (!map?.urban?.river) return undefined;
  let access = riverAccess.get(map);
  if (!access) {
    access = createUrbanRiverAccess(map, map.urban.river);
    riverAccess.set(map, access);
  }
  return access;
}

function createUrbanRiverAccess(map: GameMap, river: UrbanRiver) {
  const { sections } = river;
  const bridges = getBridgeTravelProfiles(map);
  let north = Infinity;
  let south = -Infinity;
  for (const section of sections) {
    north = Math.min(north, section.north);
    south = Math.max(south, section.south);
  }

  return {
    contains(point: GroundPoint): boolean {
      if (point.z < north || point.z > south || !isUrbanRiverPoint(river, point.x, point.z)) return true;
      return bridges.some(bridge => clipToDeck(bridge, point, point) !== undefined);
    },

    canTraverse(from: GroundPoint, to: GroundPoint): boolean {
      if (Math.min(from.z, to.z) > south || Math.max(from.z, to.z) < north) return true;
      const minX = Math.min(from.x, to.x);
      const maxX = Math.max(from.x, to.x);
      let first = 0;
      let upper = sections.length - 1;
      while (upper - first > 1) {
        const middle = Math.floor((first + upper) / 2);
        if (sections[middle]!.x <= minX) first = middle;
        else upper = middle;
      }

      let decks: Interval[] | undefined;
      for (let index = first; index + 1 < sections.length; index++) {
        const a = sections[index]!;
        const b = sections[index + 1]!;
        if (a.x > maxX) break;
        const width = b.x - a.x;
        if (width <= 0 || b.x < minX || Math.min(from.z, to.z) > Math.max(a.south, b.south)
          || Math.max(from.z, to.z) < Math.min(a.north, b.north)) continue;

        const fromX = from.x - a.x;
        const toX = to.x - a.x;
        const northSlope = (b.north - a.north) / width;
        const southSlope = (b.south - a.south) / width;
        const wet = { start: 0, end: 1 };
        // Each piece of the river is bounded by four straight edges in plan view.
        if (!clip(wet, fromX, toX) || !clip(wet, width - fromX, width - toX)
          || !clip(wet, from.z - a.north - fromX * northSlope, to.z - a.north - toX * northSlope)
          || !clip(wet, a.south + fromX * southSlope - from.z, a.south + toX * southSlope - to.z)) continue;

        decks ??= bridges.flatMap(bridge => clipToDeck(bridge, from, to) ?? []).sort((a, b) => a.start - b.start);
        if (!withinDecks(wet, decks)) return false;
      }
      return true;
    },
  };
}
