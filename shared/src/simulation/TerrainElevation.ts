import type { GameMap } from '../data/types';

export function getTerrainElevation(map: GameMap | null, x: number, z: number): number {
  if (!map?.terrain?.length) return 0;

  const gridX = (x + map.width / 2) / map.cellSize;
  const gridZ = (z + map.height / 2) / map.cellSize;
  const x0 = Math.floor(gridX);
  const z0 = Math.floor(gridZ);
  const cols = map.terrain[0]?.length ?? 0;
  const rows = map.terrain.length;
  const cx0 = Math.max(0, Math.min(cols - 1, x0));
  const cx1 = Math.max(0, Math.min(cols - 1, x0 + 1));
  const cz0 = Math.max(0, Math.min(rows - 1, z0));
  const cz1 = Math.max(0, Math.min(rows - 1, z0 + 1));

  const cell00 = map.terrain[cz0]?.[cx0];
  const cell10 = map.terrain[cz0]?.[cx1];
  const cell01 = map.terrain[cz1]?.[cx0];
  const cell11 = map.terrain[cz1]?.[cx1];
  if (!cell00 || !cell10 || !cell01 || !cell11) return 0;

  const fx = gridX - x0;
  const fz = gridZ - z0;
  if (map.countryside || map.waterBodies?.[0]?.sectionStep) {
    // The rendered terrain tiles split each quad from its northeast to southwest corner.
    if (fx + fz <= 1) {
      return cell00.elevation + (cell10.elevation - cell00.elevation) * fx + (cell01.elevation - cell00.elevation) * fz;
    }
    return cell11.elevation + (cell01.elevation - cell11.elevation) * (1 - fx) + (cell10.elevation - cell11.elevation) * (1 - fz);
  }
  const e0 = cell00.elevation * (1 - fx) + cell10.elevation * fx;
  const e1 = cell01.elevation * (1 - fx) + cell11.elevation * fx;
  return e0 * (1 - fz) + e1 * fz;
}
