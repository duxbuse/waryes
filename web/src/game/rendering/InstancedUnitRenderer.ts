import * as THREE from 'three';
import { tacticalInks } from './tacticalPalette';
import type { Unit } from '../units/Unit';
import type { Game } from '../../core/Game';
import { LAYERS } from '../utils/LayerConstants';
import { getUnitModelGeometry } from '../units/unitModelGeometry';
import { resolveUnitModelProfile, type UnitModelProfile } from '../units/unitModelProfiles';
import { Gait } from './Gait';
import { FiringPose } from './FiringPose';
import { MuzzleFlashes } from '../effects/MuzzleFlashes';
import { VehicleDust } from '../effects/VehicleDust';
import { TEXTURE_MANIFEST_FIXTURE, type TextureManifest, type TextureTier } from '../textures/textureManifest';
import { resolveUnitTextureBinding } from '../textures/unitTextureBindings';
import { loadTextureForBinding } from '../textures/mapTextureResolver';

interface InstanceGroup {
  mesh: THREE.InstancedMesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>;
  units: Set<string>;
  modelRadius: number;
  profile: UnitModelProfile;
  model: ReturnType<typeof getUnitModelGeometry>;
  gait: Gait | null;
  firing: FiringPose | null;
}

interface Motion {
  x: number; z: number; frame: number; speed: number; weight: number; phase: number; dust: number;
}

const TEAM_COLORS = {
  player: new THREE.Color(tacticalInks.player),
  ally: new THREE.Color(tacticalInks.ally),
  enemy: new THREE.Color(tacticalInks.enemy),
};

function getTeamColor(unit: Unit): THREE.Color {
  if (unit.team === 'enemy') return TEAM_COLORS.enemy;
  return unit.ownerId === 'player' ? TEAM_COLORS.player : TEAM_COLORS.ally;
}

function applyUnitPaint(material: THREE.MeshLambertMaterial): void {
  material.onBeforeCompile = shader => {
    // Vertex paint defines where team markings and surface texture can appear.
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', '#include <common>\nattribute vec2 unitPaint;\nvarying vec4 vLivery;')
      .replace('#include <color_vertex>', `
        vColor.xyz = color.xyz;
        #ifdef USE_INSTANCING_COLOR
          vColor.xyz = mix(vColor.xyz, instanceColor, unitPaint.x);
        #endif
        vLivery = vec4(uv, unitPaint);
      `);
    shader.fragmentShader = shader.fragmentShader
      .replace('#include <common>', '#include <common>\nvarying vec4 vLivery;')
      .replace('#include <map_fragment>', `
        #ifdef USE_MAP
          float patina = dot(texture2D(map, vMapUv).rgb, vec3(0.25, 0.65, 0.1));
          diffuseColor.rgb *= mix(1.0, 0.53 + 1.6 * patina, max(0.0, vLivery.w));
        #endif
      `)
      .replace('#include <color_fragment>', `
        // Let small standards resolve to solid team ink, even under the low sun.
        vec3 unitInk = vColor.rgb;
        vec2 p = abs(2.0 * vLivery.xy - 1.0);
        vec2 pixel = fwidth(vLivery.xy);
        if (vLivery.z > 0.5) {
          float detail = 1.0 - smoothstep(0.055, 0.22, max(pixel.x, pixel.y));
          float frame = max(p.x, p.y);
          float seal = min(p.x * 2.7 + p.y, max(p.x, p.y * 5.0 + p.x * 0.5));
          vec3 enamel = vColor.rgb;
          if (frame > 0.76) enamel = frame > 0.90 ? vec3(0.13, 0.09, 0.06) : vec3(0.85, 0.54, 0.21);
          if (seal < 0.63) enamel = seal < 0.26 ? vec3(1.0, 0.83, 0.55) : vec3(0.05, 0.035, 0.025);
          unitInk = mix(vColor.rgb, enamel, detail);
          totalEmissiveRadiance += unitInk * 0.24;
        }
        diffuseColor.rgb *= unitInk;
        totalEmissiveRadiance += max(0.0, -vLivery.w) * unitInk * 0.72;
      `);
  };
}

/** Renders one batch per visual model, with team colors assigned per instance. */
export class InstancedUnitRenderer {
  private readonly textureLoader = new THREE.TextureLoader();
  private readonly textureCache = new Map<string, THREE.Texture>();
  private readonly travel = new WeakMap<Unit, Motion>();
  private frame = 0;
  private dust?: VehicleDust;
  private flashes?: MuzzleFlashes;
  private readonly groups = new Map<string, InstanceGroup>();
  private readonly unitToGroupKey = new Map<string, string>();
  private readonly matrix = new THREE.Matrix4();
  private readonly groupPositions = new THREE.Box3();

  constructor(
    private readonly game: Game,
    private readonly scene: THREE.Scene,
    private readonly textureManifest: TextureManifest = TEXTURE_MANIFEST_FIXTURE,
    private textureTier: TextureTier = 'low',
  ) {}

  initialize(): void {
    console.log('[InstancedUnitRenderer] Initialized');
  }

  setTextureTier(tier: TextureTier): void {
    if (this.textureTier === tier) return;

    this.textureTier = tier;
    this.disposeTextures();
    for (const { mesh: { material }, profile } of this.groups.values()) {
      material.map = this.loadCategoryTexture(profile.textureCategory);
      material.needsUpdate = true;
    }
  }

  registerUnit(unit: Unit): void {
    const profile = resolveUnitModelProfile(unit);
    const key = `${profile.faction}:${profile.shape}:${profile.textureCategory}:${unit.modelLimit ?? 'full'}`;
    let group = this.groups.get(key);
    if (!group) {
      group = this.createGroup(profile, getUnitModelGeometry(profile, unit.modelLimit), 16);
      this.groups.set(key, group);
    }
    group.units.add(unit.id);
    this.unitToGroupKey.set(unit.id, key);
  }

  unregisterUnit(unit: Unit): void {
    const key = this.unitToGroupKey.get(unit.id);
    if (key === undefined) return;

    this.unitToGroupKey.delete(unit.id);
    const group = this.groups.get(key)!;
    group.units.delete(unit.id);
    if (group.units.size === 0) {
      this.removeGroup(group);
      this.groups.delete(key);
    }
  }

  update(dt = 0): void {
    this.frame++;
    this.flashes?.begin();
    const visible = !this.game.cameraController?.isTacticalView;
    for (let [key, group] of this.groups) {
      group.mesh.visible = visible;
      if (!visible) {
        group.mesh.count = 0;
        continue;
      }

      const previousMesh = group.mesh;
      if (group.units.size > previousMesh.instanceMatrix.count) {
        const capacity = Math.max(group.units.size, previousMesh.instanceMatrix.count * 2);
        this.removeGroup(group);
        group = this.createGroup(group.profile, group.model, capacity, group.units);
        this.groups.set(key, group);
      }

      const mesh = group.mesh;
      let index = 0;
      let maxScale = 0;
      this.groupPositions.makeEmpty();
      for (const id of group.units) {
        const unit = this.game.unitManager.getUnitById(id);
        if (!unit || unit.health <= 0 || !unit.mesh.visible || !this.game.fogOfWarManager.isUnitVisible(unit)) continue;

        const { position, quaternion, scale } = unit.mesh;
        this.animate(group, unit, index, dt);
        if (group.firing) {
          if (unit.firing?.slots.some(slot => slot.flash)) this.flashes ??= new MuzzleFlashes(this.scene);
          group.firing.pose(index, unit, group.gait, this.flashes, this.game.camera);
        }
        this.matrix.compose(position, quaternion, scale);
        mesh.setMatrixAt(index, this.matrix);
        mesh.setColorAt(index, getTeamColor(unit));
        this.groupPositions.expandByPoint(position);
        maxScale = Math.max(maxScale, Math.abs(scale.x), Math.abs(scale.y), Math.abs(scale.z));
        index++;
      }
      mesh.count = index;
      if (index > 0) {
        group.gait?.commit();
        group.firing?.commit();
        mesh.instanceMatrix.needsUpdate = true;
        mesh.instanceColor!.needsUpdate = true;
        const bounds = this.groupPositions.getBoundingSphere(mesh.boundingSphere!);
        bounds.radius += group.modelRadius * maxScale;
      }
    }
    this.dust?.update(dt, visible);
    this.flashes?.commit();
  }

  private animate(group: InstanceGroup, unit: Unit, index: number, dt: number): void {
    const { profile, gait } = group;
    if (profile.textureCategory === 'AIR' || profile.textureCategory === 'HEL') return;
    const { x, z } = unit.mesh.position;
    let state = this.travel.get(unit);
    if (!state) {
      let seed = 0;
      for (const char of unit.id) seed = (seed * 31 + char.charCodeAt(0)) % 997;
      state = { x, z, frame: -1, speed: 0, weight: 0, phase: (seed * 0.618) % 1, dust: 0 };
      this.travel.set(unit, state);
    }
    const dx = x - state.x, dz = z - state.z;
    const distance = Math.hypot(dx, dz);
    // Ignore placement jumps and the first pose after fog, boarding or tactical view.
    const reset = !dt || state.frame !== this.frame - 1 || distance > Math.max(1, 180 * dt);
    state.x = x;
    state.z = z;
    state.frame = this.frame;
    if (reset || (distance === 0 && state.weight === 0)) {
      state.speed = state.weight = state.dust = 0;
      gait?.pose(index, state.phase, 0, 0);
      return;
    }
    const yaw = unit.mesh.rotation.y;
    const direction = dx * Math.sin(yaw) + dz * Math.cos(yaw) < 0 ? -1 : 1;
    if (gait) {
      // Large boards accelerate travel. Cap cadence so even the fastest elites take readable steps.
      const mapSize = this.game.currentMap?.size;
      const speed = distance / dt / (mapSize && mapSize !== 'small' ? 3.6 : 1);
      state.speed = THREE.MathUtils.damp(state.speed, Math.min(6, speed), 10, dt);
      state.weight = THREE.MathUtils.clamp(state.weight + (speed > 0.08 ? 7 : -5) * dt, 0, 1);
      const run = THREE.MathUtils.smoothstep(state.speed, 1.8, 4);
      const cadence = Math.min(profile.textureCategory === 'INF' ? 2.1 : 1.45, speed / gait.stride(run));
      state.phase = (state.phase + direction * cadence * dt + 1) % 1;
      gait.pose(index, state.phase, state.weight, run);
    } else if (distance > 0.08 * dt) {
      state.dust += Math.min(distance, dt * 12);
      if (state.dust < 0.65) return;
      state.dust %= 0.65;
      const terrain = this.game.getTerrainAt(x, z)?.type;
      if (terrain === 'river' || terrain === 'water') return;
      this.dust ??= new VehicleDust(this.scene, this.game.camera);
      this.dust.emit(group.model, unit.mesh, direction, distance / dt, terrain, this.game.currentMap?.biome);
    }
  }

  private createGroup(profile: UnitModelProfile, model: InstanceGroup['model'], capacity: number, units = new Set<string>()): InstanceGroup {
    const { body, legs } = model;
    const mesh = new THREE.InstancedMesh(body, this.getMaterial(profile.textureCategory), capacity);
    const gait = legs.length ? new Gait(legs, capacity, profile.shape.startsWith('walker-')) : null;
    const firing = model.mounts.length ? new FiringPose(model.mounts, capacity) : null;
    if (gait || firing) {
      mesh.customDepthMaterial = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking });
      for (const material of [mesh.material, mesh.customDepthMaterial]) {
        gait?.bind(material);
        firing?.bind(material);
      }
    }
    mesh.layers.set(LAYERS.RENDER_ONLY);
    mesh.castShadow = mesh.receiveShadow = true;
    mesh.renderOrder = 999;
    mesh.count = 0;
    mesh.boundingSphere = new THREE.Sphere();
    mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    mesh.setColorAt(0, TEAM_COLORS.player);
    mesh.instanceColor!.setUsage(THREE.DynamicDrawUsage);
    this.scene.add(mesh);
    const sphere = body.boundingSphere!;
    const modelRadius = sphere.radius + sphere.center.length() + (gait || firing ? 1 : 0);
    return { mesh, model, units, profile, modelRadius, gait, firing };
  }

  private removeGroup({ mesh, gait, firing }: InstanceGroup): void {
    this.scene.remove(mesh);
    mesh.material.dispose();
    mesh.customDepthMaterial?.dispose();
    gait?.dispose();
    firing?.texture.dispose();
    mesh.dispose();
  }

  private getMaterial(category: string): THREE.MeshLambertMaterial {
    const material = new THREE.MeshLambertMaterial({
      map: this.loadCategoryTexture(category),
      vertexColors: true,
      emissive: 0x161315,
      emissiveIntensity: 0.45,
    });
    applyUnitPaint(material);
    return material;
  }

  private loadCategoryTexture(category: string): THREE.Texture | null {
    const binding = resolveUnitTextureBinding(this.textureManifest, { category }, this.textureTier);
    const texture = loadTextureForBinding(binding, this.textureLoader, this.textureCache);
    if (!texture) return null;

    texture.wrapS = THREE.RepeatWrapping;
    texture.wrapT = THREE.RepeatWrapping;
    texture.anisotropy = 4;
    return texture;
  }

  dispose(): void {
    for (const group of this.groups.values()) this.removeGroup(group);
    this.groups.clear();
    this.unitToGroupKey.clear();
    this.dust?.dispose();
    delete this.dust;
    this.flashes?.dispose();
    delete this.flashes;
    this.disposeTextures();
  }

  private disposeTextures(): void {
    for (const texture of this.textureCache.values()) texture.dispose();
    this.textureCache.clear();
  }

  getStats() {
    let totalUnits = 0;
    for (const group of this.groups.values()) totalUnits += group.units.size;
    return { groupCount: this.groups.size, totalUnits, drawCallsSaved: totalUnits - this.groups.size };
  }
}
