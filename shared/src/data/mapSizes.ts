import { DeterministicRNG } from '../utils/DeterministicRNG';

// Keep compact IDs for old recordings and short simulation fixtures.
export const PLAYABLE_MAP_SIZES = ['large', 'xl', 'xxl'] as const;
export const MAP_SIZE_IDS = ['small', 'medium', ...PLAYABLE_MAP_SIZES] as const;
export type MapSize = typeof MAP_SIZE_IDS[number];
export const DEFAULT_MAP_SIZE = PLAYABLE_MAP_SIZES[1];

export const MIN_PLAYABLE_ZONES = 6;
export const MAX_PLAYABLE_ZONES = 12;

/** The zones field sets the render capacity at each size. */
export const MAP_SIZES = {
  small: { width: 300, height: 300, zones: 3, towns: 3 },
  medium: { width: 1000, height: 1000, zones: 9, towns: 6 },
  large: { width: 10000, height: 10000, zones: MAX_PLAYABLE_ZONES, towns: 10 },
  xl: { width: 100000, height: 100000, zones: MAX_PLAYABLE_ZONES, towns: 10 },
  xxl: { width: 125000, height: 125000, zones: MAX_PLAYABLE_ZONES, towns: 10 },
} satisfies Record<MapSize, { width: number; height: number; zones: number; towns: number }>;

/** Draw independently of terrain retries and the order in which scenery is generated. */
export function captureZoneCount(size: MapSize, seed: number): number {
  const max = MAP_SIZES[size].zones;
  return isWideMap(size) ? new DeterministicRNG(seed).nextInt(MIN_PLAYABLE_ZONES, max) : max;
}

export function mapSizeLabel(size: MapSize): string {
  const { width } = MAP_SIZES[size];
  return width >= 1000 ? width / 1000 + ' km' : width + ' m';
}

export function isWideMap(size?: MapSize): boolean {
  return size !== undefined && MAP_SIZES[size].width >= 10000;
}

/** The larger boards share the original 10 km scenery and rendering budgets. */
export function mapProfile(size: MapSize) {
  return size === 'small' || size === 'medium' ? size : 'large';
}
