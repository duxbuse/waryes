import type { CaptureZone, GameMap } from '../../data/types';
import { getBuildingAccessPoints } from '../../simulation/BuildingAccess';
import { getBridgeTravelProfiles } from '../../simulation/BridgeTravelElevation';
import { getGroundNavigation, type GroundPoint } from '../../simulation/GroundNavigation';

function siteValue(map: GameMap, x: number, z: number): number {
  // Measure from the usable deployment edges. A reinforcement road may reach
  // a remote flank even when neither army can start anywhere near it.
  let flank = Infinity;
  for (const d of map.deploymentZones) {
    const dx = Math.max(d.minX - x, 0, x - d.maxX) / map.width;
    const dz = Math.max(d.minZ - z, 0, z - d.maxZ) / map.height;
    if (Math.hypot(dx, dz) <= .18) return 1;
    // The countryside plays west to east, the other maps north to south.
    flank = Math.min(flank, map.countryside ? dz : dx);
  }
  return flank > .22 ? 3 : 2;
}

// Reserve a gap on the axis that best separates each pair. Use the fixed
// landmarks throughout so resizing one zone cannot bias the next.
function limits(map: GameMap, zone: CaptureZone, x: number, z: number) {
  const box = { minX: -map.width / 2, maxX: map.width / 2, minZ: -map.height / 2, maxZ: map.height / 2 };
  function separate(dx: number, dz: number, fraction: number) {
    if (Math.abs(dx) > Math.abs(dz)) {
      if (dx > 0) box.maxX = Math.min(box.maxX, x + dx * fraction);
      else box.minX = Math.max(box.minX, x + dx * fraction);
    } else {
      if (dz > 0) box.maxZ = Math.min(box.maxZ, z + dz * fraction);
      else box.minZ = Math.max(box.minZ, z + dz * fraction);
    }
  }
  for (const other of map.captureZones) {
    if (zone !== other) separate((other.objectiveX ?? other.x) - x, (other.objectiveZ ?? other.z) - z, .46);
  }
  for (const d of map.deploymentZones) {
    separate(Math.max(d.minX, Math.min(x, d.maxX)) - x, Math.max(d.minZ, Math.min(z, d.maxZ)) - z, .9);
  }
  return box;
}

function shapeZone(map: GameMap, zone: CaptureZone, x: number, z: number) {
  const { cellSize: cell } = map;
  const bounds = limits(map, zone, x, z);
  const nav = getGroundNavigation(map);
  const village = map.settlements.find(s => s.captureZoneId === zone.id && s.size !== 'city');
  const core = Math.max(100, cell * .55, village?.radius ?? 0);
  let left = x - core, right = x + core, top = z - core, bottom = z + core;
  function include(p: GroundPoint, margin: number) {
    left = Math.min(left, p.x - margin);
    right = Math.max(right, p.x + margin);
    top = Math.min(top, p.z - margin);
    bottom = Math.max(bottom, p.z + margin);
  }

  // A bridgehead can be contested from dry ground beyond either ramp.
  // Keep island objectives local to the island between the two spans.
  const bridges = getBridgeTravelProfiles(map);
  const crossing = bridges.find(b =>
    b.ends.some(p => Math.hypot(p.x - x, p.z - z) < Math.max(420, cell * 1.5)) &&
    !(b.roadId && bridges.some(other => other !== b && other.roadId === b.roadId)));
  if (crossing) {
    for (const end of crossing.ends) include(end, Math.max(115, cell * .9));
  }

  // Find a usable patch on each approach. Give built-up areas a short
  // perimeter and allow open sites more lateral room to contest the flag.
  const range = map.urban ? 0 : village ? 3 : 5;
  const col = Math.floor((x + map.width / 2) / cell);
  const row = Math.floor((z + map.height / 2) / cell);
  const woods: GroundPoint[] = [];
  for (let j = row - range; range && j <= row + range; j++) {
    for (let i = col - range; i <= col + range; i++) {
      if (map.terrain[j]?.[i]?.type !== 'forest') continue;
      const p = { x: (i + .5) * cell - map.width / 2, z: (j + .5) * cell - map.height / 2 };
      if (nav.contains(p)) woods.push(p);
    }
  }
  for (const sign of [-1, 1]) {
    const onSide = (p: GroundPoint) => sign * (map.countryside ? p.x - x : p.z - z) > 0;
    const distance = (p: GroundPoint) => Math.hypot(p.x - x, p.z - z);
    const wood = woods.filter(onSide).sort((a, b) => distance(a) - distance(b))[0];
    if (wood) include(wood, cell * .35);
    else if (!village) {
      let reach = map.urban ? 600 : cell * range;
      let cover: GroundPoint | undefined;
      for (const b of map.buildings) {
        if (!b.garrisonCapacity || !onSide(b) || distance(b) > reach) continue;
        if (map.urban && !getBuildingAccessPoints(b).some(p => nav.canMoveDirectly({ x, z }, p))) continue;
        cover = b;
        reach = distance(b);
      }
      if (cover) include(cover, Math.max(40, cell * .25));
      else if (!crossing) include({ x, z }, Math.max(160, cell * 1.6));
    }
  }
  left = Math.max(left, bounds.minX);
  right = Math.min(right, bounds.maxX);
  top = Math.max(top, bounds.minZ);
  bottom = Math.min(bottom, bounds.maxZ);
  zone.x = (left + right) / 2;
  zone.z = (top + bottom) / 2;
  zone.width = right - left;
  zone.height = bottom - top;
}

export function applyObjectiveTerrain(map: GameMap): void {
  // Small layouts pay 2/4/6. Store the final payout so every view and the
  // simulation read exactly the same whole number.
  const homeVP = map.captureZones.length <= 8 ? 2 : 1;
  for (const zone of map.captureZones) {
    zone.objectiveX ??= zone.x;
    zone.objectiveZ ??= zone.z;
    zone.pointsPerTick = homeVP * siteValue(map, zone.objectiveX, zone.objectiveZ);
    shapeZone(map, zone, zone.objectiveX, zone.objectiveZ);
  }
}
