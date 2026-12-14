import { Vector3 } from 'three';
import type { Building, GameMap } from '../data/types';
import { getTravelElevation } from './BridgeTravelElevation';
import { createCountrysideNavigation } from './CountrysideNavigation';
import { findGridPath, gridToWorld, worldToGrid, type GridCoordinate, type GridPathSearchOptions } from './GridPathfinding';
import { getTerrainElevation } from './TerrainElevation';
import { getUrbanRiverAccess } from './UrbanRiverNavigation';
import { createUrbanStreetRouter } from './UrbanStreetNavigation';

export type GroundPoint = { x: number; z: number };

export function hasRuralWater(map: GameMap | null): map is GameMap {
  return !!map && map.size === 'small' && !map.urban && !map.countryside && !!map.waterBodies?.length;
}
export interface GroundNavigator {
  contains(point: GroundPoint): boolean;
  canMoveDirectly(from: GroundPoint, to: GroundPoint): boolean;
  findPath(from: Vector3, to: Vector3): Vector3[] | null;
  findNearestReachablePosition(from: Vector3, to: Vector3, maxRadius: number): Vector3 | null;
}

type GroundObstacle = Pick<Building, 'x' | 'z' | 'width' | 'depth' | 'rotation'>;
type Footprint = Pick<Building, 'x' | 'z' | 'width' | 'depth'> & { sin: number; cos: number };

const MAX_ROUTE_ITERATIONS = 4096;
const MAX_FALLBACK_ROUTES = 12;
const navigators = new WeakMap<GameMap, { ground: GroundNavigation; navigation: GroundNavigator }>();

export function getGroundNavigation(map: GameMap): GroundNavigator {
  let cached = navigators.get(map);
  if (!cached) {
    const ground = new GroundNavigation(map);
    const navigation = map.countryside
      ? createCountrysideNavigation(map, map.countryside, ground, () => ground.obstacleRevision)
      : ground;
    cached = { ground, navigation };
    navigators.set(map, cached);
  }
  return cached.navigation;
}

/** Release a destroyed building's footprint without rebuilding the map's navigation. */
export function removeGroundBuilding(map: GameMap, building: Building): void {
  navigators.get(map)?.ground.removeBuilding(building);
}

class GroundNavigation implements GroundNavigator {
  private readonly columns: number;
  private readonly rows: number;
  private readonly footprints = new Map<number, Footprint[]>();
  private readonly buildingFootprints = new WeakMap<Building, Footprint>();
  private readonly urbanRoute: ReturnType<typeof createUrbanStreetRouter> | undefined;
  private readonly urbanRiver: ReturnType<typeof getUrbanRiverAccess>;
  private readonly ruralWater?: Uint8Array[];
  private readonly hasSettlementObjective: boolean;
  obstacleRevision = 0;
  private navGrid: number[][] | undefined;

  constructor(private readonly map: GameMap) {
    this.columns = map.terrain[0]?.length ?? 0;
    this.rows = map.terrain.length;
    this.urbanRiver = getUrbanRiverAccess(map);
    // The rural generator paints water on the terrain grid. Rasterize oriented
    // decks on that same grid once so orders and movement share a crossing.
    if (hasRuralWater(map)) {
      const decks = map.bridges.map(b => ({ ...b, cos: Math.cos(b.angle), sin: Math.sin(b.angle) }));
      this.ruralWater = map.terrain.map((row, z) => Uint8Array.from(row, (tile, x) => {
        if (tile.type !== 'water' && tile.type !== 'river') return 0;
        const point = this.toWorld({ x, z });
        for (const deck of decks) {
          const dx = point.x - deck.x, dz = point.z - deck.z;
          if (Math.abs(dx * deck.cos + dz * deck.sin) <= deck.length / 2 &&
            Math.abs(dz * deck.cos - dx * deck.sin) <= deck.width / 2) return 0;
        }
        return 1;
      }));
    }
    this.urbanRoute = map.urban
      ? createUrbanStreetRouter(map, (from, to) => this.canMoveDirectly(from, to), () => this.obstacleRevision)
      : undefined;
    this.hasSettlementObjective = map.captureZones.some(zone => zone.id === 'zone_settlement');
    for (const building of map.buildings) {
      if (building.destroyed || this.buildingFootprints.has(building)) continue;
      this.buildingFootprints.set(building, this.indexObstacle(building));
    }
    for (const { start, end } of map.countryside?.fences ?? []) {
      const x = end.x - start.x;
      const z = end.z - start.z;
      // Reserve space for vehicle clearance around the fence and both gate posts.
      this.indexObstacle({
        x: (start.x + end.x) / 2, z: (start.z + end.z) / 2,
        rotation: -Math.atan2(z, x), width: Math.hypot(x, z) + 3, depth: 3.2,
      });
    }
  }

  removeBuilding(building: Building): void {
    const footprint = this.buildingFootprints.get(building);
    if (!footprint) return;
    this.buildingFootprints.delete(building);
    this.obstacleRevision++;

    const { start, end } = this.footprintBounds(footprint);
    for (let z = start.z; z <= end.z; z++) {
      for (let x = start.x; x <= end.x; x++) {
        const key = z * this.columns + x;
        const footprints = this.footprints.get(key)!;
        footprints.splice(footprints.indexOf(footprint), 1);
        if (!footprints.length) this.footprints.delete(key);
        if (this.navGrid) this.navGrid[z]![x] = this.contains(this.toWorld({ x, z })) ? 1 : Infinity;
      }
    }
  }

  contains(point: GroundPoint): boolean {
    return this.isInsideMap(point) && this.urbanRiver?.contains(point) !== false &&
      !this.isRuralWater(point) && !this.intersectsBuilding(point, point);
  }

  private isRuralWater(point: GroundPoint): boolean {
    if (!this.ruralWater) return false;
    const { x, z } = this.toGrid(point);
    return this.ruralWater[z]?.[x] === 1;
  }

  canMoveDirectly(from: GroundPoint, to: GroundPoint): boolean {
    return this.contains(from) && this.contains(to) && this.canTraverse(from, to);
  }

  findPath(from: Vector3, to: Vector3): Vector3[] | null {
    if (!this.contains(from) || !this.contains(to)) return null;
    if (this.canTraverse(from, to)) return [to.clone()];
    const streetRoute = this.urbanRoute?.(from, to);
    if (streetRoute) return streetRoute;

    this.navGrid ??= this.map.terrain.map((row, z) => row.map((_, x) =>
      this.contains(this.toWorld({ x, z })) ? 1 : Infinity,
    ));
    const start = this.findAnchor(from);
    const goal = this.findAnchor(to);
    if (!start || !goal) return null;

    const options: GridPathSearchOptions = {
      navGrid: this.navGrid,
      start,
      goal,
      // A winding river can force a search around most of the 75 × 75 board.
      maxIterations: this.ruralWater ? this.columns * this.rows : MAX_ROUTE_ITERATIONS,
      straightLineDistanceLimit: Math.hypot(this.columns, this.rows),
      canTraverse: (a, b) => this.canTraverse(this.toWorld(a), this.toWorld(b)),
    };
    // Long approaches to rural settlements need to find a route within the same search budget.
    if (this.hasSettlementObjective) options.heuristicWeight = 3;
    const route = findGridPath(options) ?? (this.hasSettlementObjective
      ? findGridPath({ ...options, start: goal, goal: start })?.reverse()
      : undefined);
    if (!route) return null;

    const turns = route.filter((point, index) => {
      const previous = route[index - 1];
      const next = route[index + 1];
      return !previous || !next || point.x - previous.x !== next.x - point.x || point.z - previous.z !== next.z - point.z;
    });
    const waypoints = turns.map(point => this.groundPosition(this.toWorld(point)));
    if (waypoints[0]?.distanceToSquared(from) === 0) waypoints.shift();
    if (waypoints.at(-1)?.distanceToSquared(to) !== 0) waypoints.push(to.clone());
    return waypoints;
  }

  findNearestReachablePosition(from: Vector3, to: Vector3, maxRadius: number): Vector3 | null {
    if (!Number.isFinite(maxRadius) || maxRadius < 0 || !Number.isFinite(to.x) || !Number.isFinite(to.z) || !this.contains(from)) return null;
    if (this.findPath(from, to)) return to.clone();

    const low = this.toGrid({ x: to.x - maxRadius, z: to.z - maxRadius });
    const high = this.toGrid({ x: to.x + maxRadius, z: to.z + maxRadius });
    const radiusSquared = maxRadius ** 2;
    const candidates: { point: GroundPoint; distance: number }[] = [];
    for (let z = low.z; z <= high.z; z++) {
      for (let x = low.x; x <= high.x; x++) {
        const point = this.toWorld({ x, z });
        const distance = (point.x - to.x) ** 2 + (point.z - to.z) ** 2;
        if (distance <= radiusSquared && this.contains(point)) candidates.push({ point, distance });
      }
    }

    candidates.sort((a, b) => a.distance - b.distance);
    for (const { point } of candidates.slice(0, MAX_FALLBACK_ROUTES)) {
      const destination = this.groundPosition(point);
      if (this.findPath(from, destination)) return destination;
    }
    return null;
  }

  private findAnchor(point: GroundPoint): GridCoordinate | undefined {
    const center = this.toGrid(point);
    const candidates: { grid: GridCoordinate; world: GroundPoint; distance: number }[] = [];
    for (let z = Math.max(0, center.z - 1); z <= Math.min(this.rows - 1, center.z + 1); z++) {
      for (let x = Math.max(0, center.x - 1); x <= Math.min(this.columns - 1, center.x + 1); x++) {
        const grid = { x, z };
        const world = this.toWorld(grid);
        const distance = (world.x - point.x) ** 2 + (world.z - point.z) ** 2;
        if (this.navGrid?.[z]?.[x] !== Infinity) candidates.push({ grid, world, distance });
      }
    }
    candidates.sort((a, b) => a.distance - b.distance);
    return candidates.find(({ world }) => this.canTraverse(point, world))?.grid;
  }

  private canTraverse(from: GroundPoint, to: GroundPoint): boolean {
    const dx = to.x - from.x;
    const dz = to.z - from.z;
    const distance = Math.hypot(dx, dz);
    if (distance === 0) return this.contains(from);
    if (this.urbanRiver?.canTraverse(from, to) === false) return false;

    const fractions = [1];
    this.collectTileBoundaries(fractions, from.x, to.x, this.map.width);
    this.collectTileBoundaries(fractions, from.z, to.z, this.map.height);
    if (this.map.countryside) {
      this.collectTileBoundaries(fractions, from.x + from.z, to.x + to.z, this.map.width + this.map.height);
    }
    fractions.sort((a, b) => a - b);

    let previous = from;
    let previousFraction = 0;
    let startHeight = this.elevation(from.x, from.z);
    for (const fraction of fractions) {
      const length = (fraction - previousFraction) * distance;
      if (length < 1e-8) continue;

      const next = { x: from.x + dx * fraction, z: from.z + dz * fraction };
      if (this.ruralWater && this.isRuralWater({ x: (previous.x + next.x) / 2, z: (previous.z + next.z) / 2 })) return false;
      if (this.intersectsBuilding(previous, next)) return false;

      const endHeight = this.elevation(next.x, next.z);
      const middleHeight = this.elevation((previous.x + next.x) / 2, (previous.z + next.z) / 2);
      // Bilinear terrain inside one tile is quadratic along the segment, with its steepest slope at one of the endpoints.
      const startRise = -3 * startHeight + 4 * middleHeight - endHeight;
      const endRise = startHeight - 4 * middleHeight + 3 * endHeight;
      if (Math.max(Math.abs(startRise), Math.abs(endRise)) > length + 1e-6) return false;

      previous = next;
      previousFraction = fraction;
      startHeight = endHeight;
    }
    return true;
  }

  private collectTileBoundaries(fractions: number[], from: number, to: number, size: number): void {
    const min = Math.min(from, to);
    const max = Math.max(from, to);
    const cellSize = this.map.cellSize;
    const first = Math.floor((min + size / 2) / cellSize) + 1;
    for (let boundary = first * cellSize - size / 2; boundary < max; boundary += cellSize) {
      fractions.push((boundary - from) / (to - from));
    }
  }

  private isInsideMap(point: GroundPoint): boolean {
    return Number.isFinite(point.x) && Number.isFinite(point.z) &&
      Math.abs(point.x) <= this.map.width / 2 && Math.abs(point.z) <= this.map.height / 2;
  }

  private toGrid(point: GroundPoint): GridCoordinate {
    const { x, z } = worldToGrid(point.x, point.z, this.map.width, this.map.height, this.map.cellSize);
    return {
      x: Math.max(0, Math.min(this.columns - 1, x)),
      z: Math.max(0, Math.min(this.rows - 1, z)),
    };
  }

  private toWorld(point: GridCoordinate): GroundPoint {
    return gridToWorld(point.x, point.z, this.map.width, this.map.height, this.map.cellSize);
  }

  private groundPosition(point: GroundPoint): Vector3 {
    return new Vector3(point.x, this.elevation(point.x, point.z), point.z);
  }

  private elevation(x: number, z: number): number {
    return this.urbanRiver ? getTravelElevation(this.map, x, z) : getTerrainElevation(this.map, x, z);
  }

  private indexObstacle(building: GroundObstacle): Footprint {
    const rotation = building.rotation ?? 0;
    const footprint = { ...building, sin: Math.sin(rotation), cos: Math.cos(rotation) };
    const { start, end } = this.footprintBounds(footprint);
    for (let z = start.z; z <= end.z; z++) {
      for (let x = start.x; x <= end.x; x++) {
        const key = z * this.columns + x;
        const footprints = this.footprints.get(key);
        if (footprints) footprints.push(footprint);
        else this.footprints.set(key, [footprint]);
      }
    }
    return footprint;
  }

  private footprintBounds({ x, z, width, depth, sin, cos }: Footprint): { start: GridCoordinate; end: GridCoordinate } {
    const halfX = (Math.abs(cos) * width + Math.abs(sin) * depth) / 2;
    const halfZ = (Math.abs(sin) * width + Math.abs(cos) * depth) / 2;
    return {
      start: this.toGrid({ x: x - halfX, z: z - halfZ }),
      end: this.toGrid({ x: x + halfX, z: z + halfZ }),
    };
  }

  private intersectsBuilding(from: GroundPoint, to: GroundPoint): boolean {
    if (this.footprints.size === 0) return false;
    const start = this.toGrid({ x: Math.min(from.x, to.x), z: Math.min(from.z, to.z) });
    const end = this.toGrid({ x: Math.max(from.x, to.x), z: Math.max(from.z, to.z) });
    for (let z = start.z; z <= end.z; z++) {
      for (let x = start.x; x <= end.x; x++) {
        const footprints = this.footprints.get(z * this.columns + x);
        if (footprints?.some(footprint => intersectsFootprint(footprint, from, to))) return true;
      }
    }
    return false;
  }
}

function intersectsFootprint(footprint: Footprint, from: GroundPoint, to: GroundPoint): boolean {
  const localPoint = (point: GroundPoint): GroundPoint => {
    const x = point.x - footprint.x;
    const z = point.z - footprint.z;
    return { x: x * footprint.cos - z * footprint.sin, z: x * footprint.sin + z * footprint.cos };
  };
  const start = localPoint(from);
  const end = localPoint(to);
  let entry = 0;
  let exit = 1;
  for (const axis of ['x', 'z'] as const) {
    const half = (axis === 'x' ? footprint.width : footprint.depth) / 2;
    const step = end[axis] - start[axis];
    if (step === 0) {
      if (Math.abs(start[axis]) > half) return false;
    } else {
      const a = (-half - start[axis]) / step;
      const b = (half - start[axis]) / step;
      entry = Math.max(entry, Math.min(a, b));
      exit = Math.min(exit, Math.max(a, b));
      if (entry > exit) return false;
    }
  }
  return true;
}
