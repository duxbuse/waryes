import type { Building, CaptureZone, GameMap } from '../data/types';
import { getBuildingAccessPoints } from '../simulation/BuildingAccess';
import { getGroundNavigation, type GroundPoint } from '../simulation/GroundNavigation';
import { insideCaptureZone } from '../simulation/MatchRules';

interface Shelter extends GroundPoint { building?: Building; bonus: number }
const shelters = new WeakMap<CaptureZone, Shelter[]>();

/** Cache the terrain scan. Occupation and building destruction change during play. */
export function objectiveCover(map: GameMap, zone: CaptureZone) {
  const cached = shelters.get(zone);
  if (cached) return cached;
  const cover: Shelter[] = [];
  const nav = getGroundNavigation(map);
  for (const b of map.buildings) {
    if (b.garrisonCapacity && insideCaptureZone(zone, b.x, b.z) &&
        getBuildingAccessPoints(b).some(p => nav.contains(p)))
      cover.push({ x: b.x, z: b.z, building: b, bonus: 100 + 200 * (b.stealthBonus ?? 0) });
  }
  const { cellSize, width, height } = map;
  const col = Math.floor((zone.x + (width - zone.width) / 2) / cellSize);
  const row = Math.floor((zone.z + (height - zone.height) / 2) / cellSize);
  for (let i = row; i <= row + Math.ceil(zone.height / cellSize); i++) {
    for (let j = col; j <= col + Math.ceil(zone.width / cellSize); j++) {
      const tile = map.terrain[i]?.[j];
      if (!tile || (tile.type !== 'forest' && tile.cover === 'none')) continue;
      const x = (j + .5) * cellSize - width / 2;
      const z = (i + .5) * cellSize - height / 2;
      if (insideCaptureZone(zone, x, z) && nav.contains({ x, z }))
        cover.push({ x, z, bonus: tile.type === 'forest' || tile.cover === 'heavy' ? 75 : 0 });
    }
  }
  shelters.set(zone, cover);
  return cover;
}
