const distance = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
const samePoint = (a, b) => a.x === b.x && a.y === b.y;
const cross = (a, b, c) => (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);

function distancesAlong(points) {
  let length = 0;
  return points.map((point, index) => {
    if (index > 0) length += distance(points[index - 1], point);
    return length;
  });
}

function anchorsOn(road, toward, additional = 0) {
  const cumulative = distancesAlong(road.points);
  const length = cumulative.at(-1);
  return [...new Set([0.24, 0.42, 0.59, 0.77].map(fraction =>
    cumulative.findIndex(offset => offset >= fraction * length)))]
    .filter(index => cumulative[index] >= 135 && length - cumulative[index] >= 135)
    .map(index => ({
      road, index, point: road.points[index],
      towardTown: additional + (road.from === toward ? cumulative[index] : length - cumulative[index]),
    }));
}

function segments(points) {
  return points.slice(1).map((b, index) => {
    const a = points[index];
    return {
      a, b, left: Math.min(a.x, b.x), right: Math.max(a.x, b.x),
      top: Math.min(a.y, b.y), bottom: Math.max(a.y, b.y),
    };
  });
}

function blocksLink(first, second, joins) {
  if (first.right < second.left || second.right < first.left
    || first.bottom < second.top || second.bottom < first.top) return false;
  const { a, b } = first;
  const { a: c, b: d } = second;
  const side = (first, second, third) => {
    const area = cross(first, second, third);
    return Math.abs(area) < 1e-6 ? 0 : Math.sign(area);
  };
  const cSide = side(a, b, c);
  const dSide = side(a, b, d);
  if (cSide * dSide > 0 || side(c, d, a) * side(c, d, b) > 0) return false;
  const join = joins.find(point => (samePoint(point, a) || samePoint(point, b))
    && (samePoint(point, c) || samePoint(point, d)));
  if (!join) return true;
  if (cSide || dSide) return false;

  const freeEnd = samePoint(join, a) ? b : a;
  const otherEnd = samePoint(join, c) ? d : c;
  return (freeEnd.x - join.x) * (otherEnd.x - join.x) + (freeEnd.y - join.y) * (otherEnd.y - join.y) > 0;
}

export function clearRoadPath(roads) {
  const occupied = roads.flatMap(({ points }) => segments(points));
  return (points, joins = [points[0], points.at(-1)]) =>
    !segments(points).some(segment => occupied.some(other => blocksLink(segment, other, joins)));
}

function split(region, { road, index }, junction) {
  const before = { ...road, id: road.from + '--' + junction.id, to: junction.id, points: road.points.slice(0, index + 1) };
  const after = { ...road, id: junction.id + '--' + road.to, from: junction.id, points: road.points.slice(index) };
  region.roads.splice(region.roads.indexOf(road), 1, before, after);
}

export function addLocalRoadLinks(region, banks, makeRoad) {
  for (const bank of banks) {
    const townId = bank + '-town';
    const farmId = bank + '-farm';
    const connecting = (a, b) => region.roads.find(road =>
      (road.from === a && road.to === b) || (road.from === b && road.to === a));
    const access = connecting(bank + '-deploy', townId);
    const lane = connecting(townId, farmId);
    const farmApproach = connecting(farmId, 'farm-' + bank);
    const exit = region.places.find(({ id }) => id === bank + '-exit')?.point;
    if (!access || !lane || !exit) continue;

    const farmDistance = distancesAlong(lane.points).at(-1);
    const entrySites = anchorsOn(access, townId).filter(({ point }) => distance(point, exit) >= 1100);
    const farmSites = [
      ...anchorsOn(lane, townId),
      ...(farmApproach ? anchorsOn(farmApproach, farmId, farmDistance) : []),
    ];
    const opportunities = entrySites.flatMap(entry => farmSites.map(farm => {
      const oldLength = entry.towardTown + farm.towardTown;
      const directLength = distance(entry.point, farm.point);
      return { entry, farm, savings: oldLength - directLength, limit: oldLength - Math.max(160, oldLength * 0.08) };
    })).filter(({ savings, limit }) => savings > 160 && limit > 0)
      .sort((a, b) => b.savings - a.savings);
    if (opportunities.length === 0) continue;

    const clearPath = clearRoadPath([...region.roads, ...region.bridges]);
    const name = bank === 'west' ? 'West bypass' : 'East bypass';
    for (const { entry, farm, limit } of opportunities.slice(0, 8)) {
      const from = { id: bank + '-bypass-entry', name: name + ' north junction', kind: 'junction', point: entry.point };
      const to = { id: bank + '-bypass-farm', name: name + ' farm junction', kind: 'junction', point: farm.point };
      const joins = [from.point, to.point];
      const link = makeRoad('local', name, from, to, points =>
        samePoint(points[0], from.point) && samePoint(points.at(-1), to.point)
        && distancesAlong(points).at(-1) <= limit
        && clearPath(points, joins));
      if (!link) continue;
      split(region, entry, from);
      split(region, farm, to);
      region.places.push(from, to);
      region.roads.push({ ...link, bypass: bank });
      break;
    }
  }
}
