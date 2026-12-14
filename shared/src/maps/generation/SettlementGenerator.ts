/**
 * Settlement Generator - Creates varied settlements with different layouts
 * Supports organic (European), grid (American), and mixed layouts
 */

import {
  Settlement,
  SettlementSize,
  LayoutType,
  Building,
  BuildingCategory,
  BuildingSubtype,
  Road,
  SETTLEMENT_PARAMS,
  SETTLEMENT_COMPOSITION,
  BUILDING_SPECS,
  BuildingSpec,
  LegacyBuildingType,
  ROAD_WIDTHS,
  TerrainCell,
  WaterBody,
} from '../../data/types';

type Point = { x: number; z: number };

type Bounds = { minX: number; minZ: number; maxX: number; maxZ: number };

function outsideMap(x: number, z: number, { footprint }: BuildingSpec, bounds?: Bounds) {
  if (!bounds) return false;
  const margin = Math.max(footprint.width, footprint.depth) / 2;
  return x - margin < bounds.minX || x + margin > bounds.maxX ||
    z - margin < bounds.minZ || z + margin > bounds.maxZ;
}

/** Streets and buildings use the same 10 m survey grid. */
function survey(x: number, z: number, terrain: TerrainCell[][]) {
  const col = Math.floor((x + terrain[0]!.length * 5) / 10);
  const row = Math.floor((z + terrain.length * 5) / 10);
  return terrain[row]?.[col];
}

function blockedStreet(x: number, z: number, terrain?: TerrainCell[][]): boolean {
  const cell = terrain && survey(x, z, terrain);
  return cell?.type === 'water' || cell?.type === 'river' || (cell?.type === 'hill' && cell.elevation > 50);
}

/** Return a line through an offset in the settlement's rotated grid. */
function gridLine({ position, mainAxis }: Settlement, axis: 'ns' | 'ew', offset: number) {
  const perpendicular = mainAxis + Math.PI / 2;
  const along = axis === 'ns' ? mainAxis : perpendicular;
  const across = axis === 'ns' ? perpendicular : mainAxis;
  const x = position.x + Math.cos(across) * offset;
  const z = position.z + Math.sin(across) * offset;
  return (d: number) => ({ x: x + Math.cos(along) * d, z: z + Math.sin(along) * d });
}

type SeededRandom = () => number;

// Helper to create seeded random
function createSeededRandom(seed: number): SeededRandom {
  let s = seed;
  return () => {
    s = (s * 1103515245 + 12345) & 0x7fffffff;
    return s / 0x7fffffff;
  };
}

// Settlement name prefixes and suffixes for procedural naming
const NAME_PREFIXES = [
  'Oak', 'Maple', 'Pine', 'River', 'Hill', 'Stone', 'Green', 'White', 'Black', 'Red',
  'North', 'South', 'East', 'West', 'Old', 'New', 'High', 'Low', 'Fair', 'Bright',
  'Clear', 'Dark', 'Silver', 'Golden', 'Iron', 'Copper', 'Mill', 'Bridge', 'Cross', 'Spring'
];

const NAME_SUFFIXES: Record<SettlementSize, string[]> = {
  hamlet: ['stead', 'farm', 'hollow', 'grove', 'creek'],
  village: ['ville', 'ton', 'bury', 'ford', 'dale', 'field', 'wood'],
  town: ['town', 'wich', 'ham', 'port', 'borough', 'bridge'],
  city: ['city', 'polis', 'burg', 'haven', 'gate', 'worth'],
};

export class SettlementGenerator {
  private random: SeededRandom;
  private settlementCounter: number = 0;

  constructor(seed: number) {
    this.random = createSeededRandom(seed);
  }

  /**
   * Reset the random generator with a new seed
   */
  reseed(seed: number): void {
    this.random = createSeededRandom(seed);
    this.settlementCounter = 0;
  }

  /**
   * Generate a random settlement name
   */
  private generateName(size: SettlementSize): string {
    const prefix = NAME_PREFIXES[Math.floor(this.random() * NAME_PREFIXES.length)] ?? 'Oak';
    const suffixes = NAME_SUFFIXES[size];
    const suffix = suffixes[Math.floor(this.random() * suffixes.length)] ?? 'town';
    return prefix + suffix;
  }

  /**
   * Pick a layout type based on settlement size weights
   */
  private pickLayoutType(size: SettlementSize): LayoutType {
    const weights = SETTLEMENT_PARAMS[size].layoutWeights;
    const total = weights.organic + weights.grid + weights.mixed;
    const roll = this.random() * total;

    if (roll < weights.organic) return 'organic';
    if (roll < weights.organic + weights.grid) return 'grid';
    return 'mixed';
  }

  /**
   * Generate a complete settlement
   */
  generate(
    position: { x: number; z: number },
    size: SettlementSize,
    layoutType?: LayoutType,
    mainRoadAngle?: number,
    densityMultiplier: number = 1.0,
    mapBounds?: Bounds,
    terrain?: TerrainCell[][],
    _waterBodies?: WaterBody[],
    ruralFootprint?: { radius: number; buildingLimit: number }
  ): Settlement {
    const params = SETTLEMENT_PARAMS[size];
    const layout = layoutType ?? this.pickLayoutType(size);

    // Calculate radius - keep mostly constant to actually increase density
    // Only slightly increase radius for very high multipliers to prevent total overcrowding
    const radiusMultiplier = Math.pow(densityMultiplier, 0.2);
    const generatedRadius = (params.radius.min + this.random() * (params.radius.max - params.radius.min)) * radiusMultiplier;
    const radius = ruralFootprint?.radius ?? generatedRadius;

    // Calculate building count - scale directly by multiplier
    const buildingCount = Math.floor(
      (params.buildingCount.min + this.random() * (params.buildingCount.max - params.buildingCount.min)) * densityMultiplier
    );

    // Determine main axis (for grid alignment)
    const mainAxis = mainRoadAngle ?? this.random() * Math.PI;

    // Create settlement shell
    const settlement: Settlement = {
      id: `settlement_${this.settlementCounter++}`,
      name: this.generateName(size),
      position,
      size,
      layoutType: layout,
      bounds: {
        minX: position.x - radius,
        maxX: position.x + radius,
        minZ: position.z - radius,
        maxZ: position.z + radius,
      },
      radius,
      focalPoint: { ...position }, // Will be adjusted for mixed layouts
      mainAxis,
      entryPoints: [],
      buildings: [],
      streets: [],
      blockPool: [], // Smart placement pool
    };

    // Generate streets based on layout type
    // Hamlets don't have internal streets - just a dirt road to the main road network
    const lane = ruralFootprint !== undefined && (size === 'hamlet' || radius < 85);
    if (lane) {
      this.generateVillageLane(settlement);
    } else if (size !== 'hamlet') {
      switch (layout) {
        case 'organic':
          this.generateOrganicStreets(settlement, terrain);
          break;
        case 'grid':
          this.generateGridStreets(settlement, terrain);
          break;
        case 'mixed':
          this.generateMixedStreets(settlement);
          break;
      }
    }

    // Generate entry points for external road connections
    if (!lane) this.generateEntryPoints(settlement);

    // Generate buildings
    this.generateBuildings(settlement, Math.min(buildingCount, ruralFootprint?.buildingLimit ?? Infinity),
      densityMultiplier, mapBounds, terrain, lane);

    return settlement;
  }

  private generateVillageLane(settlement: Settlement): void {
    const { radius, position, mainAxis } = settlement;
    const dx = Math.cos(mainAxis);
    const dz = Math.sin(mainAxis);
    const start = { x: position.x + dx * radius, z: position.z + dz * radius };
    const end = { x: position.x - dx * radius * 0.75, z: position.z - dz * radius * 0.75 };
    const type = settlement.size === 'hamlet' ? 'dirt' : 'town';
    settlement.streets.push({ id: `${settlement.id}_lane`, points: [start, position, end], type, width: ROAD_WIDTHS[type] });
    settlement.entryPoints.push({ ...start, direction: mainAxis, roadType: type });
  }

  /** Radiate irregular streets until they hit water or steep ground, then add cross streets. */
  private generateOrganicStreets({ position, radius, streets, id }: Settlement, terrain?: TerrainCell[][]): void {
    const width = ROAD_WIDTHS.town;
    const count = 5 + Math.floor(this.random() * 4);
    const radials: Point[][] = [];
    for (let i = 0; i < count; i++) {
      let angle = (i / count) * Math.PI * 2 + (this.random() - 0.5) * 0.5;
      const points = [{ ...position }];
      for (let step = 0; step < 8; step++) {
        const last = points.at(-1)!;
        angle += (this.random() - 0.5) * 0.4;
        const x = last.x + Math.cos(angle) * (radius / 8);
        const z = last.z + Math.sin(angle) * (radius / 8);
        if (blockedStreet(x, z, terrain)) break;
        points.push({ x, z });
      }
      radials.push(points);
      streets.push({ id: `${id}_radial_${i}`, points, width, type: 'town' });
    }

    const layers = Math.floor(radius / 50);
    for (let layer = 1; layer < layers; layer++) {
      const sample = (radial: Point[]) => {
        const index = Math.floor((layer / layers) * radial.length) + Math.floor((this.random() - 0.5) * 2);
        return radial[Math.max(1, Math.min(index, radial.length - 1))];
      };
      for (let i = 0; i < count; i++) {
        const a = sample(radials[i]!);
        const b = sample(radials[(i + 1) % count]!);
        if (!a || !b || this.random() > 0.85) continue;
        const dx = (a.x + b.x) / 2 - position.x;
        const dz = (a.z + b.z) / 2 - position.z;
        const factor = 1 + (this.random() - 0.5) * 15 / Math.sqrt(dx ** 2 + dz ** 2);
        const bend = { x: position.x + dx * factor, z: position.z + dz * factor };
        streets.push({ id: `${id}_web_${layer}_${i}`, points: [a, bend, b], width: width * 0.8, type: 'town' });
      }
    }
  }

  /** Central streets extend past the regular block grid to meet road entries. */
  private generateGridStreets(settlement: Settlement, terrain?: TerrainCell[][]): void {
    const { id, streets, radius } = settlement;
    const blockSize = 120 + this.random() * 60;
    const extent = radius * 0.85;
    const halfBlocks = Math.floor(extent * 2 / blockSize) / 2;
    for (const axis of ['ns', 'ew'] as const) {
      const prefix = `${id}_${axis}`;
      for (let i = -halfBlocks; i <= halfBlocks; i++) {
        const at = gridLine(settlement, axis, i * blockSize);
        const start = at(-extent);
        const end = at(extent);
        const main = i === 0 && axis === 'ns';
        const type = main ? 'highway' : 'town';
        const width = ROAD_WIDTHS.town * (main ? 1.3 : 1);
        if (!blockedStreet((start.x + end.x) / 2, (start.z + end.z) / 2, terrain)) {
          streets.push({ id: `${prefix}_${i}`, points: [start, end], width, type });
        }
        if (i !== 0) continue;
        const extension = ROAD_WIDTHS.town * (main ? 1.3 : 1.1);
        streets.push(
          { id: `${prefix}_ext_${main ? 'N' : 'E'}`, points: [end, at(radius)], width: extension, type },
          { id: `${prefix}_ext_${main ? 'S' : 'W'}`, points: [start, at(-radius)], width: extension, type },
        );
      }
    }
  }

  /** Mixed settlements wrap a grid around an organic core. */
  private generateMixedStreets(settlement: Settlement): void {
    const { id, position, streets, radius } = settlement;
    const width = ROAD_WIDTHS.town;
    const coreRadius = radius * 0.35;
    this.generateOrganicStreets({ ...settlement, radius: coreRadius });
    // Preserve the paired core streets and their order for existing seeded layouts.
    streets.push(...streets);
    const ring = Array.from({ length: 25 }, (_, i) => {
      const angle = (i / 24) * Math.PI * 2;
      return { x: position.x + Math.cos(angle) * coreRadius, z: position.z + Math.sin(angle) * coreRadius };
    });
    streets.push({ id: `${id}_core_ring`, points: ring, width: width * 1.2, type: 'town' });

    const blockSize = 120 + this.random() * 60;
    const extent = radius * 0.9;
    const halfBlocks = Math.floor(extent * 2 / blockSize) / 2;
    for (let i = -halfBlocks; i <= halfBlocks; i++) {
      for (const axis of ['ns', 'ew'] as const) {
        const at = gridLine(settlement, axis, i * blockSize);
        const start = at(-extent);
        const end = at(extent);
        let points: Point[] = [];
        const finish = (suffix: number | 'end') => {
          if (points.length < 2) return;
          streets.push({ id: `${id}_grid_${axis}_${i}_${suffix}`, points, width, type: 'town' });
          points = [];
        };
        for (let step = 0; step <= 20; step++) {
          const t = step / 20;
          const x = start.x + (end.x - start.x) * t;
          const z = start.z + (end.z - start.z) * t;
          if (Math.abs(x) > 2000 || Math.abs(z) > 2000) continue;
          if ((x - position.x) ** 2 + (z - position.z) ** 2 > coreRadius ** 2 + 400) points.push({ x, z });
          else finish(step);
        }
        finish('end');
      }
    }

    // Initialize Block Pool for Smart Targeting (Grid Only)
    // We pre-calculate valid block grid coordinates to avoid retrying full blocks
    settlement.blockPool = [];
    const maxBlocks = Math.ceil(radius * 0.95 / (120 + 30)); // Increase range slightly to ensure we catch edge blocks
    for (let u = -maxBlocks; u <= maxBlocks; u++) {
      for (let v = -maxBlocks; v <= maxBlocks; v++) {
        // Prioritize center blocks by sorting distance later if needed,
        // but for now just add all valid grid coordinates
        settlement.blockPool.push({ u, v, failures: 0 });
      }
    }
    // Shuffle pool
    for (let i = settlement.blockPool.length - 1; i > 0; i--) {
      const j = Math.floor(this.random() * (i + 1));
      [settlement.blockPool[i], settlement.blockPool[j]] = [settlement.blockPool[j]!, settlement.blockPool[i]!];
    }
  }

  /**
   * Generate entry points where external roads should connect
   */
  private generateEntryPoints(settlement: Settlement): void {
    const { position, radius, layoutType, mainAxis, size } = settlement;
    const params = SETTLEMENT_PARAMS[size];
    const numConnections = Math.floor(
      params.roadConnections.min + this.random() * (params.roadConnections.max - params.roadConnections.min + 1)
    );

    const roadType = size === 'hamlet' ? 'dirt' : size === 'village' ? 'town' : 'highway';
    const grid = layoutType === 'grid';
    const count = grid ? Math.min(numConnections, 4) : numConnections;
    for (let i = 0; i < count; i++) {
      const direction = grid
        ? mainAxis + i * (Math.PI / 2)
        : (i / count) * Math.PI * 2 + (this.random() - 0.5) * 0.5;
      settlement.entryPoints.push({
        x: position.x + Math.cos(direction) * radius,
        z: position.z + Math.sin(direction) * radius,
        direction, roadType,
      });
    }
  }

  /**
   * Generate buildings for the settlement
   */
  private generateBuildings(
    settlement: Settlement,
    targetCount: number,
    densityMultiplier: number = 1.0,
    mapBounds?: Bounds,
    terrain?: TerrainCell[][],
    lane = false
  ): void {
    const { size } = settlement;
    const composition = SETTLEMENT_COMPOSITION[size];

    // Calculate target counts per category
    const categoryTargets: Record<BuildingCategory, number> = {
      residential: 0,
      commercial: 0,
      industrial: 0,
      civic: 0,
      agricultural: 0,
      infrastructure: 0,
    };

    let remaining = targetCount;
    for (const category of Object.keys(composition) as BuildingCategory[]) {
      const { min, max } = composition[category];
      const percentage = min + this.random() * (max - min);
      categoryTargets[category] = Math.floor(targetCount * percentage);
      remaining -= categoryTargets[category];
    }

    // Distribute remaining to residential
    categoryTargets.residential += remaining;

    // Place buildings by category
    const placedBuildings: Building[] = [];

    // Place focal building first (church/chapel for organic, town hall for grid cities)
    const focalBuilding = this.placeFocalBuilding(settlement, lane);
    if (focalBuilding) {
      placedBuildings.push(focalBuilding);
      categoryTargets.civic = Math.max(0, categoryTargets.civic - 1);
    }

    // Generate placement queue
    const placementQueue: BuildingSpec[] = [];

    for (const category of ['civic', 'commercial', 'residential', 'industrial', 'agricultural', 'infrastructure'] as BuildingCategory[]) {
      const count = categoryTargets[category];

      // Get available specs for this category
      const availableSpecs = BUILDING_SPECS.filter(
        s => s.category === category && s.allowedIn.includes(size)
      );

      if (!availableSpecs.length) continue;
      for (let i = 0; i < count; i++) {
        const spec = availableSpecs[Math.floor(this.random() * availableSpecs.length)];
        if (spec) placementQueue.push(spec);
      }
    }

    // Reserve large plots for important buildings first.
    const area = ({ footprint }: BuildingSpec) => footprint.width * footprint.depth;
    placementQueue.sort((a, b) => this.getBuildingPriority(b) - this.getBuildingPriority(a) || area(b) - area(a));

    let failureCount = 0;
    for (const spec of placementQueue) {
      const building = this.placeBuilding(settlement, spec, placedBuildings, densityMultiplier, mapBounds, terrain);
      if (building) placedBuildings.push(building);
      else failureCount++;
    }

    if (failureCount > 0) {
      console.warn(`[SettlementGenerator] Failed to place ${failureCount}/${placementQueue.length} buildings in settlement ${settlement.name} (${settlement.size})`);
    }

    settlement.buildings = placedBuildings;
  }

  /**
   * Place the focal building (church, town hall, etc.)
   */
  private placeFocalBuilding(settlement: Settlement, lane: boolean): Building | null {
    const { size, position, layoutType } = settlement;

    // Determine focal building type
    let spec: BuildingSpec | undefined;
    if (size === 'city') {
      spec = BUILDING_SPECS.find(s => s.subtype === 'cathedral');
    } else if (size === 'town') {
      spec = layoutType === 'grid'
        ? BUILDING_SPECS.find(s => s.subtype === 'town_hall')
        : BUILDING_SPECS.find(s => s.subtype === 'church');
    } else if (size === 'village') {
      spec = BUILDING_SPECS.find(s => s.subtype === 'church');
    } else {
      spec = BUILDING_SPECS.find(s => s.subtype === 'chapel');
    }

    if (!spec) return null;

    if (lane) {
      const { mainAxis } = settlement;
      const offset = Math.hypot(spec.footprint.width, spec.footprint.depth) / 2 + 8;
      return this.createBuilding(spec, position.x - Math.sin(mainAxis) * offset,
        position.z + Math.cos(mainAxis) * offset, settlement.id, mainAxis);
    }
    return this.createBuilding(spec, position.x, position.z, settlement.id, 0);
  }

  /**
   * Place a building of a specific category
   */
  private placeBuilding(
    settlement: Settlement,
    spec: BuildingSpec,
    existingBuildings: Building[],
    densityMultiplier: number = 1.0,
    mapBounds?: Bounds,
    terrain?: TerrainCell[][]
  ): Building | null {
    const { position, radius, mainAxis, layoutType, blockPool } = settlement;
    const zoneMultiplier = this.getZoneMultiplier(spec.category);
    const randomAttempts = 15;
    const blockSize = 120 + this.random() * 60; // Larger blocks: 120-180m

    for (let attempt = 0; attempt < randomAttempts; attempt++) {
      let x: number, z: number, rotation: number;

      let blockIndex = -1;
      if (layoutType === 'grid' && blockPool?.length) {
        // Favor central blocks while leaving some variation in the choice of lot.
        blockIndex = Math.floor(this.random() * Math.min(blockPool.length, 10));
        const block = blockPool[blockIndex]!;
        const side = Math.floor(this.random() * 4); // +v, +u, -v, -u
        const setback = 8 + this.random() * 4;
        const edge = blockSize / 2 - setback - spec.footprint.depth / 2;
        const faceLength = blockSize - 30; // Clear 15 m at each intersection.
        const spread = faceLength - Math.max(spec.footprint.width, spec.footprint.depth);
        const offset = (this.random() - 0.5) * Math.max(1, spread);
        const u = (block.u + 0.5) * blockSize + (side === 1 ? edge : side === 3 ? -edge : offset);
        const v = (block.v + 0.5) * blockSize + (side === 0 ? edge : side === 2 ? -edge : offset);
        const rotOffset = [0, -Math.PI / 2, Math.PI, Math.PI / 2][side]!;

        // Rotate the lot and its street frontage with the settlement grid.
        const cos = Math.cos(mainAxis);
        const sin = Math.sin(mainAxis);

        x = position.x + (u * cos - v * sin);
        z = position.z + (u * sin + v * cos);
        rotation = mainAxis + rotOffset;
      } else {
        // Organic layout: place along streets or in zones
        const angle = this.random() * Math.PI * 2;
        const distance = radius * zoneMultiplier.min + this.random() * radius * (zoneMultiplier.max - zoneMultiplier.min);

        x = position.x + Math.cos(angle) * distance;
        z = position.z + Math.sin(angle) * distance;

        // Face toward center (with some variation)
        rotation = Math.atan2(position.z - z, position.x - x) + (this.random() - 0.5) * 0.3;
      }

      if (outsideMap(x, z, spec, mapBounds)) continue;
      if (!this.checkOverlap(x, z, spec.footprint.width, spec.footprint.depth, rotation, existingBuildings, settlement.streets, densityMultiplier)) {
        this.random(); // Preserve the draw formerly used for sampling placement logs.
        return this.createBuilding(spec, x, z, settlement.id, rotation);
      }

      if (blockPool && blockIndex >= 0 && ++blockPool[blockIndex]!.failures > 15) {
        blockPool.splice(blockIndex, 1);
      }
    }

    // Only homes and small businesses can occupy a second row or block interior.
    const infill = spec.category === 'residential' || (spec.category === 'commercial' && spec.size === 'small');
    for (let tier = 1; tier <= (infill ? 2 : 1); tier++) {
      const spot = this.findSpotAlongStreets(settlement, spec, existingBuildings, densityMultiplier, tier, mapBounds);
      if (spot) return spot;
    }
    if (!infill) return null;

    const attempts = densityMultiplier > 1.5 ? 200 : 100;
    for (let i = 0; i < attempts; i++) {
      const r = Math.sqrt(this.random()) * radius * 0.9;
      const theta = this.random() * Math.PI * 2;
      const x = position.x + Math.cos(theta) * r;
      const z = position.z + Math.sin(theta) * r;
      const cell = terrain && survey(x, z, terrain);
      if (cell?.type === 'water' || cell?.type === 'river' || outsideMap(x, z, spec, mapBounds)) continue;

      // Align with nearest street
      let rotation = this.random() * Math.PI * 2;
      let minDescDistSq = Infinity;

      // Simple nearest searching
      for (const street of settlement.streets) {
        for (let j = 0; j < street.points.length - 1; j++) {
          const p1 = street.points[j];
          const p2 = street.points[j + 1];
          if (!p1 || !p2) continue;
          // Check distance to segment center for speed
          const mx = (p1.x + p2.x) / 2;
          const mz = (p1.z + p2.z) / 2;
          const dSq = (x - mx) ** 2 + (z - mz) ** 2;

          if (dSq < minDescDistSq) {
            minDescDistSq = dSq;
            // Align parallel to road
            rotation = Math.atan2(p2.z - p1.z, p2.x - p1.x);
          }
        }
      }

      // If really far from any road (>150m), revert to main axis or random
      if (minDescDistSq > 150 * 150) {
        rotation = this.random() * Math.PI * 2;
      }

      if (!this.checkOverlap(x, z, spec.footprint.width, spec.footprint.depth, rotation, existingBuildings, settlement.streets, densityMultiplier)) {
        return this.createBuilding(spec, x, z, settlement.id, rotation);
      }
    }
    return null;
  }

  /**
   * Deterministic fallback: Walk along random streets and try to place buildings on empty lots
   */
  private findSpotAlongStreets(
    settlement: Settlement,
    spec: BuildingSpec,
    existingBuildings: Building[],
    densityMultiplier: number,
    tier: number = 1,
    mapBounds?: Bounds
  ): Building | null {
    // Shuffle streets to avoid bias
    const streets = [...settlement.streets];
    // Fisher-Yates shuffle
    for (let i = streets.length - 1; i > 0; i--) {
      const j = Math.floor(this.random() * (i + 1));
      [streets[i], streets[j]] = [streets[j]!, streets[i]!];
    }

    // Parameters for probing
    // Step size matching building width to avoid checking overlapping spots too much
    const stepSize = Math.max(10, spec.footprint.width);

    for (const street of streets) {
      // Calculate specific setback for this street and building
      // Distance from road center to building center
      // Road half-width + Building half-depth + small margin (2m)
      // Tier 2 adds an extra offset tightly behind the first row
      const tierOffset = (tier - 1) * (spec.footprint.depth + 2);
      const setback = (street.width / 2) + (spec.footprint.depth / 2) + 2 + tierOffset;

      // Iterate segments
      for (let i = 0; i < street.points.length - 1; i++) {
        const p1 = street.points[i];
        const p2 = street.points[i + 1];
        if (!p1 || !p2) continue;

        const dx = p2.x - p1.x;
        const dz = p2.z - p1.z;
        const len = Math.sqrt(dx * dx + dz * dz);
        if (len < stepSize) continue;

        const dirX = dx / len;
        const dirZ = dz / len;

        // Perpendicular normals (Left and Right)
        const normX = -dirZ;
        const normZ = dirX;

        // Walk along segment
        for (let d = stepSize / 2; d < len; d += stepSize) {
          // Try Left (-Normal) and Right (+Normal)
          // Randomize order for variety
          const sides = this.random() > 0.5 ? [1, -1] : [-1, 1];

          for (const side of sides) {
            const px = p1.x + dirX * d + normX * setback * side;
            const pz = p1.z + dirZ * d + normZ * setback * side;

            // Rotation: face the street
            const rotation = Math.atan2(-normZ * side, -normX * side);

            if (outsideMap(px, pz, spec, mapBounds)) continue;
            if (!this.checkOverlap(px, pz, spec.footprint.width, spec.footprint.depth, rotation, existingBuildings, settlement.streets, densityMultiplier)) {
              return this.createBuilding(spec, px, pz, settlement.id, rotation);
            }
          }
        }
      }
    }

    return null;
  }

  /**
   * Get placement priority for a building spec
   * Higher number = higher priority (placed earlier)
   */
  private getBuildingPriority(spec: BuildingSpec): number {
    // High priority: Vital civic, large factories, government
    if (['town_hall', 'cathedral', 'government_office', 'hospital', 'large_factory', 'power_plant'].includes(spec.subtype)) {
      return 3;
    }
    // Medium priority: Infrastructure, large commercial, special civic
    if (['train_station', 'department_store', 'skyscraper', 'school', 'library', 'police_station', 'fire_station', 'market_hall', 'warehouse_complex'].includes(spec.subtype)) {
      return 2;
    }
    // Low priority: Generic residential, small shops, etc.
    return 1;
  }

  /**
   * Get placement zone multipliers based on building category
   */
  private getZoneMultiplier(category: BuildingCategory): { min: number; max: number } {
    switch (category) {
      case 'civic':
        return { min: 0, max: 0.3 }; // Center
      case 'commercial':
        return { min: 0.1, max: 0.5 }; // Inner
      case 'residential':
        return { min: 0.2, max: 0.8 }; // Spread out
      case 'industrial':
        return { min: 0.5, max: 0.9 }; // Outer
      case 'agricultural':
        return { min: 0.7, max: 1.0 }; // Edge
      case 'infrastructure':
        return { min: 0.3, max: 0.7 }; // Spread
      default:
        return { min: 0.2, max: 0.8 };
    }
  }

  /**
   * Check if a building would overlap with existing buildings
   */
  private checkOverlap(
    x: number,
    z: number,
    width: number,
    depth: number,
    _rotation: number,
    existingBuildings: Building[],
    streets: Road[] | undefined,
    densityMultiplier: number = 1.0
  ): boolean {
    // Reduce padding for dense layouts
    // For extreme density, allow slight overlap (-0.5) to pack tight row houses
    // Modified to 0.5 to prevent z-fighting flicker
    const padding = densityMultiplier > 1.8 ? 0.5 : (densityMultiplier > 1.2 ? 1 : 3);

    // Create OBB for the proposed building
    const polyA = this.getRotatedCorners(x, z, width + padding * 2, depth + padding * 2, _rotation);

    for (const building of existingBuildings) {
      // Fast AABB check first
      const minDx = (width + building.width) / 2 + padding + 10; // Extra safe margin for rotation
      const minDz = (depth + building.depth) / 2 + padding + 10;
      if (Math.abs(x - building.x) > minDx || Math.abs(z - building.z) > minDz) {
        continue;
      }

      // Precise SAT check
      const polyB = this.getRotatedCorners(building.x, building.z, building.width + padding * 2, building.depth + padding * 2, building.rotation || 0);

      if (this.doPolygonsIntersect(polyA, polyB)) {
        return true;
      }
    }

    // Check overlap with streets
    if (streets) {
      // Use inner radius (min dimension) to allow buildings to sit closer to roads
      const buildingRadius = Math.min(width, depth) / 2;

      for (const street of streets) {
        // Simple check against street points
        for (let i = 0; i < street.points.length - 1; i++) {
          const p1 = street.points[i];
          const p2 = street.points[i + 1];
          if (!p1 || !p2) continue;

          // Distance from point to line segment
          const l2 = (p1.x - p2.x) ** 2 + (p1.z - p2.z) ** 2;
          if (l2 === 0) continue;

          let t = ((x - p1.x) * (p2.x - p1.x) + (z - p1.z) * (p2.z - p1.z)) / l2;
          t = Math.max(0, Math.min(1, t));

          const px = p1.x + t * (p2.x - p1.x);
          const pz = p1.z + t * (p2.z - p1.z);

          const distSq = (x - px) ** 2 + (z - pz) ** 2;
          // Very tight tolerance for high density cities
          const buffer = densityMultiplier > 1.5 ? 0.5 : 2;
          const minD = buildingRadius + (street.width / 2) + buffer;

          if (distSq < minD * minD) {
            return true;
          }
        }
      }
    }

    return false;
  }

  /**
   * Create a building from a spec
   */
  private createBuilding(
    spec: BuildingSpec,
    x: number,
    z: number,
    settlementId: string,
    rotation: number
  ): Building {
    const floors = typeof spec.floors === 'number' ? spec.floors : 1;
    const heightPerFloor = 3; // 3m per floor

    // Map subtype to legacy type for backwards compatibility
    const legacyType = this.mapToLegacyType(spec.category, spec.subtype);

    // Base height calculation: 3m per floor + special adjustments
    let baseHeight = floors * heightPerFloor;
    if (spec.subtype === 'clock_tower') baseHeight += 15; // Tall spire
    if (spec.subtype === 'church' || spec.subtype === 'cathedral') baseHeight += 10;
    if (spec.subtype === 'skyscraper') baseHeight += 5; // Penthouse/mechanical
    if (spec.subtype === 'silo_cluster') baseHeight = 15; // Fixed height for silos

    return {
      x,
      z,
      width: spec.footprint.width,
      depth: spec.footprint.depth,
      height: baseHeight,
      type: legacyType,
      category: spec.category,
      subtype: spec.subtype,
      floors,
      garrisonCapacity: Math.max(2, Math.min(5, Math.floor(Math.sqrt(spec.footprint.width * spec.footprint.depth) / 5))),
      defenseBonus: 0.5,
      stealthBonus: 0.5,
      settlementId,
      rotation,
    };
  }

  /**
   * Map building category/subtype to legacy type for backwards compatibility
   */
  private mapToLegacyType(category: BuildingCategory, subtype: BuildingSubtype): LegacyBuildingType {
    switch (category) {
      case 'residential':
      case 'agricultural':
        return 'house';
      case 'civic':
        if (subtype.includes('church') || subtype.includes('cathedral') || subtype.includes('chapel')) {
          return 'church';
        }
        return 'house';
      case 'industrial':
        return 'factory';
      case 'commercial':
      case 'infrastructure':
        if (subtype === 'skyscraper' || subtype === 'office_building') return 'factory'; // Tall buildings feel more like factory blocks
        return 'shop';
      default:
        return 'house';
    }
  }

  /**
   * Helper: Get corners of a rotated rectangle
   */
  private getRotatedCorners(x: number, z: number, w: number, d: number, angle: number): { x: number; z: number }[] {
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const hw = w / 2;
    const hd = d / 2;

    // Corners relative to center
    // TL: -hw, -hd
    // TR: +hw, -hd
    // BR: +hw, +hd
    // BL: -hw, +hd

    // Rotate: x' = x*cos - z*sin, z' = x*sin + z*cos
    const corners = [
      { x: -hw, z: -hd },
      { x: hw, z: -hd },
      { x: hw, z: hd },
      { x: -hw, z: hd }
    ];

    return corners.map(p => ({
      x: x + (p.x * cos - p.z * sin),
      z: z + (p.x * sin + p.z * cos)
    }));
  }

  /**
   * Helper: SAT Collision Check
   */
  private doPolygonsIntersect(a: { x: number; z: number }[], b: { x: number; z: number }[]): boolean {
    const polygons = [a, b];

    for (const polygon of polygons) {
      for (let i = 0; i < polygon.length; i++) {
        // Get normal vector to this edge
        const p1 = polygon[i]!;
        const p2 = polygon[(i + 1) % polygon.length]!;

        const normal = { x: p2.z - p1.z, z: p1.x - p2.x };

        // Project both polygons onto this normal
        let minA = Infinity, maxA = -Infinity;
        for (const p of a) {
          const projected = normal.x * p.x + normal.z * p.z;
          if (projected < minA) minA = projected;
          if (projected > maxA) maxA = projected;
        }

        let minB = Infinity, maxB = -Infinity;
        for (const p of b) {
          const projected = normal.x * p.x + normal.z * p.z;
          if (minB === Infinity || projected < minB) minB = projected; // Fix types or logic if needed, but simple number works
          if (maxB === -Infinity || projected > maxB) maxB = projected;
        }

        // Check for gap
        if (maxA < minB || maxB < minA) {
          return false; // Found a separating axis
        }
      }
    }
    return true; // No separating axis found -> collision
  }
}
