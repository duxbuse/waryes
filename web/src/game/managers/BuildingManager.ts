import type { Game } from '../../core/Game';
import type { Building } from '../../data/types';
import type { Unit } from '../units/Unit';
import * as THREE from 'three';
import { BuildingIndex } from '@shared/simulation/SimBuildingManager';
import { removeGroundBuilding } from '@shared/simulation/GroundNavigation';

interface GarrisonedBuildingVisuals {
  building: Building;
  mesh: THREE.Mesh;
  originalMaterial: THREE.Material | THREE.Material[];
  garrisonedMaterial: THREE.MeshBasicMaterial;
  occupancyIndicator: THREE.Mesh | null;
  occupancyCanvas: HTMLCanvasElement | null;
  occupancyTexture: THREE.CanvasTexture | null;
}

export class BuildingManager {
  private readonly game: Game;
  readonly sim = new BuildingIndex<Unit>();
  private readonly buildingVisuals: Map<Building, GarrisonedBuildingVisuals> = new Map();

  constructor(game: Game) {
    this.game = game;
  }

  /** Initialize building manager with map buildings */
  initialize(buildings: Building[]): void {
    this.sim.initialize(buildings);
  }

  private getOccupancyVisuals(building: Building): GarrisonedBuildingVisuals | undefined {
    const existing = this.buildingVisuals.get(building);
    if (existing) return existing;
    const mesh = this.findBuildingMesh(building);
    if (!mesh) return undefined;
    const visuals: GarrisonedBuildingVisuals = {
      building,
      mesh,
      originalMaterial: mesh.material,
      garrisonedMaterial: new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.6 }),
      occupancyIndicator: null,
      occupancyCanvas: null,
      occupancyTexture: null,
    };
    this.createOccupancyIndicator(visuals);
    this.buildingVisuals.set(building, visuals);
    return visuals;
  }

  private findBuildingMesh(building: Building): THREE.Mesh | null {
    let foundMesh: THREE.Mesh | null = null;

    this.game.scene.traverse((obj) => {
      if (obj.userData['building'] === building && obj instanceof THREE.Group) {
        for (const child of obj.children) {
          if (child instanceof THREE.Mesh) {
            foundMesh = child;
            break;
          }
        }
      }
    });

    return foundMesh;
  }

  private createOccupancyIndicator(visuals: GarrisonedBuildingVisuals): void {
    const canvas = document.createElement('canvas');
    canvas.width = 256;
    canvas.height = 128;
    visuals.occupancyCanvas = canvas;

    const texture = new THREE.CanvasTexture(canvas);
    texture.needsUpdate = true;
    visuals.occupancyTexture = texture;

    const material = new THREE.MeshBasicMaterial({
      map: texture,
      transparent: true,
      opacity: 0.9,
      side: THREE.DoubleSide,
      depthTest: false,
    });

    const size = 2.0;
    const geometry = new THREE.PlaneGeometry(size * 2, size);
    const indicator = new THREE.Mesh(geometry, material);

    const building = visuals.building;
    indicator.position.set(building.x, this.game.getElevationAt(building.x, building.z) + building.height + 5, building.z);
    indicator.renderOrder = 1005;
    indicator.visible = false;

    visuals.occupancyIndicator = indicator;
    this.game.scene.add(indicator);
  }

  private updateOccupancyText(visuals: GarrisonedBuildingVisuals): void {
    if (!visuals.occupancyCanvas || !visuals.occupancyTexture) return;

    const context = visuals.occupancyCanvas.getContext('2d');
    if (!context) return;

    const occupants = this.sim.getOccupants(visuals.building);
    const currentCount = occupants.length;
    const maxCapacity = visuals.building.garrisonCapacity;

    context.clearRect(0, 0, visuals.occupancyCanvas.width, visuals.occupancyCanvas.height);

    context.fillStyle = 'rgba(0, 0, 0, 0.7)';
    context.fillRect(10, 10, 236, 108);

    let borderColor = '#00aaff';
    let hasPlayer = false;
    let hasEnemy = false;
    for (const unit of occupants) {
      if (unit.team === 'player') hasPlayer = true;
      if (unit.team === 'enemy') hasEnemy = true;
    }

    if (hasPlayer && hasEnemy) {
      borderColor = '#ff8800';
    } else if (hasPlayer) {
      borderColor = '#0088ff';
    } else if (hasEnemy) {
      borderColor = '#ff0000';
    }

    context.strokeStyle = borderColor;
    context.lineWidth = 3;
    context.strokeRect(10, 10, 236, 108);

    context.fillStyle = '#ffffff';
    context.font = 'bold 48px Arial';
    context.textAlign = 'center';
    context.textBaseline = 'middle';
    context.fillText(`${currentCount}/${maxCapacity}`, 128, 64);

    visuals.occupancyTexture.needsUpdate = true;
  }

  private updateBuildingVisuals(visuals: GarrisonedBuildingVisuals): void {
    const occupants = this.sim.getOccupants(visuals.building);

    if (occupants.length === 0) {
      this.removeBuildingVisuals(visuals);
      return;
    }

    let hasPlayer = false;
    let hasEnemy = false;

    for (const unit of occupants) {
      if (unit.team === 'player') hasPlayer = true;
      if (unit.team === 'enemy') hasEnemy = true;
    }

    let color: THREE.Color;
    if (hasPlayer && hasEnemy) {
      color = new THREE.Color(0xff8800);
    } else if (hasPlayer) {
      color = new THREE.Color(0x0088ff);
    } else {
      color = new THREE.Color(0xff0000);
    }

    visuals.garrisonedMaterial.color.copy(color);
    visuals.mesh.material = visuals.garrisonedMaterial;

    if (visuals.occupancyIndicator) {
      this.updateOccupancyText(visuals);
      visuals.occupancyIndicator.visible = true;
    }
  }

  updateAuthoritativeGarrison(unit: Unit, buildingId?: string): void {
    const building = buildingId === undefined ? null : this.sim.getBuildingById(buildingId) ?? null;
    if (unit.garrisonedBuilding === building) return;
    this.removeOccupant(unit);
    if (!building || !this.sim.tryGarrison(unit, building)) return;
    unit.mesh.visible = false;
    const visuals = this.getOccupancyVisuals(building);
    if (visuals) this.updateBuildingVisuals(visuals);
  }

  removeOccupant(unit: Unit): void {
    const building = unit.garrisonedBuilding;
    if (!building || !this.sim.removeOccupant(unit, building)) return;
    unit.mesh.visible = true;
    const visuals = this.buildingVisuals.get(building);
    if (visuals) this.updateBuildingVisuals(visuals);
  }

  applyDestroyedBuildings(ids: readonly string[]): void {
    for (const id of ids) {
      const building = this.sim.getBuildingById(id);
      if (!building || building.destroyed) continue;
      const occupants = this.sim.getOccupants(building);
      if (this.sim.destroyBuilding(building)) this.showDestruction(building, occupants);
    }
  }

  private showDestruction(building: Building, occupants: readonly Unit[]): void {
    const map = this.game.currentMap;
    if (map) removeGroundBuilding(map, building);
    const visuals = this.buildingVisuals.get(building);
    if (visuals) this.removeBuildingVisuals(visuals);
    for (const unit of occupants) unit.mesh.visible = true;
    this.game.mapRenderer?.showDestroyedBuilding(building);
  }

  private removeBuildingVisuals(visuals: GarrisonedBuildingVisuals): void {
    visuals.mesh.material = visuals.originalMaterial;
    visuals.garrisonedMaterial.dispose();
    const indicator = visuals.occupancyIndicator;
    if (indicator) {
      this.game.scene.remove(indicator);
      indicator.geometry.dispose();
      (indicator.material as THREE.Material).dispose();
    }
    visuals.occupancyTexture?.dispose();
    this.buildingVisuals.delete(visuals.building);
  }

  hasCapacity(building: Building): boolean {
    return this.sim.hasCapacity(building);
  }

  getOccupants(building: Building): Unit[] {
    return this.sim.getOccupants(building);
  }

  getBuildingAt(position: THREE.Vector3): Building | null {
    return this.sim.getBuildingAt(position);
  }

  /** Update - billboard occupancy indicators */
  update(): void {

    for (const [, visuals] of this.buildingVisuals) {
      if (visuals.occupancyIndicator && visuals.occupancyIndicator.visible) {
        visuals.occupancyIndicator.quaternion.copy(this.game.camera.quaternion);
      }
    }
  }

  /** Clear all garrisons */
  clear(): void {
    for (const visuals of this.buildingVisuals.values()) this.removeBuildingVisuals(visuals);
    this.sim.clear();
  }
}
