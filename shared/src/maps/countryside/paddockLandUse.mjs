import { getElevation, getRiverAt } from './localGeography.mjs';

function cropRotation(seed, x, y) {
  let value = seed ^ Math.imul(Math.round(x), 0x9e3779b1) ^ Math.imul(Math.round(y), 0x85ebca77);
  value = Math.imul(value ^ (value >>> 16), 0x7feb352d);
  return ((value ^ (value >>> 15)) >>> 0) / 4_294_967_296;
}

export function surveyPaddockLandUse(region, farmsteads) {
  const attachedFields = new Set(farmsteads.map(({ field }) => field));
  const half = region.size / 2;
  return region.fields.map(({ points }, index) => {
    if (attachedFields.has(index)) return 'pasture';

    const { x, y } = points.reduce((center, point) => ({
      x: center.x + point.x / points.length,
      y: center.y + point.y / points.length,
    }), { x: 0, y: 0 });
    const { west, east } = getRiverAt(region, y);
    const bankDistance = Math.max(west - x, x - east);
    const bankElevation = getElevation(region, x < west ? west - 10 : east + 10, y);
    const rise = getElevation(region, x, y) - bankElevation;
    const grade = Math.hypot(
      getElevation(region, x + 50, y) - getElevation(region, x - 50, y),
      getElevation(region, x, y + 50) - getElevation(region, x, y - 50),
    ) / 100;

    // Low riverside parcels are wetter. Keep them in seasonal grasses.
    if (bankDistance < 950 && rise < 13) return 'hay';
    if (grade > 0.085) return 'pasture';

    const farmDistance = Math.min(...farmsteads.map(({ point }) => Math.hypot(point.x + half - x, point.z + half - y)));
    const closeToFarm = Math.max(0, 1 - farmDistance / 1200);
    const closeToWater = Math.max(0, 1 - bankDistance / 2100);
    const pasture = 0.08 + grade * 6 + closeToFarm * 0.36;
    const hay = 0.13 + closeToWater * 0.21;
    const rotation = cropRotation(region.seed, x, y);
    if (rotation < pasture) return 'pasture';
    if (rotation < pasture + hay) return 'hay';
    return rotation < pasture + hay + 0.19 ? 'tilled' : 'cereal';
  });
}
