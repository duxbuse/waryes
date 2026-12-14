import { bridgeRampBlend, rampLength } from '@shared/simulation/BridgeTravelElevation';
import type { RoadPort } from './roadJunctions';
import type { CountrysideRoad, TerrainSampler, WorldPoint } from './types';

export interface BridgeLanding extends WorldPoint {
  height: number;
  width: number;
  dx: number;
  dz: number;
}

export interface RoadEndDetails {
  startPort?: RoadPort;
  endPort?: RoadPort;
  startLanding?: BridgeLanding;
  endLanding?: BridgeLanding;
}

export const roadClearance = 0.22;
const sampleSpacing = 3;

function unit(x: number, z: number) {
  const length = Math.hypot(x, z);
  return { x: x / length, z: z / length };
}

function interpolate(a: number, b: number, t: number) {
  return a + (b - a) * t;
}

function sampleRoad(points: WorldPoint[], startDistance: number, endInset: number) {
  const segments = [];
  let length = 0;
  for (let i = 1; i < points.length; i++) {
    const start = points[i - 1]!;
    const end = points[i]!;
    const span = Math.hypot(end.x - start.x, end.z - start.z);
    if (span === 0) continue;
    segments.push({ start, end, span, distance: length });
    length += span;
  }

  const samples = [];
  for (const { start, end, span, distance } of segments) {
    const first = Math.max(startDistance, distance);
    const last = Math.min(length - endInset, distance + span);
    if (first >= last) continue;
    const count = Math.ceil((last - first) / sampleSpacing);
    for (let i = samples.length ? 1 : 0; i <= count; i++) {
      const along = interpolate(first, last, i / count);
      const t = (along - distance) / span;
      samples.push({ x: interpolate(start.x, end.x, t), z: interpolate(start.z, end.z, t), distance: along });
    }
  }
  return { samples, length };
}

export function createRoadStrip(
  road: CountrysideRoad,
  groundAt: TerrainSampler,
  { startPort, endPort, startLanding, endLanding }: RoadEndDetails,
) {
  const { samples, length } = sampleRoad(road.points, startPort?.distance ?? 0, endPort?.distance ?? 0);
  if (samples.length < 2) return [];
  return samples.map((point, i) => {
    const first = i === 0;
    const last = i === samples.length - 1;
    const previous = samples[first ? i : i - 1]!;
    const next = samples[last ? i : i + 1]!;
    const arrival = first ? unit(next.x - point.x, next.z - point.z) : unit(point.x - previous.x, point.z - previous.z);
    const departure = last ? arrival : unit(next.x - point.x, next.z - point.z);
    let heading = unit(arrival.x + departure.x, arrival.z + departure.z);
    const fromStart = point.distance;
    const fromEnd = length - point.distance;
    const nearStart = startLanding && (!endLanding || fromStart <= fromEnd);
    const landing = nearStart ? startLanding : endLanding;
    const distanceToLanding = nearStart ? fromStart : fromEnd;
    const atLanding = nearStart ? (first ? startLanding : undefined) : (last ? endLanding : undefined);
    const portEdges = first && startPort ? [startPort.left, startPort.right]
      : last && endPort ? [endPort.right, endPort.left] : null;
    const halfWidth = (atLanding?.width ?? road.width) / 2;
    if (atLanding) {
      const sign = Math.sign(heading.x * atLanding.dx + heading.z * atLanding.dz) || 1;
      heading = { x: sign * atLanding.dx, z: sign * atLanding.dz };
    }

    const blend = landing ? bridgeRampBlend(distanceToLanding) : 0;
    const center = atLanding ?? point;
    const edges = [-1, 1].map((side, index) => {
      const portPoint = portEdges?.[index];
      const x = portPoint?.x ?? center.x - heading.z * halfWidth * side;
      const z = portPoint?.z ?? center.z + heading.x * halfWidth * side;
      const ground = groundAt(x, z) + roadClearance;
      const y = atLanding ? atLanding.height : ground + Math.max(0, (landing?.height ?? ground) - ground) * blend;
      return { x, y, z };
    });

    // Tie the raised road into the bank with earth sloping away from both edges.
    const shoulders = landing && distanceToLanding <= rampLength + sampleSpacing
      ? edges.map(({ x, y, z }, side) => {
        const spread = Math.max(0, y - groundAt(x, z)) * 1.75;
        const outward = side * 2 - 1;
        const footX = x - heading.z * spread * outward;
        const footZ = z + heading.x * spread * outward;
        return { x: footX, y: groundAt(footX, footZ) - 0.06, z: footZ };
      })
      : null;

    // The road asset's paint and wear run along V.
    const textureDistance = point.distance / 14;
    return { distance: point.distance, edges, shoulders, uvs: [[0, textureDistance], [1, textureDistance]] };
  });
}
