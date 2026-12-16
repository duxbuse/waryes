/**
 * MapGenerator - Procedural map generation for Stellar Siege
 *
 * Generates European-style town maps with:
 * - Roads and streets
 * - Buildings (houses, churches, factories)
 * - Natural terrain (forests, fields, rivers)
 * - Capture zones
 * - Deployment zones
 */

import type {
  GameMap,
  MapSize,
  Road,
  RoadType,
  Intersection,
  Building,
  CaptureZone,
  DeploymentZone,
  BuildingSubtype,
  LegacyBuildingType,
  EntryPoint,
  ResupplyPoint,
  TerrainCell,
  WaterBody,
  Bridge,
  Settlement,
  SettlementSize,
  LayoutType,
  TerrainFeature,
  TerrainFeatureType,
  BiomeType,
  BiomeConfig,
} from '../../data/types';
import { MAP_SIZES, mapProfile, isWideMap, captureZoneCount, ROAD_WIDTHS, ELEVATION_CONFIGS, FEATURE_PARAMS } from '../../data/types';
import { BIOME_CONFIGS, selectBiomeFromSeed } from '../../data/biomeConfigs';
import { SettlementGenerator } from './SettlementGenerator';
import { generateRiverValley, valleyObjectives } from './RiverValley';
import { generateUrbanMap } from './generateUrbanMap';
import { placeRuralObjectives, planSmallObjectives } from './ObjectiveLayout';
import { applyObjectiveTerrain } from './ObjectiveTerrain';
import { generateCountrysideMap } from '@shared/maps/countryside/generateCountrysideMap';
import { getUrbanCityProfile, type UrbanCityId, type UrbanCityProfile } from '@shared/maps/urban/urbanCityProfiles';

type MapPoint = { x: number; z: number };
type RoadBridge = Bridge & { elevation: number };
type Crossing = { river: WaterBody; point: MapPoint; segment: number; along: number };
type RoadObstacle = MapPoint & { radius: number };
type Town = RoadObstacle & Pick<Settlement, 'size' | 'layoutType' | 'entryPoints'>;

function distance(a: MapPoint, b: MapPoint): number {
  return Math.sqrt((a.x - b.x) ** 2 + (a.z - b.z) ** 2);
}

/** The grading corridor uses a nominal 20 m deck, independent of the rendered width. */
function onBridge(bridge: Bridge, x: number, z: number, halfLength: number, halfWidth: number): boolean {
  const c = Math.cos(-bridge.angle);
  const s = Math.sin(-bridge.angle);
  const dx = x - bridge.x;
  const dz = z - bridge.z;
  return Math.abs(dx * c - dz * s) < halfLength && Math.abs(dx * s + dz * c) < halfWidth;
}

function straightRoad(start: MapPoint, end: MapPoint, segments: number): MapPoint[] {
  return Array.from({ length: segments + 1 }, (_, i) => {
    const t = i / segments;
    return { x: start.x + (end.x - start.x) * t, z: start.z + (end.z - start.z) * t };
  });
}

type RuralSettlementSize = Exclude<SettlementSize, 'city'>;

interface RuralSite {
  position: MapPoint;
  score: number;
  access?: MapPoint;
}

const RURAL_FOOTPRINTS = {
  small: { hamlet: [26, 7], village: [43, 14], town: [48, 18] },
  medium: { hamlet: [36, 8], village: [71, 21], town: [132, 46] },
  large: { hamlet: [65, 8], village: [123, 23], town: [228, 78] },
} as const;

// Seeded random number generator
class SeededRandom {
  private seed: number;

  constructor(seed: number) {
    this.seed = seed;
  }

  next(): number {
    this.seed = (this.seed * 1103515245 + 12345) & 0x7fffffff;
    return this.seed / 0x7fffffff;
  }

  nextInt(min: number, max: number): number {
    return Math.floor(this.next() * (max - min + 1)) + min;
  }

  nextFloat(min: number, max: number): number {
    return this.next() * (max - min) + min;
  }

  /** Retain the original shuffle draws so existing seeds generate the same roads and zones. */
  skipShuffle(items: readonly unknown[]): void {
    for (let i = 1; i < items.length; i++) this.next();
  }
}

export class MapGenerator {
  private rng: SeededRandom;
  private seed: number;
  private size: MapSize;
  private biome: BiomeType;
  private readonly urbanCity: UrbanCityProfile | undefined;
  private readonly useCountryside: boolean;
  private biomeConfig: BiomeConfig;
  private width: number;
  private height: number;
  private cellSize: number; // meters per terrain cell (adaptive based on map size)
  private terrain: TerrainCell[][] = [];

  // Road network data
  private intersections: Intersection[] = [];

  // Water system data
  private waterBodies: WaterBody[] = [];
  private readonly riverSegments = new WeakMap<WaterBody, Map<number, number[]>>();
  private bridges: RoadBridge[] = [];
  private readonly bridgesByRoad = new Map<string, RoadBridge[]>();
  private roadIdCounter = 0;

  // Settlement system
  private settlementGenerator: SettlementGenerator;
  private settlements: Settlement[] = [];

  // Terrain features
  private terrainFeatures: TerrainFeature[] = [];

  // Elevation slope tracking
  private riverSource: { x: number; z: number } | null = null;
  private riverSinks: { x: number; z: number }[] = [];

  constructor(seed: number, size: MapSize, biomeOverride?: BiomeType, urbanCity?: UrbanCityId) {
    this.seed = seed;
    this.size = size;
    this.rng = new SeededRandom(seed);
    this.urbanCity = urbanCity && getUrbanCityProfile(urbanCity);
    this.useCountryside = !this.urbanCity && size === 'large' && biomeOverride === 'plains';

    // Select biome - use override if provided, otherwise select from seed
    this.biome = this.urbanCity ? 'cities' : biomeOverride ?? selectBiomeFromSeed(seed);
    this.biomeConfig = BIOME_CONFIGS[this.biome];

    this.settlementGenerator = new SettlementGenerator(seed);

    const sizeConfig = MAP_SIZES[size];
    this.width = sizeConfig.width;
    this.height = sizeConfig.height;

    // Adaptive cell size - larger cells for bigger maps to keep grid manageable
    // Target max ~250x250 grid = 62,500 cells for performance
    const maxGridSize = 250;
    const baseCellSize = 4;
    const maxDimension = Math.max(this.width, this.height);
    this.cellSize = Math.max(baseCellSize, Math.ceil(maxDimension / maxGridSize));
  }

  generate(): GameMap {
    if (this.useCountryside) return generateCountrysideMap(this.seed);
    if (this.biome === 'cities') return generateUrbanMap(this.seed, this.size, this.urbanCity);

    const count = captureZoneCount(this.size, this.seed);
    const map = this.generateRuralMap(count);
    if (map) return map;
    // Keep both the advertised biome and seed on deterministic retries.
    for (const offset of [0x59732db1, 0x32415f17, 0x1968d505]) {
      const retry = new MapGenerator(this.seed ^ offset, this.size, this.biome).generateRuralMap(count);
      if (retry) return { ...retry, seed: this.seed };
    }
    throw new Error(`No connected objective layout for ${this.size} ${this.biome} seed ${this.seed}`);
  }

  private generateRuralMap(count: number): GameMap | undefined {
    const terrain = isWideMap(this.size) ? this.generateValleyMap(count) : this.generateTerrainMap();
    if (!terrain) return;
    const map = this.size === 'small' ? this.populateSmallMap(terrain) : terrain;
    if (!placeRuralObjectives(map)) return;
    this.linkCaptureZonesToSettlements(map.captureZones);
    if (isWideMap(map.size)) applyObjectiveTerrain(map);
    return map;
  }

  private generateValleyMap(count: number): GameMap | undefined {
    this.initializeTerrain();
    const { seed, size, biome, width, height, cellSize, terrain } = this;
    const deploymentZones = this.generateDeploymentZones();
    const valley = generateRiverValley(seed, width, biome, terrain, deploymentZones);
    if (!valley) return;
    const { landmarks, ...plan } = valley;
    const captureZones = valleyObjectives(landmarks, count);
    this.waterBodies = plan.waterBodies;
    for (const river of this.waterBodies) this.indexRiver(river, river.width / 2 + 60);

    // Leave the crest sites exposed. Around the lower sites build real streets
    // and garrisonable buildings, keeping the road and objective entrances clear.
    this.settlements = [];
    this.settlementGenerator.reseed(seed);
    const settle = (position: MapPoint, size: 'village' | 'town' | 'hamlet', angle: number) => {
      const footprint = size === 'town' ? { radius: 170, buildingLimit: 42 }
        : size === 'village' ? { radius: 108, buildingLimit: 20 } : { radius: 74, buildingLimit: 9 };
      const settlement = this.settlementGenerator.generate(position, size, 'organic', angle, 1, {
        minX: -width / 2, maxX: width / 2, minZ: -height / 2, maxZ: height / 2,
      }, undefined, undefined, footprint);
      // Keep the closest navigation column connected to the flag, even
      // when one large-map cell contains an entire village.
      const approach = (Math.floor((position.x + width / 2) / cellSize) + .5) * cellSize - width / 2;
      settlement.buildings = settlement.buildings.filter(b => {
        const radius = Math.hypot(b.width, b.depth) / 2;
        if (size !== 'hamlet' && (Math.abs(b.x - approach) < radius + 5 ||
          distance(b, position) < radius + 17)) return false;
        if (plan.bridges.some(deck => Math.abs(b.x - deck.x) < deck.width / 2 + radius &&
          Math.abs(b.z - deck.z) < deck.length / 2 + 20 + radius)) return false;
        return !this.isBuildingOnWater(b) && !this.isBuildingOnRoad(b, plan.roads);
      });
      settlement.streets = settlement.streets.filter(road => road.points.every(p => !this.isOnWater(p.x, p.z)));
      if (settlement.buildings.length >= 3) {
        this.levelSite(position, settlement.radius);
        this.settlements.push(settlement);
      }
    };
    for (const { x, z, type, town } of landmarks) {
      if (type === 'radio_tower') this.levelSite({ x, z }, 30);
      else settle({ x, z }, town ? 'town' : 'village', Math.atan2(-z, -x));
    }
    // One minor settlement per long link, away from deployments and the wet banks.
    for (const road of plan.roads) {
      if (road.points.length < 4) continue;
      const k = Math.floor(road.points.length / 2);
      const a = road.points[k - 1]!, b = road.points[k]!;
      const position = { x: (a.x + b.x) / 2, z: (a.z + b.z) / 2 };
      if (Math.abs(position.z) > height * .37 || this.getElevationAt(position.x, position.z) < cellSize * .25 ||
        landmarks.some(q => distance(q, position) < width * .048) ||
        this.settlements.some(s => distance(s.position, position) < width * .04)) continue;
      settle(position, 'hamlet', Math.atan2(b.z - a.z, b.x - a.x) + Math.PI / 2);
    }
    const { settlements } = this;
    const buildings = settlements.flatMap(site => site.buildings);
    const roads = plan.roads.concat(settlements.flatMap(site => site.streets));
    return {
      seed, size, biome, width, height, cellSize, terrain, ...plan, captureZones, roads, settlements, buildings,
      intersections: [], deploymentZones, entryPoints: this.generateEntryPoints(deploymentZones, roads),
      resupplyPoints: this.generateResupplyPoints(deploymentZones, roads), baseElevation: 0,
      maxElevation: Math.max(...terrain.map(row => Math.max(...row.map(cell => cell.elevation)))),
    };
  }

  // Level all triangles under a site. Limit the cut into the hillside with
  // a sloped shoulder and never raise the riverbed or a bridge landing.
  private levelSite(p: MapPoint, radius: number) {
    const step = this.cellSize;
    const cx = (p.x + this.width / 2) / step, cz = (p.z + this.height / 2) / step;
    const pad = radius / step + 1;
    const limits = [];
    let level = this.getElevationAt(p.x, p.z);
    for (let z = Math.floor(cz - pad - 5); z <= cz + pad + 5; z++) {
      for (let x = Math.floor(cx - pad - 5); x <= cx + pad + 5; x++) {
        const cell = this.terrain[z]?.[x];
        if (!cell) continue;
        const margin = Math.max(0, Math.max(Math.abs(x - cx), Math.abs(z - cz)) - pad);
        const rise = margin * step * .52;
        if (cell.elevation === 0) level = Math.min(level, rise);
        limits.push({ cell, rise });
      }
    }
    for (const { cell, rise } of limits) {
      cell.elevation = Math.max(level - rise, Math.min(level + rise, cell.elevation));
    }
  }

  private generateTerrainMap(): GameMap {
    // Reset water system data
    this.waterBodies = [];
    this.bridges = [];
    this.bridgesByRoad.clear();
    this.settlements = [];
    this.settlementGenerator.reseed(this.seed);

    const objectives = this.size === 'small' ? planSmallObjectives(this.width) : undefined;
    this.initializeTerrain();
    const deploymentZones = this.generateDeploymentZones();
    this.generateTerrainFeatures(deploymentZones);
    this.generateElevation();
    this.smoothElevationTransitions();
    this.generateWaterBodies(deploymentZones);

    if (this.size === 'small') this.generateSmallMapCore();
    else this.placeRuralSettlements(deploymentZones);
    this.filterBuildingsOnWater();

    // Grade the regional network before attaching each settlement's streets.
    const roads = this.generateRoads();
    this.createBridgesForRoads(roads);
    this.createBridgesForRoadCrossings(roads);
    this.gradeTerrainAroundRoads(roads);
    const streets = this.settlements.flatMap(settlement => settlement.streets);
    roads.push(...this.filterOverlappingStreets(streets, roads));
    this.filterBuildingsOnRoads(roads);

    const captureZones = objectives ?? this.generateCaptureZones(deploymentZones, roads);
    if (!objectives) this.linkCaptureZonesToSettlements(captureZones);
    const buildings = this.settlements.flatMap(settlement => settlement.buildings);
    buildings.push(...this.generateRoadBuildings(roads, buildings));
    this.generatePonds(buildings);
    this.generateFarmFields(buildings);
    this.generateNaturalTerrain(roads, buildings);
    this.updateTerrainWithFeatures(roads, buildings);
    const entryPoints = this.generateEntryPoints(deploymentZones, roads);
    const resupplyPoints = this.generateResupplyPoints(deploymentZones, roads);

    // The original elevation range includes sea level and precedes the final bank smoothing.
    let baseElevation = 0;
    let maxElevation = 0;
    for (const row of this.terrain) {
      for (const cell of row) {
        baseElevation = Math.min(baseElevation, cell.elevation);
        maxElevation = Math.max(maxElevation, cell.elevation);
      }
    }
    this.smoothWaterBankElevations();

    const { seed, size, biome, width, height, cellSize, terrain, intersections, settlements,
      waterBodies, bridges, terrainFeatures } = this;
    return {
      seed, size, biome, width, height, cellSize, terrain, roads, intersections, buildings, settlements,
      captureZones, deploymentZones, entryPoints, resupplyPoints, waterBodies, bridges, terrainFeatures,
      baseElevation, maxElevation,
    };
  }

  private populateSmallMap(map: GameMap): GameMap {
    // Infill follows the existing approaches and keeps the deployment and capture areas usable.
    const firstNew = this.settlements.length;
    this.placeRuralSettlements(map.deploymentZones, map);
    const added = this.settlements.slice(firstNew);
    const roads = added.flatMap(settlement => settlement.streets);
    const buildings = added.flatMap(settlement => settlement.buildings);
    this.updateTerrainWithFeatures(roads, buildings);
    return { ...map, roads: [...map.roads, ...roads], buildings: [...map.buildings, ...buildings] };
  }

  private placeRuralSettlements(deployment: readonly DeploymentZone[], smallMap?: GameMap): void {
    const density = this.biomeConfig.settlementDensity;
    const count = this.size === 'small' ? 2 : this.size === 'medium'
      ? 4 + Math.round(3 * density) : 9 + Math.round(10 * density);
    const allowsTown = this.biomeConfig.settlementTypes.includes('town');
    const allowsHamlet = this.biomeConfig.settlementTypes.includes('hamlet');
    const random = new SeededRandom(this.seed ^ 0x409bfcd1);
    const sites: MapPoint[] = [];
    const spacing = Math.max(9, this.width / 24);
    for (let z = -this.height / 2 + spacing; z < this.height / 2 - spacing; z += spacing) {
      for (let x = -this.width / 2 + spacing; x < this.width / 2 - spacing; x += spacing) {
        sites.push({ x: x + random.nextFloat(-0.32, 0.32) * spacing, z: z + random.nextFloat(-0.32, 0.32) * spacing });
      }
    }

    for (let i = this.settlements.length; i < count; i++) {
      const primary = i === 0;
      const preferred = primary && allowsTown && !smallMap ? 'town'
        : !primary && allowsHamlet && i % 2 === 1 ? 'hamlet' : 'village';
      const choices: RuralSettlementSize[] = preferred === 'town' ? ['town', 'village']
        : preferred === 'village' && allowsHamlet ? ['village', 'hamlet'] : [preferred];
      for (const size of choices) {
        if (this.placeRuralSettlement(sites, size, deployment, smallMap)) break;
      }
    }
  }

  private placeRuralSettlement(
    points: readonly MapPoint[], size: RuralSettlementSize, deployment: readonly DeploymentZone[], smallMap?: GameMap,
  ): boolean {
    const [radius, buildingLimit] = RURAL_FOOTPRINTS[mapProfile(this.size)][size];
    const candidates = points.flatMap(position => {
      const site = this.scoreRuralSite(position, radius, deployment, smallMap);
      return site ? [site] : [];
    }).sort((a, b) => b.score - a.score);

    for (const { position, access } of candidates.slice(0, 12)) {
      const direction = access ?? { x: 0, z: 0 };
      const mainAxis = Math.atan2(direction.z - position.z, direction.x - position.x);
      const settlement = this.settlementGenerator.generate(position, size, 'organic', mainAxis, 1, {
        minX: -this.width / 2 + 5, maxX: this.width / 2 - 5,
        minZ: -this.height / 2 + 5, maxZ: this.height / 2 - 5,
      }, undefined, undefined, { radius, buildingLimit });

      const entry = settlement.entryPoints[0];
      if (access && entry) {
        const type = entry.roadType;
        settlement.streets.push({
          id: `${settlement.id}_access`, type, width: ROAD_WIDTHS[type],
          points: [access, { x: entry.x, z: entry.z }],
        });
      }

      const otherBuildings = smallMap && [
        ...smallMap.buildings,
        ...this.settlements.flatMap(site => site.buildings),
      ];
      const roads = smallMap ? [...smallMap.roads, ...settlement.streets] : settlement.streets;
      settlement.buildings = settlement.buildings.filter(building => {
        const extent = Math.hypot(building.width, building.depth) / 2;
        if (deployment.some(zone => building.x + extent > zone.minX && building.x - extent < zone.maxX
          && building.z + extent > zone.minZ && building.z - extent < zone.maxZ)) return false;
        if (this.isBuildingOnWater(building) || this.isBuildingOnRoad(building, roads)) return false;
        if (!otherBuildings || !smallMap) return true;

        return !otherBuildings.some(other => Math.hypot(other.x - building.x, other.z - building.z)
          < extent + Math.hypot(other.width, other.depth) / 2 + 2)
          && !smallMap.captureZones.some(zone => Math.hypot(
            (zone.objectiveX ?? zone.x) - building.x, (zone.objectiveZ ?? zone.z) - building.z,
          ) < extent + 12);
      });
      if (settlement.buildings.length < 3) continue;
      this.settlements.push(settlement);
      return true;
    }
    return false;
  }

  private scoreRuralSite(
    position: MapPoint, radius: number, deployment: readonly DeploymentZone[], map?: GameMap,
  ): RuralSite | undefined {
    const { x, z } = position;
    const extent = radius + 7;
    if (Math.abs(x) + extent >= this.width / 2 || Math.abs(z) + extent >= this.height / 2) return;
    if (deployment.some(zone => x + extent > zone.minX && x - extent < zone.maxX
      && z + extent > zone.minZ && z - extent < zone.maxZ)) return;

    let clearance = Infinity;
    for (const settlement of this.settlements) {
      clearance = Math.min(clearance, Math.hypot(x - settlement.position.x, z - settlement.position.z) - settlement.radius);
    }
    if (clearance < radius + Math.max(13, this.width * 0.029)) return;

    if (!this.isDrySettlementPoint(x, z)) return;
    const centerElevation = this.getElevationAt(x, z);
    let minimum = centerElevation;
    let maximum = centerElevation;
    for (const band of [0.5, 0.98]) {
      for (let i = 0; i < 8; i++) {
        const angle = i * Math.PI / 4;
        const sx = x + Math.cos(angle) * radius * band;
        const sz = z + Math.sin(angle) * radius * band;
        if (!this.isDrySettlementPoint(sx, sz)) return;
        const elevation = this.getElevationAt(sx, sz);
        minimum = Math.min(minimum, elevation);
        maximum = Math.max(maximum, elevation);
      }
    }
    const relief = maximum - minimum;
    if (relief > Math.min(26, radius * 0.35 + 5)) return;

    const score = (Number.isFinite(clearance) ? Math.min(clearance / this.width, 0.65) * 22
      : -Math.hypot(x, z) / this.width * 10) - 17 * relief / radius;
    if (!map) return { position, score };
    const access = this.findRuralAccess(position, radius, map.roads);
    return access && { position, access, score: score - Math.hypot(x - access.x, z - access.z) / radius };
  }

  private isDrySettlementPoint(x: number, z: number): boolean {
    const cell = this.getTerrainAt(x, z);
    return !!cell && cell.type !== 'water' && cell.type !== 'river';
  }

  private findRuralAccess(site: MapPoint, radius: number, roads: readonly Road[]): MapPoint | undefined {
    let result: MapPoint | undefined;
    let nearest = radius + 45;
    for (const road of roads) {
      if (road.type === 'bridge') continue;
      for (let i = 1; i < road.points.length; i++) {
        const a = road.points[i - 1]!;
        const b = road.points[i]!;
        const point = this.projectToSegment(site, a, b);
        const distance = Math.hypot(site.x - point.x, site.z - point.z);
        if (distance < radius * 0.60 + road.width / 2) return;
        if (distance < radius + road.width / 2 || distance >= nearest) continue;
        const steps = Math.ceil((distance - radius) / 5);
        let dry = true;
        for (let j = 0; j <= steps; j++) {
          const ratio = ((distance - radius) / distance) * (j / steps);
          if (!this.isDrySettlementPoint(point.x + (site.x - point.x) * ratio, point.z + (site.z - point.z) * ratio)) {
            dry = false;
            break;
          }
        }
        if (!dry) continue;
        nearest = distance;
        result = point;
      }
    }
    return result;
  }

  private projectToSegment(point: MapPoint, start: MapPoint, end: MapPoint): MapPoint {
    const dx = end.x - start.x;
    const dz = end.z - start.z;
    const t = Math.max(0, Math.min(1, ((point.x - start.x) * dx + (point.z - start.z) * dz) / (dx * dx + dz * dz || 1)));
    return { x: start.x + t * dx, z: start.z + t * dz };
  }

  // Keep the original road layout for small seeds. Compact infill follows later.
  private generateSmallMapCore(): void {
    const roll = this.rng.next();
    let towns = 0;
    let villages = 0;
    let hamlets = 0;
    if (roll < 0.2) {
      hamlets = 2 + Math.floor(this.rng.next() * 2);
    } else if (roll < 0.85) {
      villages = 1 + Math.floor(this.rng.next() * 2);
      hamlets = 1 + Math.floor(this.rng.next() * 2);
    } else {
      towns = 1;
      hamlets = 1 + Math.floor(this.rng.next() * 2);
    }

    const sizes: SettlementSize[] = [];
    const distribution = { town: towns, village: villages, hamlet: hamlets } as const;
    for (const size of ['town', 'village', 'hamlet'] as const) {
      if (!this.biomeConfig.settlementTypes.includes(size)) continue;
      const count = Math.floor(distribution[size] * this.biomeConfig.settlementDensity);
      for (let i = 0; i < count; i++) sizes.push(size);
    }

    const positions = this.getSmallMapCorePositions(sizes.length);
    // These draws preserve the seeded legacy road layout.
    this.rng.skipShuffle(positions);
    this.rng.skipShuffle(sizes);

    for (const [index, size] of sizes.entries()) {
      const pos = positions[index];
      if (!pos) break;

      const normalizedDistance = Math.hypot(pos.x, pos.z) / (Math.min(this.width, this.height) / 2);
      let layoutType: LayoutType | undefined;
      if (normalizedDistance < 0.3) layoutType = this.rng.next() < 0.7 ? 'organic' : undefined;
      else if (normalizedDistance > 0.7) layoutType = this.rng.next() < 0.5 ? 'grid' : undefined;

      const settlement = this.settlementGenerator.generate(
        pos, size, layoutType, Math.atan2(-pos.z, -pos.x), 1,
        { minX: -this.width / 2 + 10, maxX: this.width / 2 - 10, minZ: -this.height / 2 + 10, maxZ: this.height / 2 - 10 },
        this.terrain, this.waterBodies,
      );
      if (this.isTerrainSuitableForSettlement(pos.x, pos.z, settlement.radius)) this.settlements.push(settlement);
    }
  }

  /**
   * Check if terrain at position is suitable for a settlement
   * Requirements: slope < 15%, elevation variance < 10m within footprint
   */
  private isTerrainSuitableForSettlement(
    worldX: number,
    worldZ: number,
    radius: number
  ): boolean {
    // Sample elevation at several points within the settlement footprint
    const samples: number[] = [];
    const numSamples = 16; // Sample at 16 points in a circle

    for (let i = 0; i < numSamples; i++) {
      const angle = (i / numSamples) * Math.PI * 2;
      const sampleX = worldX + Math.cos(angle) * radius;
      const sampleZ = worldZ + Math.sin(angle) * radius;

      const elevation = this.getElevationAt(sampleX, sampleZ);
      samples.push(elevation);
    }

    // Add center point
    samples.push(this.getElevationAt(worldX, worldZ));

    // Check elevation variance (max 10m change)
    const maxAllowedVariance = 10;
    const minElevation = Math.min(...samples);
    const maxElevation = Math.max(...samples);
    const elevationVariance = maxElevation - minElevation;

    if (elevationVariance > maxAllowedVariance) {
      return false; // Too steep/varied
    }

    // Check average slope (should be < 15% = 8.5 degrees)
    const avgSlope = elevationVariance / radius;
    const maxSlope = 0.15; // 15% grade

    return avgSlope < maxSlope;
  }

  /**
   * Get elevation at a world position using bilinear interpolation
   */
  public getElevationAt(worldX: number, worldZ: number): number {
    // Convert world coords to grid coords
    const gridX = (worldX + this.width / 2) / this.cellSize;
    const gridZ = (worldZ + this.height / 2) / this.cellSize;

    // Get the four surrounding grid cells
    const x0 = Math.floor(gridX);
    const z0 = Math.floor(gridZ);
    const x1 = x0 + 1;
    const z1 = z0 + 1;

    // Clamp to terrain bounds
    const cols = this.terrain[0]!.length;
    const rows = this.terrain.length;
    const cx0 = Math.max(0, Math.min(cols - 1, x0));
    const cx1 = Math.max(0, Math.min(cols - 1, x1));
    const cz0 = Math.max(0, Math.min(rows - 1, z0));
    const cz1 = Math.max(0, Math.min(rows - 1, z1));

    // Get elevations at corners
    const e00 = this.terrain[cz0]![cx0]!.elevation;
    const e10 = this.terrain[cz0]![cx1]!.elevation;
    const e01 = this.terrain[cz1]![cx0]!.elevation;
    const e11 = this.terrain[cz1]![cx1]!.elevation;

    // Bilinear interpolation
    const fx = gridX - x0;
    const fz = gridZ - z0;

    const e0 = e00 * (1 - fx) + e10 * fx;
    const e1 = e01 * (1 - fx) + e11 * fx;

    return e0 * (1 - fz) + e1 * fz;
  }

  /**
   * Get positions for settlements
   */
  private getSmallMapCorePositions(count: number): Array<{ x: number; z: number }> {
    const positions: Array<{ x: number; z: number }> = [];

    // Central position (for main town/city)
    const centerOffset = Math.max(20, this.width * 0.03);
    positions.push({
      x: this.rng.nextFloat(-centerOffset, centerOffset),
      z: this.rng.nextFloat(-centerOffset, centerOffset),
    });

    // Distributed positions in a circle
    const numRings = Math.ceil((count - 1) / 6);
    let remaining = count - 1;

    for (let ring = 1; ring <= numRings && remaining > 0; ring++) {
      const ringRadius = (ring / (numRings + 1)) * Math.min(this.width, this.height) / 2 * 0.8;
      const numInRing = Math.min(remaining, 4 + ring * 2);

      for (let i = 0; i < numInRing && remaining > 0; i++) {
        const angle = (i / numInRing) * Math.PI * 2 + this.rng.nextFloat(-0.3, 0.3);
        const dist = ringRadius * this.rng.nextFloat(0.8, 1.2);

        // Check minimum distance from existing positions
        const x = Math.cos(angle) * dist;
        const z = Math.sin(angle) * dist;

        let tooClose = false;
        for (const existing of positions) {
          const d = Math.sqrt((x - existing.x) ** 2 + (z - existing.z) ** 2);
          if (d < 400) { // Minimum 400m between settlements to preventing merging/overlaps
            tooClose = true;
            break;
          }
        }

        if (!tooClose) {
          positions.push({ x, z });
          remaining--;
        }
      }
    }

    return positions;
  }

  /**
   * Link capture zones to nearest settlements
   */
  private linkCaptureZonesToSettlements(captureZones: CaptureZone[]): void {
    for (const zone of captureZones) {
      let nearestSettlement: Settlement | null = null;
      let nearestDist = Infinity;

      for (const settlement of this.settlements) {
        const dx = zone.x - settlement.position.x;
        const dz = zone.z - settlement.position.z;
        const dist = Math.sqrt(dx * dx + dz * dz);

        if (dist < nearestDist && dist < settlement.radius * 1.5) {
          nearestDist = dist;
          nearestSettlement = settlement;
        }
      }

      if (nearestSettlement && nearestSettlement.captureZoneId !== 'zone_settlement') {
        nearestSettlement.captureZoneId = zone.id;
        if (this.waterBodies[0]?.sectionStep) nearestSettlement.name = zone.name;
      }
    }
  }

  /**
   * Generate buildings along roads (outside of settlements)
   */
  private generateRoadBuildings(roads: Road[], existingBuildings: Building[]): Building[] {
    const buildings: Building[] = [];

    for (const road of roads) {
      // Skip settlement internal streets
      if (road.id?.includes('settlement')) continue;

      const roadBuildings = this.generateRoadBuildingsForRoad(road);
      buildings.push(...roadBuildings);
    }

    return this.removeOverlappingBuildings([...existingBuildings, ...buildings])
      .filter(b => !existingBuildings.includes(b));
  }

  /**
   * Generate buildings along a single road
   */
  private generateRoadBuildingsForRoad(road: Road): Building[] {
    const buildings: Building[] = [];

    // Place buildings along road at intervals
    for (let i = 0; i < road.points.length - 1; i++) {
      const p1 = road.points[i]!;
      const p2 = road.points[i + 1]!;

      const dx = p2.x - p1.x;
      const dz = p2.z - p1.z;
      const length = Math.sqrt(dx * dx + dz * dz);
      const numBuildings = Math.floor(length / Math.max(40, this.cellSize * 2));

      for (let j = 0; j < numBuildings; j++) {
        const t = (j + 0.5) / numBuildings;
        const x = p1.x + dx * t;
        const z = p1.z + dz * t;

        // Check map bounds
        if (Math.abs(x) > this.width / 2 - 15 || Math.abs(z) > this.height / 2 - 15) {
          continue;
        }

        // Check if inside any settlement
        let insideSettlement = false;
        for (const settlement of this.settlements) {
          const sdx = x - settlement.position.x;
          const sdz = z - settlement.position.z;
          if (Math.sqrt(sdx * sdx + sdz * sdz) < settlement.radius) {
            insideSettlement = true;
            break;
          }
        }
        if (insideSettlement) continue;

        // Perpendicular offset
        const perpX = -dz / length;
        const perpZ = dx / length;
        const offset = this.rng.nextFloat(15, 25) * (this.rng.next() > 0.5 ? 1 : -1);

        if (this.rng.next() > 0.6) {
          const typeRoll = this.rng.next();
          let subtype: BuildingSubtype = 'detached_house';
          let bWidth = 12;
          let bDepth = 12;
          let bHeight = 4;
          let bType: LegacyBuildingType = 'house';

          if (typeRoll > 0.9) {
            subtype = 'small_factory';
            bWidth = 20; bDepth = 30; bHeight = 8; bType = 'factory';
          } else if (typeRoll > 0.8) {
            subtype = 'warehouse';
            bWidth = 20; bDepth = 25; bHeight = 6; bType = 'factory';
          } else if (typeRoll > 0.7) {
            subtype = 'gas_station';
            bWidth = 15; bDepth = 12; bHeight = 4; bType = 'shop';
          } else if (typeRoll > 0.6) {
            subtype = 'shop';
            bWidth = 10; bDepth = 12; bHeight = 6; bType = 'shop';
          }

          const building: Building = {
            x: x + perpX * offset,
            z: z + perpZ * offset,
            width: bWidth,
            depth: bDepth,
            height: bHeight,
            type: bType,
            subtype: subtype,
            garrisonCapacity: Math.max(2, Math.min(5, Math.floor(Math.sqrt(bWidth * bDepth) / 5))),
            defenseBonus: 0.5,
            stealthBonus: 0.5,
          };
          buildings.push(building);
        }
      }
    }

    return buildings;
  }

  private initializeTerrain(): void {
    const cols = Math.ceil(this.width / this.cellSize);
    const rows = Math.ceil(this.height / this.cellSize);
    this.terrain = Array.from({ length: rows }, () =>
      Array.from({ length: cols }, () => ({ type: 'field', elevation: 0, cover: 'light' })),
    );
  }

  /**
   * Generate terrain features (hills, mountains, valleys, etc.) based on map size
   */
  private generateTerrainFeatures(deploymentZones: DeploymentZone[]): void {
    const config = ELEVATION_CONFIGS[mapProfile(this.size)];

    // Apply biome elevation feature weights (override base config)
    const featureChances = { ...config.featureChances };
    for (const [featureType, weight] of Object.entries(this.biomeConfig.elevationFeatureWeights)) {
      if (weight !== undefined) {
        featureChances[featureType as TerrainFeatureType] = weight;
      }
    }

    // Determine number of features to place (random within range)
    let featureCount = Math.floor(
      this.rng.nextFloat(config.featureCount.min, config.featureCount.max + 1)
    );

    // Calculate deployment zone buffer (scaled to map size)
    const deploymentBuffer = Math.max(50, Math.max(this.width, this.height) * 0.1);

    // Map edge margin (10% of smallest dimension)
    const edgeMargin = Math.min(this.width, this.height) * 0.1;

    // Mountain biome uses special distributed placement to avoid center clustering
    if (this.biome === 'mountains') {
      // Reduce deployment buffer for mountain biome to allow more placement (mountains can be near deployment zones)
      const mountainDeploymentBuffer = deploymentBuffer * 0.5;
      this.createDistributedMountainRanges(deploymentZones, mountainDeploymentBuffer, edgeMargin);
      return;
    }

    // Guaranteed features for specific biomes
    if (this.biome === 'mesa') {
      // Always generate at least one plateau for mesa
      const plateau = this.createTerrainFeature(
        'plateau',
        deploymentZones,
        deploymentBuffer,
        edgeMargin
      );

      if (plateau) {
        this.terrainFeatures.push(plateau);

        // ALWAYS create a cluster for the main plateau
        const clusterMembers = this.createFeatureCluster(
          plateau,
          'plateau',
          deploymentZones,
          deploymentBuffer,
          edgeMargin
        );
        this.terrainFeatures.push(...clusterMembers);

        // Count this towards the total feature count
        featureCount = Math.max(0, featureCount - 1);
      }
    }

    // Try to place each remaining feature
    for (let i = 0; i < featureCount; i++) {
      const featureType = this.selectFeatureType(featureChances);
      const feature = this.createTerrainFeature(
        featureType,
        deploymentZones,
        deploymentBuffer,
        edgeMargin
      );

      if (feature) {
        this.terrainFeatures.push(feature);

        // Create clusters for plateaus (mesa regions) and mountains (mountain ranges)
        if (featureType === 'plateau' || featureType === 'mountain') {
          const clusterMembers = this.createFeatureCluster(
            feature,
            featureType,
            deploymentZones,
            deploymentBuffer,
            edgeMargin
          );
          this.terrainFeatures.push(...clusterMembers);
        }
      }
    }
  }

  /**
   * Create distributed mountain ranges across multiple map regions
   * Prevents all mountains from clustering in the center by placing ranges in different strategic areas
   */
  private createDistributedMountainRanges(
    deploymentZones: DeploymentZone[],
    deploymentBuffer: number,
    edgeMargin: number
  ): void {
    // Instead of fixed regions, use a more natural approach:
    // 1. Scatter anchor mountains with bias away from center
    // 2. Create ranges around successful anchors
    // 3. Add standalone mountains in gaps

    // Determine how many mountain ranges to create (5-8 ranges for proper mountain biome)
    const numRanges = Math.floor(this.rng.nextFloat(5, 9));

    const halfWidth = this.width / 2;
    const halfHeight = this.height / 2;

    // Create mountain ranges with natural scatter
    for (let i = 0; i < numRanges; i++) {
      // Use rejection sampling to bias placement away from center
      let x = 0, z = 0;
      let attempts = 0;
      const maxAttempts = 100;

      while (attempts < maxAttempts) {
        // Random position across entire map
        x = this.rng.nextFloat(-halfWidth * 0.9, halfWidth * 0.9);
        z = this.rng.nextFloat(-halfHeight * 0.9, halfHeight * 0.9);

        // Calculate distance from center (normalized 0-1)
        const distFromCenter = Math.sqrt((x / halfWidth) ** 2 + (z / halfHeight) ** 2);

        // Bias: prefer positions further from center (60%+ distance from center)
        // Accept with probability based on distance
        const acceptProbability = Math.max(0.2, distFromCenter);
        if (this.rng.next() < acceptProbability) {
          break; // Accept this position
        }
        attempts++;
      }

      // Try to place an anchor mountain at this position
      const anchor = this.createMountainAtPosition(
        x,
        z,
        deploymentZones,
        deploymentBuffer,
        edgeMargin
      );

      if (anchor) {
        this.terrainFeatures.push(anchor);

        // Create a cluster (range) around this anchor
        const clusterMembers = this.createFeatureCluster(
          anchor,
          'mountain',
          deploymentZones,
          deploymentBuffer,
          edgeMargin
        );
        this.terrainFeatures.push(...clusterMembers);
      } else {
        console.warn(`[MapGen] Failed to place anchor mountain ${i + 1}`);
      }
    }

    // Add standalone mountains (50-70% of total mountain count)
    // These are scattered across the map without clustering
    const totalMountains = this.terrainFeatures.filter(f => f.type === 'mountain').length;
    const targetStandalone = Math.floor(totalMountains * this.rng.nextFloat(0.5, 0.7));

    let standalonesCreated = 0;
    const maxStandaloneAttempts = targetStandalone * 10; // Allow many attempts
    let standaloneAttempts = 0;

    while (standalonesCreated < targetStandalone && standaloneAttempts < maxStandaloneAttempts) {
      standaloneAttempts++;

      // Random position with slight bias away from center
      const x = this.rng.nextFloat(-halfWidth * 0.9, halfWidth * 0.9);
      const z = this.rng.nextFloat(-halfHeight * 0.9, halfHeight * 0.9);

      const standalone = this.createMountainAtPosition(
        x,
        z,
        deploymentZones,
        deploymentBuffer,
        edgeMargin
      );

      if (standalone) {
        this.terrainFeatures.push(standalone);
        standalonesCreated++;
      }
    }



    // Also add some other terrain features for variety (hills, ridges, valleys)
    const config = ELEVATION_CONFIGS[mapProfile(this.size)];
    const otherFeatureCount = Math.floor(this.rng.nextFloat(config.featureCount.min, config.featureCount.max + 1));

    for (let i = 0; i < otherFeatureCount; i++) {
      // Select non-mountain features
      const featureTypes: TerrainFeatureType[] = ['hill', 'ridge', 'valley', 'plains'];
      const featureType = featureTypes[Math.floor(this.rng.next() * featureTypes.length)]!;

      const feature = this.createTerrainFeature(
        featureType,
        deploymentZones,
        deploymentBuffer,
        edgeMargin
      );

      if (feature) {
        this.terrainFeatures.push(feature);
      }
    }
  }

  /**
   * Create a mountain at a specific position
   */
  private createMountainAtPosition(
    targetX: number,
    targetZ: number,
    deploymentZones: DeploymentZone[],
    deploymentBuffer: number,
    edgeMargin: number
  ): TerrainFeature | null {
    const featureParams = FEATURE_PARAMS['mountain'];

    // Scale radius with map size
    const mapScale = Math.max(this.width, this.height) / 1000;
    const radiusScale = featureParams.radiusScaleWithMap ? Math.max(1, mapScale) : 1;

    const radius = this.rng.nextFloat(
      featureParams.radiusRange.min * radiusScale,
      featureParams.radiusRange.max * radiusScale
    );

    // Try positions near the target with some variance
    const maxAttempts = 50;
    for (let attempt = 0; attempt < maxAttempts; attempt++) {
      // Add some randomness around target position (within 100m)
      const variance = 100;
      const x = targetX + this.rng.nextFloat(-variance, variance);
      const z = targetZ + this.rng.nextFloat(-variance, variance);

      // Check map bounds with reduced edge margin
      const effectiveMargin = edgeMargin * 0.5;
      if (Math.abs(x) > this.width / 2 - effectiveMargin - radius ||
        Math.abs(z) > this.height / 2 - effectiveMargin - radius) {
        continue;
      }

      // Check deployment zones
      if (!this.isPositionValidForFeature(x, z, radius, deploymentZones, deploymentBuffer)) {
        continue;
      }

      // Check spacing - allow up to 50% overlap for realistic ranges
      let tooClose = false;
      for (const existing of this.terrainFeatures) {
        const dx = x - existing.x;
        const dz = z - existing.z;
        const dist = Math.sqrt(dx * dx + dz * dz);

        // Mountains can overlap up to 50% (so minimum distance is 50% of combined radii)
        // This creates realistic mountain ranges with overlapping peaks
        const minDist = (radius + existing.params.radius) * 0.5;

        if (dist < minDist) {
          tooClose = true;
          break;
        }
      }

      if (tooClose) continue;

      // Valid position found! Create the mountain
      let elevationDelta = this.rng.nextFloat(
        featureParams.elevationRange.min,
        featureParams.elevationRange.max
      );

      // If there are mountains on the plains biome, they are never more than 50% the max height
      if (this.biome === 'plains') {
        elevationDelta *= 0.5;
      }

      const params: any = {
        elevationDelta,
        radius,
        falloffExponent: 2,
        peakSharpness: this.rng.nextFloat(0.3, 0.7),
      };

      params.falloffExponent = this.rng.nextFloat(1.8, 2.5);

      return {
        id: `mountain_${this.terrainFeatures.length}`,
        type: 'mountain',
        x,
        z,
        params,
      };
    }

    // Failed to find valid position
    return null;
  }

  /**
   * Create a cluster of similar features around an anchor feature
   * Used to create mesa regions (clustered plateaus) and mountain ranges (clustered mountains)
   */
  private createFeatureCluster(
    anchor: TerrainFeature,
    type: TerrainFeatureType,
    deploymentZones: DeploymentZone[],
    deploymentBuffer: number,
    edgeMargin: number
  ): TerrainFeature[] {
    const clusterMembers: TerrainFeature[] = [];

    // Number of cluster members (4-7 additional features for mountain ranges)
    const memberCount = Math.floor(this.rng.nextFloat(4, 8));

    // Cluster radius - how far cluster members can be from anchor
    // Larger for plateaus (mesas are spread out), tighter for mountains
    const clusterRadiusMultiplier = type === 'plateau' ? this.rng.nextFloat(2.5, 4.5) : this.rng.nextFloat(1.8, 3.5);
    const clusterRadius = anchor.params.radius * clusterRadiusMultiplier;

    for (let i = 0; i < memberCount; i++) {
      // Try to place cluster member near anchor
      const maxAttempts = 20;
      for (let attempt = 0; attempt < maxAttempts; attempt++) {
        // Random position within cluster radius
        const angle = this.rng.nextFloat(0, Math.PI * 2);
        const distance = this.rng.nextFloat(anchor.params.radius * 0.8, clusterRadius);
        const x = anchor.x + Math.cos(angle) * distance;
        const z = anchor.z + Math.sin(angle) * distance;

        // Size variation - cluster members can be 60%-120% of anchor size
        const sizeVariation = this.rng.nextFloat(0.6, 1.2);
        const radius = anchor.params.radius * sizeVariation;

        // Check if position is within map bounds with edge margin
        if (Math.abs(x) > this.width / 2 - edgeMargin - radius ||
          Math.abs(z) > this.height / 2 - edgeMargin - radius) {
          continue;
        }

        // Check if position is valid (deployment zones)
        if (!this.isPositionValidForFeature(x, z, radius, deploymentZones, deploymentBuffer)) {
          continue;
        }

        // Check spacing with existing features (more lenient for cluster members)
        let tooClose = false;
        for (const existing of [...this.terrainFeatures, ...clusterMembers]) {
          const dx = x - existing.x;
          const dz = z - existing.z;
          const dist = Math.sqrt(dx * dx + dz * dz);

          // For cluster members, allow closer spacing (30% of combined radii instead of 50%)
          const minDist = (radius + existing.params.radius) * 0.3;

          if (dist < minDist) {
            tooClose = true;
            break;
          }
        }

        if (tooClose) continue;

        // Valid position found! Create cluster member with variation
        const elevationVariation = this.rng.nextFloat(0.8, 1.1);
        const elevationDelta = anchor.params.elevationDelta * elevationVariation;

        const params: any = {
          elevationDelta,
          radius,
          falloffExponent: anchor.params.falloffExponent,
        };

        // Copy type-specific parameters with variation
        if (type === 'plateau') {
          params.angle = this.rng.nextFloat(0, Math.PI * 2); // Random orientation
          params.length = radius * this.rng.nextFloat(3, 7); // Elongated
          params.flatTopRadius = radius * this.rng.nextFloat(0.5, 0.75);
          params.falloffExponent = 3;
        } else if (type === 'mountain') {
          params.peakSharpness = this.rng.nextFloat(0.3, 0.7); // Less sharp peaks
          params.falloffExponent = this.rng.nextFloat(1.8, 2.5); // More gradual slopes for wider base
        }

        const clusterMember: TerrainFeature = {
          id: `${type}_cluster_${this.terrainFeatures.length + clusterMembers.length}`,
          type,
          x,
          z,
          params,
        };

        clusterMembers.push(clusterMember);
        break; // Successfully placed this cluster member
      }
    }

    return clusterMembers;
  }

  /**
   * Select a feature type based on weighted probabilities
   */
  private selectFeatureType(chances: Record<string, number>): TerrainFeatureType {
    const totalWeight = Object.values(chances).reduce((sum, weight) => sum + weight, 0);
    let random = this.rng.nextFloat(0, totalWeight);

    for (const [type, weight] of Object.entries(chances)) {
      random -= weight;
      if (random <= 0) {
        return type as TerrainFeatureType;
      }
    }

    // Fallback (should never happen)
    return 'hill';
  }

  /**
   * Create a terrain feature at a valid location
   */
  private createTerrainFeature(
    type: TerrainFeatureType,
    deploymentZones: DeploymentZone[],
    deploymentBuffer: number,
    edgeMargin: number
  ): TerrainFeature | null {
    const featureParams = FEATURE_PARAMS[type];

    // Scale radius with map size if needed
    const mapScale = Math.max(this.width, this.height) / 1000; // Normalize to 1km
    const radiusScale = featureParams.radiusScaleWithMap ? Math.max(1, mapScale) : 1;

    const radius = this.rng.nextFloat(
      featureParams.radiusRange.min * radiusScale,
      featureParams.radiusRange.max * radiusScale
    );

    // Try multiple positions to find a valid placement
    const maxAttempts = 30;
    for (let attempt = 0; attempt < maxAttempts; attempt++) {
      // Random position within map bounds (with margin)
      const x = this.rng.nextFloat(
        -this.width / 2 + edgeMargin + radius,
        this.width / 2 - edgeMargin - radius
      );
      const z = this.rng.nextFloat(
        -this.height / 2 + edgeMargin + radius,
        this.height / 2 - edgeMargin - radius
      );

      // Check if position is valid
      if (!this.isPositionValidForFeature(x, z, radius, deploymentZones, deploymentBuffer)) {
        continue;
      }

      // Check spacing with existing features
      let tooClose = false;
      for (const existing of this.terrainFeatures) {
        const dx = x - existing.x;
        const dz = z - existing.z;
        const dist = Math.sqrt(dx * dx + dz * dz);
        const minDist = (radius + existing.params.radius) * 0.5; // Half sum of radii

        if (dist < minDist) {
          tooClose = true;
          break;
        }
      }

      if (tooClose) continue;

      // Valid position found! Create the feature
      let elevationDelta = this.rng.nextFloat(
        featureParams.elevationRange.min,
        featureParams.elevationRange.max
      );

      // Biome-specific height scaling for plateaus
      // Plains: reduce plateau heights by 50-70% for gentler terrain (15-30m vs 30-60m in mesa)
      if (type === 'plateau' && this.biome === 'plains') {
        elevationDelta *= this.rng.nextFloat(0.3, 0.5); // 30-50% of original height
      }

      const params: any = {
        elevationDelta,
        radius,
        falloffExponent: 2, // Default smooth falloff
      };

      // Add type-specific parameters
      if (type === 'hill') {
        // Hills can be circular or elongated (oval/rounded ridge shapes)
        const elongated = this.rng.nextFloat(0, 1) > 0.4; // 60% chance of elongation
        if (elongated) {
          params.angle = this.rng.nextFloat(0, Math.PI * 2);
          // Moderately longer than wide (1.5-3x) for gentle oval shapes
          params.length = radius * this.rng.nextFloat(1.5, 3);
        }
        params.falloffExponent = 2; // Smooth rounded slopes
      } else if (type === 'ridge' || type === 'valley') {
        params.angle = this.rng.nextFloat(0, Math.PI * 2);
        params.length = radius * this.rng.nextFloat(2, 4);
        params.falloffExponent = 1.5; // Linear-ish for ridges/valleys
      } else if (type === 'mountain') {
        params.peakSharpness = this.rng.nextFloat(0.3, 0.7); // Less sharp peaks
        params.falloffExponent = this.rng.nextFloat(1.8, 2.5); // More gradual slopes for wider base
      } else if (type === 'plateau') {
        // Plateaus are elongated like ridges but with flat tops
        params.angle = this.rng.nextFloat(0, Math.PI * 2);
        // Much longer than wide (2-6x) for natural stretched appearance
        params.length = radius * this.rng.nextFloat(3, 7);
        // Flat top is most of the width
        params.flatTopRadius = radius * this.rng.nextFloat(0.5, 0.75);
        params.falloffExponent = 3; // Cliff-like edges
      } else if (type === 'plains') {
        params.falloffExponent = 1; // Very gentle
      }

      return {
        id: `${type}_${this.terrainFeatures.length}`,
        type,
        x,
        z,
        params,
      };
    }

    // Failed to find valid position after max attempts
    return null;
  }

  /**
   * Check if a position is valid for placing a terrain feature
   */
  private isPositionValidForFeature(
    x: number,
    z: number,
    radius: number,
    deploymentZones: DeploymentZone[],
    buffer: number
  ): boolean {
    // Check deployment zones
    for (const zone of deploymentZones) {
      // Expand zone by buffer + radius
      const expandedMinX = zone.minX - buffer - radius;
      const expandedMaxX = zone.maxX + buffer + radius;
      const expandedMinZ = zone.minZ - buffer - radius;
      const expandedMaxZ = zone.maxZ + buffer + radius;

      if (
        x >= expandedMinX &&
        x <= expandedMaxX &&
        z >= expandedMinZ &&
        z <= expandedMaxZ
      ) {
        return false; // Too close to deployment zone
      }
    }

    return true;
  }

  private generateElevation(): void {
    // Get map-specific elevation configuration
    const config = ELEVATION_CONFIGS[mapProfile(this.size)];
    const octaves = 4;
    const persistence = 0.5;

    for (let z = 0; z < this.terrain.length; z++) {
      for (let x = 0; x < this.terrain[z]!.length; x++) {
        // Convert grid coordinates to world coordinates
        const worldX = (x * this.cellSize) - this.width / 2;
        const worldZ = (z * this.cellSize) - this.height / 2;

        // 1. Calculate base procedural noise
        let noiseValue = 0;
        let amplitude = 1;
        let frequency = config.baseNoiseScale;
        let maxValue = 0;

        for (let i = 0; i < octaves; i++) {
          const nx = x * frequency;
          const nz = z * frequency;
          const noiseVal = this.gradientNoise(nx, nz);
          noiseValue += noiseVal * amplitude;
          maxValue += amplitude;
          amplitude *= persistence;
          frequency *= 2;
        }

        // Normalize noise to [-1, 1] and scale by amplitude
        noiseValue = (noiseValue / maxValue) * config.baseNoiseAmplitude;

        // 1.5 Add gentle rolling hills (very large scale, low frequency)
        // This prevents open areas from looking unnaturally flat
        const hillScale = 0.025; // Higher frequency for more visible hills
        const hillAmplitude = 3.0; // Subtle hills (3m) - enough for visual interest without disrupting LOS
        // Use a different offset so it doesn't align with base noise
        const hillNoise = this.gradientNoise((worldX + 500) * hillScale, (worldZ - 500) * hillScale);
        noiseValue += hillNoise * hillAmplitude;

        // 2. Calculate feature contributions with diminishing returns for overlapping features
        // Group contributions by feature type to prevent excessive stacking
        const contributionsByType: Map<TerrainFeatureType, number[]> = new Map();

        for (const feature of this.terrainFeatures) {
          let contribution = 0;

          switch (feature.type) {
            case 'hill':
              contribution = this.calculateHillElevation(worldX, worldZ, feature);
              break;
            case 'ridge':
              contribution = this.calculateRidgeElevation(worldX, worldZ, feature);
              break;
            case 'mountain':
              contribution = this.calculateMountainElevation(worldX, worldZ, feature);
              break;
            case 'valley':
              contribution = this.calculateValleyElevation(worldX, worldZ, feature);
              break;
            case 'plateau':
              contribution = this.calculatePlateauElevation(worldX, worldZ, feature);
              break;
            case 'plains':
              contribution = this.calculatePlainsElevation(worldX, worldZ, feature);
              break;
          }

          // Only track non-zero contributions
          if (Math.abs(contribution) > 0.01) {
            if (!contributionsByType.has(feature.type)) {
              contributionsByType.set(feature.type, []);
            }
            contributionsByType.get(feature.type)!.push(contribution);
          }
        }

        // Apply diminishing returns for overlapping features of the same type
        // First feature: 100%, Second: 50%, Third: 25%, Fourth+: 10%
        let featureElevation = 0;
        for (const [_type, contributions] of contributionsByType) {
          // Sort by absolute magnitude (largest first)
          contributions.sort((a, b) => Math.abs(b) - Math.abs(a));

          for (let i = 0; i < contributions.length; i++) {
            let scale = 1.0;
            if (i === 1) scale = 0.5;       // Second feature: 50%
            else if (i === 2) scale = 0.25; // Third feature: 25%
            else if (i >= 3) scale = 0.1;   // Fourth+ features: 10%

            featureElevation += contributions[i]! * scale;
          }
        }

        // 3. Combine base elevation + noise + features
        const totalElevation = config.baseElevation + noiseValue + featureElevation;

        // 4. Clamp to valid range (minimum 0 meters)
        this.terrain[z]![x]!.elevation = Math.max(0, totalElevation);

        // 5. Update terrain type based on elevation
        const elevation = this.terrain[z]![x]!.elevation;
        if (elevation > 30) {
          this.terrain[z]![x]!.type = 'hill';
          this.terrain[z]![x]!.cover = 'light';
        } else if (elevation < 2) {
          // Low areas might become wetlands (unless already water)
          if (this.terrain[z]![x]!.type !== 'water') {
            this.terrain[z]![x]!.type = 'field';
          }
        }
      }
    }
  }

  /**
   * Smooth elevation transitions using Gaussian blur
   * Blends 70% smoothed + 30% original to preserve detail
   */
  private smoothElevationTransitions(): void {
    const rows = this.terrain.length;
    const cols = this.terrain[0]!.length;

    // 3x3 Gaussian kernel
    const kernel = [
      [1, 2, 1],
      [2, 4, 2],
      [1, 2, 1]
    ];
    const kernelSum = 16;

    const originalElevations = this.terrain.map(row => row.map(cell => cell.elevation));

    // Apply smoothing
    for (let z = 0; z < rows; z++) {
      for (let x = 0; x < cols; x++) {
        let smoothedValue = 0;

        // Apply kernel
        for (let kz = -1; kz <= 1; kz++) {
          for (let kx = -1; kx <= 1; kx++) {
            const nz = z + kz;
            const nx = x + kx;

            // Clamp to terrain bounds
            const clampedZ = Math.max(0, Math.min(rows - 1, nz));
            const clampedX = Math.max(0, Math.min(cols - 1, nx));

            const weight = kernel[kz + 1]![kx + 1]!;
            smoothedValue += originalElevations[clampedZ]![clampedX]! * weight;
          }
        }

        smoothedValue /= kernelSum;

        // Blend 70% smoothed + 30% original to preserve detail
        const originalValue = originalElevations[z]![x]!;
        this.terrain[z]![x]!.elevation = smoothedValue * 0.7 + originalValue * 0.3;
      }
    }
  }

  /**
   * Calculate elevation contribution from a hill feature
   * Smooth radial falloff
   */
  private calculateHillElevation(
    worldX: number,
    worldZ: number,
    feature: TerrainFeature
  ): number {
    const dx = worldX - feature.x;
    const dz = worldZ - feature.z;

    // If hill has angle and length, use elongated oval shape
    if (feature.params.angle !== undefined && feature.params.length !== undefined) {
      // Rotate point to align with hill's axis
      const angle = feature.params.angle;
      const cosA = Math.cos(angle);
      const sinA = Math.sin(angle);
      const rotX = dx * cosA + dz * sinA;
      const rotZ = -dx * sinA + dz * cosA;

      // Elongated oval: scale along main axis
      const halfLength = feature.params.length / 2;
      const width = feature.params.radius;

      // Calculate distance from center of oval using ellipse formula
      // If outside the main length, use distance from end caps
      let normalizedDist: number;

      if (Math.abs(rotX) <= halfLength) {
        // Within main body - simple perpendicular distance
        normalizedDist = Math.abs(rotZ) / width;
      } else {
        // Beyond ends - distance from nearest end cap (circular)
        const endDist = Math.abs(rotX) - halfLength;
        const sideDist = rotZ;
        const capDist = Math.sqrt(endDist * endDist + sideDist * sideDist);
        normalizedDist = capDist / width;
      }

      if (normalizedDist >= 1) return 0;

      // Smooth falloff for gentle rounded slopes
      const falloff = Math.pow(1 - normalizedDist, feature.params.falloffExponent ?? 2);
      return feature.params.elevationDelta * falloff;
    }

    // Legacy circular hill (or 40% of hills)
    const dist = Math.sqrt(dx * dx + dz * dz);
    if (dist >= feature.params.radius) return 0;

    // Smooth radial falloff
    const normalized = dist / feature.params.radius;
    const falloff = Math.pow(1 - normalized, feature.params.falloffExponent ?? 2);

    return feature.params.elevationDelta * falloff;
  }

  /**
   * Calculate elevation contribution from a ridge feature
   * Elongated shape along angle axis
   */
  private calculateRidgeElevation(
    worldX: number,
    worldZ: number,
    feature: TerrainFeature
  ): number {
    const dx = worldX - feature.x;
    const dz = worldZ - feature.z;

    // Rotate point to ridge-aligned coordinates
    const angle = feature.params.angle ?? 0;
    const cosA = Math.cos(angle);
    const sinA = Math.sin(angle);
    const localX = dx * cosA + dz * sinA;  // Along ridge
    const localZ = -dx * sinA + dz * cosA; // Perpendicular to ridge

    // Check if within length along ridge axis
    const halfLength = (feature.params.length ?? feature.params.radius * 2) / 2;
    if (Math.abs(localX) > halfLength) return 0;

    // Check perpendicular distance
    const perpDist = Math.abs(localZ);
    if (perpDist >= feature.params.radius) return 0;

    // Falloff along perpendicular axis
    const perpNormalized = perpDist / feature.params.radius;
    const perpFalloff = Math.pow(1 - perpNormalized, feature.params.falloffExponent ?? 1.5);

    // Gentle falloff along length axis (to avoid cliff at ends)
    const lengthNormalized = Math.abs(localX) / halfLength;
    const lengthFalloff = Math.pow(1 - lengthNormalized, 2);

    return feature.params.elevationDelta * perpFalloff * lengthFalloff;
  }

  /**
   * Calculate elevation contribution from a mountain feature
   * Peaked with noise detail for natural look
   */
  private calculateMountainElevation(
    worldX: number,
    worldZ: number,
    feature: TerrainFeature
  ): number {
    const dx = worldX - feature.x;
    const dz = worldZ - feature.z;
    const dist = Math.sqrt(dx * dx + dz * dz);

    if (dist >= feature.params.radius) return 0;

    // Base elevation with steep falloff
    const normalized = dist / feature.params.radius;
    const baseFalloff = Math.pow(1 - normalized, feature.params.falloffExponent ?? 3);

    // Add peak sharpness - concentrate elevation at center
    const sharpness = feature.params.peakSharpness ?? 0.7;
    const peakFactor = 1 + sharpness * (1 - normalized) * 2;

    // Add subtle noise detail for natural rocky appearance
    const noiseScale = 0.1;
    const noiseDetail = this.gradientNoise(worldX * noiseScale, worldZ * noiseScale) * 0.15;

    return feature.params.elevationDelta * baseFalloff * peakFactor * (1 + noiseDetail);
  }

  /**
   * Calculate elevation contribution from a valley feature
   * Inverted ridge with flat floor
   */
  private calculateValleyElevation(
    worldX: number,
    worldZ: number,
    feature: TerrainFeature
  ): number {
    const dx = worldX - feature.x;
    const dz = worldZ - feature.z;

    // Rotate point to valley-aligned coordinates
    const angle = feature.params.angle ?? 0;
    const cosA = Math.cos(angle);
    const sinA = Math.sin(angle);
    const localX = dx * cosA + dz * sinA;  // Along valley
    const localZ = -dx * sinA + dz * cosA; // Perpendicular to valley

    // Check if within length along valley axis
    const halfLength = (feature.params.length ?? feature.params.radius * 2) / 2;
    if (Math.abs(localX) > halfLength) return 0;

    // Check perpendicular distance
    const perpDist = Math.abs(localZ);
    if (perpDist >= feature.params.radius) return 0;

    // Falloff from edges (inverted - lowest at center)
    const perpNormalized = perpDist / feature.params.radius;
    const perpFalloff = Math.pow(1 - perpNormalized, feature.params.falloffExponent ?? 1.5);

    // Flatten the valley floor (center 30% is flat)
    const flatRadius = feature.params.radius * 0.3;
    const effectiveFalloff = perpDist < flatRadius ? 1.0 : perpFalloff;

    // Gentle falloff along length axis
    const lengthNormalized = Math.abs(localX) / halfLength;
    const lengthFalloff = Math.pow(1 - lengthNormalized, 2);

    // Negative elevation for valley depression
    return feature.params.elevationDelta * effectiveFalloff * lengthFalloff;
  }

  /**
   * Calculate elevation contribution from a plateau feature
   * Flat top with steep cliff edges and natural roughness
   */
  private calculatePlateauElevation(
    worldX: number,
    worldZ: number,
    feature: TerrainFeature
  ): number {
    const dx = worldX - feature.x;
    const dz = worldZ - feature.z;

    // If plateau has angle and length, use elongated shape (like ridges but with flat top)
    if (feature.params.angle !== undefined && feature.params.length !== undefined) {
      // Rotate point to align with plateau's axis
      const angle = feature.params.angle;
      const cosA = Math.cos(angle);
      const sinA = Math.sin(angle);
      const rotX = dx * cosA + dz * sinA;
      const rotZ = -dx * sinA + dz * cosA;

      // Add multi-scale noise for natural edge roughness
      // Large-scale noise creates major erosion patterns
      const edgeNoiseScale1 = 0.02;
      const edgeNoise1 = Math.sin(worldX * edgeNoiseScale1) * Math.cos(worldZ * edgeNoiseScale1);

      // Medium-scale noise creates smaller irregularities
      const edgeNoiseScale2 = 0.08;
      const edgeNoise2 = Math.sin(worldX * edgeNoiseScale2) * Math.cos(worldZ * edgeNoiseScale2);

      // Combine noise layers (major + minor variations)
      const edgeRoughness = edgeNoise1 * 0.7 + edgeNoise2 * 0.3;

      // Elongated plateau: flat along length, curved at ends
      // Add roughness to dimensions for irregular shape
      const halfLength = (feature.params.length / 2) * (1 + edgeRoughness * 0.15);
      const width = feature.params.radius * (1 + edgeRoughness * 0.12);

      // Distance perpendicular to main axis (determines if within width)
      const perpDist = Math.abs(rotZ);
      if (perpDist > width) return 0;

      // Distance along main axis
      const alongDist = Math.abs(rotX);

      // Flat top width with subtle roughness
      const flatWidth = (feature.params.flatTopRadius ?? width * 0.6) * (1 + edgeRoughness * 0.08);

      // If within the main length and flat width, return elevation with subtle top variation
      if (alongDist < halfLength && perpDist <= flatWidth) {
        // Add very subtle variation to flat top (1-3% height variation)
        const topVariation = 1 + edgeRoughness * 0.02;
        return feature.params.elevationDelta * topVariation;
      }

      // Calculate distance to nearest edge (either side or end)
      let distToEdge: number;

      if (alongDist < halfLength) {
        // Along the sides - distance to side edge
        distToEdge = perpDist - flatWidth;
      } else {
        // Beyond the ends - distance to end caps
        const endDist = alongDist - halfLength;
        const sideDist = Math.max(0, perpDist - flatWidth);
        distToEdge = Math.sqrt(endDist * endDist + sideDist * sideDist);
      }

      // Cliff edge falloff with variable steepness for natural look
      const edgeWidth = width - flatWidth;
      if (distToEdge >= edgeWidth) return 0;

      const normalized = distToEdge / edgeWidth;

      // Vary cliff steepness based on noise (some areas steeper than others)
      const baseFalloff = feature.params.falloffExponent ?? 3;
      const falloffVariation = baseFalloff * (1 + edgeRoughness * 0.3);
      const falloff = Math.pow(1 - normalized, falloffVariation);

      return feature.params.elevationDelta * falloff;
    }

    // Legacy circular plateau (fallback for old saves)
    // Add multi-scale noise for natural edge roughness
    const edgeNoiseScale1 = 0.02;
    const edgeNoise1 = Math.sin(worldX * edgeNoiseScale1) * Math.cos(worldZ * edgeNoiseScale1);
    const edgeNoiseScale2 = 0.08;
    const edgeNoise2 = Math.sin(worldX * edgeNoiseScale2) * Math.cos(worldZ * edgeNoiseScale2);
    const edgeRoughness = edgeNoise1 * 0.7 + edgeNoise2 * 0.3;

    const dist = Math.sqrt(dx * dx + dz * dz);
    const roughRadius = feature.params.radius * (1 + edgeRoughness * 0.12);
    if (dist >= roughRadius) return 0;

    const flatRadius = (feature.params.flatTopRadius ?? feature.params.radius * 0.5) * (1 + edgeRoughness * 0.08);

    if (dist <= flatRadius) {
      // Add very subtle variation to flat top
      const topVariation = 1 + edgeRoughness * 0.02;
      return feature.params.elevationDelta * topVariation;
    }

    const edgeWidth = roughRadius - flatRadius;
    const edgeDist = dist - flatRadius;
    const normalized = edgeDist / edgeWidth;

    // Vary cliff steepness based on noise
    const baseFalloff = feature.params.falloffExponent ?? 3;
    const falloffVariation = baseFalloff * (1 + edgeRoughness * 0.3);
    const falloff = Math.pow(1 - normalized, falloffVariation);

    return feature.params.elevationDelta * falloff;
  }

  /**
   * Calculate elevation contribution from a plains feature
   * Gentle flattening influence that dampens noise
   */
  private calculatePlainsElevation(
    worldX: number,
    worldZ: number,
    feature: TerrainFeature
  ): number {
    const dx = worldX - feature.x;
    const dz = worldZ - feature.z;
    const dist = Math.sqrt(dx * dx + dz * dz);

    if (dist >= feature.params.radius) return 0;

    // Very gentle influence - just dampens terrain variation
    const normalized = dist / feature.params.radius;
    const influence = Math.pow(1 - normalized, feature.params.falloffExponent ?? 1);

    // Plains push terrain toward the base elevation (flattening effect)
    return feature.params.elevationDelta * influence;
  }

  /**
   * Gradient-based noise function for smoother, more natural terrain
   * Based on Perlin noise concepts with 2D gradients
   */
  private gradientNoise(x: number, z: number): number {
    // Grid cell coordinates
    const x0 = Math.floor(x);
    const z0 = Math.floor(z);
    const x1 = x0 + 1;
    const z1 = z0 + 1;

    // Fractional position within cell (0-1)
    const sx = x - x0;
    const sz = z - z0;

    // Smooth interpolation (smoothstep)
    const u = this.smoothstep(sx);
    const v = this.smoothstep(sz);

    // Gradients at grid corners
    const g00 = this.dotGridGradient(x0, z0, x, z);
    const g10 = this.dotGridGradient(x1, z0, x, z);
    const g01 = this.dotGridGradient(x0, z1, x, z);
    const g11 = this.dotGridGradient(x1, z1, x, z);

    // Bilinear interpolation
    const nx0 = this.lerp(g00, g10, u);
    const nx1 = this.lerp(g01, g11, u);
    return this.lerp(nx0, nx1, v);
  }

  /**
   * Compute dot product between gradient and distance vector
   */
  private dotGridGradient(ix: number, iz: number, x: number, z: number): number {
    // Get gradient from integer coordinates
    const gradient = this.getGradient(ix, iz);

    // Distance from grid point
    const dx = x - ix;
    const dz = z - iz;

    // Dot product
    return dx * gradient.x + dz * gradient.z;
  }

  /**
   * Generate deterministic gradient vector for a grid point
   */
  private getGradient(ix: number, iz: number): { x: number; z: number } {
    // Hash the coordinates with seed for deterministic randomness
    const hash = this.hash2D(ix, iz);

    // Convert hash to angle (0-2π)
    const angle = (hash / 255.0) * Math.PI * 2;

    return {
      x: Math.cos(angle),
      z: Math.sin(angle)
    };
  }

  /**
   * 2D hash function for deterministic randomness
   */
  private hash2D(x: number, z: number): number {
    // Mix coordinates with seed
    let hash = this.seed;
    hash = ((hash << 5) + hash) + x; // hash * 33 + x
    hash = ((hash << 5) + hash) + z; // hash * 33 + z

    // Final mixing
    hash = ((hash ^ (hash >>> 16)) * 0x85ebca6b) | 0;
    hash = ((hash ^ (hash >>> 13)) * 0xc2b2ae35) | 0;
    hash = ((hash ^ (hash >>> 16))) | 0;

    // Return 0-255
    return Math.abs(hash) % 256;
  }

  /**
   * Smoothstep interpolation (3rd order Hermite polynomial)
   */
  private smoothstep(t: number): number {
    return t * t * (3 - 2 * t);
  }

  /**
   * Linear interpolation
   */
  private lerp(a: number, b: number, t: number): number {
    return a + t * (b - a);
  }

  /**
   * Legacy pseudoNoise function kept for backwards compatibility
   * (used in forest generation and lake generation)
   */
  private pseudoNoise(x: number, z: number): number {
    // Simple pseudo-noise using sin
    const n = Math.sin(x * 12.9898 + z * 78.233 + this.seed) * 43758.5453;
    return n - Math.floor(n);
  }

  private generateDeploymentZones(): DeploymentZone[] {
    // Scale deployment zone size with map size
    const margin = Math.max(30, this.width * 0.03);
    const zoneDepth = Math.max(50, this.height * 0.08);

    // Available width for deployment (map width minus margins)
    const availableWidth = this.width - margin * 2;

    // Deployment zones cover 50% of the map width, split into 1-5 sections
    // Each team gets unique section count and positions
    const totalDeploymentWidth = availableWidth * 0.5;
    const minGap = Math.max(20, availableWidth * 0.05); // Minimum gap between sections

    const zones: DeploymentZone[] = [];

    // Create section positions for a team with unique randomization
    const createSections = (team: 'player' | 'enemy', minZ: number, maxZ: number) => {
      // Each team gets independent section count with weighted probability
      // 1 section most common, 5 sections least common
      const weights = [40, 28, 18, 10, 4]; // Probabilities for 1, 2, 3, 4, 5 sections
      const totalWeight = weights.reduce((a, b) => a + b, 0);
      const roll = this.rng.nextFloat(0, totalWeight);
      let cumulative = 0;
      let numSections = 1;
      for (let i = 0; i < weights.length; i++) {
        cumulative += weights[i]!;
        if (roll < cumulative) {
          numSections = i + 1;
          break;
        }
      }

      // Calculate width per section (account for gaps)
      const totalGapWidth = (numSections - 1) * minGap;
      const sectionWidth = (totalDeploymentWidth - totalGapWidth) / numSections;

      // Generate random positions for sections
      const sectionPositions: { minX: number; maxX: number }[] = [];

      // Place sections with random positions, checking for overlaps
      for (let i = 0; i < numSections; i++) {
        let placed = false;
        let attempts = 0;

        while (!placed && attempts < 50) {
          attempts++;

          // Random position within available width
          const minX = -this.width / 2 + margin + this.rng.nextFloat(0, availableWidth - sectionWidth);
          const maxX = minX + sectionWidth;

          // Check for overlap with existing sections (including gap)
          let overlaps = false;
          for (const existing of sectionPositions) {
            if (minX < existing.maxX + minGap && maxX > existing.minX - minGap) {
              overlaps = true;
              break;
            }
          }

          if (!overlaps) {
            sectionPositions.push({ minX, maxX });
            placed = true;
          }
        }

        // Fallback: if random placement fails, use slot-based placement
        if (!placed) {
          const slotWidth = availableWidth / numSections;
          const slotStart = -this.width / 2 + margin + i * slotWidth;
          const maxOffset = slotWidth - sectionWidth;
          const offset = this.rng.nextFloat(0, Math.max(0, maxOffset));
          sectionPositions.push({
            minX: slotStart + offset,
            maxX: slotStart + offset + sectionWidth,
          });
        }
      }

      // Add zones for this team
      for (const pos of sectionPositions) {
        zones.push({
          team,
          minX: pos.minX,
          maxX: pos.maxX,
          minZ,
          maxZ,
        });
      }
    };

    // Player zones (bottom of map)
    createSections(
      'player',
      -this.height / 2 + margin,
      -this.height / 2 + margin + zoneDepth
    );

    if (isWideMap(this.size)) {
      // Equal travel distances to midfield even when the seed splits the start.
      return zones.concat(zones.map(zone => ({
        ...zone, team: 'enemy' as const, minZ: -zone.maxZ, maxZ: -zone.minZ,
      })));
    }

    // Enemy zones (top of map)
    createSections(
      'enemy',
      this.height / 2 - margin - zoneDepth,
      this.height / 2 - margin
    );

    return zones;
  }

  /**
   * Generate road network using hierarchical approach:
   * 1. Interstate (large maps only) - bypasses towns, connects map edges
   * 2. Highway - connects towns to each other and to interstate
   * 3. Town streets - organic curved streets within town radius
   * 4. Dirt roads - access to isolated buildings
   */
  private generateRoads(): Road[] {
    const roads: Road[] = [];
    const mapScale = Math.max(this.width, this.height) / 300;
    const isLargeMap = mapScale >= 10;

    // Reset road network state
    this.intersections = [];
    this.roadIdCounter = 0;

    // We need capture zones first to know where towns are
    // Note: This is called before captureZones in generate(), so we create temp town positions
    const townPositions = this.getTownPositions();

    // List of zones to avoid (future bridges/ramps)
    const bridgeAvoidanceZones: RoadObstacle[] = [];

    // Step 1: Generate main corridor (interstate or highway)
    const mainRoad = this.generateMainCorridor(townPositions, isLargeMap, bridgeAvoidanceZones);
    this.detectBridgeZones(mainRoad, bridgeAvoidanceZones);
    roads.push(mainRoad);

    // Step 2: Generate highways connecting towns
    // Note: detectBridgeZones is now handled inside generateHighwayNetwork for incremental updates
    const highways = this.generateHighwayNetwork(townPositions, mainRoad, bridgeAvoidanceZones);
    roads.push(...highways);

    // Step 3: Generate town streets (organic European style)
    for (const town of townPositions) {
      if (this.size !== 'small' && this.hasRegionalRoadAccess(town, roads)) continue;
      const townStreets = this.generateTownStreets(town, roads, bridgeAvoidanceZones);
      townStreets.forEach(road => this.detectBridgeZones(road, bridgeAvoidanceZones));
      roads.push(...townStreets);
    }

    // Step 4: Post-process - merge parallel roads
    const mergedRoads = this.mergeParallelRoads(roads);

    // Step 5: Detect and create intersections
    this.detectIntersections(mergedRoads);

    // Step 6: Ensure at least 5 cross-map routes for vehicle access
    this.ensureMapConnectivity(mergedRoads, townPositions);

    return mergedRoads;
  }

  private hasRegionalRoadAccess(
    town: MapPoint & { entryPoints: readonly MapPoint[] }, roads: readonly Road[],
  ): boolean {
    return [town, ...town.entryPoints].some(point => roads.some(road =>
      road.points.some((start, index) => {
        const end = road.points[index + 1];
        return end !== undefined && this.pointToSegmentDistance(point.x, point.z, start.x, start.z, end.x, end.z) < road.width / 2 + 3;
      }),
    ));
  }

  /**
   * Detect potential bridge locations (river crossings) for a road
   * and add them to avoidance zones for future roads
   */
  private detectBridgeZones(
    road: Road,
    zones: RoadObstacle[]
  ): void {
    const rivers = this.waterBodies.filter((w) => w.type === 'river');
    const bridgeLength = 30;
    const rampLength = 30; // Extra buffer for the ramp leading up to the bridge
    const avoidanceRadius = (bridgeLength / 2) + rampLength + 10; // Total radius to avoid

    for (let i = 0; i < road.points.length - 1; i++) {
      const p1 = road.points[i]!;
      const p2 = road.points[i + 1]!;

      for (const river of rivers) {
        const crossing = this.findRiverCrossing(p1, p2, river);
        if (crossing) {
          zones.push({
            x: crossing.x,
            z: crossing.z,
            radius: avoidanceRadius,
          });
        }
      }
    }
  }

  /**
   * Get town positions from settlements for road generation
   * Uses the already-generated settlements for consistency
   */
  private getTownPositions(): Town[] {
    // Return positions from settlements (already generated)
    return this.settlements.map(s => ({
      x: s.position.x,
      z: s.position.z,
      radius: s.radius,
      size: s.size,
      layoutType: s.layoutType,
      entryPoints: s.entryPoints,
    }));
  }

  /**
   * Generate main north-south corridor
   * Interstate on large maps (bypasses towns), Highway on smaller maps
   */
  private generateMainCorridor(
    towns: Town[],
    isLargeMap: boolean,
    bridgeAvoidanceZones: RoadObstacle[]
  ): Road {
    const roadType: RoadType = isLargeMap ? 'interstate' : 'highway';
    const bypassDistance = isLargeMap ? 80 : 30; // Interstate stays further from towns

    // Find a path from south to north that avoids towns (for interstate)
    // Add margin to keep roads within battlefield boundaries
    const margin = 10;
    const startZ = -this.height / 2 + margin;
    const endZ = this.height / 2 - margin;

    // Calculate x position that avoids towns (for interstate) or goes through center
    let corridorX = this.rng.nextFloat(-this.width / 8, this.width / 8);

    if (isLargeMap) {
      // For interstate, find a corridor that bypasses all towns
      corridorX = this.findBypassCorridor(towns, bypassDistance);
    }

    // Generate smooth bezier path
    const points = this.generateSmoothBezierPath(
      { x: corridorX + this.rng.nextFloat(-20, 20), z: startZ },
      { x: corridorX + this.rng.nextFloat(-20, 20), z: endZ },
      roadType,
      isLargeMap ? [...towns, ...bridgeAvoidanceZones] : bridgeAvoidanceZones // Avoid towns + existing bridges
    );

    return {
      id: `road_${this.roadIdCounter++}`,
      points,
      width: ROAD_WIDTHS[roadType],
      type: roadType,
    };
  }

  /** Prefer a clear corridor, falling back to the widest available gap. */
  private findBypassCorridor(towns: Town[], minDistance: number): number {
    const candidates: number[] = [];
    let bestX = 0;
    let bestDist = 0;
    for (let x = -this.width / 3; x <= this.width / 3; x += this.width / 20) {
      const gap = Math.min(...towns.map(town => Math.abs(x - town.x)));
      if (gap >= minDistance) candidates.push(x);
      if (gap > bestDist) {
        bestDist = gap;
        bestX = x;
      }
    }
    return candidates.length ? candidates[Math.floor(this.rng.next() * candidates.length)]! : bestX;
  }

  /** Link villages and larger settlements to the corridor and their nearest neighbor. */
  private generateHighwayNetwork(towns: Town[], mainRoad: Road, avoid: RoadObstacle[]): Road[] {
    const roads: Road[] = [];
    const significant = towns.filter(t => t.size !== 'hamlet');
    const connect = (a: MapPoint, b: MapPoint, type: RoadType) => {
      const road = this.createRoadBetweenPoints(a, b, type, avoid);
      roads.push(road);
      this.detectBridgeZones(road, avoid);
    };

    for (const [i, town] of significant.entries()) {
      const connection = this.findClosestPointOnRoad(town, mainRoad, avoid);
      if (connection.distance > town.radius && connection.distance < this.width / 2) {
        const highway = this.size === 'small';
        connect(town, connection.point, highway ? 'highway' : 'town');
      }

      // Consider each pair only once, without redirecting an already generated road.
      let nearest: Town | undefined;
      let best = this.width / 2;
      for (const other of significant.slice(i + 1)) {
        const gap = distance(town, other);
        if (gap < best) {
          best = gap;
          nearest = other;
        }
      }
      if (nearest) connect(town, nearest, Math.max(this.width, this.height) / 300 >= 5 ? 'highway' : 'town');
    }
    return roads;
  }

  /**
   * Find closest point on a road to a given position
   * Optionally avoids points within specified zones
   */
  private findClosestPointOnRoad(
    pos: { x: number; z: number },
    road: Road,
    avoidZones: RoadObstacle[] = []
  ): { point: { x: number; z: number }; distance: number } {
    let closestPoint = road.points[0]!;
    let closestDist = Infinity;

    for (const point of road.points) {
      // Leave space around ramps, including crossings without a built bridge.
      if (avoidZones.some(zone => distance(point, zone) < zone.radius)) continue;
      if (this.isPointNearRiver(point.x, point.z, 60)) continue;
      const dist = distance(pos, point);
      if (dist < closestDist) {
        closestDist = dist;
        closestPoint = point;
      }
    }

    return { point: { x: closestPoint.x, z: closestPoint.z }, distance: closestDist };
  }

  /**
   * Create a road between two points with smooth bezier curve
   */
  private createRoadBetweenPoints(
    start: { x: number; z: number },
    end: { x: number; z: number },
    type: RoadType,
    bridgeAvoidanceZones: RoadObstacle[] = []
  ): Road {
    const points = this.generateSmoothBezierPath(start, end, type, bridgeAvoidanceZones);

    return {
      id: `road_${this.roadIdCounter++}`,
      points,
      width: ROAD_WIDTHS[type],
      type,
    };
  }

  /** Every generated settlement has entry points, including the lane in a hamlet. */
  private generateTownStreets(town: Town, roads: Road[], avoid: RoadObstacle[]): Road[] {
    const streets: Road[] = [];
    const type = town.size === 'hamlet' ? 'dirt' : 'town';

    for (const { x, z } of town.entryPoints) {
      if (Math.abs(x) > this.width / 2 - 10 || Math.abs(z) > this.height / 2 - 10) continue;
      const entry = { x, z };
      let start: MapPoint | undefined;
      let best = this.width / 3;
      for (const road of roads) {
        // The nearest point defaults to the road origin when all its points are excluded.
        const { point } = this.findClosestPointOnRoad(entry, road, avoid);
        const gap = distance(point, entry);
        if (gap < best) {
          best = gap;
          start = point;
        }
      }
      if (!start || best <= 10) continue;
      if (town.layoutType === 'grid') {
        const points = straightRoad(start, entry, Math.max(5, Math.ceil(best / Math.max(10, this.cellSize))));
        streets.push({ id: `road_${this.roadIdCounter++}`, points, width: ROAD_WIDTHS[type], type });
      } else {
        streets.push(this.createRoadBetweenPoints(start, entry, type, avoid));
      }
      if (this.size !== 'small') break;
    }
    return streets;
  }

  /**
   * Merge parallel roads that are close together and traveling in similar directions
   * Also removes very short roads that are likely duplicates
   * NEW: Also trims roads at intersection points to prevent overlapping
   */
  private mergeParallelRoads(roads: Road[]): Road[] {
    const mergeThreshold = 50; // meters - roads closer than this may merge
    const angleThreshold = Math.PI / 4; // 45 degrees - similar direction threshold

    const result: Road[] = [];
    const removed = new Set<number>();

    const roadPriority: Record<RoadType, number> = {
      interstate: 4,
      highway: 3,
      bridge: 3,
      town: 2,
      dirt: 1,
    };

    // First pass: remove very short roads (likely duplicates)
    for (let i = 0; i < roads.length; i++) {
      const road = roads[i]!;
      const length = this.calculateRoadLength(road);
      if (length < 15) { // Roads shorter than 15m are likely artifacts
        removed.add(i);
      }
    }

    // Second pass: remove parallel duplicates AND overlapping roads
    for (let i = 0; i < roads.length; i++) {
      if (removed.has(i)) continue;

      const roadA = roads[i]!;
      let dominated = false;

      for (let j = 0; j < roads.length; j++) {
        if (i === j || removed.has(j)) continue;

        const roadB = roads[j]!;

        // Check if roads are parallel and close
        const areParallel = this.areRoadsParallelAndClose(roadA, roadB, mergeThreshold, angleThreshold);

        // Also check if roads overlap significantly (share similar paths)
        const overlapPercent = this.calculateRoadOverlapPercentage(roadA, roadB, mergeThreshold);
        const hasSignificantOverlap = overlapPercent > 0.3; // More than 30% overlap

        if (areParallel || hasSignificantOverlap) {
          // Keep the higher priority road
          if (roadPriority[roadB.type] > roadPriority[roadA.type]) {
            dominated = true;
            removed.add(i);
            break;
          } else if (roadPriority[roadA.type] > roadPriority[roadB.type]) {
            removed.add(j);
          } else {
            // Same priority: keep the longer road
            const lenA = this.calculateRoadLength(roadA);
            const lenB = this.calculateRoadLength(roadB);
            if (lenB > lenA * 1.2) { // B is significantly longer
              dominated = true;
              removed.add(i);
              break;
            } else if (lenA > lenB * 1.2) { // A is significantly longer
              removed.add(j);
            }
            // If similar length, remove the one with more overlap
            else if (hasSignificantOverlap && overlapPercent > 0.5) {
              removed.add(j); // Remove the second one
            }
          }
        }
      }

      if (!dominated) {
        result.push(roadA);
      }
    }

    // Third pass: Trim roads at intersection points to prevent overlapping
    // Sort roads by priority (higher priority roads processed first)
    result.sort((a, b) => roadPriority[b.type] - roadPriority[a.type]);

    const trimmed: Road[] = [];
    for (let i = 0; i < result.length; i++) {
      const road = result[i]!;

      // Trim this road against all higher-priority roads already processed
      let trimmedRoad = road;
      for (const existingRoad of trimmed) {
        if (roadPriority[existingRoad.type] >= roadPriority[road.type]) {
          trimmedRoad = this.trimRoadAtIntersection(trimmedRoad, existingRoad);
        }
      }

      trimmed.push(trimmedRoad);
    }

    return trimmed;
  }

  /**
   * Calculate total length of a road
   */
  private calculateRoadLength(road: Road): number {
    let length = 0;
    for (let i = 0; i < road.points.length - 1; i++) {
      const p1 = road.points[i]!;
      const p2 = road.points[i + 1]!;
      length += Math.sqrt((p2.x - p1.x) ** 2 + (p2.z - p1.z) ** 2);
    }
    return length;
  }

  /**
   * Calculate what percentage of roadA's length overlaps with roadB
   * Returns a value between 0 and 1
   */
  private calculateRoadOverlapPercentage(
    roadA: Road,
    roadB: Road,
    distThreshold: number
  ): number {
    let overlappingSegments = 0;
    let totalSegments = 0;

    // Check each point in roadA to see if it's close to any part of roadB
    for (let i = 0; i < roadA.points.length - 1; i++) {
      const pointA = roadA.points[i]!;
      totalSegments++;

      // Check distance to all segments of roadB
      let minDistToB = Infinity;
      for (let j = 0; j < roadB.points.length - 1; j++) {
        const p1 = roadB.points[j]!;
        const p2 = roadB.points[j + 1]!;
        const dist = this.pointToSegmentDistance(pointA.x, pointA.z, p1.x, p1.z, p2.x, p2.z);
        minDistToB = Math.min(minDistToB, dist);
      }

      // If this segment of roadA is close to roadB, count it as overlapping
      const combinedWidth = (roadA.width + roadB.width) / 2;
      if (minDistToB < combinedWidth + distThreshold) {
        overlappingSegments++;
      }
    }

    return totalSegments > 0 ? overlappingSegments / totalSegments : 0;
  }

  /**
   * Check if two roads are parallel and close to each other
   */
  private areRoadsParallelAndClose(
    roadA: Road,
    roadB: Road,
    distThreshold: number,
    angleThreshold: number
  ): boolean {
    // Sample points from each road and check proximity and direction
    const samplesA = this.sampleRoadPoints(roadA, 8);
    const samplesB = this.sampleRoadPoints(roadB, 8);

    let closeCount = 0;
    let parallelCount = 0;

    for (const pointA of samplesA) {
      for (const pointB of samplesB) {
        const dist = Math.sqrt((pointA.x - pointB.x) ** 2 + (pointA.z - pointB.z) ** 2);
        if (dist < distThreshold) {
          closeCount++;

          // Check if directions are similar
          const angleDiff = Math.abs(pointA.angle - pointB.angle);
          const normalizedAngle = Math.min(angleDiff, Math.PI - angleDiff);
          if (normalizedAngle < angleThreshold) {
            parallelCount++;
          }
        }
      }
    }

    // Roads are parallel and close if at least 2 sample points are close and parallel
    return closeCount >= 2 && parallelCount >= 1;
  }

  /**
   * Sample points and directions from a road
   */
  private sampleRoadPoints(road: Road, numSamples: number): Array<{ x: number; z: number; angle: number }> {
    const samples: Array<{ x: number; z: number; angle: number }> = [];
    const step = Math.max(1, Math.floor(road.points.length / numSamples));

    for (let i = 0; i < road.points.length - 1; i += step) {
      const p1 = road.points[i]!;
      const p2 = road.points[Math.min(i + 1, road.points.length - 1)]!;
      const angle = Math.atan2(p2.z - p1.z, p2.x - p1.x);
      samples.push({ x: p1.x, z: p1.z, angle });
    }

    return samples;
  }

  /**
   * Trim a road at its intersection with another road to prevent overlapping
   * If the road crosses the existing road, trim it at the intersection point
   */
  private trimRoadAtIntersection(road: Road, existingRoad: Road): Road {
    // Find all intersection points
    const intersectionPoints = this.findRoadIntersectionPoints(road, existingRoad);

    if (intersectionPoints.length === 0) {
      return road; // No intersection, return unchanged
    }

    // Find the intersection point closest to the start of the road
    let closestIntersection = intersectionPoints[0]!;
    let minDistFromStart = Infinity;

    const startPoint = road.points[0]!;
    for (const intersection of intersectionPoints) {
      const dist = Math.sqrt(
        (intersection.x - startPoint.x) ** 2 +
        (intersection.z - startPoint.z) ** 2
      );
      if (dist < minDistFromStart) {
        minDistFromStart = dist;
        closestIntersection = intersection;
      }
    }

    // If the intersection is very close to the start (within combined widths), don't trim
    const combinedWidth = (road.width + existingRoad.width) / 2;
    if (minDistFromStart < combinedWidth) {
      return road; // Intersection is at the start, keep the road
    }

    // Find which segment of the road contains the intersection point
    let trimIndex = -1;
    let minDistToSegment = Infinity;

    for (let i = 0; i < road.points.length - 1; i++) {
      const p1 = road.points[i]!;
      const p2 = road.points[i + 1]!;

      const dist = this.pointToSegmentDistance(
        closestIntersection.x, closestIntersection.z,
        p1.x, p1.z, p2.x, p2.z
      );

      if (dist < minDistToSegment && dist < combinedWidth) {
        minDistToSegment = dist;
        trimIndex = i + 1; // Trim after this point
      }
    }

    // If we found a trim point, cut the road there
    if (trimIndex > 0 && trimIndex < road.points.length - 1) {
      const newPoints = road.points.slice(0, trimIndex);
      // Add the intersection point as the final point
      newPoints.push({ x: closestIntersection.x, z: closestIntersection.z });

      return {
        ...road,
        points: newPoints,
      };
    }

    return road;
  }

  /**
   * Detect intersections between roads
   */
  private detectIntersections(roads: Road[]): void {
    this.intersections = [];
    const intersectionMap = new Map<string, Intersection>();

    for (let i = 0; i < roads.length; i++) {
      for (let j = i + 1; j < roads.length; j++) {
        const roadA = roads[i]!;
        const roadB = roads[j]!;

        // Find intersection points between the two roads
        const intersectionPoints = this.findRoadIntersectionPoints(roadA, roadB);

        for (const point of intersectionPoints) {
          // Round to 0.5m precision to avoid duplicates (was 5m, caused 3.5m position errors)
          const key = `${Math.round(point.x * 2) / 2}_${Math.round(point.z * 2) / 2}`;

          if (!intersectionMap.has(key)) {
            const roadIds = [roadA.id, roadB.id].filter((id): id is string => id !== undefined);
            intersectionMap.set(key, {
              id: `intersection_${this.intersections.length}`,
              x: point.x,
              z: point.z,
              roadIds,
              type: this.determineIntersectionType(roadA, roadB, point),
            });
          } else {
            // Add road to existing intersection
            const existing = intersectionMap.get(key)!;
            if (roadA.id && !existing.roadIds.includes(roadA.id)) {
              existing.roadIds.push(roadA.id);
            }
            if (roadB.id && !existing.roadIds.includes(roadB.id)) {
              existing.roadIds.push(roadB.id);
            }
          }
        }
      }
    }

    this.intersections = Array.from(intersectionMap.values());
  }

  /**
   * Find points where two roads intersect or connect
   * Updated to detect both overlapping roads and endpoint connections
   */
  private findRoadIntersectionPoints(
    roadA: Road,
    roadB: Road
  ): Array<{ x: number; z: number }> {
    const intersections: Array<{ x: number; z: number }> = [];
    const threshold = (roadA.width + roadB.width) / 2 + 5;

    // Check 1: Point-to-point proximity (overlapping roads)
    for (let i = 0; i < roadA.points.length; i++) {
      const pointA = roadA.points[i]!;

      for (let j = 0; j < roadB.points.length; j++) {
        const pointB = roadB.points[j]!;

        const dist = Math.sqrt((pointA.x - pointB.x) ** 2 + (pointA.z - pointB.z) ** 2);
        if (dist < threshold) {
          // Average the positions
          intersections.push({
            x: (pointA.x + pointB.x) / 2,
            z: (pointA.z + pointB.z) / 2,
          });
          // Skip nearby points to avoid duplicates
          j += 3;
        }
      }
    }

    // Check 2: Endpoint-to-segment proximity (connecting roads after trimming)
    // Check if roadA endpoints are near roadB segments
    const endpointsA = [roadA.points[0]!, roadA.points[roadA.points.length - 1]!];
    for (const endpoint of endpointsA) {
      for (let j = 0; j < roadB.points.length - 1; j++) {
        const p1 = roadB.points[j]!;
        const p2 = roadB.points[j + 1]!;
        const dist = this.pointToSegmentDistance(endpoint.x, endpoint.z, p1.x, p1.z, p2.x, p2.z);

        if (dist < threshold) {
          intersections.push({ x: endpoint.x, z: endpoint.z });
          break; // Only add once per endpoint
        }
      }
    }

    // Check if roadB endpoints are near roadA segments
    const endpointsB = [roadB.points[0]!, roadB.points[roadB.points.length - 1]!];
    for (const endpoint of endpointsB) {
      for (let i = 0; i < roadA.points.length - 1; i++) {
        const p1 = roadA.points[i]!;
        const p2 = roadA.points[i + 1]!;
        const dist = this.pointToSegmentDistance(endpoint.x, endpoint.z, p1.x, p1.z, p2.x, p2.z);

        if (dist < threshold) {
          intersections.push({ x: endpoint.x, z: endpoint.z });
          break; // Only add once per endpoint
        }
      }
    }

    return intersections;
  }

  /**
   * Determine intersection type based on road angles
   */
  private determineIntersectionType(
    roadA: Road,
    roadB: Road,
    point: { x: number; z: number }
  ): 'T' | 'cross' | 'Y' | 'merge' {
    // Get directions of both roads at intersection
    const dirA = this.getRoadDirectionAtPoint(roadA, point);
    const dirB = this.getRoadDirectionAtPoint(roadB, point);

    const angleDiff = Math.abs(dirA - dirB);
    const normalizedAngle = Math.min(angleDiff, Math.PI - angleDiff, Math.PI * 2 - angleDiff);

    if (normalizedAngle < Math.PI / 8) {
      return 'merge';
    } else if (normalizedAngle > Math.PI / 3 && normalizedAngle < Math.PI * 2 / 3) {
      return 'cross';
    } else if (normalizedAngle > Math.PI * 2 / 3) {
      return 'T';
    } else {
      return 'Y';
    }
  }

  /**
   * Get road direction at a specific point
   */
  private getRoadDirectionAtPoint(road: Road, point: { x: number; z: number }): number {
    // Find closest segment
    let closestIdx = 0;
    let closestDist = Infinity;

    for (let i = 0; i < road.points.length; i++) {
      const p = road.points[i]!;
      const dist = Math.sqrt((p.x - point.x) ** 2 + (p.z - point.z) ** 2);
      if (dist < closestDist) {
        closestDist = dist;
        closestIdx = i;
      }
    }

    // Get direction from this point to next (or previous if at end)
    const i1 = closestIdx;
    const i2 = Math.min(closestIdx + 1, road.points.length - 1);

    if (i1 === i2 && i1 > 0) {
      const p1 = road.points[i1 - 1]!;
      const p2 = road.points[i1]!;
      return Math.atan2(p2.z - p1.z, p2.x - p1.x);
    }

    const p1 = road.points[i1]!;
    const p2 = road.points[i2]!;
    return Math.atan2(p2.z - p1.z, p2.x - p1.x);
  }

  /** Provide five through routes, including two north-south and one east-west highway. */
  private ensureMapConnectivity(roads: Road[], towns: Town[]): void {
    const routes = (axis: 'x' | 'z', span: number) => {
      const across = axis === 'x' ? 'z' : 'x';
      const edge = span / 2 - 50;
      const positions: number[] = [];
      let highways = 0;
      for (const { type, points } of roads) {
        if (!points.some(p => p[axis] < -edge) || !points.some(p => p[axis] > edge)) continue;
        positions.push(points.reduce((sum, p) => sum + p[across], 0) / points.length);
        if (type === 'highway' || type === 'interstate') highways++;
      }
      return { positions, highways };
    };
    const ns = routes('z', this.height);
    const ew = routes('x', this.width);
    const edgeX = this.width / 2 - 10;
    const edgeZ = this.height / 2 - 10;
    const add = (id: string, type: RoadType, start: MapPoint, end: MapPoint) => {
      const points = this.generateSmoothBezierPath(start, end, type, towns);
      roads.push({ id: `connectivity_${id}`, points, width: ROAD_WIDTHS[type], type });
    };
    const northSouth = (id: string, type: RoadType, jitter: number) => {
      const x = this.findDiversePosition(ns.positions, this.width);
      add(id, type, { x: x + this.rng.nextFloat(-jitter, jitter), z: -edgeZ },
        { x: x + this.rng.nextFloat(-jitter, jitter), z: edgeZ });
      ns.positions.push(x);
    };
    if (ns.highways === 0) northSouth('ns_straight_highway', 'highway', 5);
    if (ns.highways < 2) {
      const x = this.findDiversePosition(ns.positions, this.width);
      const offset = (this.width * this.rng.nextFloat(0.3, 0.5) / 2) * (this.rng.next() > 0.5 ? 1 : -1);
      const start = Math.max(-edgeX, Math.min(edgeX, x - offset));
      const end = Math.max(-edgeX, Math.min(edgeX, x + offset));
      add('ns_curvy_highway', 'highway', { x: start, z: -edgeZ }, { x: end, z: edgeZ });
      ns.positions.push((start + end) / 2);
    }
    for (let i = 0; ns.positions.length < 3; i++) northSouth(`ns_filler_${i}`, 'town', 15);

    const needed = Math.max(ew.highways ? 0 : 1, 5 - ns.positions.length - ew.positions.length);
    const variance = this.height * 0.4;
    for (let i = 0; i < needed; i++) {
      const z = this.findDiversePosition(ew.positions, this.height);
      const jitter = () => Math.max(-edgeZ, Math.min(edgeZ, z + this.rng.nextFloat(-variance, variance)));
      const start = jitter();
      const end = jitter();
      add(`ew_${i}`, ew.highways === 0 && i === 0 ? 'highway' : 'town',
        { x: -edgeX, z: start }, { x: edgeX, z: end });
      ew.positions.push((start + end) / 2);
    }
  }

  /**
   * Find a diverse position that maximizes distance from existing positions
   */
  private findDiversePosition(existingPositions: number[], range: number): number {
    if (existingPositions.length === 0) {
      // First position: place near center with some randomness
      return this.rng.nextFloat(-range / 6, range / 6);
    }

    // Try multiple candidates and pick the one furthest from existing positions
    const numCandidates = 10;
    let bestPosition = 0;
    let bestMinDist = -Infinity;

    for (let i = 0; i < numCandidates; i++) {
      const candidate = this.rng.nextFloat(-range / 2 + 30, range / 2 - 30);

      // Find minimum distance to existing positions
      const minDist = Math.min(
        ...existingPositions.map(pos => Math.abs(candidate - pos))
      );

      if (minDist > bestMinDist) {
        bestMinDist = minDist;
        bestPosition = candidate;
      }
    }

    return bestPosition;
  }

  /**
   * Generate smooth bezier path between two points
   * Uses cubic bezier with curvature limits based on road type
   */
  private generateSmoothBezierPath(
    start: { x: number; z: number },
    end: { x: number; z: number },
    roadType: RoadType,
    avoidZones: RoadObstacle[]
  ): { x: number; z: number }[] {
    const points: { x: number; z: number }[] = [];

    // Separate lakes from other avoid zones
    const lakes: RoadObstacle[] = [];
    const nonLakeZones = [...avoidZones];

    for (const water of this.waterBodies) {
      if (water.type === 'lake') {
        const center = this.getWaterBodyCenter(water);
        lakes.push({
          x: center.x,
          z: center.z,
          radius: (water.radius ?? 50) + 30, // Lake radius + 30m buffer
        });
      }
    }

    // Check if the direct path intersects any lakes
    const pathWaypoints = this.generateLakeAvoidanceWaypoints(start, end, lakes);

    // If waypoints were added, generate path through waypoints
    if (pathWaypoints.length > 2) {
      // Generate smooth path through each segment
      const allPoints: { x: number; z: number }[] = [];
      for (let i = 0; i < pathWaypoints.length - 1; i++) {
        const segmentStart = pathWaypoints[i]!;
        const segmentEnd = pathWaypoints[i + 1]!;
        const segmentPoints = straightRoad(segmentStart, segmentEnd, Math.max(3, Math.floor(distance(segmentStart, segmentEnd) / Math.max(20, this.cellSize))));
        // Skip first point of subsequent segments to avoid duplicates
        if (i > 0) segmentPoints.shift();
        allPoints.push(...segmentPoints);
      }
      return allPoints;
    }

    // No lake intersections, proceed with normal generation
    const allAvoidZones = [...nonLakeZones, ...lakes];

    // NOTE: Terrain features (mountains, hills, plateaus) are NOT added to avoid zones
    // Roads will cut through terrain and the grading system will flatten the road bed
    // This prevents sharp turns caused by trying to go around terrain features

    // Calculate path length for determining segment count
    const dx = end.x - start.x;
    const dz = end.z - start.z;
    const pathLength = Math.sqrt(dx * dx + dz * dz);

    // Curvature limits based on road type (much gentler - reduced by 60%)
    const curvatureLimits: Record<RoadType, number> = {
      interstate: 0.02, // Very gentle - almost straight
      highway: 0.04,    // Very gentle
      bridge: 0.02,     // Bridges are straight
      town: 0.08,       // Gentle curves
      dirt: 0.15,       // Can have moderate curves
    };
    const maxCurvature = curvatureLimits[roadType];

    // Number of control points based on path length (fewer = smoother)
    const numControlPoints = Math.max(3, Math.min(8, Math.floor(pathLength / 80)));

    // Generate smooth deviation pattern using noise-like smooth random values
    // This prevents sharp direction changes between control points
    const deviationPattern: number[] = [];
    for (let i = 0; i <= numControlPoints; i++) {
      const t = i / numControlPoints;
      // Use smooth noise-like pattern instead of pure random
      const noiseValue = Math.sin(t * Math.PI * 2 + this.rng.nextFloat(0, Math.PI * 2));
      // Scale deviation down strongly at endpoints for smooth entry/exit
      const endpointScale = Math.sin(t * Math.PI);
      deviationPattern.push(noiseValue * endpointScale);
    }

    // Smooth the deviation pattern to prevent sharp turns
    const smoothedPattern: number[] = [];
    for (let i = 0; i <= numControlPoints; i++) {
      if (i === 0 || i === numControlPoints) {
        smoothedPattern.push(0); // No deviation at endpoints
      } else {
        // Average with neighbors for smoothness
        const prev = deviationPattern[i - 1] ?? 0;
        const curr = deviationPattern[i] ?? 0;
        const next = deviationPattern[i + 1] ?? 0;
        smoothedPattern.push((prev + curr * 2 + next) / 4);
      }
    }

    // Generate control points with smooth deviations
    const controlPoints: { x: number; z: number }[] = [];
    // Maximum perpendicular deviation from straight line - allows detours around lakes
    // Increased to 40% and 1000m to allow roads to route around large cities
    const maxPerpendicularDeviation = Math.min(pathLength * 0.4, 1000); // Increased from 200m

    for (let i = 0; i <= numControlPoints; i++) {
      const t = i / numControlPoints;
      const straightX = start.x + dx * t;
      const straightZ = start.z + dz * t;
      let baseX = straightX;
      let baseZ = straightZ;

      // Add perpendicular deviation using smoothed pattern
      const deviationScale = maxCurvature * pathLength;
      const perpX = -dz / pathLength;
      const perpZ = dx / pathLength;
      const deviation = smoothedPattern[i]! * deviationScale;

      baseX += perpX * deviation;
      baseZ += perpZ * deviation;

      // Avoid zones (towns and lakes) - push away more strongly
      for (const zone of allAvoidZones) {
        const distToZone = Math.sqrt((baseX - zone.x) ** 2 + (baseZ - zone.z) ** 2);
        if (distToZone < zone.radius + 40) {
          // Push away from zone more aggressively for lakes
          const pushDir = Math.atan2(baseZ - zone.z, baseX - zone.x);
          const targetDist = zone.radius + 40;
          const pushDist = Math.min(targetDist - distToZone + 20, 150); // Max 150m push (increased from 50m)
          baseX += Math.cos(pushDir) * pushDist;
          baseZ += Math.sin(pushDir) * pushDist;
        }
      }

      // Clamp total deviation from straight line to prevent extreme detours
      const deviationFromStraight = Math.sqrt(
        (baseX - straightX) ** 2 + (baseZ - straightZ) ** 2
      );
      if (deviationFromStraight > maxPerpendicularDeviation) {
        const scale = maxPerpendicularDeviation / deviationFromStraight;
        baseX = straightX + (baseX - straightX) * scale;
        baseZ = straightZ + (baseZ - straightZ) * scale;
      }

      controlPoints.push({ x: baseX, z: baseZ });
    }

    // Validate and fix control points to prevent sharp turns and loops
    // Calculate the main direction of travel
    const mainDirX = dx / pathLength;
    const mainDirZ = dz / pathLength;

    // Helper to check if a point makes forward progress
    const getForwardProgress = (p: { x: number; z: number }) => {
      return (p.x - start.x) * mainDirX + (p.z - start.z) * mainDirZ;
    };

    // Helper to calculate turn angle between three points
    const getTurnAngle = (p1: { x: number; z: number }, p2: { x: number; z: number }, p3: { x: number; z: number }) => {
      const dx1 = p2.x - p1.x;
      const dz1 = p2.z - p1.z;
      const dx2 = p3.x - p2.x;
      const dz2 = p3.z - p2.z;
      const len1 = Math.sqrt(dx1 * dx1 + dz1 * dz1);
      const len2 = Math.sqrt(dx2 * dx2 + dz2 * dz2);
      if (len1 < 0.001 || len2 < 0.001) return 0;
      const dot = (dx1 * dx2 + dz1 * dz2) / (len1 * len2);
      return Math.acos(Math.max(-1, Math.min(1, dot)));
    };

    // Fix control points that would create sharp turns or go backwards
    const maxTurnAngle = Math.PI / 2; // 90 degrees max
    const fixedControlPoints: { x: number; z: number }[] = [controlPoints[0]!];

    for (let i = 1; i < controlPoints.length - 1; i++) {
      const prev = fixedControlPoints[fixedControlPoints.length - 1]!;
      const curr = controlPoints[i]!;
      const next = controlPoints[i + 1]!;

      // Check forward progress - point should be further along than previous
      const prevProgress = getForwardProgress(prev);
      const currProgress = getForwardProgress(curr);

      if (currProgress <= prevProgress) {
        // Point goes backwards - interpolate along main path instead
        const t = i / numControlPoints;
        fixedControlPoints.push({
          x: start.x + dx * t,
          z: start.z + dz * t,
        });
        continue;
      }

      // Check turn angle
      const turnAngle = getTurnAngle(prev, curr, next);
      if (turnAngle > maxTurnAngle) {
        // Turn too sharp - interpolate between prev and a point on the straight path
        const t = i / numControlPoints;
        const straightPoint = {
          x: start.x + dx * t,
          z: start.z + dz * t,
        };
        // Blend towards the straight path
        fixedControlPoints.push({
          x: curr.x * 0.3 + straightPoint.x * 0.7,
          z: curr.z * 0.3 + straightPoint.z * 0.7,
        });
        continue;
      }

      fixedControlPoints.push(curr);
    }

    // Always add the final point
    fixedControlPoints.push(controlPoints[controlPoints.length - 1]!);

    // Generate smooth curve through fixed control points using Catmull-Rom
    // Increase segment density for smoother, more natural-looking roads
    const segmentsPerControl = Math.max(8, Math.floor(pathLength / (fixedControlPoints.length * Math.max(5, this.cellSize))));

    for (let i = 0; i < fixedControlPoints.length - 1; i++) {
      const p0 = fixedControlPoints[Math.max(0, i - 1)]!;
      const p1 = fixedControlPoints[i]!;
      const p2 = fixedControlPoints[i + 1]!;
      const p3 = fixedControlPoints[Math.min(fixedControlPoints.length - 1, i + 2)]!;

      for (let j = 0; j < segmentsPerControl; j++) {
        const t = j / segmentsPerControl;
        const t2 = t * t;
        const t3 = t2 * t;

        // Catmull-Rom spline
        const x = 0.5 * (
          (2 * p1.x) +
          (-p0.x + p2.x) * t +
          (2 * p0.x - 5 * p1.x + 4 * p2.x - p3.x) * t2 +
          (-p0.x + 3 * p1.x - 3 * p2.x + p3.x) * t3
        );

        const z = 0.5 * (
          (2 * p1.z) +
          (-p0.z + p2.z) * t +
          (2 * p0.z - 5 * p1.z + 4 * p2.z - p3.z) * t2 +
          (-p0.z + 3 * p1.z - 3 * p2.z + p3.z) * t3
        );

        points.push({ x, z });
      }
    }

    // Add final point
    points.push({ x: end.x, z: end.z });

    // Clamp all points to battlefield boundaries to ensure roads stay within map
    const clampedPoints = this.clampRoadPointsToBoundaries(points);

    return clampedPoints;
  }

  /**
   * Clamp road points to stay within battlefield boundaries
   * Ensures roads don't extend beyond the map edges
   */
  private clampRoadPointsToBoundaries(points: { x: number; z: number }[]): { x: number; z: number }[] {
    const margin = 5; // 5 meter margin from edge to prevent roads right at boundary
    const minX = -this.width / 2 + margin;
    const maxX = this.width / 2 - margin;
    const minZ = -this.height / 2 + margin;
    const maxZ = this.height / 2 - margin;

    return points.map(point => ({
      x: Math.max(minX, Math.min(maxX, point.x)),
      z: Math.max(minZ, Math.min(maxZ, point.z)),
    }));
  }

  /**
   * Check if terrain at position is suitable for a capture zone
   * Relaxed requirements: we no longer strictly forbid water/river in the entire zone,
   * because we will search for a valid spot for the objective building.
   * Just avoid completely invalid areas (deep ocean, mountains).
   */
  private isTerrainSuitableForCaptureZone(
    worldX: number,
    worldZ: number,
    width: number,
    height: number
  ): boolean {
    // These are provisional samples. The final layout pass enforces bounds and
    // routes after scenery generation, keeping the seeded geography independent.
    // Sample terrain at several points within the capture zone footprint
    // Check center, corners, and midpoints of edges
    const positions = [
      { x: worldX, z: worldZ }, // Center
      { x: worldX - width / 2, z: worldZ - height / 2 }, // Top-left
      { x: worldX + width / 2, z: worldZ - height / 2 }, // Top-right
      { x: worldX - width / 2, z: worldZ + height / 2 }, // Bottom-left
      { x: worldX + width / 2, z: worldZ + height / 2 }, // Bottom-right
    ];

    const elevations: number[] = [];
    let waterCount = 0;

    for (const pos of positions) {
      const terrain = this.getTerrainAt(pos.x, pos.z);
      if (!terrain) continue;

      // Count water cells
      if (terrain.type === 'water' || terrain.type === 'river') {
        waterCount++;
      } else {
        elevations.push(terrain.elevation);
      }
    }

    // If more than 60% is water, reject the zone
    if (waterCount > positions.length * 0.6) return false;

    // If we have no dry land samples, reject
    if (elevations.length === 0) return false;

    // Check elevation variance - reject absolute mountain peaks
    const minElevation = Math.min(...elevations);
    const maxElevation = Math.max(...elevations);
    const elevationVariance = maxElevation - minElevation;

    // Allow more variance for larger zones
    // Relaxed check: allow up to 25m variance across the whole zone
    if (elevationVariance > 25) {
      return false; // Too steep/rugged
    }

    return true;
  }

  /**
   * Find a valid location for an objective building within the zone area
   * Scans for a flat, dry spot of size 20x20m
   */
  private findValidObjectiveLocation(
    zoneX: number,
    zoneZ: number,
    zoneWidth: number,
    zoneHeight: number
  ): { x: number; z: number } | null {
    // Try center first
    if (this.isLocationValidForBuilding(zoneX, zoneZ, 20)) {
      return { x: zoneX, z: zoneZ };
    }

    // Search in a grid pattern
    const step = 20; // 20m grid
    const halfW = zoneWidth / 2 - 10; // Keep 10m margin
    const halfH = zoneHeight / 2 - 10;

    // Spiral search or grid search
    // Simple grid search for now
    for (let x = -halfW; x <= halfW; x += step) {
      for (let z = -halfH; z <= halfH; z += step) {
        // Skip center (already checked)
        if (Math.abs(x) < 5 && Math.abs(z) < 5) continue;

        const worldX = zoneX + x;
        const worldZ = zoneZ + z;

        if (this.isLocationValidForBuilding(worldX, worldZ, 20)) {
          return { x: worldX, z: worldZ };
        }
      }
    }

    // Attempt random samples as fallback
    for (let i = 0; i < 20; i++) {
      const x = this.rng.nextFloat(-halfW, halfW);
      const z = this.rng.nextFloat(-halfH, halfH);
      const worldX = zoneX + x;
      const worldZ = zoneZ + z;
      if (this.isLocationValidForBuilding(worldX, worldZ, 20)) {
        return { x: worldX, z: worldZ };
      }
    }

    return null;
  }

  /**
   * Helper to check if a specific spot is valid for a building
   */
  private isLocationValidForBuilding(x: number, z: number, size: number): boolean {
    const halfSize = size / 2;
    // Check corners and center
    const checks = [
      { x: x, z: z },
      { x: x - halfSize, z: z - halfSize },
      { x: x + halfSize, z: z - halfSize },
      { x: x - halfSize, z: z + halfSize },
      { x: x + halfSize, z: z + halfSize },
    ];

    const elevs: number[] = [];

    for (const p of checks) {
      const t = this.getTerrainAt(p.x, p.z);
      if (!t) return false;
      if (t.type === 'water' || t.type === 'river') return false;
      // Avoid roads? Maybe, but objectives near roads are fine.
      // Avoid overlapping existing buildings? Logic needs that context, but this is map gen.
      elevs.push(t.elevation);
    }

    // Check flatness
    const min = Math.min(...elevs);
    const max = Math.max(...elevs);
    if (max - min > 5) return false; // Max 5m slope for the building itself

    return true;
  }



  private findSettlementObjective(roads: readonly Road[]): CaptureZone | undefined {
    const settlements = this.settlements.filter(site => site.buildings.length >= 4)
      .sort((a, b) => Number(a.size === 'hamlet') - Number(b.size === 'hamlet')
        || Math.hypot(a.position.x, a.position.z) - Math.hypot(b.position.x, b.position.z));
    const buildings = settlements.flatMap(site => site.buildings);
    const width = 82;
    const height = width * 0.82;
    for (const settlement of settlements) {
      for (const offset of [17, 25, 33]) {
        for (let direction = 0; direction < 8; direction++) {
          const angle = settlement.mainAxis + (direction + 0.5) * Math.PI / 4;
          const x = settlement.position.x + Math.cos(angle) * offset;
          const z = settlement.position.z + Math.sin(angle) * offset;
          if (!this.isLocationValidForBuilding(x, z, 13) || !this.isTerrainSuitableForCaptureZone(x, z, width, height)) continue;
          if (this.bridges.some(bridge => Math.hypot(x - bridge.x, z - bridge.z) < Math.max(45, bridge.length / 2 + 24))) continue;
          if (buildings.some(building => Math.hypot(x - building.x, z - building.z) < Math.hypot(building.width, building.depth) / 2 + 7)) continue;

          let roadsideDistance = Infinity;
          let approach: MapPoint | undefined;
          for (const road of roads) {
            if (road.type === 'bridge') continue;
            for (let i = 1; i < road.points.length; i++) {
              const closest = this.projectToSegment({ x, z }, road.points[i - 1]!, road.points[i]!);
              const distance = Math.hypot(x - closest.x, z - closest.z) - road.width / 2;
              if (distance < roadsideDistance) {
                roadsideDistance = distance;
                approach = closest;
              }
            }
          }
          if (!approach || roadsideDistance < 8 || roadsideDistance > 26
            || !this.hasClearApproach(approach, { x, z }, buildings)) continue;

          const id = 'zone_settlement';
          settlement.captureZoneId = id;
          return {
            id, name: 'ALPHA', objectiveType: 'supply_cache', x, z, objectiveX: x, objectiveZ: z, width, height,
            pointsPerTick: 2, owner: 'neutral', captureProgress: 0, visualVariant: 0,
          };
        }
      }
    }
  }

  private hasClearApproach(from: MapPoint, to: MapPoint, buildings: readonly Building[]): boolean {
    const distance = Math.hypot(to.x - from.x, to.z - from.z);
    const steps = Math.max(1, Math.ceil(distance / 4));
    let elevation = this.getElevationAt(from.x, from.z);
    for (let i = 0; i <= steps; i++) {
      const x = from.x + (to.x - from.x) * i / steps;
      const z = from.z + (to.z - from.z) * i / steps;
      const nextElevation = this.getElevationAt(x, z);
      if (!this.isDrySettlementPoint(x, z) || Math.abs(nextElevation - elevation) > distance / steps * 0.85
        || buildings.some(building => Math.abs(x - building.x) < building.width / 2 + 2
          && Math.abs(z - building.z) < building.depth / 2 + 2)) return false;
      elevation = nextElevation;
    }
    return true;
  }

  private generateCaptureZones(deploymentZones: DeploymentZone[], roads: readonly Road[]): CaptureZone[] {
    // NATO phonetic alphabet for zone callsigns
    const NATO_PHONETIC = [
      'ALPHA', 'BRAVO', 'CHARLIE', 'DELTA', 'ECHO',
      'FOXTROT', 'GOLF', 'HOTEL', 'INDIA', 'JULIET',
      'KILO', 'LIMA', 'MIKE', 'NOVEMBER', 'OSCAR',
    ];

    const sizeConfig = MAP_SIZES[this.size];
    const numZones = sizeConfig.zones;
    const zones: CaptureZone[] = [];
    const minZoneDistance = 60; // Minimum distance between zone edges

    // Scale factors
    const mapRadius = Math.min(this.width, this.height) * 0.45; // Safe generating area

    // Helper to check for overlaps with existing zones
    const checkOverlap = (x: number, z: number, w: number, h: number): boolean => {
      for (const zone of zones) {
        // loose AABB check with buffer
        const xDist = Math.abs(x - zone.x);
        const zDist = Math.abs(z - zone.z);
        const minX = (w + zone.width) / 2 + minZoneDistance;
        const minZ = (h + zone.height) / 2 + minZoneDistance;

        if (xDist < minX && zDist < minZ) {
          return true; // Overlap
        }
      }
      return false;
    };



    // 1. PLACE CENTRAL OBJECTIVE (Large, low value)
    const settlementObjective = this.size === 'small' ? undefined : this.findSettlementObjective(roads);
    const centerW = this.rng.nextFloat(100, 210);
    const centerH = this.rng.nextFloat(100, 210);
    const centerPos = settlementObjective ? undefined : this.findHighGroundPosition(0, 0, 100, centerW, centerH, deploymentZones);

    if (settlementObjective) {
      zones.push(settlementObjective);
    } else if (centerPos) {
      zones.push({
        id: 'zone_central',
        name: NATO_PHONETIC[0]!,
        x: centerPos.x,
        z: centerPos.z,
        width: centerW,
        height: centerH,
        pointsPerTick: 1, // Central, easy to find, hard to hold but low value
        owner: 'neutral',
        captureProgress: 0,
        objectiveType: 'radio_tower',
        visualVariant: 0,
      });
    }

    // 2. PLACE REMAINING ZONES
    let failures = 0;
    const maxFailures = 50;
    this.rng.skipShuffle(this.biomeConfig.objectiveTypes);

    while (zones.length < numZones && failures < maxFailures) {
      // Random position in the map
      const angle = this.rng.nextFloat(0, Math.PI * 2);
      // Distribute from near center to edge, but push outwards for variety
      const distPercent = Math.sqrt(this.rng.nextFloat(0.1, 1.0)); // Bias away from center
      const dist = distPercent * mapRadius;

      const targetX = Math.cos(angle) * dist;
      const targetZ = Math.sin(angle) * dist;

      // Determine size and points based on distance from center
      let width: number, height: number, _points: number;

      if (distPercent < 0.3) {
        // Inner ring: Large size, low points
        width = this.rng.nextFloat(80, 180);
        height = this.rng.nextFloat(80, 180);
        _points = 1;
      } else if (distPercent < 0.6) {
        // Mid ring: Medium size, medium points
        width = this.rng.nextFloat(60, 150);
        height = this.rng.nextFloat(60, 150);
        _points = 2;
      } else {
        // Outer ring: Small size, high points - reward pushing to flanks
        width = this.rng.nextFloat(40, 105);
        height = this.rng.nextFloat(40, 105);
        _points = 3;
      }
      const zonePoints = _points;

      // Try to find valid terrain
      const pos = this.findValidCaptureZonePosition(targetX, targetZ, width, height, 100, deploymentZones);

      if (pos) {
        // Check for overlap with buffer
        if (!checkOverlap(pos.x, pos.z, width, height)) {
          const zoneIndex = zones.length;
          zones.push({
            id: `zone_${String.fromCharCode(65 + zoneIndex)}`,
            name: NATO_PHONETIC[zoneIndex] ?? `ZONE ${String.fromCharCode(65 + zoneIndex)}`,
            x: pos.x,
            z: pos.z,
            objectiveX: pos.objectiveX ?? pos.x,
            objectiveZ: pos.objectiveZ ?? pos.z,
            width,
            height,
            pointsPerTick: zonePoints,
            owner: 'neutral',
            captureProgress: 0,
            objectiveType: 'supply_cache',
            visualVariant: Math.floor(this.rng.next() * 3)
          });

          failures = 0; // Reset failures on success
        } else {
          failures++;
        }
      } else {
        failures++;
      }
    }

    if (zones.length < numZones) {
      console.warn(`Could only generate ${zones.length}/${numZones} capture zones due to placement constraints.`);
    }

    return zones;
  }

  /**
   * Find a position with high elevation within a search area
   */
  private findHighGroundPosition(
    centerX: number,
    centerZ: number,
    searchRadius: number,
    width: number,
    height: number,
    deploymentZones?: DeploymentZone[]
  ): { x: number; z: number } | null {
    let bestPos = { x: centerX, z: centerZ };
    let maxElevation = -Infinity;
    const samples = 12;

    for (let i = 0; i < samples; i++) {
      const angle = (i / samples) * Math.PI * 2;
      const dist = this.rng.nextFloat(0, searchRadius);
      const x = centerX + Math.cos(angle) * dist;
      const z = centerZ + Math.sin(angle) * dist;

      const elev = this.getElevationAt(x, z);

      // Check deployment zones if provided
      let validPos = true;
      if (deploymentZones) {
        const buffer = 50;
        for (const zone of deploymentZones) {
          const minX = zone.minX - buffer - width / 2;
          const maxX = zone.maxX + buffer + width / 2;
          const minZ = zone.minZ - buffer - height / 2;
          const maxZ = zone.maxZ + buffer + height / 2;
          if (x >= minX && x <= maxX && z >= minZ && z <= maxZ) {
            validPos = false;
            break;
          }
        }
      }

      if (validPos && elev > maxElevation && this.isTerrainSuitableForCaptureZone(x, z, width, height)) {
        maxElevation = elev;
        bestPos = { x, z };
      }
    }

    return maxElevation > -Infinity ? bestPos : null;
  }

  /**
   * Find a position with high elevation within a search area
   */
  private findValidCaptureZonePosition(
    targetX: number,
    targetZ: number,
    width: number,
    height: number,
    searchRadius: number,
    deploymentZones?: DeploymentZone[]
  ): { x: number; z: number; objectiveX?: number; objectiveZ?: number } | null {
    const centerX = targetX;
    const centerZ = targetZ;

    let bestPos: { x: number; z: number; objectiveX?: number; objectiveZ?: number } | null = null;
    let maxElevation = -Infinity;
    const samples = 12;

    for (let i = 0; i < samples; i++) {
      const angle = (i / samples) * Math.PI * 2;
      const dist = this.rng.nextFloat(0, searchRadius);
      const x = centerX + Math.cos(angle) * dist;
      const z = centerZ + Math.sin(angle) * dist;

      const elev = this.getElevationAt(x, z);

      // Check deployment zones if provided
      let validPos = true;
      if (deploymentZones) {
        const buffer = 50;
        for (const zone of deploymentZones) {
          const minX = zone.minX - buffer - width / 2;
          const maxX = zone.maxX + buffer + width / 2;
          const minZ = zone.minZ - buffer - height / 2;
          const maxZ = zone.maxZ + buffer + height / 2;
          if (x >= minX && x <= maxX && z >= minZ && z <= maxZ) {
            validPos = false;
            break;
          }
        }
      }

      if (validPos && this.isTerrainSuitableForCaptureZone(x, z, width, height)) {
        // New logic: search for a valid objective placement spot within this valid zone
        const objectiveLoc = this.findValidObjectiveLocation(x, z, width, height);

        if (objectiveLoc) {
          // Prefer higher elevation if multiple valid found
          if (elev > maxElevation) {
            maxElevation = elev;
            bestPos = { x, z, objectiveX: objectiveLoc.x, objectiveZ: objectiveLoc.z };
          }
        }
      }
    }

    return bestPos;
  }



  // Old generateBuildings, generateTown, and generateRoadBuildings methods
  // have been replaced by the settlement system (see generateSettlements() and
  // generateRoadBuildings() methods above)

  private removeOverlappingBuildings(buildings: Building[]): Building[] {
    const result: Building[] = [];

    for (const building of buildings) {
      let overlaps = false;

      for (const existing of result) {
        const dx = Math.abs(building.x - existing.x);
        const dz = Math.abs(building.z - existing.z);
        const minDx = (building.width + existing.width) / 2 + 5;
        const minDz = (building.depth + existing.depth) / 2 + 5;

        if (dx < minDx && dz < minDz) {
          overlaps = true;
          break;
        }
      }

      if (!overlaps) {
        result.push(building);
      }
    }

    return result;
  }

  private generateNaturalTerrain(roads: Road[], buildings: Building[]): void {
    const roadFootprint = this.getRoadFootprint(roads);
    // Past 10 km, expand the groves with the grid instead of adding more of them.
    const extent = Math.max(this.width, this.height);
    const mapScale = Math.min(10000, extent) / 300;
    const radiusScale = Math.sqrt(mapScale) * Math.max(1, extent / 10000);

    // Maximum forest radius scales with map size (about 8% of map dimension)
    // - 300m map: ~24m max radius
    // - 10000m map: ~800m max radius
    const maxForestRadius = Math.max(this.width, this.height) * 0.08;

    // Apply biome forest density (from biome config instead of random)
    const forestDensity = this.rng.nextFloat(
      this.biomeConfig.forestDensity.min,
      this.biomeConfig.forestDensity.max
    );

    // Base forest count scales with density AND map size
    // Scale min forests with map size (at least 1, but scaling up)
    const minForests = Math.floor(4 * forestDensity * Math.max(1, mapScale * 0.5));

    const maxForests = Math.floor((4 + mapScale * 3) * forestDensity);

    const numForests = this.rng.nextInt(minForests, Math.max(minForests + 1, maxForests));

    // Forest size also scales with density
    const baseSizeMin = 20 * (0.8 + forestDensity * 0.2);
    const baseSizeMax = 50 * (0.8 + forestDensity * 0.4);

    const margin = Math.max(30, this.width * 0.05);

    for (let i = 0; i < numForests; i++) {
      const centerX = this.rng.nextFloat(-this.width / 2 + margin, this.width / 2 - margin);
      const centerZ = this.rng.nextFloat(-this.height / 2 + margin, this.height / 2 - margin);
      // Scale forest radius with map size, density, and biome size scale
      const baseRadius = this.rng.nextFloat(baseSizeMin, baseSizeMax);
      const scaledRadius = baseRadius * radiusScale * this.biomeConfig.forestSizeScale;
      const radius = Math.min(scaledRadius, maxForestRadius);

      this.paintForest(centerX, centerZ, radius, roadFootprint, buildings);
    }

    // For very high density maps, add additional scattered tree clusters
    if (forestDensity > 2.5) {
      const numClusters = this.rng.nextInt(5, Math.floor(15 * (forestDensity - 2)));
      for (let i = 0; i < numClusters; i++) {
        const centerX = this.rng.nextFloat(-this.width / 2 + margin, this.width / 2 - margin);
        const centerZ = this.rng.nextFloat(-this.height / 2 + margin, this.height / 2 - margin);
        // Smaller scattered clusters, also capped, with biome size scale
        const clusterRadius = Math.min(
          this.rng.nextFloat(10, 25) * radiusScale * this.biomeConfig.forestSizeScale,
          maxForestRadius
        );
        this.paintForest(centerX, centerZ, clusterRadius, roadFootprint, buildings);
      }
    }

    // Smoothing pass: blend forests that are within 5m edge-to-edge
    // This creates more natural connected shapes and unique forest formations
    this.smoothForestEdges(roadFootprint, buildings);
  }

  private paintForest(
    centerX: number,
    centerZ: number,
    radius: number,
    roadFootprint: Uint8Array[],
    buildings: Building[]
  ): void {
    const cols = this.terrain[0]!.length;
    const rows = this.terrain.length;

    // Use unique seed offset based on forest center for variety
    const forestSeed = Math.abs(centerX * 1000 + centerZ) % 10000;

    // Generate 16 unique radii for cardinal directions (every 22.5 degrees)
    const numDirections = 16;
    const directionalRadii: number[] = [];
    for (let i = 0; i < numDirections; i++) {
      // Each direction gets a random multiplier between 0.3 and 1.4 of base radius
      const noise = this.pseudoNoise(forestSeed + i * 100, forestSeed - i * 50);
      const multiplier = 0.3 + noise * 1.1; // Range: 0.3 to 1.4
      directionalRadii.push(radius * multiplier);
    }

    // Largest directional multiplier (1.4) plus both edge noise terms (0.23).
    const extent = radius * 1.64;
    const gridX = centerX + this.width / 2;
    const gridZ = centerZ + this.height / 2;
    const minX = Math.max(0, Math.floor((gridX - extent) / this.cellSize));
    const minZ = Math.max(0, Math.floor((gridZ - extent) / this.cellSize));
    const maxX = Math.min(cols - 1, Math.ceil((gridX + extent) / this.cellSize));
    const maxZ = Math.min(rows - 1, Math.ceil((gridZ + extent) / this.cellSize));
    for (let z = minZ; z <= maxZ; z++) {
      for (let x = minX; x <= maxX; x++) {
        const worldX = (x * this.cellSize) - this.width / 2;
        const worldZ = (z * this.cellSize) - this.height / 2;

        const dx = worldX - centerX;
        const dz = worldZ - centerZ;
        const dist = Math.sqrt(dx * dx + dz * dz);

        // Calculate angle from forest center (0 to 2*PI)
        let angle = Math.atan2(dz, dx);
        if (angle < 0) angle += Math.PI * 2;

        // Find which two directional radii to interpolate between
        const anglePerDirection = (Math.PI * 2) / numDirections;
        const directionIndex = angle / anglePerDirection;
        const lowerIndex = Math.floor(directionIndex) % numDirections;
        const upperIndex = (lowerIndex + 1) % numDirections;

        // Blend factor between the two directions (0 to 1)
        const blendFactor = directionIndex - Math.floor(directionIndex);

        // Smooth interpolation using smoothstep for natural blending
        const smoothBlend = blendFactor * blendFactor * (3 - 2 * blendFactor);

        // Interpolate between the two directional radii
        const baseEffectiveRadius = directionalRadii[lowerIndex]! * (1 - smoothBlend) +
          directionalRadii[upperIndex]! * smoothBlend;

        // Add fine detail noise for jagged edges (smaller scale variation)
        const fineNoise1 = this.pseudoNoise(
          worldX * 0.12 + forestSeed,
          worldZ * 0.12
        ) * radius * 0.15;

        const fineNoise2 = this.pseudoNoise(
          worldX * 0.25 + forestSeed + 200,
          worldZ * 0.25
        ) * radius * 0.08;

        const effectiveRadius = baseEffectiveRadius + fineNoise1 + fineNoise2;

        if (dist < effectiveRadius) {
          // Check if not on road, building, or water
          if (!roadFootprint[z]![x] &&
            !this.isOnBuilding(worldX, worldZ, buildings) &&
            !this.isOnWater(worldX, worldZ)) {
            this.terrain[z]![x]!.type = 'forest';
            this.terrain[z]![x]!.cover = 'heavy';
          }
        }
      }
    }
  }

  /**
   * Smoothing pass to blend forests that are within 5m edge-to-edge
   * This creates more natural, connected forest shapes instead of isolated circles
   */
  private smoothForestEdges(roadFootprint: Uint8Array[], buildings: Building[]): void {
    const cols = this.terrain[0]!.length;
    const rows = this.terrain.length;

    // Calculate how many cells = 5 meters
    const blendDistance = Math.ceil(5 / this.cellSize);

    // Multiple passes to fully blend nearby forests
    const numPasses = 3;

    for (let pass = 0; pass < numPasses; pass++) {
      // Collect cells to convert to forest (don't modify during iteration)
      const cellsToForest: Array<{ x: number; z: number }> = [];

      for (let z = blendDistance; z < rows - blendDistance; z++) {
        for (let x = blendDistance; x < cols - blendDistance; x++) {
          const cell = this.terrain[z]![x]!;

          // Only process non-forest cells
          if (cell.type === 'forest' || cell.type === 'road' ||
            cell.type === 'building' || cell.type === 'river' ||
            cell.type === 'water') {
            continue;
          }

          // Count forest neighbors in the blend radius
          let forestNeighbors = 0;
          let totalChecked = 0;

          // Check neighboring cells within blend distance
          for (let dz = -blendDistance; dz <= blendDistance; dz++) {
            for (let dx = -blendDistance; dx <= blendDistance; dx++) {
              if (dx === 0 && dz === 0) continue;

              const dist = Math.sqrt(dx * dx + dz * dz);
              if (dist > blendDistance) continue;

              totalChecked++;
              const neighbor = this.terrain[z + dz]?.[x + dx];
              if (neighbor?.type === 'forest') {
                forestNeighbors++;
              }
            }
          }

          // If enough neighbors are forest, this cell bridges two forests
          // Threshold: at least 40% of nearby cells are forest
          const forestRatio = forestNeighbors / totalChecked;
          if (forestRatio >= 0.4) {
            // Check if this cell would connect distinct forest clusters
            // (has forest neighbors on at least 2 opposite-ish sides)
            const hasNorth = this.terrain[z - 1]?.[x]?.type === 'forest';
            const hasSouth = this.terrain[z + 1]?.[x]?.type === 'forest';
            const hasEast = this.terrain[z]?.[x + 1]?.type === 'forest';
            const hasWest = this.terrain[z]?.[x - 1]?.type === 'forest';
            const hasNE = this.terrain[z - 1]?.[x + 1]?.type === 'forest';
            const hasNW = this.terrain[z - 1]?.[x - 1]?.type === 'forest';
            const hasSE = this.terrain[z + 1]?.[x + 1]?.type === 'forest';
            const hasSW = this.terrain[z + 1]?.[x - 1]?.type === 'forest';

            // Check for bridging pattern (forest on opposing sides)
            const bridgesNS = (hasNorth || hasNE || hasNW) && (hasSouth || hasSE || hasSW);
            const bridgesEW = (hasEast || hasNE || hasSE) && (hasWest || hasNW || hasSW);
            const bridgesDiag1 = (hasNE) && (hasSW);
            const bridgesDiag2 = (hasNW) && (hasSE);

            if (bridgesNS || bridgesEW || bridgesDiag1 || bridgesDiag2 || forestRatio >= 0.5) {
              const worldX = (x * this.cellSize) - this.width / 2;
              const worldZ = (z * this.cellSize) - this.height / 2;

              // Make sure not on road, building, or water
              if (!roadFootprint[z]![x] &&
                !this.isOnBuilding(worldX, worldZ, buildings) &&
                !this.isOnWater(worldX, worldZ)) {
                cellsToForest.push({ x, z });
              }
            }
          }
        }
      }

      // Apply the changes
      for (const cell of cellsToForest) {
        this.terrain[cell.z]![cell.x]!.type = 'forest';
        this.terrain[cell.z]![cell.x]!.cover = 'heavy';
      }

      // If no changes made, we're done
      if (cellsToForest.length === 0) break;
    }
  }

  private getRoadFootprint(roads: readonly Road[]): Uint8Array[] {
    const columns = this.terrain[0]!.length;
    const rows = this.terrain.length;
    const halfWidth = this.width / 2;
    const halfHeight = this.height / 2;
    const footprint = Array.from({ length: rows }, () => new Uint8Array(columns));
    for (const road of roads) {
      const clearance = road.width + 5;
      for (let i = 0; i < road.points.length - 1; i++) {
        const p1 = road.points[i]!;
        const p2 = road.points[i + 1]!;
        const startX = Math.max(0, Math.floor((Math.min(p1.x, p2.x) - clearance + halfWidth) / this.cellSize));
        const endX = Math.min(columns - 1, Math.ceil((Math.max(p1.x, p2.x) + clearance + halfWidth) / this.cellSize));
        const startZ = Math.max(0, Math.floor((Math.min(p1.z, p2.z) - clearance + halfHeight) / this.cellSize));
        const endZ = Math.min(rows - 1, Math.ceil((Math.max(p1.z, p2.z) + clearance + halfHeight) / this.cellSize));
        for (let z = startZ; z <= endZ; z++) {
          const worldZ = z * this.cellSize - halfHeight;
          const row = footprint[z]!;
          for (let x = startX; x <= endX; x++) {
            if (row[x]) continue;
            const worldX = x * this.cellSize - halfWidth;
            if (this.pointToSegmentDistance(worldX, worldZ, p1.x, p1.z, p2.x, p2.z) < clearance) row[x] = 1;
          }
        }
      }
    }
    return footprint;
  }

  private isOnBuilding(x: number, z: number, buildings: Building[]): boolean {
    for (const building of buildings) {
      const dx = Math.abs(x - building.x);
      const dz = Math.abs(z - building.z);
      if (dx < building.width / 2 + 5 && dz < building.depth / 2 + 5) {
        return true;
      }
    }
    return false;
  }

  /**
   * Check if a point is on any water body (lake, river, or pond)
   */
  private isOnWater(x: number, z: number): boolean {
    for (const water of this.waterBodies) {
      if (water.type === 'lake' || water.type === 'pond') {
        // Check if inside lake/pond polygon
        if (this.isPointInPolygon(x, z, water.points)) {
          return true;
        }
      } else if (water.type === 'river') {
        // Check distance to river path
        const halfWidth = water.width / 2;
        for (const i of this.nearbySegments(water, x, z)) {
          const p1 = water.points[i]!;
          const p2 = water.points[i + 1]!;
          const dist = this.pointToSegmentDistance(x, z, p1.x, p1.z, p2.x, p2.z);
          if (dist < halfWidth) {
            return true;
          }
        }
      }
    }
    return false;
  }

  /**
   * Check if a building overlaps with any water body
   */
  private isBuildingOnWater(building: Building): boolean {
    // Check building corners and center
    const halfW = building.width / 2;
    const halfD = building.depth / 2;
    const checkPoints = [
      { x: building.x, z: building.z }, // center
      { x: building.x - halfW, z: building.z - halfD }, // corners
      { x: building.x + halfW, z: building.z - halfD },
      { x: building.x - halfW, z: building.z + halfD },
      { x: building.x + halfW, z: building.z + halfD },
    ];

    for (const point of checkPoints) {
      if (this.isOnWater(point.x, point.z)) {
        return true;
      }
    }
    return false;
  }

  /**
   * Remove buildings from settlements that are on water
   * Called after water generation to clean up conflicts
   */
  private filterBuildingsOnWater(): void {
    for (const settlement of this.settlements) {
      // Filter out buildings that are on water
      settlement.buildings = settlement.buildings.filter(b => !this.isBuildingOnWater(b));
    }
  }

  /**
   * Check if a building overlaps with any road
   */
  private isBuildingOnRoad(building: Building, roads: Road[]): boolean {
    // Get building corners for more accurate collision
    const halfW = building.width / 2;
    const halfD = building.depth / 2;
    const corners = [
      { x: building.x - halfW, z: building.z - halfD },
      { x: building.x + halfW, z: building.z - halfD },
      { x: building.x - halfW, z: building.z + halfD },
      { x: building.x + halfW, z: building.z + halfD },
      { x: building.x, z: building.z }, // center
    ];

    for (const road of roads) {
      const roadBuffer = road.width / 2 + 2; // Road half-width plus small buffer

      for (let i = 0; i < road.points.length - 1; i++) {
        const p1 = road.points[i]!;
        const p2 = road.points[i + 1]!;

        // Check if any corner is too close to the road segment
        for (const corner of corners) {
          const dist = this.pointToSegmentDistance(corner.x, corner.z, p1.x, p1.z, p2.x, p2.z);
          if (dist < roadBuffer) {
            return true;
          }
        }
      }
    }
    return false;
  }

  /**
   * Filter out settlement streets that overlap with main roads (highways, interstates)
   * This prevents town streets from rendering on top of major roads
   */
  private filterOverlappingStreets(streets: Road[], mainRoads: Road[]): Road[] {
    // Only check against highways and interstates
    const majorRoads = mainRoads.filter(r => r.type === 'highway' || r.type === 'interstate');
    if (majorRoads.length === 0) return streets;

    return streets.filter(street => {
      // Check if any point of the street is too close to a major road
      for (const point of street.points) {
        for (const majorRoad of majorRoads) {
          for (let i = 0; i < majorRoad.points.length - 1; i++) {
            const p1 = majorRoad.points[i]!;
            const p2 = majorRoad.points[i + 1]!;
            const dist = this.pointToSegmentDistance(point.x, point.z, p1.x, p1.z, p2.x, p2.z);
            // If street point is within the major road's width, filter it out
            if (dist < majorRoad.width / 2 + 2) {
              return false;
            }
          }
        }
      }
      return true;
    });
  }

  /**
   * Remove buildings that overlap with roads
   * Called after road generation to clean up conflicts
   */
  private filterBuildingsOnRoads(roads: Road[]): void {
    for (const settlement of this.settlements) {
      settlement.buildings = settlement.buildings.filter(b => !this.isBuildingOnRoad(b, roads));
    }
  }

  private pointToSegmentDistance(
    px: number, pz: number,
    x1: number, z1: number,
    x2: number, z2: number
  ): number {
    const dx = x2 - x1;
    const dz = z2 - z1;
    const lengthSq = dx * dx + dz * dz;

    if (lengthSq === 0) {
      return Math.sqrt((px - x1) ** 2 + (pz - z1) ** 2);
    }

    let t = ((px - x1) * dx + (pz - z1) * dz) / lengthSq;
    t = Math.max(0, Math.min(1, t));

    const projX = x1 + t * dx;
    const projZ = z1 + t * dz;

    return Math.sqrt((px - projX) ** 2 + (pz - projZ) ** 2);
  }

  private updateTerrainWithFeatures(roads: Road[], buildings: Building[]): void {
    const cols = this.terrain[0]!.length;
    const rows = this.terrain.length;
    const roadFootprint = this.getRoadFootprint(roads);

    // Mark roads
    for (let z = 0; z < rows; z++) {
      for (let x = 0; x < cols; x++) {
        const worldX = (x * this.cellSize) - this.width / 2;
        const worldZ = (z * this.cellSize) - this.height / 2;

        // Don't overwrite water bodies (rivers, lakes, ponds)
        if (this.terrain[z]![x]!.type !== 'river' && this.terrain[z]![x]!.type !== 'water') {
          if (roadFootprint[z]![x]) {
            this.terrain[z]![x]!.type = 'road';
            this.terrain[z]![x]!.cover = 'none';
          } else if (this.isOnBuilding(worldX, worldZ, buildings)) {
            this.terrain[z]![x]!.type = 'building';
            this.terrain[z]![x]!.cover = 'full';
          }
        }
      }
    }
  }

  // Get terrain at world position
  getTerrainAt(worldX: number, worldZ: number): TerrainCell | null {
    const x = Math.floor((worldX + this.width / 2) / this.cellSize);
    const z = Math.floor((worldZ + this.height / 2) / this.cellSize);

    if (z >= 0 && z < this.terrain.length && x >= 0 && x < this.terrain[0]!.length) {
      return this.terrain[z]![x]!;
    }
    return null;
  }

  private nearDeploymentEdge(z: number, team: DeploymentZone['team']): boolean {
    const threshold = this.height / 2 - this.height * 0.15;
    return team === 'player' ? z < -threshold : z > threshold;
  }

  /** Up to four road entries per team, plus the central air entry. */
  private generateEntryPoints(deploymentZones: DeploymentZone[], roads: Road[]): EntryPoint[] {
    const entries: EntryPoint[] = [];
    const spawnRates = { highway: 2, secondary: 3, dirt: 5, air: 5 };
    const edge = this.height / 2 - Math.max(30, this.width * 0.03);
    for (const team of ['player', 'enemy'] as const) {
      if (!deploymentZones.some(zone => zone.team === team)) continue;
      const z = team === 'player' ? -edge : edge;
      const add = (id: string, x: number, type: EntryPoint['type']) => {
        entries.push({ id, team, x, z, type, spawnRate: spawnRates[type], queue: [], rallyPoint: null });
      };

      let count = 0;
      for (const road of roads) {
        const point = road.points.find(p => this.nearDeploymentEdge(p.z, team));
        if (!point) continue;
        const type = road.width >= 8 ? 'highway' : road.width < 5 ? 'dirt' : 'secondary';
        add(`${team}_entry_${count++}`, point.x, type);
        if (count === 4) break;
      }
      if (!count) {
        for (const x of [-this.width / 4, 0, this.width / 4]) add(`${team}_entry_${count++}`, x, 'secondary');
      }
      add(`${team}_air_entry`, 0, 'air');
    }
    return entries;
  }

  /** Rank roads above cover and use evenly spaced field positions as a fallback. */
  private generateResupplyPoints(deploymentZones: DeploymentZone[], roads: Road[]): ResupplyPoint[] {
    const result: ResupplyPoint[] = [];
    const { zones } = MAP_SIZES[this.size];
    const count = zones <= 3 ? 2 : zones <= 5 ? 3 : 5;
    const roadScore = { interstate: 150, highway: 120, bridge: 100, town: 70, dirt: 40 };
    const limit = this.width / 2 - Math.max(30, this.width * 0.03);
    const width = 2 * limit;
    const minSpacing = Math.min(width / (count + 1), 80);

    for (const team of ['player', 'enemy'] as const) {
      if (!deploymentZones.some(zone => zone.team === team)) continue;
      const z = team === 'player' ? -this.height / 2 : this.height / 2;
      const direction = team === 'player' ? 0 : Math.PI;
      const candidates: { x: number; score: number }[] = [];

      for (const road of roads) {
        for (let i = 1; i < road.points.length; i++) {
          const start = road.points[i - 1]!;
          const end = road.points[i]!;
          const point = this.nearDeploymentEdge(start.z, team) ? start : end;
          // On wide maps the surveyed trunk roads start at the border.
          // An inland bend is not a second entrance to the same highway.
          if (isWideMap(this.size) ? point.z === z : this.nearDeploymentEdge(point.z, team)) {
            candidates.push({ x: point.x, score: roadScore[road.type] });
          }
        }
      }

      const rows = this.terrain.length;
      const first = team === 'player' ? 0 : Math.floor(rows * 0.85);
      const last = team === 'player' ? Math.ceil(rows * 0.15) : rows - 1;
      for (let row = first; row <= last; row++) {
        const cells = this.terrain[row]!;
        for (let col = 0; col < cells.length; col++) {
          if (cells[col]?.type !== 'forest') continue;
          const neighbors = [this.terrain[row - 1]?.[col], this.terrain[row + 1]?.[col], cells[col - 1], cells[col + 1]];
          if (neighbors.some(cell => cell?.type === 'field' || cell?.type === 'road')) {
            candidates.push({ x: col * this.cellSize - this.width / 2 + this.cellSize / 2, score: 35 });
          }
        }
      }

      for (let i = 0; i < 5; i++) candidates.push({ x: -limit + width * ((i + 0.5) / 5), score: 20 });
      candidates.sort((a, b) => b.score - a.score);
      const selected: number[] = [];
      for (const candidate of candidates) {
        if (selected.length === count) break;
        const x = Math.max(-limit + 15, Math.min(limit - 15, candidate.x));
        if (!selected.some(other => Math.abs(x - other) < minSpacing)) selected.push(x);
      }
      while (selected.length < 2) selected.push(-limit + width * (0.3 + selected.length * 0.4));
      selected.forEach((x, index) => result.push({
        id: `${team}_resupply_${index}`, x, z, team, radius: 10, capacity: 2, isActive: true, direction,
      }));
    }
    return result;
  }

  // ============================================================
  // WATER SYSTEM - Lakes, Rivers, Ponds
  // ============================================================

  /**
   * Generate all water bodies for the map
   * Called BEFORE road generation so roads can avoid lakes and create bridges
   */
  private generateWaterBodies(deploymentZones: DeploymentZone[]): void {
    // Reset slope tracking
    this.riverSource = null;
    this.riverSinks = [];

    // Generate lake (70% chance)
    const lake = this.generateLake(deploymentZones);

    // Generate river system (always if lake exists, 90% otherwise - increased from 80%)
    const hasLake = lake !== null;
    if (hasLake || this.rng.next() < 0.9) {
      this.generateRiverSystem(lake);
    }

    // Apply general elevation slope based on river flow BEFORE smoothing
    this.applyRiverBasedElevationSlope();

    // Smooth water bank transitions to eliminate jaggedness
    this.smoothWaterBankElevations();
  }

  /**
   * Apply a linear elevation slope across the map based on river flow.
   * Source: 1-10m raised, Sinks: 0-10m lowered.
   */
  private applyRiverBasedElevationSlope(): void {
    if (!this.riverSource || this.riverSinks.length === 0) return;

    // Calculate average sink position
    let avgSinkX = 0;
    let avgSinkZ = 0;
    for (const sink of this.riverSinks) {
      avgSinkX += sink.x;
      avgSinkZ += sink.z;
    }
    avgSinkX /= this.riverSinks.length;
    avgSinkZ /= this.riverSinks.length;

    // Gradient vector from source to average sink
    const dx = avgSinkX - this.riverSource.x;
    const dz = avgSinkZ - this.riverSource.z;
    const distSq = dx * dx + dz * dz;
    if (distSq < 100) return; // Points too close to define a meaningful slope

    const dist = Math.sqrt(distSq);
    const ux = dx / dist;
    const uz = dz / dist;

    // Determine raise/lower amounts
    const raiseAmount = this.rng.nextFloat(1, 10);
    const lowerAmount = this.rng.nextFloat(0, 10);
    const totalDiff = raiseAmount + lowerAmount;

    // We want to apply an adjustment: adj = raiseAmount - (projection_distance / total_distance) * totalDiff
    // Where projection_distance is the distance along the (ux, uz) vector from the source.

    // Find map extent along this axis to normalize
    const corners = [
      { x: -this.width / 2, z: -this.height / 2 },
      { x: this.width / 2, z: -this.height / 2 },
      { x: -this.width / 2, z: this.height / 2 },
      { x: this.width / 2, z: this.height / 2 },
    ];

    let minProj = Infinity;
    let maxProj = -Infinity;
    for (const corner of corners) {
      const proj = (corner.x - this.riverSource.x) * ux + (corner.z - this.riverSource.z) * uz;
      minProj = Math.min(minProj, proj);
      maxProj = Math.max(maxProj, proj);
    }

    const projRange = maxProj - minProj;
    if (projRange < 10) return;

    const cols = this.terrain[0]?.length ?? 0;
    const rows = this.terrain.length;

    for (let z = 0; z < rows; z++) {
      for (let x = 0; x < cols; x++) {
        const worldX = x * this.cellSize - this.width / 2;
        const worldZ = z * this.cellSize - this.height / 2;

        const proj = (worldX - this.riverSource.x) * ux + (worldZ - this.riverSource.z) * uz;

        // Interpolate from raised upstream terrain to lowered downstream terrain.
        const t = (proj - minProj) / projRange;
        const adjustment = raiseAmount - t * totalDiff;
        this.terrain[z]![x]!.elevation += adjustment;
      }
    }
  }

  /**
   * Smooth elevation transitions around water bodies to eliminate jaggedness
   * Applies multiple passes of local averaging near water edges
   */
  private smoothWaterBankElevations(): void {
    const cols = this.terrain[0]?.length ?? 0;
    const rows = this.terrain.length;

    const radius = Math.max(2, Math.ceil(15 / this.cellSize));
    const water: number[] = [];
    const banks = new Set<number>();
    const wet = (cell: TerrainCell) => cell.type === 'river' || cell.type === 'water';

    // Shorelines are fixed across passes. Visit their neighbourhood once.
    for (let z = 0; z < rows; z++) {
      for (let x = 0; x < cols; x++) {
        if (!wet(this.terrain[z]![x]!)) continue;
        water.push(z * cols + x);
        for (let nz = Math.max(0, z - radius); nz <= Math.min(rows - 1, z + radius); nz++) {
          for (let nx = Math.max(0, x - radius); nx <= Math.min(cols - 1, x + radius); nx++) {
            banks.add(nz * cols + nx);
          }
        }
      }
    }

    const next = new Float64Array(banks.size);
    const smooth = (cells: number[], passes: number, bed: boolean) => {
      const reach = bed ? 2 : 1;
      for (let pass = 0; pass < passes; pass++) {
        for (let i = 0; i < cells.length; i++) {
          const x = cells[i]! % cols;
          const z = Math.floor(cells[i]! / cols);
          let total = 0, weights = 0;
          for (let dz = -reach; dz <= reach; dz++) {
            for (let dx = -reach; dx <= reach; dx++) {
              const neighbour = this.terrain[z + dz]?.[x + dx];
              if (!neighbour || (bed && !wet(neighbour))) continue;
              const weight = bed ? 1 : dx || dz ? 1 / (1 + Math.sqrt(dx * dx + dz * dz)) : 2;
              total += neighbour.elevation * weight;
              weights += weight;
            }
          }
          next[i] = total / weights;
        }
        for (let i = 0; i < cells.length; i++) {
          const cell = this.terrain[Math.floor(cells[i]! / cols)]![cells[i]! % cols]!;
          cell.elevation = cell.type === 'water' ? Math.min(0, next[i]!) : next[i]!;
        }
      }
    };
    smooth(water, 5, true);
    smooth([...banks], 7, false);
  }

  /**
   * Generate a lake with irregular polygon shape
   * 70% chance of spawning, avoids deployment zones, prefers low elevation areas
   */
  private generateLake(deploymentZones: DeploymentZone[]): WaterBody | null {
    if (this.rng.next() > 0.7) return null;

    const deployBuffer = 100;

    // Find candidate positions (prefer low elevation)
    const candidates: Array<{ x: number; z: number; elevation: number }> = [];
    const numCandidates = 15;

    for (let i = 0; i < numCandidates; i++) {
      const x = this.rng.nextFloat(-this.width / 3, this.width / 3);
      const z = this.rng.nextFloat(-this.height / 3, this.height / 3);

      // Check deployment zone buffer
      let valid = true;
      for (const zone of deploymentZones) {
        const closestX = Math.max(zone.minX, Math.min(zone.maxX, x));
        const closestZ = Math.max(zone.minZ, Math.min(zone.maxZ, z));
        const dist = Math.sqrt((x - closestX) ** 2 + (z - closestZ) ** 2);
        if (dist < deployBuffer) {
          valid = false;
          break;
        }
      }

      if (valid) {
        const elevation = this.getElevationAt(x, z);
        candidates.push({ x, z, elevation });
      }
    }

    if (candidates.length === 0) return null;

    // Sort by elevation (lowest first) and pick from the lowest 30%
    candidates.sort((a, b) => a.elevation - b.elevation);
    const topCandidates = Math.max(1, Math.floor(candidates.length * 0.3));
    const chosen = candidates[this.rng.nextInt(0, topCandidates - 1)]!;

    const centerX = chosen.x;
    const centerZ = chosen.z;

    const mapScale = Math.max(this.width, this.height) / 300;
    const baseRadius = this.rng.nextFloat(30, 60) * Math.sqrt(mapScale);
    const numPoints = this.rng.nextInt(8, 14);
    const points: { x: number; z: number }[] = [];

    for (let i = 0; i < numPoints; i++) {
      const angle = (i / numPoints) * Math.PI * 2;
      const radiusVariation = baseRadius * this.rng.nextFloat(0.6, 1.2);
      const noiseOffset = this.pseudoNoise(i * 0.5, this.seed) * baseRadius * 0.3;
      const r = radiusVariation + noiseOffset;
      points.push({
        x: centerX + Math.cos(angle) * r,
        z: centerZ + Math.sin(angle) * r,
      });
    }

    const lake: WaterBody = {
      id: `lake_${this.waterBodies.length}`,
      type: 'lake',
      points,
      width: baseRadius * 2,
      radius: baseRadius,
    };

    this.waterBodies.push(lake);
    this.paintLakeToTerrain(lake);
    return lake;
  }

  private paintLakeToTerrain(lake: WaterBody): void {
    const cols = this.terrain[0]?.length ?? 0;
    const rows = this.terrain.length;
    const bankWidth = 15; // Width of sloped bank around lake edge

    // First pass: paint water cells and create depression
    for (let z = 0; z < rows; z++) {
      for (let x = 0; x < cols; x++) {
        const worldX = x * this.cellSize - this.width / 2;
        const worldZ = z * this.cellSize - this.height / 2;

        if (this.isPointInPolygon(worldX, worldZ, lake.points)) {
          // Inside lake - set to water
          this.terrain[z]![x]!.type = 'water';
          this.terrain[z]![x]!.cover = 'none';
          this.terrain[z]![x]!.elevation = 0;
        } else {
          // Check if near lake edge for bank slope
          const distToLake = this.distanceToPolygonEdge(worldX, worldZ, lake.points);
          if (distToLake < bankWidth) {
            // Create gradual slope toward lake
            const currentElevation = this.terrain[z]![x]!.elevation;
            const slopeFactor = distToLake / bankWidth; // 0 at edge, 1 at bankWidth distance

            // Smooth cubic interpolation (smoothstep) for natural slope
            const smoothFactor = slopeFactor * slopeFactor * (3 - 2 * slopeFactor);

            // Lower elevation smoothly from current height to water level
            const targetElevation = Math.max(0, currentElevation * smoothFactor);
            this.terrain[z]![x]!.elevation = targetElevation;
          }
        }
      }
    }
  }

  /**
   * Calculate distance from a point to the nearest edge of a polygon
   */
  private distanceToPolygonEdge(x: number, z: number, polygon: { x: number; z: number }[]): number {
    let minDist = Infinity;
    const n = polygon.length;

    for (let i = 0; i < n; i++) {
      const p1 = polygon[i]!;
      const p2 = polygon[(i + 1) % n]!;
      const dist = this.pointToSegmentDistance(x, z, p1.x, p1.z, p2.x, p2.z);
      minDist = Math.min(minDist, dist);
    }

    return minDist;
  }

  private isPointInPolygon(x: number, z: number, polygon: { x: number; z: number }[]): boolean {
    let inside = false;
    const n = polygon.length;
    for (let i = 0, j = n - 1; i < n; j = i++) {
      const pi = polygon[i]!;
      const pj = polygon[j]!;
      if (pi.z > z !== pj.z > z && x < ((pj.x - pi.x) * (z - pi.z)) / (pj.z - pi.z) + pi.x) {
        inside = !inside;
      }
    }
    return inside;
  }

  private generateRiverSystem(lake: WaterBody | null): void {
    const mainRiver = this.generateMainRiver(lake);
    if (!mainRiver) return;

    this.waterBodies.push(mainRiver);
    this.paintRiverToTerrain(mainRiver);

    if (this.rng.next() < 0.8) { // Increased from 0.5
      const numTributaries = this.rng.nextInt(1, 3); // Increased from 1-2
      for (let i = 0; i < numTributaries; i++) {
        const tributary = this.generateTributary(mainRiver);
        if (tributary) {
          this.waterBodies.push(tributary);
          this.paintRiverToTerrain(tributary);
        }
      }
    }
  }

  private generateMainRiver(lake: WaterBody | null): WaterBody | null {
    const mapScale = Math.max(this.width, this.height) / 300;
    const riverWidth = this.rng.nextFloat(8, 15) * Math.sqrt(mapScale);

    const edges = ['north', 'south', 'east', 'west'] as const;
    const startEdge = edges[this.rng.nextInt(0, 3)]!;
    let endEdge: (typeof edges)[number];

    if (lake) {
      endEdge = startEdge;
    } else {
      if (startEdge === 'north')
        endEdge = this.rng.next() < 0.7 ? 'south' : this.rng.next() < 0.5 ? 'east' : 'west';
      else if (startEdge === 'south')
        endEdge = this.rng.next() < 0.7 ? 'north' : this.rng.next() < 0.5 ? 'east' : 'west';
      else if (startEdge === 'east')
        endEdge = this.rng.next() < 0.7 ? 'west' : this.rng.next() < 0.5 ? 'north' : 'south';
      else endEdge = this.rng.next() < 0.7 ? 'east' : this.rng.next() < 0.5 ? 'north' : 'south';
    }

    const start = this.getEdgePoint(startEdge);
    const end = lake ? this.getLakeEdgePoint(lake, start) : this.getEdgePoint(endEdge);
    const points = this.generateMeanderingPath(start, end);

    // Track slope source and sinks
    this.riverSource = start;
    if (!lake) {
      this.riverSinks.push(end);
    }

    const river: WaterBody = {
      id: `river_${this.waterBodies.length}`,
      type: 'river',
      points,
      width: riverWidth,
    };

    // Add metadata for renderer to know this river connects to a lake
    // This enables smooth width tapering at the connection point
    if (lake) {
      (river as any).connectsToLake = true;
      (river as any).lakeId = lake.id;
    }

    return river;
  }

  private generateTributary(mainRiver: WaterBody): WaterBody | null {
    const mapScale = Math.max(this.width, this.height) / 300;
    const tributaryWidth = this.rng.nextFloat(4, 8) * Math.sqrt(mapScale);

    const mainPoints = mainRiver.points;
    // Try multiple join points to find a valid one
    for (let attempt = 0; attempt < 5; attempt++) {
      const joinIndex = this.rng.nextInt(
        Math.floor(mainPoints.length * 0.2), // Expanded search range
        Math.floor(mainPoints.length * 0.8)
      );
      const joinPoint = mainPoints[joinIndex]!;

      const edges = ['north', 'south', 'east', 'west'] as const;
      const startEdge = edges[this.rng.nextInt(0, 3)]!;
      const start = this.getEdgePoint(startEdge);

      const dist = Math.sqrt((start.x - joinPoint.x) ** 2 + (start.z - joinPoint.z) ** 2);

      // Minimum length check (15% of map size)
      if (dist > Math.min(this.width, this.height) * 0.15) {
        const points = this.generateMeanderingPath(start, joinPoint);

        // Tributary starts at edge, so it's a sink (water flowing into main river)
        this.riverSinks.push(start);

        return {
          id: `tributary_${this.waterBodies.length}`,
          type: 'river',
          points,
          width: tributaryWidth,
        };
      }
    }

    return null;
  }

  private getEdgePoint(edge: 'north' | 'south' | 'east' | 'west'): { x: number; z: number } {
    const margin = 0.1;
    switch (edge) {
      case 'north':
        return {
          x: this.rng.nextFloat((-this.width / 2) * (1 - margin), (this.width / 2) * (1 - margin)),
          z: this.height / 2,
        };
      case 'south':
        return {
          x: this.rng.nextFloat((-this.width / 2) * (1 - margin), (this.width / 2) * (1 - margin)),
          z: -this.height / 2,
        };
      case 'east':
        return {
          x: this.width / 2,
          z: this.rng.nextFloat((-this.height / 2) * (1 - margin), (this.height / 2) * (1 - margin)),
        };
      case 'west':
        return {
          x: -this.width / 2,
          z: this.rng.nextFloat((-this.height / 2) * (1 - margin), (this.height / 2) * (1 - margin)),
        };
    }
  }

  private getWaterBodyCenter(water: WaterBody): { x: number; z: number } {
    let sumX = 0;
    let sumZ = 0;
    for (const p of water.points) {
      sumX += p.x;
      sumZ += p.z;
    }
    return { x: sumX / water.points.length, z: sumZ / water.points.length };
  }

  /**
   * Find point on lake edge where river should meet the lake
   * Traces line from riverStart toward lake center and finds intersection with lake perimeter
   */
  private getLakeEdgePoint(lake: WaterBody, riverStart: { x: number; z: number }): { x: number; z: number } {
    const lakeCenter = this.getWaterBodyCenter(lake);

    // Direction from river start toward lake center
    const dx = lakeCenter.x - riverStart.x;
    const dz = lakeCenter.z - riverStart.z;
    const length = Math.sqrt(dx * dx + dz * dz);
    const dirX = dx / length;
    const dirZ = dz / length;

    // Find intersection with lake polygon
    // Cast ray from start toward lake and find where it crosses lake boundary
    let closestIntersection: { x: number; z: number } | null = null;
    let closestDist = Infinity;

    const n = lake.points.length;
    for (let i = 0; i < n; i++) {
      const p1 = lake.points[i]!;
      const p2 = lake.points[(i + 1) % n]!;

      // Check if ray intersects this edge segment
      const intersection = this.raySegmentIntersection(
        riverStart,
        { x: dirX, z: dirZ },
        p1,
        p2
      );

      if (intersection) {
        const dist = Math.sqrt(
          (intersection.x - riverStart.x) ** 2 + (intersection.z - riverStart.z) ** 2
        );
        if (dist < closestDist) {
          closestDist = dist;
          closestIntersection = intersection;
        }
      }
    }

    // If we found an intersection, extend it further into the lake
    // CRITICAL: Must extend far enough so that BOTH EDGES of the river width are within the lake
    // Otherwise, one edge will terminate on land, leaving a visible gap
    if (closestIntersection) {
      // Calculate required extension: river half-width + safety margin + lake bank width
      // River can be up to 15m wide (7.5m half-width), lake bank is 15m
      // Need to extend at least: 7.5 (half-width) + 15 (bank) + 10 (safety) = 32.5m
      const extensionDistance = 40; // Push 40m into the lake to ensure full connection

      const extendedX = closestIntersection.x + dirX * extensionDistance;
      const extendedZ = closestIntersection.z + dirZ * extensionDistance;

      // Clamp to battlefield boundaries to prevent river from going off-map
      const margin = 10; // Small margin from edge
      const clampedX = Math.max(-this.width / 2 + margin, Math.min(this.width / 2 - margin, extendedX));
      const clampedZ = Math.max(-this.height / 2 + margin, Math.min(this.height / 2 - margin, extendedZ));

      return {
        x: clampedX,
        z: clampedZ,
      };
    }

    // Fallback: find nearest point on lake perimeter
    let nearestPoint = lake.points[0]!;
    let minDist = Infinity;
    for (const p of lake.points) {
      const dist = Math.sqrt((p.x - riverStart.x) ** 2 + (p.z - riverStart.z) ** 2);
      if (dist < minDist) {
        minDist = dist;
        nearestPoint = p;
      }
    }
    return nearestPoint;
  }

  /**
   * Calculate ray-segment intersection
   * Returns intersection point if ray from origin in direction intersects segment p1-p2
   */
  private raySegmentIntersection(
    origin: { x: number; z: number },
    direction: { x: number; z: number },
    p1: { x: number; z: number },
    p2: { x: number; z: number }
  ): { x: number; z: number } | null {
    const dx = p2.x - p1.x;
    const dz = p2.z - p1.z;

    const cross = direction.x * dz - direction.z * dx;
    if (Math.abs(cross) < 0.0001) return null; // Parallel

    const t2 = ((origin.x - p1.x) * direction.z - (origin.z - p1.z) * direction.x) / cross;
    if (t2 < 0 || t2 > 1) return null; // Outside segment

    const t1 = ((origin.x - p1.x) * dz - (origin.z - p1.z) * dx) / cross;
    if (t1 < 0) return null; // Behind origin

    return {
      x: origin.x + direction.x * t1,
      z: origin.z + direction.z * t1,
    };
  }

  private generateMeanderingPath(
    start: { x: number; z: number },
    end: { x: number; z: number }
  ): { x: number; z: number }[] {
    const points: { x: number; z: number }[] = [];
    const dx = end.x - start.x;
    const dz = end.z - start.z;
    const length = Math.sqrt(dx * dx + dz * dz);

    // More points for smoother curves (every 5m instead of 20m)
    const numPoints = Math.max(20, Math.floor(length / Math.max(5, this.cellSize)));
    const perpX = -dz / length;
    const perpZ = dx / length;

    // River meander parameters - gentler curves
    const maxAmplitude = length * 0.12; // Max lateral displacement

    // Generate 2-4 gentle bends using low-frequency sine waves
    const numBends = 2 + Math.floor(this.rng.next() * 2); // 2-3 bends
    const baseFrequency = (numBends * Math.PI) / length;

    // Random phase offset for variety
    const phaseOffset = this.rng.nextFloat(0, Math.PI * 2);

    // Randomly select one bend to be tighter (50% chance)
    const hasTightBend = this.rng.next() < 0.5;
    const tightBendPosition = this.rng.nextFloat(0.3, 0.7); // Where along the river
    const tightBendWidth = 0.15; // How wide the tight bend section is

    for (let i = 0; i <= numPoints; i++) {
      const t = i / numPoints;
      let x = start.x + dx * t;
      let z = start.z + dz * t;

      // Smooth falloff at edges (river enters/exits straight)
      const edgeFalloff = Math.sin(t * Math.PI);

      // Primary gentle meander using smooth sine wave
      const primaryWave = Math.sin(t * length * baseFrequency + phaseOffset);

      // Secondary smaller wave for natural variation
      const secondaryWave = Math.sin(t * length * baseFrequency * 2.3 + phaseOffset * 1.7) * 0.3;

      // Combined wave (mostly primary, little secondary)
      let waveValue = primaryWave + secondaryWave;

      // Amplitude varies smoothly along river (thinner at edges)
      let amplitude = maxAmplitude * edgeFalloff;

      // Add one tighter bend if selected
      if (hasTightBend) {
        const distFromTightBend = Math.abs(t - tightBendPosition);
        if (distFromTightBend < tightBendWidth) {
          // Increase amplitude and add sharper curve component near tight bend
          const tightness = 1 - distFromTightBend / tightBendWidth;
          const tightBoost = tightness * tightness; // Quadratic falloff
          amplitude *= 1 + tightBoost * 0.5;
          // Add a localized sharper curve
          waveValue += Math.sin((t - tightBendPosition) * 20) * tightBoost * 0.4;
        }
      }

      const displacement = waveValue * amplitude * 0.7; // Scale down overall

      x += perpX * displacement;
      z += perpZ * displacement;
      points.push({ x, z });
    }
    return points;
  }

  // Bucket segments with enough padding for banks and the 60 m road clearance.
  private indexRiver(river: WaterBody, margin: number): void {
    const cells = new Map<number, number[]>();
    for (let i = 0; i + 1 < river.points.length; i++) {
      const a = river.points[i]!;
      const b = river.points[i + 1]!;
      const x0 = Math.floor((Math.min(a.x, b.x) - margin) / this.cellSize);
      const x1 = Math.floor((Math.max(a.x, b.x) + margin) / this.cellSize);
      const z0 = Math.floor((Math.min(a.z, b.z) - margin) / this.cellSize);
      const z1 = Math.floor((Math.max(a.z, b.z) + margin) / this.cellSize);
      for (let z = z0; z <= z1; z++) {
        for (let x = x0; x <= x1; x++) {
          const key = z * 1024 + x;
          const bucket = cells.get(key);
          if (bucket) bucket.push(i);
          else cells.set(key, [i]);
        }
      }
    }
    this.riverSegments.set(river, cells);
  }

  private nearbySegments(river: WaterBody, x: number, z: number): readonly number[] {
    const cell = Math.floor(z / this.cellSize) * 1024 + Math.floor(x / this.cellSize);
    return this.riverSegments.get(river)?.get(cell) ?? [];
  }

  private paintRiverToTerrain(river: WaterBody): void {
    const cols = this.terrain[0]?.length ?? 0;
    const rows = this.terrain.length;
    const halfWidth = (river.width ?? 10) / 2;
    const bankWidth = 12; // Width of sloped bank on each side

    this.indexRiver(river, Math.max(60, halfWidth + bankWidth));

    // STEP 1: Calculate smooth elevation profile along river path
    // Sample terrain at each river point
    const riverElevations: number[] = [];
    for (let i = 0; i < river.points.length; i++) {
      const p = river.points[i]!;
      const elev = this.getTerrainElevationAt(p.x, p.z);
      riverElevations.push(elev);
    }

    // Determine source (high) and sink (low) elevations
    const startElevation = riverElevations[0]!;
    const endElevation = riverElevations[riverElevations.length - 1]!;

    // Rivers MUST flow downhill - if endpoints are backwards, reverse the elevation profile
    let sourceElevation = startElevation;
    let sinkElevation = endElevation;

    if (endElevation > startElevation) {
      // River is flowing uphill - swap to make it flow downhill
      sourceElevation = endElevation;
      sinkElevation = startElevation;
    }

    // Ensure minimum elevation drop for proper flow (at least 5m over the river length)
    const minDrop = 5;
    if (sourceElevation - sinkElevation < minDrop) {
      sinkElevation = sourceElevation - minDrop;
    }

    // Create forced downhill gradient from source to sink
    // This ensures the river ALWAYS flows downhill, even through mountains
    for (let i = 0; i < riverElevations.length; i++) {
      const t = i / (riverElevations.length - 1); // 0 to 1 along river
      const forcedElevation = sourceElevation + t * (sinkElevation - sourceElevation);

      // Take the LOWER of forced gradient or sampled terrain (carve through high terrain)
      riverElevations[i] = Math.min(riverElevations[i]!, forcedElevation);
    }

    // Smooth the river elevation profile to remove any remaining bumps
    for (let pass = 0; pass < 6; pass++) {
      const smoothed: number[] = [];
      for (let i = 0; i < riverElevations.length; i++) {
        if (i === 0 || i === riverElevations.length - 1) {
          // Keep endpoints fixed
          smoothed[i] = riverElevations[i]!;
        } else {
          // Average with neighbors for smooth gradient
          const prev = riverElevations[i - 1]!;
          const curr = riverElevations[i]!;
          const next = riverElevations[i + 1]!;
          smoothed[i] = (prev + curr * 2 + next) / 4;
        }
      }
      riverElevations.length = 0;
      riverElevations.push(...smoothed);
    }

    // Final pass: enforce strict downhill flow (no uphill, no flat for too long)
    for (let i = 1; i < riverElevations.length; i++) {
      if (riverElevations[i]! > riverElevations[i - 1]!) {
        riverElevations[i] = riverElevations[i - 1]! - 0.1; // Force slight downhill
      } else if (riverElevations[i]! === riverElevations[i - 1]!) {
        riverElevations[i] = riverElevations[i - 1]! - 0.05; // Prevent long flat sections
      }
    }

    // STEP 2: Paint river to terrain using calculated elevations
    for (let z = 0; z < rows; z++) {
      for (let x = 0; x < cols; x++) {
        const worldX = x * this.cellSize - this.width / 2;
        const worldZ = z * this.cellSize - this.height / 2;

        // Find minimum distance to any river segment and closest point
        let minDist = Infinity;
        let closestSegment = 0;
        let closestT = 0;

        for (const i of this.nearbySegments(river, worldX, worldZ)) {
          const p1 = river.points[i]!;
          const p2 = river.points[i + 1]!;
          const dist = this.pointToSegmentDistance(worldX, worldZ, p1.x, p1.z, p2.x, p2.z);
          if (dist < minDist) {
            minDist = dist;
            closestSegment = i;

            // Calculate position along segment (0 to 1)
            const dx = p2.x - p1.x;
            const dz = p2.z - p1.z;
            const lenSq = dx * dx + dz * dz;
            if (lenSq > 0.01) {
              closestT = Math.max(0, Math.min(1, ((worldX - p1.x) * dx + (worldZ - p1.z) * dz) / lenSq));
            }
          }
        }

        // Interpolate river elevation at this point
        const e1 = riverElevations[closestSegment]!;
        const e2 = riverElevations[closestSegment + 1]!;
        const riverElevation = e1 + closestT * (e2 - e1);

        const flatBuffer = 2; // Extra flat area to ensure edges aren't bumpy
        if (minDist < halfWidth + flatBuffer) {
          // Inside river - set to water and use calculated river elevation
          if (minDist < halfWidth) {
            this.terrain[z]![x]!.type = 'river';
            this.terrain[z]![x]!.cover = 'none';
          }
          // Carve slightly below river elevation for valley effect
          this.terrain[z]![x]!.elevation = riverElevation - 2.0;
        } else if (minDist < halfWidth + bankWidth) {
          // On river bank - create gradual slope from river to existing terrain
          const currentElevation = this.terrain[z]![x]!.elevation;
          const distFromEdge = minDist - (halfWidth + flatBuffer);
          const effectiveBankWidth = bankWidth - flatBuffer;
          const slopeFactor = Math.max(0, distFromEdge / effectiveBankWidth); // 0 at flat edge, 1 at bank end

          // Smooth cubic interpolation for natural slope
          const smoothFactor = slopeFactor * slopeFactor * (3 - 2 * slopeFactor);
          const targetElevation = riverElevation - 2.0 + (currentElevation - (riverElevation - 2.0)) * smoothFactor;
          this.terrain[z]![x]!.elevation = targetElevation;
        }
      }
    }
  }

  /**
   * Generate farm fields (paddocks) around agricultural buildings
   * Creates rectangular or organic fields with varied crop colors
   */
  private generateFarmFields(buildings: Building[]): void {
    const farmBuildings = buildings.filter(b =>
      b.category === 'agricultural' ||
      b.subtype === 'farmhouse' ||
      b.subtype === 'barn'
    );

    const fieldVariants = 4; // 0=Green, 1=Wheat, 2=Pasture, 3=Dirt

    for (const farm of farmBuildings) {
      // Generate 2-4 fields per farm
      const numFields = this.rng.nextInt(2, 4);

      for (let i = 0; i < numFields; i++) {
        // Random dimensions (20-60m)
        const width = this.rng.nextInt(3, 8) * this.cellSize;
        const length = this.rng.nextInt(4, 10) * this.cellSize;

        // Offset from farm building (random direction)
        const angle = this.rng.next() * Math.PI * 2;
        const dist = this.rng.nextFloat(20, 60);

        const cx = farm.x + Math.cos(angle) * dist;
        const cz = farm.z + Math.sin(angle) * dist;

        // Determine rotation (align with farm or random)
        const rotation = (this.rng.next() < 0.7 && farm.rotation !== undefined) ? farm.rotation : this.rng.next() * Math.PI * 2;

        // Pick a crop variant
        const variant = this.rng.nextInt(0, fieldVariants - 1);

        // Rasterize rotated rectangle into grid
        this.paintField(cx, cz, width, length, rotation, variant);
      }
    }
  }

  /**
   * Paint a rotated rectangular field onto the terrain
   */
  private paintField(cx: number, cz: number, width: number, length: number, rotation: number, variant: number): void {
    const cosR = Math.cos(-rotation);
    const sinR = Math.sin(-rotation);

    // Calculate bounding box to minimize iteration
    const radius = Math.sqrt(width * width + length * length) / 2;
    const minX = cx - radius;
    const maxX = cx + radius;
    const minZ = cz - radius;
    const maxZ = cz + radius;

    const minGridX = Math.max(0, Math.floor((minX + this.width / 2) / this.cellSize));
    const maxGridX = Math.min(this.terrain[0]!.length - 1, Math.ceil((maxX + this.width / 2) / this.cellSize));
    const minGridZ = Math.max(0, Math.floor((minZ + this.height / 2) / this.cellSize));
    const maxGridZ = Math.min(this.terrain.length - 1, Math.ceil((maxZ + this.height / 2) / this.cellSize));

    for (let z = minGridZ; z <= maxGridZ; z++) {
      for (let x = minGridX; x <= maxGridX; x++) {
        const cell = this.terrain[z]![x]!;

        // Don't overwrite existing important features
        if (cell.type === 'road' || cell.type === 'river' || cell.type === 'water' || cell.type === 'building' || cell.type === 'forest') {
          continue;
        }

        const worldX = x * this.cellSize - this.width / 2;
        const worldZ = z * this.cellSize - this.height / 2;

        // Transform point to local field space
        const dx = worldX - cx;
        const dz = worldZ - cz;

        const localX = dx * cosR - dz * sinR;
        const localZ = dx * sinR + dz * cosR;

        // Check if inside rectangle
        if (Math.abs(localX) <= width / 2 && Math.abs(localZ) <= length / 2) {
          // Add some noise to edges for natural look
          const edgeDist = Math.min(width / 2 - Math.abs(localX), length / 2 - Math.abs(localZ));
          if (edgeDist > 1 || this.rng.next() > 0.5) {
            cell.type = 'field';
            cell.variant = variant;
            cell.cover = 'none'; // Fields have no heavy cover
          }
        }
      }
    }
  }

  private generatePonds(buildings: Building[]): void {
    const farmBuildings = buildings.filter(
      (b) =>
        b.category === 'agricultural' ||
        b.subtype === 'barn' ||
        b.subtype === 'farmhouse' ||
        b.subtype === 'silo'
    );

    const numPonds = Math.min(farmBuildings.length, this.rng.nextInt(2, 6));

    for (let i = 0; i < numPonds; i++) {
      const farm = farmBuildings[i % farmBuildings.length];
      if (!farm) continue;

      const angle = this.rng.nextFloat(0, Math.PI * 2);
      const dist = this.rng.nextFloat(15, 30);
      const centerX = farm.x + Math.cos(angle) * dist;
      const centerZ = farm.z + Math.sin(angle) * dist;

      const mapScale = Math.max(this.width, this.height) / 300;
      const radius = this.rng.nextFloat(5, 12) * Math.sqrt(mapScale);

      const numPoints = 8;
      const pondPoints: { x: number; z: number }[] = [];

      for (let j = 0; j < numPoints; j++) {
        const a = (j / numPoints) * Math.PI * 2;
        const r = radius * this.rng.nextFloat(0.85, 1.15);
        pondPoints.push({
          x: centerX + Math.cos(a) * r,
          z: centerZ + Math.sin(a) * r,
        });
      }

      const pond: WaterBody = {
        id: `pond_${this.waterBodies.length}`,
        type: 'pond',
        points: pondPoints,
        width: radius * 2,
        radius,
      };

      this.waterBodies.push(pond);
      this.paintLakeToTerrain(pond);
    }
  }

  private addBridge(bridge: RoadBridge): void {
    this.bridges.push(bridge);
    if (!bridge.roadId) return;
    const entries = this.bridgesByRoad.get(bridge.roadId) ?? [];
    entries.push(bridge);
    this.bridgesByRoad.set(bridge.roadId, entries);
  }

  /** A winding river may cross a road several times within one span. */
  private riverSpans(road: Road, rivers: WaterBody[]): Crossing[] {
    const crossings: Crossing[] = [];
    let along = 0;
    for (let segment = 0; segment < road.points.length - 1; segment++) {
      const start = road.points[segment]!;
      const end = road.points[segment + 1]!;
      for (const river of rivers) {
        const point = this.findRiverCrossing(start, end, river);
        if (point) crossings.push({ river, point, segment, along: along + distance(point, start) });
      }
      along += distance(end, start);
    }

    // Keep rivers in order of first crossing and split groups only at gaps over 50 m.
    const groups = new Map<WaterBody, Crossing[][]>();
    for (const crossing of crossings.sort((a, b) => a.along - b.along)) {
      const spans = groups.get(crossing.river) ?? [];
      const span = spans.at(-1);
      if (span && crossing.along - span.at(-1)!.along <= 50) span.push(crossing);
      else spans.push([crossing]);
      groups.set(crossing.river, spans);
    }
    return [...groups.values()].flatMap(spans => spans.map(span => span[Math.floor(span.length / 2)]!));
  }

  private createBridgesForRoads(roads: Road[]): void {
    const rivers = this.waterBodies.filter(water => water.type === 'river');
    for (const road of roads) {
      const spans = this.riverSpans(road, rivers);
      if (!spans.length) continue;
      const profile = this.calculateRoadElevationProfile(road);
      const roadHeight = (x: number, z: number) => this.getRoadElevationFromProfile(x, z, road.points, profile);

      for (const { river, point, segment } of spans) {
        const start = road.points[segment]!;
        const end = road.points[segment + 1]!;
        if (distance(start, end) < 0.1) continue;
        const angle = Math.atan2(end.z - start.z, end.x - start.x);
        const dx = Math.cos(angle);
        const dz = Math.sin(angle);

        // The deck clears the water by at least 3 m and meets both banks and road approaches.
        const bank = Math.max(river.width + 20, 30);
        const left = this.getTerrainElevationAt(point.x - dz * bank, point.z + dx * bank);
        const right = this.getTerrainElevationAt(point.x + dz * bank, point.z - dx * bank);
        const approach = Math.max(river.width * 1.5, 25);
        const elevation = Math.max(3, (left + right) / 2,
          roadHeight(point.x - dx * approach, point.z - dz * approach),
          roadHeight(point.x + dx * approach, point.z + dz * approach));

        const endpoint = (direction: number) => {
          for (let d = 0; d < 200; d += 2) {
            const x = point.x + direction * dx * d;
            const z = point.z + direction * dz * d;
            if (Math.abs(x) > this.width / 2 || Math.abs(z) > this.height / 2) break;
            if (Math.abs(roadHeight(x, z) - elevation) <= 2) return { x, z };
          }
          return point;
        };
        const a = endpoint(-1);
        const b = endpoint(1);
        const bridge: RoadBridge = {
          id: `bridge_${this.bridges.length}`,
          x: (a.x + b.x) / 2,
          z: (a.z + b.z) / 2,
          length: Math.max(distance(a, b), 25),
          width: road.width + 2,
          angle,
          elevation,
        };
        if (road.id) bridge.roadId = road.id;
        this.addBridge(bridge);
      }
    }
  }

  /** Cluster close road crossings so a junction gets a single overpass. */
  private createBridgesForRoadCrossings(roads: Road[]): void {
    const local = (road: Road) => road.type === 'town' || road.type === 'dirt';
    for (const [i, a] of roads.entries()) {
      for (const b of roads.slice(i + 1)) {
        if (this.size !== 'small' && (local(a) || local(b)) && a.type !== 'interstate' && b.type !== 'interstate') continue;
        const clusters: MapPoint[][] = [];
        for (const point of this.findRoadIntersectionPoints(a, b)) {
          const cluster = clusters.find(group => distance(point, group[0]!) < 40);
          if (cluster) cluster.push(point);
          else clusters.push([point]);
        }
        for (const cluster of clusters) this.createOverpass(a, b, cluster);
      }
    }
  }

  private createOverpass(a: Road, b: Road, cluster: MapPoint[]): void {
    const x = cluster.reduce((sum, p) => sum + p.x, 0) / cluster.length;
    const z = cluster.reduce((sum, p) => sum + p.z, 0) / cluster.length;
    const center = { x, z };
    // Profiles must include bridges built at earlier junctions.
    const height = (road: Road) => this.getRoadElevationFromProfile(
      x, z, road.points, this.calculateRoadElevationProfile(road),
    );
    const elevated = (road: Road) => road.id && this.bridgesByRoad.get(road.id)?.some(bridge =>
      (bridge.x - x) ** 2 + (bridge.z - z) ** 2 < (bridge.length / 2 + 10) ** 2);
    const ha = height(a);
    const hb = height(b);
    const gap = Math.abs(ha - hb);
    if (gap <= 2 && !elevated(a) && !elevated(b)) return;

    const road = ha >= hb ? a : b;
    if (!road.id) return;
    const elevation = gap < 5 ? Math.max(ha, hb, Math.min(ha, hb) + 5) : Math.max(ha, hb);
    const radius = Math.max(...cluster.map(point => distance(point, center)));
    const length = Math.max(40, radius * 2 + 15);
    const existing = this.bridgesByRoad.get(road.id)?.find(bridge => (bridge.x - x) ** 2 + (bridge.z - z) ** 2 < 30 ** 2);
    if (existing) {
      existing.elevation = Math.max(existing.elevation, elevation);
      existing.length = Math.max(existing.length, length);
    } else {
      this.addBridge({
        id: `bridge_${this.bridges.length}`, roadId: road.id,
        x, z, length, width: road.width + 2, angle: this.getRoadDirectionAtPoint(road, center), elevation,
      });
    }
  }

  /**
   * Grade terrain around roads to create smooth ramps and cuts
   * This ensures roads are accessible with reasonable grades for vehicles
   */
  private gradeTerrainAroundRoads(roads: Road[]): void {
    // Grade all roads to create flat road beds that cut into terrain
    for (const road of roads) {
      // Step 1: Calculate smooth elevation profile along the road with max grade limit
      const elevationProfile = this.calculateRoadElevationProfile(road);

      // Step 2: Apply the elevation profile to terrain
      const sampleDistance = Math.max(5, this.cellSize / 2);

      for (let i = 0; i < road.points.length - 1; i++) {
        const p1 = road.points[i]!;
        const p2 = road.points[i + 1]!;
        const dx = p2.x - p1.x;
        const dz = p2.z - p1.z;
        const segmentLength = Math.sqrt(dx * dx + dz * dz);
        if (segmentLength < 0.1) continue;

        const numSamples = Math.ceil(segmentLength / sampleDistance);

        // Calculate perpendicular direction for this segment
        const perpX = -dz / segmentLength;
        const perpZ = dx / segmentLength;

        for (let j = 0; j <= numSamples; j++) {
          const t = j / numSamples;
          const px = p1.x + dx * t;
          const pz = p1.z + dz * t;

          // Leave the middle 70% of each deck ungraded so it spans the land below.
          if (road.id && this.bridgesByRoad.get(road.id)?.some(b => onBridge(b, px, pz, b.length * 0.7 / 2, 10))) continue;

          // Get smoothed road elevation from profile (not raw terrain)
          const roadElevation = elevationProfile[i]! + t * (elevationProfile[i + 1]! - elevationProfile[i]!);

          // Grade width based on road type
          const gradeWidth = road.type === 'interstate' ? 30 :
            road.type === 'highway' ? 25 :
              road.type === 'town' ? 20 : 15;

          // Apply directional grading that cuts into hillsides
          this.applyDirectionalTerrainGrading(px, pz, perpX, perpZ, roadElevation, road.width, gradeWidth);
        }
      }
    }
  }

  /** Clamp grades in both directions to 15%, preserving level bridge decks. */
  private calculateRoadElevationProfile(road: Road): number[] {
    const { points, id } = road;
    if (!points.length) return [];
    const bridges = id ? this.bridgesByRoad.get(id) : undefined;
    const terrainHeight = (p: MapPoint) => this.getTerrainElevationAt(p.x, p.z);
    const elevations = [terrainHeight(points[0]!)];
    const grade = (index: number, neighbor: number, target: number) => {
      const delta = distance(points[index]!, points[neighbor]!) * 0.15;
      const from = elevations[neighbor]!;
      return Math.max(from - delta, Math.min(from + delta, target));
    };

    for (let i = 1; i < points.length; i++) {
      const p = points[i]!;
      const deck = bridges?.find(b => onBridge(b, p.x, p.z, b.length / 2 + 2, 12));
      if (deck) {
        elevations.push(deck.elevation);
        continue;
      }
      // Under another road's overpass, avoid climbing into its 70 m approach.
      const under = this.bridges.some(b => b.roadId && b.roadId !== id && onBridge(b, p.x, p.z, b.length / 2 + 70, 15));
      const target = under ? Math.min(terrainHeight(p), elevations[i - 1]!) : terrainHeight(p);
      elevations.push(grade(i, i - 1, target));
    }
    for (let i = points.length - 2; i >= 0; i--) {
      if (bridges?.some(b => distance(points[i]!, b) < b.length / 2)) continue;
      elevations[i] = grade(i, i + 1, elevations[i]!);
    }
    return elevations;
  }

  /**
   * Get the road elevation at a specific world position by interpolating along the road profile
   */
  private getRoadElevationFromProfile(
    worldX: number,
    worldZ: number,
    roadPoints: { x: number; z: number }[],
    elevationProfile: number[]
  ): number {
    if (roadPoints.length === 0 || elevationProfile.length === 0) {
      return this.getTerrainElevationAt(worldX, worldZ);
    }

    // Find the closest segment on the road
    let closestSegment = 0;
    let closestT = 0;
    let minDist = Infinity;

    for (let i = 0; i < roadPoints.length - 1; i++) {
      const p1 = roadPoints[i]!;
      const p2 = roadPoints[i + 1]!;

      // Project point onto segment
      const dx = p2.x - p1.x;
      const dz = p2.z - p1.z;
      const lenSq = dx * dx + dz * dz;
      if (lenSq < 0.0001) continue;

      const t = Math.max(0, Math.min(1, ((worldX - p1.x) * dx + (worldZ - p1.z) * dz) / lenSq));
      const projX = p1.x + t * dx;
      const projZ = p1.z + t * dz;
      const dist = Math.sqrt((worldX - projX) ** 2 + (worldZ - projZ) ** 2);

      if (dist < minDist) {
        minDist = dist;
        closestSegment = i;
        closestT = t;
      }
    }

    const e1 = elevationProfile[closestSegment] ?? 0;
    const e2 = elevationProfile[closestSegment + 1] ?? 0;
    return e1 + closestT * (e2 - e1);
  }

  /**
   * Check if a point is close to any river
   * Used to prevent road embankments from overwriting river banks
   */
  private isPointNearRiver(x: number, z: number, threshold: number): boolean {
    for (const river of this.waterBodies) {
      if (river.type !== 'river') continue;
      for (const i of this.nearbySegments(river, x, z)) {
        const p1 = river.points[i]!;
        const p2 = river.points[i + 1]!;

        const dist = this.pointToSegmentDistance(x, z, p1.x, p1.z, p2.x, p2.z);
        if (dist < threshold) return true;
      }
    }
    return false;
  }

  /**
   * Apply terrain grading perpendicular to road direction
   * This cuts into hillsides to create a flat road bed
   */
  private applyDirectionalTerrainGrading(
    centerX: number,
    centerZ: number,
    perpX: number,
    perpZ: number,
    roadElevation: number,
    roadWidth: number,
    gradeWidth: number
  ): void {
    const cols = this.terrain[0]?.length ?? 0;
    const rows = this.terrain.length;
    const halfRoadWidth = roadWidth / 2;

    // Sample points perpendicular to the road
    const step = Math.max(2, Math.min(gradeWidth, this.cellSize / 2));
    const numSamples = Math.ceil(gradeWidth / step);

    for (let side = -1; side <= 1; side += 2) { // -1 for left, 1 for right
      for (let d = 0; d <= numSamples; d++) {
        const dist = d * step;
        const worldX = centerX + perpX * dist * side;
        const worldZ = centerZ + perpZ * dist * side;

        // Convert to cell coordinates
        const cellX = Math.floor((worldX + this.width / 2) / this.cellSize);
        const cellZ = Math.floor((worldZ + this.height / 2) / this.cellSize);

        if (cellX < 0 || cellX >= cols || cellZ < 0 || cellZ >= rows) continue;

        const cell = this.terrain[cellZ]?.[cellX];
        if (!cell) continue;

        // Skip water cells
        if (cell.type === 'water' || cell.type === 'river') continue;

        // Preserve river banks except within the 40 m bridge approach.
        const nearRamp = this.bridges.some(b => b.roadId && distance({ x: worldX, z: worldZ }, b) < b.length / 2 + 40);
        if (!nearRamp && this.isPointNearRiver(worldX, worldZ, 18)) continue;

        if (dist <= halfRoadWidth) {
          // Within road width - set to exact road elevation for flat road bed
          cell.elevation = roadElevation;
        } else {
          // Beyond road width - create smooth transition (cut/fill)
          const distBeyondRoad = dist - halfRoadWidth;
          const transitionWidth = gradeWidth - halfRoadWidth;
          const blendFactor = Math.min(1, distBeyondRoad / transitionWidth);

          // Smooth cubic interpolation
          const smoothBlend = blendFactor * blendFactor * (3 - 2 * blendFactor);

          // Blend from road elevation to natural terrain
          const naturalElevation = cell.elevation;
          cell.elevation = roadElevation * (1 - smoothBlend) + naturalElevation * smoothBlend;
        }
      }
    }
  }

  /**
   * Get terrain elevation at world position using bilinear interpolation
   */
  private getTerrainElevationAt(worldX: number, worldZ: number): number {
    const cols = this.terrain[0]?.length ?? 0;
    const rows = this.terrain.length;

    const gx = (worldX + this.width / 2) / this.cellSize;
    const gz = (worldZ + this.height / 2) / this.cellSize;

    const x0 = Math.floor(gx);
    const z0 = Math.floor(gz);
    const x1 = Math.min(x0 + 1, cols - 1);
    const z1 = Math.min(z0 + 1, rows - 1);

    const cx0 = Math.max(0, Math.min(x0, cols - 1));
    const cz0 = Math.max(0, Math.min(z0, rows - 1));
    const cx1 = Math.max(0, Math.min(x1, cols - 1));
    const cz1 = Math.max(0, Math.min(z1, rows - 1));

    const e00 = this.terrain[cz0]?.[cx0]?.elevation ?? 0;
    const e10 = this.terrain[cz0]?.[cx1]?.elevation ?? 0;
    const e01 = this.terrain[cz1]?.[cx0]?.elevation ?? 0;
    const e11 = this.terrain[cz1]?.[cx1]?.elevation ?? 0;

    const fx = gx - x0;
    const fz = gz - z0;

    const e0 = e00 + (e10 - e00) * fx;
    const e1 = e01 + (e11 - e01) * fx;
    return e0 + (e1 - e0) * fz;
  }

  private findRiverCrossing(
    p1: { x: number; z: number },
    p2: { x: number; z: number },
    river: WaterBody
  ): { x: number; z: number } | null {
    for (let i = 0; i < river.points.length - 1; i++) {
      const r1 = river.points[i]!;
      const r2 = river.points[i + 1]!;
      const intersection = this.lineIntersection(p1, p2, r1, r2);
      if (intersection) return intersection;
    }
    return null;
  }

  private lineIntersection(
    p1: { x: number; z: number },
    p2: { x: number; z: number },
    p3: { x: number; z: number },
    p4: { x: number; z: number }
  ): { x: number; z: number } | null {
    const x1 = p1.x,
      y1 = p1.z;
    const x2 = p2.x,
      y2 = p2.z;
    const x3 = p3.x,
      y3 = p3.z;
    const x4 = p4.x,
      y4 = p4.z;

    const denom = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
    if (Math.abs(denom) < 0.0001) return null;

    const t = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / denom;
    const u = -(((x1 - x2) * (y1 - y3) - (y1 - y2) * (x1 - x3)) / denom);

    if (t >= 0 && t <= 1 && u >= 0 && u <= 1) {
      return { x: x1 + t * (x2 - x1), z: y1 + t * (y2 - y1) };
    }
    return null;
  }

  /**
   * Generate waypoints to route around lakes
   * Returns array with start, waypoints (if needed), and end
   */
  private generateLakeAvoidanceWaypoints(
    start: { x: number; z: number },
    end: { x: number; z: number },
    lakes: RoadObstacle[]
  ): { x: number; z: number }[] {
    const waypoints: { x: number; z: number }[] = [start];

    // Check if direct path intersects any lakes
    for (const lake of lakes) {
      if (this.lineIntersectsCircle(start, end, lake.x, lake.z, lake.radius)) {
        // Path intersects this lake - add waypoints to go around it
        const detourPoints = this.calculateLakeDetour(start, end, lake);
        waypoints.push(...detourPoints);
      }
    }

    waypoints.push(end);
    return waypoints;
  }

  /**
   * Check if a line segment intersects a circle
   */
  private lineIntersectsCircle(
    p1: { x: number; z: number },
    p2: { x: number; z: number },
    cx: number,
    cz: number,
    radius: number
  ): boolean {
    // Vector from p1 to p2
    const dx = p2.x - p1.x;
    const dz = p2.z - p1.z;
    const len = Math.sqrt(dx * dx + dz * dz);
    if (len < 0.001) return false;

    // Normalized direction
    const dirX = dx / len;
    const dirZ = dz / len;

    // Vector from p1 to circle center
    const fx = cx - p1.x;
    const fz = cz - p1.z;

    // Project onto line direction
    const t = Math.max(0, Math.min(len, fx * dirX + fz * dirZ));

    // Closest point on line segment
    const closestX = p1.x + dirX * t;
    const closestZ = p1.z + dirZ * t;

    // Distance from circle center to closest point
    const dist = Math.sqrt((cx - closestX) ** 2 + (cz - closestZ) ** 2);

    return dist < radius;
  }

  /**
   * Calculate waypoints to detour around a lake
   * Returns one or two waypoints that route around the lake
   */
  private calculateLakeDetour(
    start: { x: number; z: number },
    end: { x: number; z: number },
    lake: { x: number; z: number; radius: number }
  ): { x: number; z: number }[] {
    // Direction from start to end
    const dx = end.x - start.x;
    const dz = end.z - start.z;
    const pathLength = Math.sqrt(dx * dx + dz * dz);

    // Perpendicular direction (to go around lake)
    const perpX = -dz / pathLength;
    const perpZ = dx / pathLength;

    // Determine which side of the lake to route around
    // Check which side is closer to the straight path
    const testRight = { x: lake.x + perpX * lake.radius, z: lake.z + perpZ * lake.radius };
    const testLeft = { x: lake.x - perpX * lake.radius, z: lake.z - perpZ * lake.radius };

    const distRight = Math.abs((testRight.x - start.x) * perpX + (testRight.z - start.z) * perpZ);
    const distLeft = Math.abs((testLeft.x - start.x) * perpX + (testLeft.z - start.z) * perpZ);

    // Choose the side that requires less deviation
    const detourSide = distRight < distLeft ? 1 : -1;

    // Create waypoints on the chosen side
    // Add 20m extra clearance beyond lake radius
    const clearance = lake.radius + 20;

    const waypoint1 = {
      x: lake.x + perpX * clearance * detourSide,
      z: lake.z + perpZ * clearance * detourSide,
    };

    return [waypoint1];
  }
}
