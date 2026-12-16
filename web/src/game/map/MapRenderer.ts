/**
 * MapRenderer - Renders the procedurally generated map in Three.js
 *
 * Performance optimizations:
 * - Merged geometries for terrain overlays (forest floor, water)
 * - Spatially culled terrain and instanced vegetation
 */

import { isWideMap } from '@shared/data/mapSizes';
import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { buildCountrysideRiverMesh } from '@shared/maps/countryside/countrysideRiverMesh';
import { TacticalZoneLabel } from '../rendering/TacticalZoneLabel';
import { getTravelElevation } from '@shared/simulation/BridgeTravelElevation';
import { drapeRoad, includeRamps } from './drapeRoad';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import type { GameMap, Building, Road, RoadType, CaptureZone, Bridge, WaterBody, BiomeType, ObjectiveType, UrbanRiver } from '../../data/types';
import { BIOME_CONFIGS } from '../../data/biomeConfigs';
import { DeterministicRNG } from '../utils/DeterministicRNG';
import { ZoneFillRenderer } from './ZoneFillRenderer';
import { TerrainZoneShader } from './TerrainZoneShader';
import { tacticalInks } from '../rendering/tacticalPalette';
import { addBuildingChunks, prepareObjective, ruralTower } from './StaticScenery';
import { renderReinforcementMarkers } from './reinforcementMarkers';
import { findRoadJunctions, markingRuns, type Junction } from './roadJunctions';
import { MAX_STRIP_STEP, stripNormal, stripPath } from './stripPath';
import { sceneryScale } from './sceneryScale';
import { addSettlementGround } from './settlementGround';
import { strategicTerrain } from './strategicTerrain';
import { strategicRoutes } from './strategicRoutes';
import { StaticMapGroup } from './StaticMapGroup';
import { applyBiomeGroundGrain, createBiomeGroundNormal, createBiomeGroundPalette, sampleBiomeMeshElevation } from './biomes/biomeGround';
import { BIOME_DETAIL } from './biomes/profiles';
import { renderBiomePlanting } from './biomes/renderBiomePlanting';
import {
  getBiomeSurfaceTextureId,
  getBridgeSurfaceTextureId,
  getBuildingRoofTextureId,
  getBuildingWallTextureId,
  getRoadSurfaceTextureId,
  getWaterSurfaceTextureId,
  resolveMapTextureBinding,
} from '../textures/mapTextureBindings';
import { applyTextureBindingToMaterial, loadTextureForBinding } from '../textures/mapTextureResolver';
import { TEXTURE_MANIFEST_FIXTURE, type TextureManifest, type TextureTier } from '../textures/textureManifest';
import { appendMultiRowStripUvs, appendWorldSpaceUvs, SURFACE_TEXTURE_TILE_SIZE } from './surfaceUvs';
import { createCountrysideBarnRenderer } from './countryside/barn';
import { cutDitches } from './countryside/ditchSurfaceCut';
import { renderFarmyards } from './countryside/farmyards';
import { planFieldDitches, renderFieldDitches, type FieldDitchPlan } from './countryside/fieldDitches';
import { renderFieldEdgePlanting } from './countryside/fieldEdgePlanting';
import { createCountrysideGroundPalette, createCountrysideGroundTexture, terrainGridNormal } from './countryside/landscape';
import { renderPaddocks } from './countryside/paddocks';
import { renderLandscapePlanting } from './countryside/renderLandscapePlanting';
import { renderCountrysideRoads } from './countryside/renderRoads';
import { COUNTRYSIDE_TEXTURE_SIZES } from './countryside/textureSizes';
import type { SurfaceResources } from './countryside/types';
import { renderVillagePlots } from './countryside/villagePlots';
import { createUrbanRiverTerrainCut } from './urban/cutUrbanRiverTerrain';
import {
  renderUrbanBuildings,
  settlementGable,
  URBAN_BUILDING_OVERVIEW_HEIGHT,
  URBAN_BUILDING_OVERVIEW_HYSTERESIS,
} from './urban/renderUrbanBuildings';
import { renderUrbanFurniture } from './urban/renderUrbanFurniture';
import { renderUrbanRiver } from './urban/renderUrbanRiver';
import { renderUrbanSurfaces } from './urban/renderUrbanSurfaces';
import { createUrbanBridgeRailings } from './urban/urbanBridgeRailings';
import { weatherLandscape } from './siegeLandscape';
import { addBridgeSpires } from './ironBridgeSpires';
import { addAbbey } from './abbey';

const ROAD_HEIGHT_OFFSET = 0.45;

const surfaceNoise = `
float hash(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

float valueNoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
    mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
    u.y
  );
}
`;

/** The render grid spans the entire map, including partially filled edge cells. */
function terrainSampler(map: GameMap) {
  if (map.countryside || map.waterBodies[0]?.sectionStep) return (x: number, z: number) => getTerrainElevation(map, x, z);
  const rows = map.terrain.length;
  const cols = map.terrain[0]?.length ?? 0;
  const stepX = map.width / cols;
  const stepZ = map.height / rows;
  return (x: number, z: number) => {
    const gx = (x + map.width / 2) / stepX;
    const gz = (z + map.height / 2) / stepZ;
    const x0 = Math.floor(gx);
    const z0 = Math.floor(gz);
    const left = THREE.MathUtils.clamp(x0, 0, cols - 1);
    const right = THREE.MathUtils.clamp(x0 + 1, 0, cols - 1);
    const sample = (row: number) => {
      const cells = map.terrain[THREE.MathUtils.clamp(row, 0, rows - 1)];
      const start = cells?.[left]?.elevation ?? 0;
      return start + ((cells?.[right]?.elevation ?? 0) - start) * (gx - x0);
    };
    const near = sample(z0);
    return near + (sample(z0 + 1) - near) * (gz - z0);
  };
}

function findLegacyBridgeRoad(bridge: Bridge, roads: readonly Road[]): Road | undefined {
  const axisX = Math.cos(bridge.angle);
  const axisZ = Math.sin(bridge.angle);
  let match: Road | undefined;
  let nearest = Math.min(2.5, bridge.width / 4);
  for (const road of roads) {
    for (let i = 1; i < road.points.length; i++) {
      const a = road.points[i - 1]!;
      const b = road.points[i]!;
      const dx = b.x - a.x;
      const dz = b.z - a.z;
      const length = Math.hypot(dx, dz);
      if (length < 0.001 || Math.abs(dx * axisX + dz * axisZ) / length < 0.94) continue;
      const offsetX = bridge.x - a.x;
      const offsetZ = bridge.z - a.z;
      const t = THREE.MathUtils.clamp((offsetX * dx + offsetZ * dz) / (length * length), 0, 1);
      const distance = Math.hypot(offsetX - dx * t, offsetZ - dz * t);
      if (distance < nearest) {
        nearest = distance;
        match = road;
      }
    }
  }
  return match;
}

function getBridgeDeckElevations(bridge: Bridge, map: GameMap): readonly [number, number] {
  if (bridge.deckElevations) return bridge.deckElevations;
  const dx = Math.cos(bridge.angle);
  const dz = Math.sin(bridge.angle);
  const sections = Math.max(2, Math.ceil(2 * bridge.width / map.cellSize));
  const endpoint = (direction: number) => {
    // Sample the rendered bank across the full landing, including the first two rows inland.
    let bank = -Infinity;
    for (let row = 0; row <= 2; row++) {
      const along = direction * (bridge.length / 2 - row * Math.min(map.cellSize, bridge.length / 4));
      for (let i = 0; i <= sections; i++) {
        const across = bridge.width * (i / sections - 0.5);
        bank = Math.max(bank, sampleBiomeMeshElevation(map,
          bridge.x + dx * along - dz * across, bridge.z + dz * along + dx * across));
      }
    }
    return bank + ROAD_HEIGHT_OFFSET;
  };
  return [endpoint(-1), endpoint(1)];
}

export class MapRenderer {
  private scene: THREE.Scene;
  private mapGroup: StaticMapGroup;
  private relayMarker: THREE.Group | undefined;
  private readonly captureVisuals = new Map<string, {
    slot: number; group: THREE.Group; label: TacticalZoneLabel; flag: THREE.MeshBasicMaterial;
    owner?: CaptureZone['owner']; contested?: boolean;
  }>();
  private animationTime: number = 0; // For pulsing animations

  // Shader-based terrain zone tinting
  private terrainZoneShader: TerrainZoneShader | null = null;
  private biome: BiomeType;
  private textureManifest: TextureManifest;
  private textureTier: TextureTier;
  private textureLoader: THREE.TextureLoader;
  private loadedTextures: Map<string, THREE.Texture>;
  private surfaceResources: SurfaceResources = { materials: new Set(), textures: new Set() };
  private removeBuildingModel: ((building: Building) => void) | undefined;
  private readonly pendingUrbanRubble: Array<() => void> = [];
  private urbanOverview = false;
  private readonly scenery = new THREE.Group();
  private overviewRoads: THREE.Mesh | undefined;
  private updatePlanting: ReturnType<typeof renderBiomePlanting>;
  private readonly plantingFocus = new THREE.Vector3();
  private updateTerrain: ((height: number) => void) | undefined;

  // Zone fill renderer for territorial capture visualization
  private zoneFillRenderer: ZoneFillRenderer | null = null;

  // Materials
  private materials: {
    ground: THREE.MeshStandardMaterial;
    water: THREE.ShaderMaterial;
    building: THREE.MeshStandardMaterial;
    church: THREE.MeshStandardMaterial;
    factory: THREE.MeshStandardMaterial;
    roof: THREE.MeshStandardMaterial;
    gable: THREE.MeshStandardMaterial;
    tower: THREE.MeshStandardMaterial;
  };

  // Road materials by type
  private roadMaterials: Record<RoadType, THREE.MeshStandardMaterial>;

  private static createSeededRng(...parts: Array<number | string>): DeterministicRNG {
    let hash = 0x811c9dc5;

    for (const part of parts) {
      const text = typeof part === 'number' ? part.toString(36) : part;

      for (let i = 0; i < text.length; i++) {
        hash ^= text.charCodeAt(i);
        hash = Math.imul(hash, 0x01000193);
      }
    }

    return new DeterministicRNG(hash === 0 ? 1 : hash >>> 0);
  }

  constructor(
    scene: THREE.Scene,
    biome: BiomeType,
    textureManifest: TextureManifest = TEXTURE_MANIFEST_FIXTURE,
    textureTier: TextureTier = 'low'
  ) {
    this.scene = scene;
    this.mapGroup = new StaticMapGroup();
    this.mapGroup.name = 'map';
    this.scenery.raycast = () => this.scenery.visible;
    this.biome = biome;
    this.textureManifest = textureManifest;
    this.textureTier = textureTier;
    this.textureLoader = new THREE.TextureLoader();
    this.loadedTextures = new Map<string, THREE.Texture>();

    // Get biome configuration for colors
    const biomeConfig = BIOME_CONFIGS[biome];

    const road = (color: number, roughness: number, metalness: number, bridge = false) =>
      new THREE.MeshStandardMaterial({
        color, roughness, metalness, side: THREE.DoubleSide,
        polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -1,
        // The water pass rejects the stencil value of visible bridge pixels.
        ...(bridge && { stencilWrite: true, stencilRef: 1, stencilZPass: THREE.ReplaceStencilOp }),
      });
    this.roadMaterials = {
      dirt: road(0x8b7355, 0.95, 0),
      town: road(0x6a6a6a, 0.85, 0.1),
      highway: road(0x4a4a4a, 0.8, 0.15),
      interstate: road(0x3a3a3a, 0.75, 0.2),
      bridge: road(0xa89078, 0.85, 0.05, true),
    };

    // Initialize materials with biome colors
    this.materials = {
      ground: new THREE.MeshStandardMaterial({
        color: 0xffffff, // White base color to allow vertex colors to show through
        vertexColors: true, // Enable vertex colors for cliff/grass blending
        roughness: 0.9,
        metalness: 0.0,
      }),
      water: new THREE.ShaderMaterial({
        uniforms: {
          time: { value: 0.0 },
          waterColor: { value: new THREE.Color(biomeConfig.waterColor ?? 0x3a6a8a) },
          deepWaterColor: { value: new THREE.Color(biomeConfig.waterColor ?? 0x3a6a8a).multiplyScalar(0.7) },
          opacity: { value: 0.8 },
          waveScale: { value: 0.5 },
          waveSpeed: { value: 0.3 },
          waterMap: { value: new THREE.Texture() },
          waterMapTileSize: { value: SURFACE_TEXTURE_TILE_SIZE },
          showShallows: { value: false },
          naturalBanks: { value: false },
          bankWidth: { value: 1.1 },
          strategicView: { value: false },
        },
        vertexShader: `
          varying vec3 vWorldPos;
          varying vec3 vNormal;
          attribute float shoreDistance;
          varying float vShoreDistance;
          uniform float time;
          uniform float waveScale;
          uniform float waveSpeed;

          ${surfaceNoise}

          void main() {
            vec3 pos = position;
            vec4 worldPosition = modelMatrix * vec4(pos, 1.0);
            vWorldPos = worldPosition.xyz;
            vShoreDistance = shoreDistance;

            // Wave displacement using hash noise instead of sin/cos
            float wave = (valueNoise(pos.xz * 0.08 + time * waveSpeed * 0.5) - 0.5) * waveScale * 2.0;
            pos.y += wave;

            // Approximate normal from noise gradient
            float eps = 0.5;
            float wL = (valueNoise(vec2(pos.x - eps, pos.z) * 0.08 + time * waveSpeed * 0.5) - 0.5) * waveScale * 2.0;
            float wR = (valueNoise(vec2(pos.x + eps, pos.z) * 0.08 + time * waveSpeed * 0.5) - 0.5) * waveScale * 2.0;
            float wD = (valueNoise(vec2(pos.x, pos.z - eps) * 0.08 + time * waveSpeed * 0.5) - 0.5) * waveScale * 2.0;
            float wU = (valueNoise(vec2(pos.x, pos.z + eps) * 0.08 + time * waveSpeed * 0.5) - 0.5) * waveScale * 2.0;
            vNormal = normalize(vec3(wL - wR, 2.0 * eps, wD - wU));

            vec4 mvPosition = modelViewMatrix * vec4(pos, 1.0);
            gl_Position = projectionMatrix * mvPosition;
          }
        `,
        fragmentShader: `
          varying vec3 vWorldPos;
          varying vec3 vNormal;
          varying float vShoreDistance;
          uniform vec3 waterColor;
          uniform vec3 deepWaterColor;
          uniform float opacity;
          uniform float time;
          uniform sampler2D waterMap;
          uniform float waterMapTileSize;
          uniform bool showShallows;
          uniform bool naturalBanks;
          uniform float bankWidth;
          uniform bool strategicView;

          ${surfaceNoise}

          float fbm(vec2 p) {
            float v = 0.0;
            v += 0.5 * valueNoise(p); p *= 2.01;
            v += 0.25 * valueNoise(p); p *= 2.02;
            v += 0.125 * valueNoise(p);
            return v;
          }

          void main() {
            if (strategicView) {
              // Keep a thin line of surf on each surveyed bank, even at full zoom.
              float edge = vShoreDistance / max(0.1, fwidth(vShoreDistance));
              float sparkle = valueNoise(vWorldPos.xz * vec2(0.003, 0.012) + time * 0.06);
              vec3 deep = mix(vec3(0.082, 0.178, 0.205), vec3(0.21, 0.35, 0.38), sparkle);
              vec3 bank = mix(vec3(0.27, 0.49, 0.49), vec3(0.70, 0.74, 0.61), sparkle);
              gl_FragColor = vec4(mix(bank, deep, smoothstep(0.0, 2.4, edge)), 0.98);
              return;
            }
            // Use world-space XZ for noise (works on any geometry, even without UVs)
            vec2 wp = vWorldPos.xz * 0.05;

            // Calculate view direction for Fresnel effect
            vec3 viewDir = normalize(cameraPosition - vWorldPos);
            float fresnel = pow(1.0 - abs(dot(viewDir, vNormal)), 2.5);

            // Animated distortion using world-space hash noise
            vec2 distorted = wp + vec2(
              fbm(wp * 1.6 + vec2(time * 0.2, 0.0)) * 0.02 - 0.01,
              fbm(wp * 1.6 + vec2(0.0, time * 0.2) + 5.0) * 0.02 - 0.01
            );

            // Mix water colors based on Fresnel
            vec3 finalColor = mix(deepWaterColor, waterColor, fresnel);

            // Sample water albedo texture using world-space tiling
            vec2 waterUv = vWorldPos.xz / waterMapTileSize;
            vec3 waterTex = texture2D(waterMap, waterUv).rgb;
            finalColor *= mix(vec3(1.0), waterTex, naturalBanks ? 0.42 : 0.85);

            // Subtle shimmer using layered noise
            float shimmer = fbm(distorted * 2.4 + time * 0.4) * 0.15 + 0.925;
            finalColor *= shimmer;

            if (showShallows) {
              float bankVariation = valueNoise(wp * 1.7);
              float shelf = naturalBanks ? bankWidth * (1.0 + bankVariation * 0.91) : 7.0 + bankVariation * 9.0;
              float shallows = 1.0 - smoothstep(0.0, shelf, vShoreDistance);
              vec3 silt = mix(vec3(0.23, 0.29, 0.25), vec3(0.42, 0.45, 0.32), bankVariation);
              finalColor = mix(finalColor, silt, 0.76 * shallows);
            }

            // Add reflection highlights
            float specular = pow(max(dot(vNormal, normalize(vec3(0.5, 1.0, 0.3))), 0.0), 32.0);
            finalColor += vec3(specular * 0.5);

            // Broken bands of low sunlight, glints and soot gather on the lee side of the bank.
            vec2 ripplePos = vWorldPos.xz * vec2(0.71, 3.3) + vec2(time * 0.37, -time * 0.35);
            float ripple = valueNoise(ripplePos + distorted * 8.0);
            float wind = valueNoise(wp * 2.0 + vec2(0.0, time * 0.12));
            float glitter = smoothstep(0.48, 0.94, ripple * 0.74 + wind * 0.26);
            // Narrow channels use linear biome colors. Surveyed waterways have display-space palettes.
            if (naturalBanks) {
              float edge = 1.0 - smoothstep(0.0, bankWidth * (1.0 + wind * 1.14), vShoreDistance);
              vec3 sky = vec3(0.23, 0.25, 0.27);
              finalColor = mix(finalColor * 0.36, sky, 0.10 + fresnel * 0.26);
              finalColor *= 0.55 + 0.70 * ripple;
              finalColor += vec3(0.49, 0.32, 0.18) * edge * ripple * wind;
              finalColor = linearToOutputTexel(vec4(finalColor, 1.0)).rgb;
            } else {
              finalColor = mix(finalColor, vec3(0.39, 0.32, 0.26), 0.17 + 0.24 * wind);
            }
            finalColor += vec3(0.44, 0.31, 0.17) * glitter * (0.06 + wind * wind);
            gl_FragColor = vec4(finalColor, opacity);
          }
        `,
        transparent: true,
        side: THREE.DoubleSide,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -2,
        polygonOffsetUnits: -2,
        stencilWrite: true,
        stencilFunc: THREE.NotEqualStencilFunc,
        stencilRef: 1,
        stencilZPass: THREE.ReplaceStencilOp,
      }),
      building: new THREE.MeshStandardMaterial({
        color: 0x877a6b,
        roughness: 0.8,
        metalness: 0.1,
      }),
      church: new THREE.MeshStandardMaterial({
        color: 0x51463e,
        roughness: 0.7,
        metalness: 0.1,
      }),
      factory: new THREE.MeshStandardMaterial({
        color: 0x665951,
        roughness: 0.9,
        metalness: 0.2,
      }),
      roof: new THREE.MeshStandardMaterial({
        color: 0x503b35,
        roughness: 0.8,
        metalness: 0.0,
      }),
      gable: new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.92 }),
      tower: new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.85 }),
    };

    // Use the tile pattern as grain, preserving the vertex colours of the slate and windows.
    this.materials.gable.onBeforeCompile = shader => {
      shader.fragmentShader = shader.fragmentShader.replace('#include <map_fragment>', `
        #ifdef USE_MAP
          diffuseColor.rgb *= 0.60 + 1.95 * texture2D(map, vMapUv).r;
        #endif
      `);
    };
    this.applyWaterTexture();
  }

  private applyWaterTexture(): void {
    const binding = resolveMapTextureBinding(
      this.textureManifest,
      getWaterSurfaceTextureId(),
      this.textureTier
    );
    const texture = loadTextureForBinding(binding, this.textureLoader, this.loadedTextures);
    if (texture) {
      texture.wrapS = THREE.RepeatWrapping;
      texture.wrapT = THREE.RepeatWrapping;
      this.materials.water.uniforms['waterMap']!.value = texture;
    }
  }

  private attachTextureBinding(object: THREE.Object3D, logicalTextureId: string): void {
    const binding = resolveMapTextureBinding(this.textureManifest, logicalTextureId, this.textureTier);
    object.userData['textureBinding'] = binding;

    if (object instanceof THREE.Mesh) {
      const texture = applyTextureBindingToMaterial(object.material, binding, this.textureLoader, this.loadedTextures);
      if (texture) {
        const isRoadTexture = logicalTextureId === 'surface.road.albedo' || logicalTextureId === 'surface.bridge.albedo';
        const isTerrainTexture = logicalTextureId === 'terrain.grass.albedo' || logicalTextureId === 'terrain.rock.albedo';

        if (isRoadTexture) {
          texture.repeat.set(1.25, 1.25);
          texture.offset.set(0.1, 0.05);
        } else if (logicalTextureId === 'building.roof.albedo' && object.material !== this.materials.gable) {
          object.material.color.setHex(0x70818c);
        } else if (logicalTextureId === 'building.wall.albedo') {
          object.material.color.setHex(0x867e73);
        } else if (isTerrainTexture) {
          texture.repeat.set(2.4, 2.4);
          texture.offset.set(0.15, 0.1);
        }
      }
    }
  }

  render(map: GameMap): void {
    // Clear existing map
    this.clear();

    // Create terrain zone shader and apply to ground material before rendering terrain
    const countrysideTextures = COUNTRYSIDE_TEXTURE_SIZES[this.textureTier];
    const groundMaterial = this.materials.ground.clone();
    this.surfaceResources.materials.add(groundMaterial);
    if (map.countryside) {
      const detail = createCountrysideGroundTexture(map.seed, countrysideTextures.ground);
      groundMaterial.map = detail;
      groundMaterial.bumpMap = detail;
      groundMaterial.bumpScale = 0.24;
      this.surfaceResources.textures.add(detail);
    } else {
      const { surface } = BIOME_DETAIL[map.biome];
      const normal = createBiomeGroundNormal(map.seed, surface.grain, this.textureTier);
      groundMaterial.normalMap = normal;
      groundMaterial.roughness = surface.roughness;
      if (map.urban) groundMaterial.normalScale.setScalar(0.16);
      this.surfaceResources.textures.add(normal);
    }
    this.terrainZoneShader = new TerrainZoneShader(map.captureZones.length);
    this.terrainZoneShader.applyToMaterial(groundMaterial);
    if (!map.countryside) applyBiomeGroundGrain(groundMaterial);
    weatherLandscape(this.scenery, map, groundMaterial, this.surfaceResources,
      this.materials.water.uniforms['time']!, Object.values(this.roadMaterials));
    const groundAt = (x: number, z: number) => getTerrainElevation(map, x, z);
    const cityGroundAt = (x: number, z: number) => sampleBiomeMeshElevation(map,
      Math.min(x, map.width / 2 - 0.001), Math.min(z, map.height / 2 - 0.001));
    const ditches = map.countryside ? planFieldDitches(map, map.countryside, groundAt) : undefined;

    // Render terrain
    this.renderTerrain(map, groundMaterial, ditches);

    const urbanRiver = map.urban?.river;
    this.setWaterAppearance(Boolean(map.countryside), urbanRiver, map.waterBodies[0]);
    if (map.countryside) {
      this.renderCountrysideRiver(map);
      renderCountrysideRoads(this.scenery, map, map.countryside, groundAt, this.roadMaterials,
        (mesh, type) => this.attachTextureBinding(mesh, getRoadSurfaceTextureId(type)), this.surfaceResources);
      const terrainGrid = {
        x: -map.width / 2, z: -map.height / 2, stepX: map.cellSize, stepZ: map.cellSize,
      };
      renderPaddocks(this.scenery, map.countryside, terrainGrid, groundAt, groundMaterial.map, this.surfaceResources, ditches);
      if (ditches) renderFieldDitches(this.mapGroup, ditches, terrainGrid, groundAt, this.surfaceResources);
      renderFieldEdgePlanting(this.scenery, map, map.countryside, groundAt, this.surfaceResources,
        countrysideTextures.hedge, ditches?.contains.bind(ditches));
      renderFarmyards(this.scenery, map, groundAt, this.surfaceResources);
      renderVillagePlots(this.scenery, map, map.countryside, groundAt, this.surfaceResources);
      renderLandscapePlanting(this.scenery, map, map.countryside, groundAt, this.surfaceResources, countrysideTextures.canopy);
    } else {
      this.renderWaterBodies(map, Boolean(urbanRiver));
      if (map.urban) {
        renderUrbanRiver(this.mapGroup, map, cityGroundAt, this.textureTier, this.surfaceResources, this.materials.water);
        renderUrbanSurfaces(this.scenery, map, cityGroundAt, this.textureTier, this.surfaceResources,
          material => this.terrainZoneShader?.applyToMaterial(material));
      } else {
        this.renderRoads(map.roads, map);
      }
    }

    // Render bridges over rivers
    this.renderBridges(map.bridges, map);
    addBridgeSpires(this.scenery, map.bridges, bridge => getBridgeDeckElevations(bridge, map), this.surfaceResources);

    // Render buildings (pass map for terrain elevation)
    if (map.urban) {
      const scheduleRubble = isWideMap(map.size) ? (paint: () => void) => {
        if (this.urbanOverview) this.pendingUrbanRubble.push(paint);
        else paint();
      } : undefined;
      this.removeBuildingModel = renderUrbanBuildings(
        this.scenery, map, cityGroundAt, this.textureTier, this.surfaceResources, scheduleRubble,
      );
      renderUrbanFurniture(this.scenery, map, cityGroundAt, this.surfaceResources, this.textureTier);
    } else this.renderBuildings(map.buildings, map);

    // Render deployment zones
    this.terrainZoneShader.setDeploymentZones(map.deploymentZones);

    // Render capture zones
    this.renderCaptureZones(map.captureZones, map);

    renderReinforcementMarkers(this.mapGroup, map, groundAt, this.surfaceResources);

    if (!map.countryside && !map.urban) {
      this.updatePlanting = renderBiomePlanting(this.scenery, map, BIOME_DETAIL[map.biome].planting,
        (x, z) => sampleBiomeMeshElevation(map, x, z), this.surfaceResources, countrysideTextures.canopy);
    }

    // Add to scene
    this.mapGroup.add(this.scenery);
    if (isWideMap(map.size)) {
      const routes = strategicRoutes(map, bridge => getBridgeDeckElevations(bridge, map));
      this.overviewRoads = routes;
      this.surfaceResources.materials.add(routes.material);
      this.mapGroup.add(routes);
    }
    this.scene.add(this.mapGroup);
    if (isWideMap(map.size)) this.mapGroup.cacheStaticTransforms();
  }

  showDestroyedBuilding(building: Building): void {
    this.removeBuildingModel?.(building);
  }

  prepareFrame(camera: THREE.Camera, height = camera.position.y): void {
    this.updateTerrain?.(height);
    if (this.overviewRoads) {
      const overview = height >= (this.scenery.visible ? 6500 : 5800);
      if (this.overviewRoads.visible !== overview) {
        this.overviewRoads.visible = overview;
        this.scenery.visible = !overview;
        for (const { group, label } of this.captureVisuals.values()) {
          label.setCompact(overview);
          for (const child of group.children) if (child !== label) child.visible = !overview;
        }
      }
    }
    if (this.scenery.visible && this.updatePlanting) {
      const focus = camera.getWorldDirection(this.plantingFocus);
      if (focus.y < -0.001) focus.multiplyScalar(-height / focus.y).add(camera.position);
      else focus.copy(camera.position);
      this.updatePlanting(focus, height);
    }
    const threshold = this.urbanOverview
      ? URBAN_BUILDING_OVERVIEW_HEIGHT * (1 - URBAN_BUILDING_OVERVIEW_HYSTERESIS)
      : URBAN_BUILDING_OVERVIEW_HEIGHT;
    this.urbanOverview = camera.position.y >= threshold;
    if (this.pendingUrbanRubble.length === 0) return;
    // Limit distant debris work while applying all visible close-range detail in the same frame.
    const batch = this.urbanOverview ? 4 : this.pendingUrbanRubble.length;
    for (const paint of this.pendingUrbanRubble.splice(0, batch)) paint();
  }

  clear(): void {
    this.mapGroup.releaseTransformCache();
    if (this.mapGroup.parent) {
      this.scene.remove(this.mapGroup);
    }

    // Fence and tree instances can share geometry.
    const geometries = new Set<THREE.BufferGeometry>();
    this.mapGroup.traverse((obj) => {
      if (obj instanceof THREE.Mesh) geometries.add(obj.geometry);
      if (obj instanceof THREE.InstancedMesh) obj.dispose();
    });
    geometries.forEach(geometry => geometry.dispose());
    this.surfaceResources.materials.forEach(material => material.dispose());
    this.surfaceResources.textures.forEach(texture => texture.dispose());
    this.surfaceResources.materials.clear();
    this.surfaceResources.textures.clear();

    this.overviewRoads = undefined;
    this.updatePlanting = undefined;
    this.updateTerrain = undefined;
    this.materials.water.uniforms['strategicView']!.value = false;
    this.scenery.clear();
    this.scenery.visible = true;
    this.mapGroup.clear();
    this.removeBuildingModel = undefined;
    this.pendingUrbanRubble.length = 0;
    this.urbanOverview = false;
    this.relayMarker = undefined;
    this.captureVisuals.clear();

    this.zoneFillRenderer?.dispose();
    this.zoneFillRenderer = null;
    this.terrainZoneShader?.dispose();
    this.terrainZoneShader = null;
  }

  private renderTerrain(map: GameMap, material: THREE.MeshStandardMaterial, ditches?: FieldDitchPlan): void {
    const rows = map.terrain.length;
    const cols = map.terrain[0]?.length ?? 0;
    if (cols === 0) return;

    const chunkSize = 64;
    const tiles: THREE.Mesh[] = [];
    const countryside = map.countryside;
    const cutUrbanRiver = map.urban?.river && createUrbanRiverTerrainCut(map.urban.river);
    const palette = countryside
      ? createCountrysideGroundPalette(map, countryside)
      : createBiomeGroundPalette(map, BIOME_DETAIL[map.biome].surface);
    const color = new THREE.Color();
    const normal = new THREE.Vector3();

    for (let row = 0; row < rows; row += chunkSize) {
      for (let column = 0; column < cols; column += chunkSize) {
        const segmentsX = Math.min(chunkSize, cols - column);
        const segmentsZ = Math.min(chunkSize, rows - row);
        const width = Math.min(segmentsX * map.cellSize, map.width - column * map.cellSize);
        const depth = Math.min(segmentsZ * map.cellSize, map.height - row * map.cellSize);
        const x = -map.width / 2 + column * map.cellSize + width / 2;
        const z = -map.height / 2 + row * map.cellSize + depth / 2;
        const geometry = new THREE.PlaneGeometry(width, depth, segmentsX, segmentsZ);
        geometry.rotateX(-Math.PI / 2);

        const positions = geometry.getAttribute('position');
        const normals = geometry.getAttribute('normal');
        const colors = new Float32Array(positions.count * 3);
        for (let i = 0; i < positions.count; i++) {
          const gridX = column + i % (segmentsX + 1);
          const gridZ = row + Math.floor(i / (segmentsX + 1));
          const elevation = map.terrain[Math.min(gridZ, rows - 1)]![Math.min(gridX, cols - 1)]!.elevation;
          const worldX = Math.min(gridX * map.cellSize, map.width) - map.width / 2;
          const worldZ = Math.min(gridZ * map.cellSize, map.height) - map.height / 2;
          positions.setXYZ(i, worldX - x, elevation, worldZ - z);
          terrainGridNormal(map, gridX, gridZ, normal);
          normals.setXYZ(i, normal.x, normal.y, normal.z);
          palette(color, worldX, worldZ, elevation, normal);
          color.toArray(colors, i * 3);
        }
        geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
        appendWorldSpaceUvs(geometry, SURFACE_TEXTURE_TILE_SIZE, x, z);
        if (ditches) cutDitches(geometry, ditches, x, z);
        if (cutUrbanRiver) cutUrbanRiver(geometry, x, z, width, depth);

        const ground = new THREE.Mesh(geometry, material);
        ground.castShadow = Boolean(countryside);
        ground.receiveShadow = true;
        ground.position.set(x, 0, z);
        ground.name = `terrain-chunk-${column / chunkSize}-${row / chunkSize}`;
        if (!countryside) this.attachTextureBinding(ground, getBiomeSurfaceTextureId(map.biome));
        tiles.push(ground);
        this.mapGroup.add(ground);
      }
    }
    if (isWideMap(map.size)) {
      const strategic = strategicTerrain(map, this.terrainZoneShader!, this.surfaceResources);
      let active = false;
      this.updateTerrain = height => {
        const distant = height >= (active ? 1050 : 1250);
        if (active === distant) return;
        active = distant;
        for (const tile of tiles) tile.material = active ? strategic : material;
        this.materials.water.uniforms['strategicView']!.value = active;
      };
    }
  }

  private setWaterAppearance(countryside: boolean, urbanRiver?: UrbanRiver, river?: WaterBody): void {
    const { water } = this.materials;
    const { uniforms } = water;
    // Surveyed water already sits over the channel. A screen-space bias can put it over the bridge at long zoom.
    water.polygonOffset = !countryside && !urbanRiver && !river?.sectionStep;
    uniforms['bankWidth']!.value = river?.sectionStep ? Math.min(18, river.width * 0.045) : 1.1;
    const color = new THREE.Color(BIOME_CONFIGS[this.biome].waterColor ?? 0x3a6a8a);
    uniforms['waterColor']!.value.copy(color);
    uniforms['deepWaterColor']!.value.copy(color).multiplyScalar(0.7);
    uniforms['opacity']!.value = countryside || urbanRiver ? 0.96 : 0.8;
    uniforms['waveScale']!.value = countryside || urbanRiver ? 0.05 : 0.16;
    uniforms['showShallows']!.value = !urbanRiver || urbanRiver.kind === 'coast';
    uniforms['naturalBanks']!.value = !countryside && !urbanRiver;
    if (countryside) {
      uniforms['waterColor']!.value.setRGB(0.46, 0.55, 0.55);
      uniforms['deepWaterColor']!.value.setRGB(0.28, 0.37, 0.37);
    } else if (urbanRiver?.kind === 'coast') {
      uniforms['waterColor']!.value.setRGB(0.44, 0.52, 0.56);
      uniforms['deepWaterColor']!.value.setRGB(0.23, 0.33, 0.41);
    } else if (urbanRiver) {
      uniforms['waterColor']!.value.setRGB(0.41, 0.46, 0.48);
      uniforms['deepWaterColor']!.value.setRGB(0.26, 0.33, 0.35);
    }
  }

  private renderCountrysideRiver(map: GameMap): void {
    const sections = map.countryside!.river;
    const { positions, indices } = buildCountrysideRiverMesh(map);
    if (indices.length === 0) return;
    const columns = positions.length / 3 / sections.length;
    const shoreDistances = new Float32Array(positions.length / 3);
    for (const [row, { east, west }] of sections.entries()) {
      for (let column = 0; column < columns; column++) {
        const fraction = column / (columns - 1);
        shoreDistances[row * columns + column] = (east - west) * Math.min(fraction, 1 - fraction);
      }
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    geometry.setAttribute('shoreDistance', new THREE.BufferAttribute(shoreDistances, 1));
    geometry.setIndex(indices);
    geometry.computeVertexNormals();
    const mesh = new THREE.Mesh(geometry, this.materials.water);
    mesh.name = `river-${map.waterBodies.find(water => water.type === 'river')?.id ?? 'countryside'}`;
    mesh.renderOrder = 2;
    mesh.receiveShadow = true;
    this.mapGroup.add(mesh);
  }

  /**
   * Render water bodies (rivers, lakes) as smooth geometry
   * Rivers are rendered as flowing strips, lakes are already rendered from terrain cells
   */
  private renderWaterBodies(map: GameMap, skipRivers: boolean): void {
    if (skipRivers && !map.waterBodies.some(water => water.type === 'lake')) return;
    const getElevationAt = terrainSampler(map);
    const rivers = skipRivers ? [] : map.waterBodies.filter(w => w.type === 'river');
    const lakes = map.waterBodies.filter(w => w.type === 'lake');


    // Render lakes first as smooth polygons (instead of coarse grid cells)
    for (const lake of lakes) {
      const lakeGeometry = this.createLakeGeometry(lake, getElevationAt);
      if (lakeGeometry) {
        const lakeMesh = new THREE.Mesh(lakeGeometry, this.materials.water);
        lakeMesh.name = `lake-${lake.id}`;
        lakeMesh.renderOrder = 1; // Render after terrain, before rivers
        lakeMesh.receiveShadow = true;
        this.mapGroup.add(lakeMesh);

      }
    }

    // Render each river as a smooth flowing strip
    for (const water of rivers) {
      const riverGeometry = this.createRiverStripGeometry(water, getElevationAt, map.waterBodies, MAX_STRIP_STEP * sceneryScale(map));
      if (riverGeometry) {
        const riverMesh = new THREE.Mesh(riverGeometry, this.materials.water);
        riverMesh.name = `river-${water.id}`;
        riverMesh.renderOrder = 2; // Render after lakes
        riverMesh.receiveShadow = true;
        this.mapGroup.add(riverMesh);

        // Debug: log river info

      }
    }
  }

  /**
   * Create smooth flowing geometry for a river
   * Similar to road rendering but for water bodies
   */
  private createRiverStripGeometry(
    river: WaterBody,
    getElevationAt: (x: number, z: number) => number,
    allWaterBodies: WaterBody[],
    step: number,
  ): THREE.BufferGeometry | null {
    const points = river.points;
    if (points.length < 2) return null;

    const width = river.width ?? 10;
    const halfWidth = width / 2;
    const waterHeight = 1.2; // Elevated above terrain for visibility

    // Find lakes to detect connections
    const lakes = allWaterBodies.filter(w => w.type === 'lake');

    // Helper to check if a point is near a lake
    const isNearLake = (x: number, z: number): boolean => {
      for (const lake of lakes) {
        if (lake.points.length === 0) continue;
        const lakeCenterX = lake.points.reduce((sum, p) => sum + p.x, 0) / lake.points.length;
        const lakeCenterZ = lake.points.reduce((sum, p) => sum + p.z, 0) / lake.points.length;
        const lakeRadius = lake.radius ?? 50;
        const dist = Math.sqrt((x - lakeCenterX) ** 2 + (z - lakeCenterZ) ** 2);
        if (dist < lakeRadius + 20) {
          return true;
        }
      }
      return false;
    };

    const surveyed = (river.sectionStep ?? 0) > 0;
    const adjacent = surveyed ? allWaterBodies.filter(body => body !== river && body.sectionStep && body.points.length) : [];
    const densePoints = surveyed ? points : stripPath(points, width, 'river', step);

    // 3. Generate geometry with averaged normals and width subdivisions
    //    Multiple vertices across the width prevent visible segment boundaries.
    const WIDTH_SEGMENTS = 4; // Subdivisions across width (creates WIDTH_SEGMENTS+1 verts per row)
    const vertsPerRow = WIDTH_SEGMENTS + 1;
    const vertices: number[] = [];
    const shores: number[] = [];
    const indices: number[] = [];

    for (let i = 0; i < densePoints.length; i++) {
      const p = densePoints[i]!;

      const { x: perpX, z: perpZ } = surveyed ? { x: 0, z: 1 } : stripNormal(densePoints, i);

      // Generate vertices across the width with widening for lake connections
      let effectiveHalfWidth = halfWidth;

      // Check if this river connects to a lake and WIDEN near the end (river mouth)
      const connectsToLake = (river as any).connectsToLake === true;
      if (connectsToLake) {
        const totalPoints = densePoints.length;
        const pointsFromEnd = totalPoints - 1 - i;
        const widenDistance = 40;
        const widenPoints = Math.ceil(widenDistance / step);

        if (pointsFromEnd < widenPoints) {
          const t = 1 - (pointsFromEnd / widenPoints); // 0 at start of widening, 1 at lake
          const smoothT = t * t * (3 - 2 * t);
          // Widen to 2.5x at the lake connection for a natural river mouth
          effectiveHalfWidth = halfWidth * (1 + 1.5 * smoothT);
        }
      }

      const centerElev = getElevationAt(p.x, p.z);
      const nearLake = isNearLake(p.x, p.z);
      const heightBoost = nearLake ? 0.05 : 0;

      // Emit WIDTH_SEGMENTS+1 vertices across the width (left to right)
      // Each vertex samples its own terrain elevation to stay above the bank slope
      for (let w = 0; w <= WIDTH_SEGMENTS; w++) {
        const t = w / WIDTH_SEGMENTS;                // 0 = left edge, 1 = right edge
        const offset = (1 - 2 * t) * effectiveHalfWidth; // +halfWidth to -halfWidth
        const vx = p.x + perpX * offset;
        const vz = p.z + perpZ * offset;
        const vertexElev = getElevationAt(vx, vz);
        // Use the higher of center or local elevation so water always sits above terrain
        const waterY = Math.max(centerElev, vertexElev) + waterHeight + heightBoost;
        vertices.push(vx, waterY, vz);
        // A bank submerged in another branch is open water at a confluence.
        let shore = effectiveHalfWidth - Math.abs(offset);
        for (const other of adjacent) {
          const sample = other.points[Math.round((vx - other.points[0]!.x) / other.sectionStep!)];
          if (sample) shore = Math.max(shore, other.width / 2 - Math.abs(vz - sample.z));
        }
        shores.push(shore);
      }

      // Build triangle strip indices between this row and the next
      if (i < densePoints.length - 1) {
        const row0 = i * vertsPerRow;
        const row1 = (i + 1) * vertsPerRow;
        for (let w = 0; w < WIDTH_SEGMENTS; w++) {
          indices.push(row0 + w, row0 + w + 1, row1 + w);
          indices.push(row0 + w + 1, row1 + w + 1, row1 + w);
        }
      }
    }

    if (vertices.length === 0) return null;

    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(vertices, 3));
    geometry.setAttribute('shoreDistance', new THREE.Float32BufferAttribute(shores, 1));
    geometry.setIndex(indices);
    geometry.computeVertexNormals();
    appendMultiRowStripUvs(geometry, WIDTH_SEGMENTS + 1);

    return geometry;
  }

  /**
   * Create smooth polygonal geometry for a lake
   * Renders lakes with smooth circular boundaries instead of jagged grid cells
   */
  private createLakeGeometry(
    lake: WaterBody,
    getElevationAt: (x: number, z: number) => number
  ): THREE.BufferGeometry | null {
    if (!lake.points || lake.points.length < 3) return null;

    const waterHeight = 1.2; // Same as rivers - elevated above terrain for visibility
    const vertices: number[] = [];
    const indices: number[] = [];

    // Calculate lake center
    let centerX = 0, centerZ = 0;
    for (const p of lake.points) {
      centerX += p.x;
      centerZ += p.z;
    }
    centerX /= lake.points.length;
    centerZ /= lake.points.length;

    // Get center elevation (lakes sit in terrain depressions)
    const centerElev = getElevationAt(centerX, centerZ) + waterHeight;

    // Add center vertex
    vertices.push(centerX, centerElev, centerZ);

    // Add boundary vertices (smoothed with extra interpolated points for smoother curves)
    const smoothPoints: { x: number; z: number; y: number }[] = [];

    // Subdivide each edge for smoother curves
    const subdivisionsPerEdge = 3;
    for (let i = 0; i < lake.points.length; i++) {
      const p1 = lake.points[i]!;
      const p2 = lake.points[(i + 1) % lake.points.length]!;

      for (let j = 0; j < subdivisionsPerEdge; j++) {
        const t = j / subdivisionsPerEdge;
        const x = p1.x + (p2.x - p1.x) * t;
        const z = p1.z + (p2.z - p1.z) * t;
        const elev = getElevationAt(x, z) + waterHeight;
        smoothPoints.push({ x, z, y: elev });
      }
    }

    // Add all boundary points as vertices
    for (const p of smoothPoints) {
      vertices.push(p.x, p.y, p.z);
    }

    // Create triangle fan from center to boundary
    const numBoundaryPoints = smoothPoints.length;
    for (let i = 0; i < numBoundaryPoints; i++) {
      const nextIdx = (i + 1) % numBoundaryPoints;
      // Triangle: center (0), current boundary point (i+1), next boundary point (nextIdx+1)
      indices.push(0, i + 1, nextIdx + 1);
    }

    if (vertices.length === 0 || indices.length === 0) return null;

    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(vertices, 3));
    const shores = new Float32Array(smoothPoints.length + 1);
    shores[0] = lake.radius ?? lake.points.reduce((sum, p) => sum + Math.hypot(p.x - centerX, p.z - centerZ), 0) / lake.points.length;
    geometry.setAttribute('shoreDistance', new THREE.BufferAttribute(shores, 1));
    geometry.setIndex(indices);
    geometry.computeVertexNormals();
    appendWorldSpaceUvs(geometry);

    return geometry;
  }

  private renderRoads(roads: Road[], map: GameMap): void {
    const roadGroup = new THREE.Group();
    roadGroup.name = 'roads';

    const cols = map.terrain[0]?.length ?? 0;
    const rows = map.terrain.length;
    const cellSizeX = map.width / cols;
    const cellSizeZ = map.height / rows;

    const surveyed = map.waterBodies[0]?.sectionStep ? map : undefined;
    const getTerrainElevationAt = surveyed ? (x: number, z: number) => getTravelElevation(map, x, z) : terrainSampler(map);
    const roadsById = new Map(roads.map(road => [road.id, road]));
    const roadBridges = new Map<Road, { bridge: Bridge; elevations: readonly [number, number]; dx: number; dz: number }[]>();
    for (const bridge of map.bridges) {
      if (bridge.length <= 0) continue;
      const road = bridge.roadId === undefined ? findLegacyBridgeRoad(bridge, roads) : roadsById.get(bridge.roadId);
      if (!road) continue;
      const spans = roadBridges.get(road) ?? [];
      spans.push({ bridge, elevations: getBridgeDeckElevations(bridge, map), dx: Math.cos(bridge.angle), dz: Math.sin(bridge.angle) });
      roadBridges.set(road, spans);
    }

    const getOwnedBridgeElevation = (road: Road, x: number, z: number): number | undefined => {
      const spans = roadBridges.get(road);
      if (!spans) return undefined;
      for (const { bridge, elevations, dx, dz } of spans) {
        const relativeX = x - bridge.x;
        const relativeZ = z - bridge.z;
        const along = relativeX * dx + relativeZ * dz;
        const across = relativeZ * dx - relativeX * dz;
        const tolerance = surveyed ? 0.005 : 0; // Float32 positions near distant landings.
        if (Math.abs(along) > bridge.length / 2 + tolerance || Math.abs(across) > bridge.width / 2 + tolerance) continue;
        return THREE.MathUtils.lerp(elevations[0], elevations[1], along / bridge.length + 0.5);
      }
      return undefined;
    };

    const isWater = (worldX: number, worldZ: number): boolean => {
      if (surveyed) return surveyed.waterBodies.some(({ sectionStep, points, width }) => {
        if (!sectionStep || !points.length) return false;
        const column = (worldX - points[0]!.x) / sectionStep;
        const i = Math.floor(column), a = points[i], b = points[i + 1];
        return a && b && Math.abs(worldZ - THREE.MathUtils.lerp(a.z, b.z, column - i)) < width / 2;
      });
      const x = Math.floor((worldX + map.width / 2) / cellSizeX);
      const z = Math.floor((worldZ + map.height / 2) / cellSizeZ);
      const type = map.terrain[THREE.MathUtils.clamp(z, 0, rows - 1)]?.[THREE.MathUtils.clamp(x, 0, cols - 1)]?.type;
      return type === 'river' || type === 'water';
    };

    // Collect geometries for batch merging (better performance)
    const roadGeometriesByType: Record<RoadType, THREE.BufferGeometry[]> = {
      dirt: [],
      town: [],
      highway: [],
      interstate: [],
      bridge: [],
    };

    const approach = (road: Road, points: Road['points']) =>
      surveyed && roadBridges.has(road) ? includeRamps(points, roadBridges.get(road)!) : points;
    for (const road of roads) {
      if (road.points.length < 2) continue;

      const surfaceAt = (x: number, z: number) => {
        const deck = getOwnedBridgeElevation(road, x, z);
        // Let the asphalt meet the deck ends without painting over the bridge.
        return deck === undefined ? getTerrainElevationAt(x, z) : deck - ROAD_HEIGHT_OFFSET - 0.04;
      };
      const roadGeometry = this.createRoadStripGeometry({ ...road, points: approach(road, road.points) }, surfaceAt,
        (x, z) => isWater(x, z) && getOwnedBridgeElevation(road, x, z) === undefined,
        surveyed?.cellSize ?? MAX_STRIP_STEP * sceneryScale(map));
      if (roadGeometry) {
        if (surveyed) drapeRoad(roadGeometry, surveyed, surfaceAt, ROAD_HEIGHT_OFFSET);
        roadGeometriesByType[road.type].push(roadGeometry);
      }
    }

    // Merge and add road geometries by type
    for (const [roadType, geometries] of Object.entries(roadGeometriesByType)) {
      if (geometries.length === 0) continue;

      const mergedGeometry = mergeGeometries(geometries, false);
      if (mergedGeometry) {
        const material = this.roadMaterials[roadType as RoadType];
        const mesh = new THREE.Mesh(mergedGeometry, material);
        mesh.renderOrder = 5;
        mesh.name = `${roadType}-road-mesh`;
        this.attachTextureBinding(mesh, getRoadSurfaceTextureId(roadType as RoadType));
        roadGroup.add(mesh);
      }
      // Dispose individual geometries after merging
      geometries.forEach(geo => geo.dispose());
    }

    this.scenery.add(roadGroup);

    const junctions = findRoadJunctions(roads, map.intersections,
      (road, x, z) => isWater(x, z) || getOwnedBridgeElevation(road, x, z) !== undefined);
    this.renderIntersections(junctions, getTerrainElevationAt, surveyed);
    this.renderLaneMarkings(roads, junctions, getTerrainElevationAt, getOwnedBridgeElevation, isWater, approach, surveyed);
  }

  /**
   * Create smooth road strip geometries following the road points
   * Skips water where there is no bridge for the road
   * Adds intermediate points for smooth terrain following
   */
  private createRoadStripGeometry(
    road: Road,
    getElevationAt: (x: number, z: number) => number,
    isWaterGap: (x: number, z: number) => boolean,
    step: number,
  ): THREE.BufferGeometry | null {
    const points = road.points;
    if (points.length < 2) return null;

    const halfWidth = road.width / 2;
    const allGeometries: THREE.BufferGeometry[] = [];
    const densePoints = stripPath(points, road.width, 'road', step);

    let vertices: number[] = [];
    let indices: number[] = [];
    const finish = () => {
      if (indices.length) {
        const geometry = new THREE.BufferGeometry();
        geometry.setAttribute('position', new THREE.Float32BufferAttribute(vertices, 3));
        geometry.setIndex(indices);
        geometry.computeVertexNormals();
        appendMultiRowStripUvs(geometry, 2);
        allGeometries.push(geometry);
      }
      vertices = [];
      indices = [];
    };

    for (const [i, p] of densePoints.entries()) {
      if (isWaterGap(p.x, p.z)) {
        if (vertices.length) finish();
        continue;
      }
      const { x: perpX, z: perpZ } = stripNormal(densePoints, i);

      // Calculate left and right edge positions
      const leftX = p.x - perpX * halfWidth;
      const leftZ = p.z - perpZ * halfWidth;
      const rightX = p.x + perpX * halfWidth;
      const rightZ = p.z + perpZ * halfWidth;

      // Sample elevation at multiple points across the road width for smooth sideways following
      // Use 3 samples: left edge, center, right edge - take the max to ensure road stays above terrain
      const leftElev = getElevationAt(leftX, leftZ);
      const centerElev = getElevationAt(p.x, p.z);
      const rightElev = getElevationAt(rightX, rightZ);

      // For each edge, use the higher of its own elevation or center elevation
      // This prevents the road from dipping below terrain on slopes
      const leftElevation = Math.max(leftElev, centerElev) + ROAD_HEIGHT_OFFSET;
      const rightElevation = Math.max(rightElev, centerElev) + ROAD_HEIGHT_OFFSET;

      const row = vertices.length / 3;
      vertices.push(leftX, leftElevation, leftZ, rightX, rightElevation, rightZ);
      if (row > 0) indices.push(row - 2, row, row - 1, row - 1, row, row + 1);
    }
    finish();

    // Merge all segment geometries into one
    if (allGeometries.length === 0) {
      return null;
    } else if (allGeometries.length === 1) {
      return allGeometries[0]!;
    } else {
      const merged = mergeGeometries(allGeometries, false);
      // Dispose individual geometries
      allGeometries.forEach(g => g.dispose());
      return merged;
    }
  }

  /** Join crossings with a continuous surface, in one draw per road material. */
  private renderIntersections(
    junctions: Junction[],
    getElevationAt: (x: number, z: number) => number,
    surveyed?: GameMap,
  ): void {
    if (!junctions.length) return;
    const group = new THREE.Group();
    group.name = 'intersections';
    const sides = 16;
    for (const type of new Set(junctions.map(j => j.type))) {
      const vertices: number[] = [];
      const indices: number[] = [];
      const add = (x: number, z: number) => {
        vertices.push(x, getElevationAt(x, z) + ROAD_HEIGHT_OFFSET + 0.03, z);
      };
      for (const junction of junctions) {
        if (junction.type !== type) continue;
        const { x, z, radius } = junction;
        const center = vertices.length / 3;
        add(x, z);
        for (let i = 0; i < sides; i++) {
          const angle = i * Math.PI * 2 / sides;
          add(x + Math.cos(angle) * radius, z + Math.sin(angle) * radius);
          indices.push(center, center + 1 + (i + 1) % sides, center + 1 + i);
        }
      }
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute('position', new THREE.Float32BufferAttribute(vertices, 3));
      geometry.setIndex(indices);
      geometry.computeVertexNormals();
      appendWorldSpaceUvs(geometry);
      if (surveyed) drapeRoad(geometry, surveyed, getElevationAt, ROAD_HEIGHT_OFFSET + 0.03);
      const mesh = new THREE.Mesh(geometry, this.roadMaterials[type]);
      mesh.renderOrder = 6;
      this.attachTextureBinding(mesh, getRoadSurfaceTextureId(type));
      group.add(mesh);
    }
    this.scenery.add(group);
  }

  /**
   * Render lane markings (centerline and edge lines) for paved roads
   */
  private renderLaneMarkings(
    roads: Road[],
    junctions: Junction[],
    getElevationAt: (x: number, z: number) => number,
    getBridgeElevationAt: (road: Road, x: number, z: number) => number | undefined,
    isWater: (x: number, z: number) => boolean,
    approach: (road: Road, points: Road['points']) => Road['points'],
    surveyed?: GameMap,
  ): void {
    const markingsGroup = new THREE.Group();
    markingsGroup.name = 'lane-markings';

    // Materials for lane markings - render well above roads to ensure visibility
    const centerlineMaterial = new THREE.MeshBasicMaterial({
      color: 0x967e58,
      depthTest: true,
      depthWrite: false, // Don't write to depth buffer to prevent z-fighting
      side: THREE.DoubleSide, // Render both sides
      opacity: 0.5, // More transparent to be less prominent
      transparent: true,
    });

    const edgeLineMaterial = new THREE.MeshBasicMaterial({
      color: 0x9d9181,
      depthTest: true,
      depthWrite: false, // Don't write to depth buffer to prevent z-fighting
      side: THREE.DoubleSide, // Render both sides
      opacity: 0.4, // More transparent for edge lines
      transparent: true,
    });

    const lineWidth = 0.3; // Width of lane markings in meters (smaller and more subtle)
    const lineHeightOffset = 0.1; // Height above road surface (minimal to avoid visible gap)

    this.surfaceResources.materials.add(centerlineMaterial).add(edgeLineMaterial);
    const centerlineGeometries: THREE.BufferGeometry[] = [];
    const leftEdgeGeometries: THREE.BufferGeometry[] = [];
    const rightEdgeGeometries: THREE.BufferGeometry[] = [];

    for (const road of roads) {
      // Skip dirt roads (no markings)
      if (road.type === 'dirt' || road.points.length < 2) continue;

      const edge = road.width / 2 - lineWidth / 2 - 0.1;
      const surfaceAt = (x: number, z: number) => getBridgeElevationAt(road, x, z)
        ?? (surveyed ? getElevationAt(x, z) + ROAD_HEIGHT_OFFSET : this.getRoadSurfaceElevation(x, z, road.width, getElevationAt));
      const isWaterGap = (x: number, z: number) => isWater(x, z) && getBridgeElevationAt(road, x, z) === undefined;
      for (const path of markingRuns(road, junctions)) {
        const points = surveyed ? stripPath(approach(road, path), road.width, 'road', surveyed.cellSize) : path;
        for (const [lateral, destination] of [[0, centerlineGeometries], [-edge, leftEdgeGeometries], [edge, rightEdgeGeometries]] as const) {
          const strip = this.createLineStripGeometry(points, lateral, lineWidth, surfaceAt, lineHeightOffset, isWaterGap);
          if (!strip) continue;
          if (surveyed) drapeRoad(strip, surveyed, surfaceAt, lineHeightOffset);
          destination.push(strip);
        }
      }
    }

    // Phase 4: Merge all centerline geometries into one mesh
    if (centerlineGeometries.length > 0) {
      const mergedCenterlines = mergeGeometries(centerlineGeometries, false);
      if (mergedCenterlines) {
        const mesh = new THREE.Mesh(mergedCenterlines, centerlineMaterial);
        mesh.name = 'merged-centerlines';
        mesh.renderOrder = 10; // High render order to ensure visibility over roads
        markingsGroup.add(mesh);

        // Dispose individual geometries after merging
        centerlineGeometries.forEach(g => g.dispose());
      }
    }

    // Phase 4: Merge all left edge geometries into one mesh
    if (leftEdgeGeometries.length > 0) {
      const mergedLeftEdges = mergeGeometries(leftEdgeGeometries, false);
      if (mergedLeftEdges) {
        const mesh = new THREE.Mesh(mergedLeftEdges, edgeLineMaterial);
        mesh.name = 'merged-left-edges';
        mesh.renderOrder = 10;
        markingsGroup.add(mesh);

        // Dispose individual geometries after merging
        leftEdgeGeometries.forEach(g => g.dispose());
      }
    }

    // Phase 4: Merge all right edge geometries into one mesh
    if (rightEdgeGeometries.length > 0) {
      const mergedRightEdges = mergeGeometries(rightEdgeGeometries, false);
      if (mergedRightEdges) {
        const mesh = new THREE.Mesh(mergedRightEdges, edgeLineMaterial);
        mesh.name = 'merged-right-edges';
        mesh.renderOrder = 10;
        markingsGroup.add(mesh);

        // Dispose individual geometries after merging
        rightEdgeGeometries.forEach(g => g.dispose());
      }
    }

    this.scenery.add(markingsGroup);
  }

  /**
   * Get road surface elevation at a point (matches road rendering logic)
   * Samples multiple points to get the maximum elevation, matching how roads are rendered
   */
  private getRoadSurfaceElevation(
    x: number,
    z: number,
    roadWidth: number,
    getElevationAt: (x: number, z: number) => number
  ): number {
    // Sample at center and edges (same as road rendering does)
    const centerElev = getElevationAt(x, z);
    const halfWidth = roadWidth / 2;

    // Sample at left and right edges
    const leftElev = getElevationAt(x - halfWidth, z);
    const rightElev = getElevationAt(x + halfWidth, z);

    // Use the maximum elevation (same logic as road rendering)
    const maxElev = Math.max(centerElev, leftElev, rightElev);

    return maxElev + ROAD_HEIGHT_OFFSET;
  }

  /**
   * Create a line strip geometry following road points with lateral offset
   * Breaks the strip wherever the road has no surface.
   */
  private createLineStripGeometry(
    points: { x: number; z: number }[],
    lateralOffset: number,
    lineWidth: number,
    surfaceAt: (x: number, z: number) => number,
    heightOffset: number,
    isWaterGap: (x: number, z: number) => boolean
  ): THREE.BufferGeometry | null {
    if (points.length < 2) return null;

    const vertices: number[] = [];
    const indices: number[] = [];
    const halfLineWidth = lineWidth / 2;

    let previousRow: number | undefined;

    for (let i = 0; i < points.length; i++) {
      const p = points[i]!;

      const { x: perpX, z: perpZ } = stripNormal(points, i);

      // Apply lateral offset to get the center of the line
      const centerX = p.x + perpX * lateralOffset;
      const centerZ = p.z + perpZ * lateralOffset;

      if (isWaterGap(centerX, centerZ)) {
        previousRow = undefined;
        continue;
      }
      const elevation = surfaceAt(centerX, centerZ) + heightOffset;
      const row = vertices.length / 3;

      // Create left and right vertices for the line strip
      vertices.push(
        centerX - perpX * halfLineWidth,
        elevation,
        centerZ - perpZ * halfLineWidth
      );
      vertices.push(
        centerX + perpX * halfLineWidth,
        elevation,
        centerZ + perpZ * halfLineWidth
      );

      // Create triangle indices
      if (previousRow !== undefined) {
        indices.push(previousRow, row, previousRow + 1);
        indices.push(previousRow + 1, row, row + 1);
      }
      previousRow = row;
    }

    if (vertices.length < 6 || indices.length < 3) {
      return null;
    }

    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(vertices, 3));
    geometry.setIndex(indices);
    geometry.computeVertexNormals();

    return geometry;
  }

  /**
   * Render bridges over rivers
   * Bridges connect roads across water with ramps at both ends
   */
  private renderBridges(bridges: Bridge[], map: GameMap): void {
    if (!bridges || bridges.length === 0) return;

    const bridgeGroup = new THREE.Group();
    bridgeGroup.name = 'bridges';

    const bridgeMaterial = this.roadMaterials.bridge;
    const urbanRiver = map.urban?.river;

    // Phase 4 Optimization: Collect geometries for merging
    const deckGeometries: THREE.BufferGeometry[] = [];
    const railingGeometries: THREE.BufferGeometry[] = [];
    const railingMaterial = new THREE.MeshStandardMaterial({
      color: urbanRiver ? 0xffffff : 0x7a6858,
      roughness: 0.9,
      metalness: 0.05,
      vertexColors: Boolean(urbanRiver),
    });
    this.surfaceResources.materials.add(railingMaterial);

    for (const bridge of bridges) {
      // Calculate bridge endpoints
      const halfLength = bridge.length / 2;
      const cosAngle = Math.cos(bridge.angle);
      const sinAngle = Math.sin(bridge.angle);

      // End points of the bridge
      const startX = bridge.x - cosAngle * halfLength;
      const startZ = bridge.z - sinAngle * halfLength;
      const endX = bridge.x + cosAngle * halfLength;
      const endZ = bridge.z + sinAngle * halfLength;

      // Get elevation at bridge ends (where it meets the road)
      const [startElevation, endElevation] = getBridgeDeckElevations(bridge, map);

      // Create bridge deck as a series of segments for smooth elevation transition
      const numSegments = 8;
      const halfWidth = bridge.width / 2;
      const vertices: number[] = [];
      const indices: number[] = [];

      for (let i = 0; i <= numSegments; i++) {
        const t = i / numSegments;
        const x = startX + (endX - startX) * t;
        const z = startZ + (endZ - startZ) * t;

        // Use linear interpolation for a smooth, flat deck transition
        // This prevents the "up and down" arching that caused wobbliness
        const y = startElevation + (endElevation - startElevation) * t;

        // Calculate perpendicular for width
        const perpX = -sinAngle;
        const perpZ = cosAngle;

        // Left vertex
        vertices.push(x - perpX * halfWidth, y, z - perpZ * halfWidth);
        // Right vertex
        vertices.push(x + perpX * halfWidth, y, z + perpZ * halfWidth);

        // Create triangles
        if (i > 0) {
          const baseIdx = (i - 1) * 2;
          indices.push(baseIdx, baseIdx + 2, baseIdx + 1);
          indices.push(baseIdx + 1, baseIdx + 2, baseIdx + 3);
        }
      }

      const deckGeometry = new THREE.BufferGeometry();
      deckGeometry.setAttribute('position', new THREE.Float32BufferAttribute(vertices, 3));
      deckGeometry.setIndex(indices);
      deckGeometry.computeVertexNormals();
      appendMultiRowStripUvs(deckGeometry, 2);
      deckGeometries.push(deckGeometry);

      if (urbanRiver) {
        railingGeometries.push(createUrbanBridgeRailings(bridge, [startElevation, endElevation], urbanRiver));
        continue;
      }

      // Create railing geometry following bridge curve
      const railingHeight = 0.8;
      const railingWidth = 0.25;

      for (const side of [-1, 1]) {
        const railingVertices: number[] = [];
        const railingIndices: number[] = [];

        for (let i = 0; i <= numSegments; i++) {
          const t = i / numSegments;
          const x = startX + (endX - startX) * t;
          const z = startZ + (endZ - startZ) * t;

          // Match linear deck elevation
          const y = startElevation + (endElevation - startElevation) * t;

          const perpX = -sinAngle;
          const perpZ = cosAngle;
          const offsetX = perpX * (halfWidth - railingWidth / 2) * side;
          const offsetZ = perpZ * (halfWidth - railingWidth / 2) * side;

          // Bottom of railing
          railingVertices.push(x + offsetX - perpX * railingWidth / 2, y, z + offsetZ - perpZ * railingWidth / 2);
          railingVertices.push(x + offsetX + perpX * railingWidth / 2, y, z + offsetZ + perpZ * railingWidth / 2);
          // Top of railing
          railingVertices.push(x + offsetX - perpX * railingWidth / 2, y + railingHeight, z + offsetZ - perpZ * railingWidth / 2);
          railingVertices.push(x + offsetX + perpX * railingWidth / 2, y + railingHeight, z + offsetZ + perpZ * railingWidth / 2);

          if (i > 0) {
            const baseIdx = (i - 1) * 4;
            // Bottom face
            railingIndices.push(baseIdx, baseIdx + 4, baseIdx + 1);
            railingIndices.push(baseIdx + 1, baseIdx + 4, baseIdx + 5);
            // Top face
            railingIndices.push(baseIdx + 2, baseIdx + 3, baseIdx + 6);
            railingIndices.push(baseIdx + 3, baseIdx + 7, baseIdx + 6);
            // Outer face
            railingIndices.push(baseIdx, baseIdx + 2, baseIdx + 4);
            railingIndices.push(baseIdx + 2, baseIdx + 6, baseIdx + 4);
            // Inner face
            railingIndices.push(baseIdx + 1, baseIdx + 5, baseIdx + 3);
            railingIndices.push(baseIdx + 3, baseIdx + 5, baseIdx + 7);
          }
        }

        const railingGeometry = new THREE.BufferGeometry();
        railingGeometry.setAttribute('position', new THREE.Float32BufferAttribute(railingVertices, 3));
        railingGeometry.setIndex(railingIndices);
        railingGeometry.computeVertexNormals();
        railingGeometries.push(railingGeometry);
      }
    }

    // Phase 4: Merge all deck geometries into one mesh
    if (deckGeometries.length > 0) {
      const mergedDeck = mergeGeometries(deckGeometries, false);
      if (mergedDeck) {
        const deckMesh = new THREE.Mesh(mergedDeck, bridgeMaterial);
        deckMesh.name = 'merged-bridge-decks';
        deckMesh.receiveShadow = true;
        deckMesh.castShadow = true;
        deckMesh.renderOrder = 7; // Render above roads
        this.attachTextureBinding(deckMesh, getBridgeSurfaceTextureId());
        bridgeGroup.add(deckMesh);

        // Dispose individual geometries after merging
        deckGeometries.forEach(g => g.dispose());
      }
    }

    // Phase 4: Merge all railing geometries into one mesh
    if (railingGeometries.length > 0) {
      const mergedRailings = mergeGeometries(railingGeometries, false);
      if (mergedRailings) {
        const railingMesh = new THREE.Mesh(mergedRailings, railingMaterial);
        railingMesh.name = 'merged-bridge-railings';
        railingMesh.castShadow = true;
        railingMesh.receiveShadow = Boolean(urbanRiver);
        bridgeGroup.add(railingMesh);

        // Dispose individual geometries after merging
        railingGeometries.forEach(g => g.dispose());
      }
    }

    this.mapGroup.add(bridgeGroup);
  }

  private renderBuildings(buildings: Building[], map: GameMap): void {
    const buildingGroup = new THREE.Group();
    buildingGroup.name = 'buildings';
    const getElevationAt = terrainSampler(map);
    const renderBarn = map.countryside ? createCountrysideBarnRenderer(this.surfaceResources) : undefined;
    const visuals = buildings.map(building => ({
      building,
      model: renderBarn && building.subtype === 'barn'
        ? renderBarn(building, getElevationAt)
        : this.createBuildingMesh(building, getElevationAt),
    }));
    const removeModel = addBuildingChunks(buildingGroup, visuals, this.surfaceResources);
    const removeShadow = buildings.length && map.waterBodies[0]?.sectionStep
      ? addSettlementGround(buildingGroup, map, this.surfaceResources, surfaceNoise) : undefined;
    this.removeBuildingModel = building => {
      removeModel?.(building);
      removeShadow?.(building);
    };
    this.scenery.add(buildingGroup);
  }

  private createBuildingMesh(
    building: Building,
    getElevationAt: (x: number, z: number) => number
  ): THREE.Group {
    const group = new THREE.Group();

    // Get terrain elevation at building position
    const terrainElevation = getElevationAt(building.x, building.z);
    const buildingSubtype = building.subtype;
    group.rotation.y = building.rotation ?? 0;
    group.position.set(building.x, terrainElevation, building.z);
    group.userData['building'] = building;
    const tower = ruralTower(building);
    if (tower) {
      const mesh = new THREE.Mesh(tower, this.materials.tower);
      mesh.castShadow = mesh.receiveShadow = true;
      return group.add(mesh);
    }

    // Select material based on building type/subtype
    let wallMaterial = this.materials.building;
    if (building.type === 'church' || building.subtype?.includes('church') || building.subtype?.includes('cathedral') || building.subtype?.includes('chapel')) {
      wallMaterial = this.materials.church;
    } else if (building.type === 'factory' || building.category === 'industrial') {
      wallMaterial = this.materials.factory;
    }
    const wallTextureId = getBuildingWallTextureId(building);
    const roofTextureId = getBuildingRoofTextureId(building);

    // Main building body
    const bodyGeometry = new THREE.BoxGeometry(
      building.width,
      building.height,
      building.depth
    );
    const bodyMesh = new THREE.Mesh(bodyGeometry, wallMaterial);
    bodyMesh.position.y = building.height / 2;
    bodyMesh.castShadow = true;
    bodyMesh.receiveShadow = true;
    this.attachTextureBinding(bodyMesh, wallTextureId);
    group.add(bodyMesh);

    // Style-specific geometry adjustments
    if (buildingSubtype === 'skyscraper') {
      bodyMesh.visible = false;
      const tiers = 3;
      for (let i = 0; i < tiers; i++) {
        const tierHeight = building.height * (1 - i * 0.2);
        const tierWidth = building.width * (1 - i * 0.15);
        const tierDepth = building.depth * (1 - i * 0.15);
        const tierGeo = new THREE.BoxGeometry(tierWidth, tierHeight, tierDepth);
        const tierMesh = new THREE.Mesh(tierGeo, wallMaterial);
        tierMesh.position.y = tierHeight / 2;
        tierMesh.castShadow = true;
        this.attachTextureBinding(tierMesh, wallTextureId);
        group.add(tierMesh);
      }
    } else if (buildingSubtype === 'l_building') {
      bodyMesh.visible = false;
      const wing1Geo = new THREE.BoxGeometry(building.width, building.height, building.depth * 0.4);
      const wing1 = new THREE.Mesh(wing1Geo, wallMaterial);
      wing1.position.set(0, building.height / 2, -building.depth * 0.3);
      this.attachTextureBinding(wing1, wallTextureId);
      group.add(wing1);
      const wing2Geo = new THREE.BoxGeometry(building.width * 0.4, building.height, building.depth);
      const wing2 = new THREE.Mesh(wing2Geo, wallMaterial);
      wing2.position.set(-building.width * 0.3, building.height / 2, 0);
      this.attachTextureBinding(wing2, wallTextureId);
      group.add(wing2);
    } else if (buildingSubtype === 'tenement') {
      // Add balconies
      for (let f = 1; f < (building.floors || 1); f++) {
        const balconyGeo = new THREE.BoxGeometry(building.width * 0.8, 0.5, 1);
        const balcony = new THREE.Mesh(balconyGeo, this.materials.roof);
        balcony.position.set(0, f * 3, building.depth / 2 + 0.5);
        if (roofTextureId) this.attachTextureBinding(balcony, roofTextureId);
        group.add(balcony);
      }
    } else if (buildingSubtype === 'warehouse_complex') {
      // Add skylights
      const rows = 3;
      const cols = 4;
      for (let r = 0; r < rows; r++) {
        for (let c = 0; c < cols; c++) {
          const skyGeo = new THREE.BoxGeometry(building.width * 0.1, 0.5, building.depth * 0.15);
          const sky = new THREE.Mesh(skyGeo, this.materials.roof);
          sky.position.set(
            (c / (cols - 1) - 0.5) * building.width * 0.8,
            building.height + 0.2,
            (r / (rows - 1) - 0.5) * building.depth * 0.8
          );
          if (roofTextureId) this.attachTextureBinding(sky, roofTextureId);
          group.add(sky);
        }
      }
    } else if (buildingSubtype === 'department_store') {
      // Recessed windows
      const windowGeo = new THREE.BoxGeometry(building.width * 0.9, building.height * 0.6, 1);
      const windowMat = new THREE.MeshBasicMaterial({ color: 0x222222 });
      const win = new THREE.Mesh(windowGeo, windowMat);
      win.position.set(0, building.height * 0.4, building.depth / 2 - 0.1);
      group.add(win);
    } else if (buildingSubtype === 'library') {
      // Columns
      for (let i = -2; i <= 2; i++) {
        const colGeo = new THREE.CylinderGeometry(0.5, 0.5, building.height, 8);
      const column = new THREE.Mesh(colGeo, wallMaterial);
      column.position.set(i * (building.width / 5), building.height / 2, building.depth / 2 + 2);
        this.attachTextureBinding(column, wallTextureId);
      group.add(column);
      }
      const pedimentGeo = new THREE.ConeGeometry(building.width * 0.6, 3, 4);
      pedimentGeo.rotateY(Math.PI / 4);
      const pediment = new THREE.Mesh(pedimentGeo, wallMaterial);
      pediment.position.set(0, building.height + 1.5, building.depth / 2 + 2);
      if (roofTextureId) this.attachTextureBinding(pediment, roofTextureId);
      group.add(pediment);
    } else if (buildingSubtype === 'clock_tower') {
      bodyMesh.visible = false;
      const shaftGeo = new THREE.BoxGeometry(building.width, building.height - 5, building.depth);
      const shaft = new THREE.Mesh(shaftGeo, wallMaterial);
      shaft.position.y = (building.height - 5) / 2;
      this.attachTextureBinding(shaft, wallTextureId);
      group.add(shaft);

      const headGeo = new THREE.BoxGeometry(building.width * 1.2, 5, building.depth * 1.2);
      const head = new THREE.Mesh(headGeo, wallMaterial);
      head.position.y = building.height - 2.5;
      this.attachTextureBinding(head, wallTextureId);
      group.add(head);

      const clockGeo = new THREE.CylinderGeometry(1.5, 1.5, 0.2, 16);
      const clock = new THREE.Mesh(clockGeo, new THREE.MeshBasicMaterial({ color: 0xdfb376 }));
      clock.rotation.x = Math.PI / 2;
      clock.position.set(0, building.height - 2.5, building.depth * 0.6 + 0.1);
      group.add(clock);
    } else if (buildingSubtype === 'radio_station') {
      const antennaGeo = new THREE.CylinderGeometry(0.1, 0.5, 15, 4);
      const antenna = new THREE.Mesh(antennaGeo, this.materials.factory);
      antenna.position.set(0, building.height + 7.5, 0);
      this.attachTextureBinding(antenna, wallTextureId);
      group.add(antenna);
    } else if (buildingSubtype === 'government_office') {
      const domeGeo = new THREE.SphereGeometry(building.width * 0.3, 16, 12, 0, Math.PI * 2, 0, Math.PI / 2);
      const dome = new THREE.Mesh(domeGeo, this.materials.roof);
      dome.position.y = building.height;
      if (roofTextureId) this.attachTextureBinding(dome, roofTextureId);
      group.add(dome);
    }

    // Default roof logic for standard buildings
    const needsDefaultRoof = buildingSubtype !== 'skyscraper' && buildingSubtype !== 'l_building';

    if (needsDefaultRoof) {
      if (building.type === 'church' || buildingSubtype === 'church' || buildingSubtype === 'cathedral' || buildingSubtype === 'chapel') {
        bodyMesh.scale.set(0.85, 1, 0.96);
        addAbbey(group, building, this.surfaceResources);
      } else if (building.type === 'factory' || building.category === 'industrial') {
        const numChimneys = (buildingSubtype === 'large_factory' || buildingSubtype === 'power_plant' || buildingSubtype === 'warehouse_complex') ? 2 : 1;
        for (let i = 0; i < numChimneys; i++) {
          const chimneyGeometry = new THREE.CylinderGeometry(1, 1.5, building.height * 0.5, 8);
          const chimneyMesh = new THREE.Mesh(chimneyGeometry, this.materials.factory);
          const xOffset = numChimneys > 1 ? (i === 0 ? -0.2 : 0.2) : 0.3;
          chimneyMesh.position.set(building.width * xOffset, building.height + building.height * 0.25, building.depth * 0.3);
          chimneyMesh.castShadow = true;
          this.attachTextureBinding(chimneyMesh, wallTextureId);
          group.add(chimneyMesh);
        }
      } else if (!['clock_tower', 'library', 'radio_station', 'government_office'].includes(buildingSubtype ?? '')) {
        const roofMesh = new THREE.Mesh(settlementGable(building), this.materials.gable);
        roofMesh.name = 'settlement-gable';
        roofMesh.castShadow = true;
        roofMesh.receiveShadow = true;
        if (roofTextureId) this.attachTextureBinding(roofMesh, roofTextureId);
        group.add(roofMesh);
      }
    }

    return group;
  }

  setDeploymentZonesVisible(visible: boolean): void {
    this.terrainZoneShader?.setDeploymentVisible(visible);
  }

  showRelay(map: GameMap, site?: { x:number; z:number; width:number }): void {
    if (!site || this.relayMarker) {
      if (this.relayMarker) this.relayMarker.visible = !!site;
      return;
    }
    const marker = this.relayMarker = new THREE.Group();
    const ground = terrainSampler(map);
    const label = new TacticalZoneLabel({name:'Relay',pointsPerTick:0}, 'HOLD 15s');
    label.position.set(site.x, ground(site.x, site.z)+15, site.z);
    const half = site.width / 2;
    const corners = [[-1,-1],[1,-1],[1,1],[-1,1]].map(([dx,dz]) => {
      const x = site.x+dx!*half, z = site.z+dz!*half;
      return new THREE.Vector3(x,ground(x,z)+1,z);
    });
    const outline = new THREE.LineLoop(new THREE.BufferGeometry().setFromPoints(corners),
      new THREE.LineBasicMaterial({ color:0xffcb70, depthTest:false, transparent:true }));
    outline.renderOrder = 1199;
    marker.add(label,outline);
    this.surfaceResources.materials.add(label.material);
    this.surfaceResources.materials.add(outline.material);
    if (label.material.map) this.surfaceResources.textures.add(label.material.map);
    this.mapGroup.add(marker);
    marker.updateMatrixWorld(true);
  }

  private renderCaptureZones(zones: CaptureZone[], map: GameMap): void {
    const zoneGroup = new THREE.Group();
    zoneGroup.name = 'capture-zones';
    const getElevationAt = terrainSampler(map);

    // Create zone fill renderer with shader-based output
    this.zoneFillRenderer = new ZoneFillRenderer(this.terrainZoneShader);

    for (const [slot, zone] of zones.entries()) {
      const group = new THREE.Group();
      group.name = `capture-zone-${zone.id}`;

      // Determine objective position (default to center if not specified)
      const objX = zone.objectiveX ?? zone.x;
      const objZ = zone.objectiveZ ?? zone.z;

      // Get terrain elevation at objective position
      const objElevation = getElevationAt(objX, objZ);

      // FLAG POLE (always present but small if objective is large)
      const poleGeometry = new THREE.CylinderGeometry(0.15, 0.15, 10, 8);
      const poleMaterial = new THREE.MeshStandardMaterial({ color: 0xa67b47 });
      const poleMesh = new THREE.Mesh(poleGeometry, poleMaterial);
      const poleOffsetX = zone.objectiveType ? 4 : 0;
      poleMesh.position.set(objX + poleOffsetX, objElevation + 5, objZ);
      poleMesh.castShadow = true;
      group.add(poleMesh);
      this.surfaceResources.materials.add(poleMaterial);

      // Folded swallowtail standard, visible from either side of the objective.
      const flagGeometry = new THREE.PlaneGeometry(4, 2, 3, 2);
      const cloth = flagGeometry.getAttribute('position');
      for (let i = 0; i < cloth.count; i++) cloth.setZ(i, [0, 0.38, -0.26, 0.08][i % 4]!);
      cloth.setX(7, 0.96);
      const flagMaterial = new THREE.MeshBasicMaterial({
        color: tacticalInks[zone.owner],
        side: THREE.DoubleSide,
      });
      const flagMesh = new THREE.Mesh(flagGeometry, flagMaterial);
      flagMesh.position.set(objX + poleOffsetX + 2, objElevation + 9, objZ);
      flagMesh.userData.isFlag = true;
      group.add(flagMesh);
      this.surfaceResources.materials.add(flagMaterial);

      // ZONE LABEL SPRITE - shows name and point value
      const labelSprite = new TacticalZoneLabel(zone);
      labelSprite.position.set(objX, objElevation + 20, objZ);
      group.add(labelSprite);
      this.surfaceResources.materials.add(labelSprite.material);
      if (labelSprite.material.map) this.surfaceResources.textures.add(labelSprite.material.map);

      // STRATEGIC OBJECTIVE MODEL
      if (zone.objectiveType) {
        const objectiveModel = this.createObjectiveModel(
          zone.objectiveType,
          zone.visualVariant || 0,
          objX,
          objZ,
          map
        );
        const visual = prepareObjective(objectiveModel, this.surfaceResources);
        if (map.urban) {
          // Urban plazas can be narrower than the perimeter of the supply props.
          // Scale both levels together, keeping the flag and objective centred.
          const { min, max } = new THREE.Box3().setFromObject(visual);
          visual.scale.setScalar(Math.min(
            1,
            zone.width / (2 * Math.max(-min.x, max.x)),
            zone.height / (2 * Math.max(-min.z, max.z)),
          ));
        }
        visual.position.set(objX, objElevation, objZ);
        group.add(visual);
      }

      this.captureVisuals.set(zone.id, { slot, group, label: labelSprite, flag: flagMaterial });
      zoneGroup.add(group);

      // Initialize zone in fill renderer
      this.zoneFillRenderer.initializeZone(zone.id, zone.x, zone.z, zone.width, zone.height);
      this.updateAuthoritativeCaptureZone(zone.id, zone.owner, zone.captureProgress / 100, !!zone.isContested, zone.capturingTeam);
    }

    if (zones.length && this.terrainZoneShader) {
      const areas = this.terrainZoneShader.createCaptureAreas(map);
      this.surfaceResources.materials.add(areas.material);
      zoneGroup.add(areas);
    }

    this.mapGroup.add(zoneGroup);
  }

  /**
   * Create a 3D visual model based on objective type
   */
  private createObjectiveModel(
    type: ObjectiveType,
    variant: number,
    worldX: number = 0,
    worldZ: number = 0,
    map?: GameMap
  ): THREE.Group {
    const group = new THREE.Group();
    group.name = `objective-${type}`;
    const rng = MapRenderer.createSeededRng('objective', map?.seed ?? 0, type, variant, Math.round(worldX * 10), Math.round(worldZ * 10));

    switch (type) {
      case 'radio_tower': {
        const height = 25;
        const steel = new THREE.MeshStandardMaterial({ color: 0x736760, metalness: 0.52, roughness: 0.72 });
        const tower = new THREE.Mesh(new THREE.CylinderGeometry(0.5, 2, height, 4), steel);
        tower.position.y = height / 2;
        group.add(tower);

        const braceGeometry = new THREE.BoxGeometry(0.2, height * 1.1, 0.2);
        for (let i = 0; i < 4; i++) {
          const brace = new THREE.Mesh(braceGeometry, steel);
          brace.position.y = height / 2;
          brace.rotation.y = (i * Math.PI) / 2;
          brace.rotation.z = i % 2 === 0 ? 0.05 : -0.05;
          group.add(brace);
        }

        const dish = new THREE.Mesh(
          new THREE.SphereGeometry(2, 16, 8, 0, Math.PI * 2, 0, Math.PI / 2),
          new THREE.MeshStandardMaterial({ color: 0xc9a66f }),
        );
        dish.position.y = height - 2;
        dish.rotation.x = Math.PI / 4;
        group.add(dish);
        if (variant === 0) {
          const lower = dish.clone();
          lower.position.set(1, height - 8, 1);
          lower.rotation.y = Math.PI;
          group.add(lower);
        }
        break;
      }

      case 'supply_cache':
      case 'supply_depot': {
        const isDepot = type === 'supply_depot';

        if (type === 'supply_cache') {
          // --- MUNITIONS CACHE / SMALL BASE ---
          // 1. Concrete Bollard Perimeter (20x20m ring)
          const bollardGeo = new THREE.CylinderGeometry(0.3, 0.3, 1.2, 8);
          const bollardMat = new THREE.MeshStandardMaterial({ color: 0x73665a }); // Concrete
          const perimeterSize = 10; // +/- 10m from center
          const spacing = 2; // Every 2m

          for (let x = -perimeterSize; x <= perimeterSize; x += spacing) {
            // Top/Bottom rows
            if (x !== 0) { // Skip gate at center bottom
              [-perimeterSize, perimeterSize].forEach(z => {
                if (z === perimeterSize && Math.abs(x) < 3) return; // Gate opening at z=perimeterSize
                const b = new THREE.Mesh(bollardGeo, bollardMat);
                b.position.set(x, 0.6, z);
                group.add(b);
              });
            }
          }
          for (let z = -perimeterSize + spacing; z < perimeterSize; z += spacing) {
            // Left/Right cols
            [-perimeterSize, perimeterSize].forEach(x => {
              const b = new THREE.Mesh(bollardGeo, bollardMat);
              b.position.set(x, 0.6, z);
              group.add(b);
            });
          }

          // 2. Gate (Barrier Arm)
          const armPillarGeo = new THREE.BoxGeometry(0.5, 1.5, 0.5);
          const armPillar = new THREE.Mesh(armPillarGeo, new THREE.MeshStandardMaterial({ color: 0xc79853 }));
          armPillar.position.set(-3, 0.75, perimeterSize);
          group.add(armPillar);

          const armGeo = new THREE.BoxGeometry(6, 0.2, 0.2);
          const arm = new THREE.Mesh(armGeo, new THREE.MeshStandardMaterial({ color: 0x992c21 }));
          arm.position.set(0, 1.4, perimeterSize);
          group.add(arm);

          // 3. Command Tent (Central)
          // Main tent body
          const tentGeo = new THREE.CylinderGeometry(0.1, 4, 3, 4, 1, false, Math.PI * 0.25); // Pyramid-ish
          const tentMat = new THREE.MeshStandardMaterial({ color: 0x5c5747, roughness: 0.9 }); // Dusty canvas
          const tent = new THREE.Mesh(tentGeo, tentMat);
          tent.position.y = 1.5;
          tent.rotation.y = Math.PI / 4; // Align with axes
          // Scale to make it rectangular-ish footprint if needed, or just use cone
          tent.scale.set(1.5, 1, 1);
          group.add(tent);

          // Tent entrance
          const tentDoorGeo = new THREE.BoxGeometry(1.5, 2, 2);
          const tentDoor = new THREE.Mesh(tentDoorGeo, new THREE.MeshStandardMaterial({ color: 0x211b1b })); // Darker inner
          tentDoor.position.set(0, 1, 3); // Front
          group.add(tentDoor);

          // 4. Munitions Stacks
          const crateGeo = new THREE.BoxGeometry(1, 1, 1);
          const crateMat = new THREE.MeshStandardMaterial({ color: 0x413a32 }); // Iron cases

          for (let i = 0; i < 3; i++) {
            for (let j = 0; j < 3; j++) {
              // Stack 1
              const c = new THREE.Mesh(crateGeo, crateMat);
              c.position.set(-6 + i * 1.1, 0.5, -4 + j * 1.1);
              group.add(c);

              // Random 2nd layer
              if (rng.next() > 0.3) {
                const c2 = c.clone();
                c2.position.y += 1;
                group.add(c2);
              }
            }
          }

          // Stack 2 (Fuel drums?)
          const drumGeo = new THREE.CylinderGeometry(0.4, 0.4, 1.2, 8);
          const drumMat = new THREE.MeshStandardMaterial({ color: 0x7b3125 }); // Red
          for (let k = 0; k < 5; k++) {
            const d = new THREE.Mesh(drumGeo, drumMat);
            d.position.set(5 + (rng.next() - 0.5) * 2, 0.6, -3 + (rng.next() - 0.5) * 2);
            group.add(d);
          }

        } else {
          // Supply depot crate stacks
          const crateGeo = new THREE.BoxGeometry(2, 2, 2);
          const wood = new THREE.MeshStandardMaterial({ color: 0x84583c, roughness: 0.8 });
          const painted = new THREE.MeshStandardMaterial({ color: 0x5c5747, roughness: 0.8 });
          for (let i = 0; i < 15; i++) {
            const crate = new THREE.Mesh(crateGeo, i < 4 ? wood : painted);
            crate.position.set(
              (i % 5 - 2) * 2.5 + (rng.next() - 0.5) * 2,
              1,
              Math.floor(i / 5) * 2.5 + (rng.next() - 0.5) * 2
            );
            crate.rotation.y = rng.next() * Math.PI;
            group.add(crate);

            if (i % 4 === 0) {
              const topCrate = crate.clone();
              topCrate.position.y += 2;
              group.add(topCrate);
            }
          }
        }
        // Barrels
        const barrelCount = isDepot ? 8 : 4;
        const barrelGeo = new THREE.CylinderGeometry(0.8, 0.8, 2, 8);
        const barrelMat = new THREE.MeshStandardMaterial({ color: 0x534a45, metalness: 0.5 });
        for (let i = 0; i < barrelCount; i++) {
          const barrel = new THREE.Mesh(barrelGeo, barrelMat);
          barrel.position.set(
            (rng.next() - 0.5) * 15,
            1,
            (rng.next() - 0.5) * 15
          );
          group.add(barrel);
        }

        if (isDepot) {
          // Add a simple shelter/tent
          const tentGeo = new THREE.BoxGeometry(8, 4, 12);
          const tentMat = new THREE.MeshStandardMaterial({ color: 0x5c5747 });
          const tent = new THREE.Mesh(tentGeo, tentMat);
          tent.position.set(5, 2, -5);
          group.add(tent);

          const tentRoofGeo = new THREE.ConeGeometry(6, 4, 4);
          const tentRoof = new THREE.Mesh(tentRoofGeo, tentMat);
          tentRoof.position.set(5, 5, -5);
          tentRoof.rotation.y = Math.PI / 4;
          group.add(tentRoof);
        }
        break;
      }

      case 'city_district': {
        // Dense block of tall buildings
        const buildMat = new THREE.MeshStandardMaterial({ color: 0x594b46 });
        const windowMat = new THREE.MeshBasicMaterial({ color: 0xe0904c });

        // Phase 4 Optimization: Collect geometries for merging
        const buildingGeometries: THREE.BufferGeometry[] = [];
        const windowGeometries: THREE.BufferGeometry[] = [];

        for (let i = 0; i < 3; i++) {
          for (let j = 0; j < 3; j++) {
            // Varied heights
            const h = 5 + rng.next() * 10;
            const w = 3 + rng.next();
            const d = 3 + rng.next();

            // Building body geometry (transformed to world position)
            const bGeo = new THREE.BoxGeometry(w, h, d);
            bGeo.translate((i - 1) * 5, h / 2, (j - 1) * 5);
            buildingGeometries.push(bGeo);

            // Window strip geometry (only if visible - randomly lit)
            if (rng.next() > 0.5) {
              const winGeo = new THREE.BoxGeometry(w + 0.1, h * 0.095, d + 0.1);
              winGeo.translate((i - 1) * 5, h * 0.6, (j - 1) * 5);
              windowGeometries.push(winGeo);
            }
          }
        }

        // Phase 4: Merge all building body geometries into one mesh
        if (buildingGeometries.length > 0) {
          const mergedBuildings = mergeGeometries(buildingGeometries, false);
          if (mergedBuildings) {
            const buildingMesh = new THREE.Mesh(mergedBuildings, buildMat);
            buildingMesh.name = 'merged-city-buildings';
            buildingMesh.castShadow = true;
            group.add(buildingMesh);
            buildingGeometries.forEach(g => g.dispose());
          }
        }

        // Phase 4: Merge all window geometries into one mesh
        if (windowGeometries.length > 0) {
          const mergedWindows = mergeGeometries(windowGeometries, false);
          if (mergedWindows) {
            const windowMesh = new THREE.Mesh(mergedWindows, windowMat);
            windowMesh.name = 'merged-city-windows';
            group.add(windowMesh);
            windowGeometries.forEach(g => g.dispose());
          }
        }
        // Small park in center? No, just buildings for now
        break;
      }

      default:
        // Generic "Objective" Marker for others
        const genericHeight = 8;
        const baseGeo4 = new THREE.BoxGeometry(4, genericHeight, 4);
        const baseMat4 = new THREE.MeshStandardMaterial({ color: 0x8c725d });
        const base4 = new THREE.Mesh(baseGeo4, baseMat4);
        base4.position.y = genericHeight / 2;
        group.add(base4);
        break;
    }

    return group;
  }

  // Update capture zone visuals based on ownership
  updateAuthoritativeCaptureZone(
    zoneId: string, owner: CaptureZone['owner'], progress: number, isContested: boolean,
    capturingTeam?: CaptureZone['capturingTeam'],
  ): void {
    this.zoneFillRenderer?.applyAuthoritativeCapture(zoneId, owner === 'neutral' ? null : owner, progress, capturingTeam);
    const visual = this.captureVisuals.get(zoneId);
    if (!visual || (visual.owner === owner && visual.contested === isContested)) return;
    visual.owner = owner;
    visual.contested = isContested;
    visual.flag.color.set(tacticalInks[owner]);
    visual.label.setOwner(owner, isContested);
    this.terrainZoneShader?.updateCaptureBorder(visual.slot, visual.flag.color, isContested);
  }

  getZoneFillState(zoneId: string) {
    return this.zoneFillRenderer?.getZoneFillState(zoneId) ?? null;
  }

  getMapGroup(): THREE.Group {
    return this.mapGroup;
  }

  getTerrainZoneShader(): TerrainZoneShader | null {
    return this.terrainZoneShader;
  }

  /**
   * Update animations (border pulsing, etc.)
   */
  update(dt: number): void {
    this.animationTime += dt;

    this.materials.water.uniforms['time']!.value = this.animationTime;
    this.terrainZoneShader?.setTime(this.animationTime);
  }

  dispose(): void {
    for (const texture of this.loadedTextures.values()) {
      texture.dispose();
    }
    this.loadedTextures.clear();

    // Dispose all materials
    Object.values(this.materials).forEach(mat => mat.dispose());
    Object.values(this.roadMaterials).forEach(mat => mat.dispose());
    this.clear();
  }
}
