import * as THREE from 'three';
import type { Game } from '../../core/Game';
import type { Building } from '../../data/types';
import { getUnitById, getWeaponById } from '../../data/factions';
import type { AuthoritativeUnitState } from '@shared/multiplayer/AuthoritativeState';
import { survivingModels } from '@shared/simulation/CombatMath';
import { gameRNG } from '@shared/utils/DeterministicRNG';
import type { SpawnConfig } from '../managers/UnitManager';
import { UnitUI } from '../ui/UnitUI';
import type { FireAnimation } from './FireAnimation';
import { getUnitMaterial } from './SharedMaterials';
import { getUnitModelGeometry } from './unitModelGeometry';
import { resolveUnitModelProfile } from './unitModelProfiles';
import { LAYERS } from '../utils/LayerConstants';

/** A deployment or a visible snapshot, without a second simulation on the render thread. */
export class Unit {
  readonly id: string;
  readonly name: string;
  readonly unitType: string;
  readonly team: 'player' | 'enemy';
  readonly ownerId: string;
  readonly position: THREE.Vector3;
  readonly data;
  readonly maxHealth: number;
  readonly mesh: THREE.Group;
  health: number;
  morale = 100;
  veterancy = 0;
  readonly cardIndex: number | undefined;
  isRouting = false;
  returnFireOnly = false;
  passengerCount = 0;
  passengerTypes: readonly string[] | undefined;
  returning = false;
  resupplying = false;
  firing?: FireAnimation;
  garrisonedBuilding: Building | null = null;
  readonly isMounted = false; // Mounted passengers are omitted from visibleUnits.
  private readonly unitUI: UnitUI;
  private readonly bodyMesh: THREE.Mesh;
  private readonly selectionRing: THREE.Mesh<THREE.RingGeometry>;
  private readonly selectionRingMaterial: THREE.MeshStandardMaterial;
  private selectionRingTime = gameRNG.next() * Math.PI * 2;

  constructor(config: SpawnConfig & { id: string; name: string }, game: Game) {
    this.id = config.id;
    this.veterancy = config.veterancy ?? 0;
    this.cardIndex = config.cardIndex;
    this.name = config.name;
    this.unitType = config.transportId ?? config.unitType;
    if (config.transportId) {
      this.passengerTypes = [config.unitType];
      this.passengerCount = 1;
    }
    this.team = config.team;
    this.ownerId = config.ownerId ?? config.team;
    this.position = config.position.clone();
    this.data = getUnitById(this.unitType) ?? null;
    this.health = this.maxHealth = this.data?.health ?? (config.unitType === 'tank' ? 100 : 50);

    // Create 3D mesh group
    this.mesh = new THREE.Group();
    this.mesh.position.copy(config.position);
    this.mesh.userData['unitId'] = this.id;
    const { body, selection } = getUnitModelGeometry(resolveUnitModelProfile(this));
    const material = getUnitMaterial(this.team, this.ownerId);
    this.bodyMesh = new THREE.Mesh(selection, material);
    this.bodyMesh.layers.set(LAYERS.RAYCAST_ONLY);
    this.mesh.add(this.bodyMesh);

    // Selection ring
    const ringGeometry = new THREE.RingGeometry(1.5, 1.8, 32);
    this.selectionRingMaterial = new THREE.MeshStandardMaterial({
      color: 0xb59866,
      emissive: material.color,
      emissiveIntensity: 0.5,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.8,
    });
    this.selectionRing = new THREE.Mesh(ringGeometry, this.selectionRingMaterial);
    this.selectionRing.rotation.x = -Math.PI / 2;
    this.fitRing(body);
    this.selectionRing.visible = false;
    this.mesh.add(this.selectionRing);
    this.unitUI = new UnitUI(this, game);
  }

  private fitRing(body: THREE.BufferGeometry): void {
    const ringRadius = this.selectionRing.geometry.parameters.outerRadius;
    const { min, max } = body.boundingBox!;
    this.selectionRing.position.set((max.x + min.x) / 2, 0.05, (max.z + min.z) / 2);
    this.selectionRing.scale.set(
      Math.max(1, ((max.x - min.x) / 2 + 0.4) / ringRadius),
      Math.max(1, ((max.z - min.z) / 2 + 0.4) / ringRadius),
      1,
    );
  }

  get category() { return this.data?.category ?? 'UNK'; }
  get unitDataId() { return this.data?.id ?? this.unitType; }
  get modelCount() { return this.data?.modelCount ?? 1; }
  get survivors() { return survivingModels(this.health, this.maxHealth, this.modelCount); }
  get modelLimit() {
    const alive = this.survivors;
    return alive < this.modelCount ? alive : undefined;
  }
  get cost() { return this.data?.cost ?? 100; }
  get transportCapacity() { return this.data?.transportCapacity ?? 0; }
  get isSelected() { return this.selectionRing.visible; }
  get isGarrisoned() { return this.garrisonedBuilding !== null; }
  getWeapons() { return this.data?.weapons ?? []; }

  canAttackBuildings(): boolean {
    return this.getWeapons().some(slot => {
      const weapon = getWeaponById(slot.weaponId);
      return weapon?.canTargetGround && weapon.damage > 0;
    });
  }

  setGarrisonedIn(building: Building | null) { this.garrisonedBuilding = building; }
  setSelected(selected: boolean) { this.selectionRing.visible = selected; }
  setReturnFireOnly(value: boolean) { this.returnFireOnly = value; }

  /** Returns true only when the formation needs a different render batch. */
  applyAuthoritativeState(state: AuthoritativeUnitState, interpolate = false): boolean {
    const previous = this.survivors;
    this.position.set(state.x, state.y, state.z);
    this.health = state.health;
    this.morale = state.morale;
    this.veterancy = state.veterancy ?? 0;
    this.isRouting = state.isRouting ?? false;
    this.returnFireOnly = state.returnFireOnly ?? false;
    this.passengerCount = state.passengerCount ?? 0;
    this.passengerTypes = state.passengerTypes;
    this.returning = !!state.returning;
    this.resupplying = !!state.resupplying;
    if (!interpolate) {
      this.mesh.position.copy(this.position);
      this.mesh.rotation.y = state.rotationY;
    }
    if (previous === this.survivors || this.health <= 0) return false;
    const { body, selection } = getUnitModelGeometry(resolveUnitModelProfile(this), this.modelLimit);
    this.bodyMesh.geometry = selection;
    this.fitRing(body);
    return true;
  }

  update(dt: number): void {
    // Animate selection ring glow
    if (this.selectionRing.visible) {
      this.selectionRingTime += dt * 2.5;
      const pulseIntensity = 0.3 + 0.7 * (Math.sin(this.selectionRingTime) * 0.5 + 0.5);
      this.selectionRingMaterial.emissiveIntensity = pulseIntensity;
      this.selectionRingMaterial.opacity = 0.6 + 0.3 * (Math.sin(this.selectionRingTime) * 0.5 + 0.5);
    }

    this.unitUI.update();
  }

  dispose(): void {
    this.unitUI.destroy();
    this.selectionRing.geometry.dispose();
    this.selectionRingMaterial.dispose();
  }
}
