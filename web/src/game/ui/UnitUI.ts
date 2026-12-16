import * as THREE from 'three';
import type { Unit } from '../units/Unit';
import type { Game } from '../../core/Game';
import { getWeaponById } from '../../data/factions';

type RangeRing = THREE.Line<THREE.BufferGeometry, THREE.LineBasicMaterial>;

/** Health and morale are drawn once for the whole army by BatchedUnitUIRenderer.
 * Only selected units and occupied transports need individual overlays. */
export class UnitUI {
  private rings?: RangeRing[];
  private passengers?: THREE.Mesh<THREE.PlaneGeometry, THREE.MeshBasicMaterial>;
  private lastCount = 0;

  constructor(private readonly unit: Unit, private readonly game: Game) {}

  private createRings(): RangeRing[] {
    const rings: RangeRing[] = [];
    for (const slot of this.unit.getWeapons()) {
      const weapon = getWeaponById(slot.weaponId);
      if (!weapon) continue;
      const color = weapon.isAntiAir ? (weapon.canTargetGround ? 0xaa33ff : 0x4a9eff) : 0xff3333;
      const points = Array.from({ length: 49 }, (_, i) => {
        const angle = i * Math.PI / 24 - Math.PI / 2;
        return new THREE.Vector3(Math.cos(angle) * weapon.range, 0.15, Math.sin(angle) * weapon.range);
      });
      const ring = new THREE.Line(
        new THREE.BufferGeometry().setFromPoints(points),
        new THREE.LineBasicMaterial({ color, linewidth: 2, transparent: true, opacity: 0.5, depthTest: false, fog: false }),
      );
      ring.renderOrder = 997;
      this.unit.mesh.add(ring);
      rings.push(ring);
    }
    return rings;
  }

  private createPassengerLabel() {
    const canvas = document.createElement('canvas');
    canvas.width = 256;
    canvas.height = 128;
    const label = new THREE.Mesh(new THREE.PlaneGeometry(2.4, 1.2), new THREE.MeshBasicMaterial({
      map: new THREE.CanvasTexture(canvas), transparent: true, opacity: 0.9, side: THREE.DoubleSide, depthTest: false,
    }));
    label.renderOrder = 1004;
    this.unit.mesh.add(label);
    return label;
  }

  private updatePassengerCount(texture: THREE.Texture) {
    const canvas = texture.image as HTMLCanvasElement;
    const context = canvas.getContext('2d');
    if (!context) return;
    context.clearRect(0, 0, canvas.width, canvas.height);
    context.fillStyle = 'rgba(0, 0, 0, 0.7)';
    context.fillRect(10, 10, 236, 108);
    context.strokeStyle = '#00aaff';
    context.lineWidth = 3;
    context.strokeRect(10, 10, 236, 108);
    context.fillStyle = '#ffffff';
    context.font = 'bold 48px Arial';
    context.textAlign = 'center';
    context.textBaseline = 'middle';
    context.fillText(`${this.unit.passengerCount}/${this.unit.transportCapacity}`, 128, 64);
    texture.needsUpdate = true;
    this.lastCount = this.unit.passengerCount;
  }

  update(): void {
    const { unit, game } = this;
    if (!unit.isSelected && !unit.passengerCount && !this.rings && !this.passengers) return;
    const tactical = game.cameraController.isTacticalView;
    const visible = (!tactical || unit.category === 'ART' || !!unit.data?.tags.includes('indirect_fire'))
      && game.fogOfWarManager.isUnitVisible(unit);
    if (visible && unit.isSelected) this.rings ??= this.createRings();
    if (this.rings) for (const ring of this.rings) {
      ring.visible = visible && unit.isSelected && (!tactical || ring === this.rings[0]);
    }
    if (tactical || !visible || !unit.passengerCount) {
      if (this.passengers) this.passengers.visible = false;
      return;
    }
    const label = this.passengers ??= this.createPassengerLabel();
    label.visible = true;
    if (this.lastCount !== unit.passengerCount) this.updatePassengerCount(label.material.map!);
    unit.mesh.getWorldQuaternion(label.quaternion).invert().multiply(game.camera.quaternion);
    const distance = game.camera.position.distanceTo(unit.position);
    const scale = 1 + 3 * THREE.MathUtils.clamp((distance - 20) / 130, 0, 1);
    label.scale.setScalar(scale);
    label.position.set(0, scale, 0).applyQuaternion(label.quaternion);
    label.position.y += 2.5;
  }

  destroy(): void {
    if (this.passengers) {
      this.passengers.material.map?.dispose();
      this.passengers.material.dispose();
      this.passengers.geometry.dispose();
    }
    if (this.rings) for (const ring of this.rings) {
      ring.geometry.dispose();
      ring.material.dispose();
    }
  }
}
