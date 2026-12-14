import type { Bridge, UrbanRiver } from '../../../data/types';
import type { UrbanCityProfile } from '@shared/maps/urban/urbanCityProfiles';
import type { DeterministicRNG } from '../../../utils/DeterministicRNG';
import type { UrbanStreet } from './urbanStreetPlan';
import type { UrbanPoint } from './urbanStreetShape';

const quayWidth = 6.8;
const bankSetback = 7;

function smoothstep(t: number): number {
  const value = Math.max(0, Math.min(1, t));
  return value * value * (3 - 2 * value);
}

function terraceTransition(t: number): number {
  const easedEnd = 0.125;
  const value = Math.max(0, Math.min(1, t));
  const slope = 1 / (1 - easedEnd);
  if (value < easedEnd) return slope * value ** 2 / (2 * easedEnd);
  if (value > 1 - easedEnd) return 1 - slope * (1 - value) ** 2 / (2 * easedEnd);
  return slope * (value - easedEnd / 2);
}

export function planUrbanRiver(width: number, height: number, cellSize: number, stage: number,
  xStreets: UrbanStreet[], zStreets: UrbanStreet[], mainStreet: UrbanStreet, crossingCount: number,
  random: DeterministicRNG, city?: UrbanCityProfile) {
  const row = Math.floor((zStreets.length + 1) / 2) - 1;
  const channel = zStreets[row]!;
  const center = channel.at;
  const nearbyGap = Math.min(center - zStreets[row - 1]!.at, zStreets[row + 1]!.at - center);
  const halfWater = Math.min(nearbyGap * 0.37,
    Math.max(cellSize * 1.25, Math.min(height * 0.033, 54)) * (city?.waterWidth ?? 1));
  const halfQuays = halfWater + bankSetback;
  const locality = halfQuays + quayWidth / 2 + Math.max(2, (cellSize - 8) * 1.65);
  const bendFactor = city?.bend ?? (city?.layout === 'grid' ? 0.54 : city?.layout === 'avenues' ? 0.79 : 1);
  let bend = height * random.nextFloat(0.132, 0.154) * bendFactor;
  const transition = height * 0.25;
  if (city?.streets) {
    // Keep buildable land between neighboring roads even where the bank eases into the dry survey.
    const compression = zStreets.slice(1).reduce((limit, street, index) => {
      const prior = zStreets[index]!;
      const gap = street.at - prior.at;
      const retained = (street.road.width + prior.road.width) / 2 + 7.5;
      return Math.min(limit, 1 - retained / gap);
    }, 1);
    // The plateau shifts 0.90 times the bend and the steepest transition runs through seven eighths of its length.
    bend = Math.min(bend, Math.max(0, compression) * transition * 0.875 / 0.90);
  }
  const elbow = random.nextFloat(0.35, 0.42);
  const shear = random.nextFloat(0.31, 0.36) * (city?.layout === 'grid' ? 0.38 : city?.layout === 'avenues' ? 0.77 : 1);

  function bendRiverSurvey({ x, z }: UrbanPoint): UrbanPoint {
    const u = x / width + 0.5;
    const offset = z - center;
    // The river turns once past the early town and meets a straighter reach downstream.
    const bankShift = bend * (-0.26 + 1.16 * smoothstep((u - 0.075) / (elbow - 0.075))
      - 0.40 * smoothstep((u - elbow - 0.045) / (0.82 - elbow - 0.045)));
    // The shorter easements keep the transition gradual without pinching the streets together at its midpoint.
    const reach = 1 - terraceTransition((Math.abs(offset) - locality) / transition);
    const adjustedZ = z + bankShift * reach;
    // The first survey follows the western bank. Its cross streets meet the later survey inland.
    const earlyWard = smoothstep((u - 0.04) / 0.14) * (1 - smoothstep((u - elbow + 0.07) / 0.18));
    const fromNorthQuay = -offset - locality;
    const earlyStreets = Math.max(0, fromNorthQuay) * (1 - smoothstep((fromNorthQuay - height * 0.05) / (height * 0.10)));
    return { x: x + shear * earlyWard * earlyStreets, z: adjustedZ };
  }

  const stationCount = Math.ceil(width / Math.max(4, cellSize / 2));
  const stations = new Set(Array.from({ length: stationCount + 1 }, (_, i) => i * width / stationCount - width / 2));
  for (const street of xStreets) stations.add(street.at);
  const river: UrbanRiver = {
    stage,
    sections: [...stations].sort((a, b) => a - b).map(x => ({
      x, north: bendRiverSurvey({ x, z: center - halfWater }).z, south: bendRiverSurvey({ x, z: center + halfWater }).z,
    })),
  };

  function quay(id: string, at: number): UrbanStreet {
    return { at, road: { id, width: quayWidth, type: 'town', points: [] } };
  }

  const bridges = new Set([mainStreet]);
  // Crossings connect successive districts. Keep the staging avenue as the common route at every scale.
  const crossingPositions = crossingCount === 2 ? [0.68] : crossingCount === 3 ? [0.18, 0.76] : [0.14, 0.61, 0.86];
  for (const position of crossingPositions) {
    const x = width * (position - 0.5);
    const candidates = xStreets.filter(street => !bridges.has(street));
    const nearest = candidates.reduce((best, street) => Math.abs(street.at - x) < Math.abs(best.at - x) ? street : best);
    bridges.add(nearest);
  }

  const blockSpacing = width / (xStreets.length + 1);
  const crossingX = [...bridges].map(street => street.at);
  const surveySkew = city?.streets?.skew ?? 12;
  const skewDirection = surveySkew < 0 ? -1 : 1;
  const dockOffset = blockSpacing * (width <= 300 ? 0.10 : city?.layout === 'grid' ? 0.30 : 0.36);

  function warp({ x, z }: UrbanPoint): UrbanPoint {
    const offset = z - center;
    const side = offset < 0 ? -1 : 1;
    const bankDistance = Math.abs(offset) - halfQuays;
    const outerStreet = side < 0 ? zStreets[0]!.at : zStreets.at(-1)!.at;
    const surveyDepth = Math.abs(outerStreet - center) - halfQuays;
    if (Math.abs(x) >= width / 2 || bankDistance >= surveyDepth) return bendRiverSurvey({ x, z });

    const toCrossing = crossingX.reduce((nearest, at) => Math.min(nearest, Math.abs(x - at)), width);
    const bridgeApproach = smoothstep(toCrossing / blockSpacing);
    const mapEdge = 1 - (2 * x / width) ** 2;
    const behindQuay = smoothstep((Math.abs(offset) - halfWater) / bankSetback);
    const inlandFade = 1 - smoothstep(bankDistance / surveyDepth);
    const angle = Math.tanh(Math.max(0, bankDistance) / (blockSpacing * 0.48));
    // Blocks settle into a separately surveyed bank. Only the bridge lines keep their common station.
    const heading = side < 0 ? -0.33 : -0.17;
    const phase = dockOffset * (side + heading * angle) * skewDirection;
    const bankX = x + phase * mapEdge * bridgeApproach * behindQuay * inlandFade;
    return bendRiverSurvey({ x: bankX, z });
  }

  return {
    row, corridorHalfWidth: halfQuays + quayWidth / 2, warp, river, bridges,
    quays: [quay('urban-north-quay', center - halfQuays), quay('urban-south-quay', center + halfQuays)] as const,
  };
}

export function planUrbanCoast(width: number, height: number, cellSize: number, stage: number,
  city: UrbanCityProfile, random: DeterministicRNG, firstStreet: number) {
  const north = -height / 2;
  const centerDepth = height * 0.15 * (city.waterWidth ?? 1);
  const bend = height * 0.06 * (city.bend ?? (city.layout === 'grid' ? 0.65 : 1));
  const inlet = random.nextFloat(0.23, 0.44);
  const headland = random.nextFloat(0.61, 0.77);
  const shore = (x: number) => {
    const u = x / width + 0.5;
    const bay = Math.exp(-(((u - inlet) / 0.18) ** 2));
    const point = Math.exp(-(((u - headland) / 0.13) ** 2));
    return north + centerDepth + bend * (bay - point * 0.85 + (u - 0.5) * 0.65);
  };
  const count = Math.ceil(width / Math.max(4, cellSize / 2));
  const sections = Array.from({ length: count + 1 }, (_, index) => {
    const x = index * width / count - width / 2;
    return { x, north, south: shore(x) };
  });
  const river: UrbanRiver = { kind: 'coast', stage, sections };
  const margin = 10;
  const warp = ({ x, z }: UrbanPoint): UrbanPoint => {
    const inland = Math.max(0, z - firstStreet);
    const headlandReach = height * 0.33;
    const edge = Math.max(0, 1 - (2 * x / width) ** 2);
    const reach = 1 - smoothstep(inland / headlandReach);
    const slopeSample = width * 0.015;
    const shoreSlope = (shore(x + slopeSample) - shore(x - slopeSample)) / (2 * slopeSample);
    const bearing = Math.max(-0.30, Math.min(0.30, shoreSlope));
    // Inland streets meet the launch roads at an angle that follows the adjacent bay or headland.
    const harborX = x - bearing * inland * reach * edge;
    const coastInfluence = 1 - terraceTransition((z - north) / (height * 0.61));
    return { x: harborX, z: z + (shore(harborX) - north + margin) * coastInfluence };
  };
  return { river, warp };
}

export function urbanBridgeSpan(street: UrbanStreet, halfWater: number, center: number, cellSize: number): Bridge {
  const extension = Math.max(11, cellSize * 1.45);
  return {
    id: `bridge-${street.road.id}`, roadId: street.road.id,
    x: street.at, z: center, length: 2 * (halfWater + extension), width: street.road.width, angle: Math.PI / 2,
  };
}
