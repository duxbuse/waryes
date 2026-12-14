import * as THREE from 'three';
import type { Game } from '../../core/Game';
import type { Unit } from '../units/Unit';
import { LAYERS } from '../utils/LayerConstants';
import { drawTacticalIcon, TACTICAL_ICON_ASPECT } from './drawTacticalIcon';
import { resolveTacticalUnitIcon } from './tacticalUnitIcons';
import { tacticalInks as TEAM_COLORS } from './tacticalPalette';

const ICON_TEXTURE_SIZE = 96;
const ICON_SCREEN_HEIGHT = 32;
const SHIELD_SPACING = ICON_SCREEN_HEIGHT - 2;
const CELL_STRIDE = 65536;

function cellAt(x: number, y: number): number {
  return Math.floor(y / SHIELD_SPACING) * CELL_STRIDE + Math.floor(x / SHIELD_SPACING);
}

// Prefer a small vertical nudge. Keep every marker within one shield in each axis.
const shieldOffsets = [
  [0, 0], [0, -1], [0, 1], [-1, 0], [1, 0],
  [-1, -1], [1, -1], [-1, 1], [1, 1],
] as const;

interface MarkerVisual {
  material: THREE.SpriteMaterial;
  aspect: number;
}

/** Displays each unit's physical type and optional role at strategic zoom. */
export class TacticalIconRenderer {
  private readonly visuals = new Map<string, MarkerVisual>();
  private readonly sprites = new Map<string, THREE.Sprite>();
  private readonly occupied = new Map<number, THREE.Sprite>();
  private leaderVertices = 0;
  private readonly leaders = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({
    color: TEAM_COLORS.player, transparent: true, opacity: 0.85, depthTest: false, depthWrite: false,
    fog: false, toneMapped: false,
  }));

  constructor(private readonly game: Game, private readonly scene: THREE.Scene) {}

  registerUnit(unit: Unit): void {
    if (this.sprites.has(unit.id)) return;

    const icon = resolveTacticalUnitIcon(unit);
    const teamColor = unit.team === 'enemy' ? TEAM_COLORS.enemy
      : unit.ownerId === 'player' ? TEAM_COLORS.player : TEAM_COLORS.ally;
    const visual = this.getVisual(icon, teamColor);
    if (!visual) return;

    const sprite = new THREE.Sprite(visual.material);
    // Keep the pictogram over the unit when the role badge adds width.
    sprite.center.x = 0.5 / visual.aspect;
    sprite.layers.set(LAYERS.RENDER_ONLY);
    sprite.visible = false;
    sprite.userData['tacticalIcon'] = icon;
    sprite.userData['baseMaterial'] = visual.material;
    sprite.renderOrder = teamColor === TEAM_COLORS.player ? 1510 : 1500;
    this.scene.add(sprite);
    this.sprites.set(unit.id, sprite);
  }

  unregisterUnit(unit: Unit): void {
    const sprite = this.sprites.get(unit.id);
    if (!sprite) return;
    this.scene.remove(sprite);
    this.sprites.delete(unit.id);
  }

  pickAt(x: number, y: number): THREE.Object3D | undefined {
    if (!this.game.cameraController?.isTacticalView) return;
    for (const [id, sprite] of this.sprites) {
      if (!sprite.visible || sprite.userData.screenX === undefined ||
          Math.abs(sprite.userData.screenX - x) > 14 || Math.abs(sprite.userData.screenY - y) > 14) continue;
      const unit = this.game.unitManager.getUnitById(id);
      if (unit?.ownerId === 'player' && unit.health > 0 && unit.mesh.visible &&
          this.game.fogOfWarManager.isUnitVisible(unit)) return unit.mesh;
    }
  }

  private isOccupied(x: number, y: number): boolean {
    const cell = cellAt(x, y);
    for (const [dx, dy] of shieldOffsets) {
      const sprite = this.occupied.get(cell + dx + dy * CELL_STRIDE);
      if (sprite && Math.abs(sprite.userData.screenX - x) < SHIELD_SPACING &&
          Math.abs(sprite.userData.screenY - y) < SHIELD_SPACING) return true;
    }
    return false;
  }

  private placeShield(sprite: THREE.Sprite, x: number, y: number, depth: number, width: number, height: number): void {
    sprite.userData.screenX = undefined;
    if (depth > 1 || depth < -1 || x < 0 || y < 0 || x > width || y > height) return;
    sprite.userData.screenX = x;
    sprite.userData.screenY = y;
    const margin = SHIELD_SPACING / 2;
    for (const [dx, dy] of shieldOffsets) {
      const atX = x + dx * ICON_SCREEN_HEIGHT;
      const atY = y + dy * ICON_SCREEN_HEIGHT;
      if (atX < margin || atY < margin || atX > width - margin || atY > height - margin ||
          this.isOccupied(atX, atY)) continue;
      this.occupied.set(cellAt(atX, atY), sprite);
      if (!dx && !dy) return;
      sprite.userData.screenX = atX;
      sprite.userData.screenY = atY;
      this.offsetShield(sprite, 2 * atX / width - 1, 1 - 2 * atY / height, depth);
      return;
    }
  }

  /** Reuse a single line batch linking displaced shields to their actual positions. */
  private offsetShield(sprite: THREE.Sprite, ndcX: number, ndcY: number, depth: number): void {
    let vertices = this.leaders.geometry.getAttribute('position');
    if (!vertices || vertices.count < this.sprites.size * 2) {
      this.leaders.geometry.dispose();
      const capacity = THREE.MathUtils.ceilPowerOfTwo(this.sprites.size);
      vertices = new THREE.BufferAttribute(new Float32Array(6 * capacity), 3);
      vertices.setUsage(THREE.DynamicDrawUsage);
      this.leaders.geometry.setAttribute('position', vertices);
    }
    const p = sprite.position;
    vertices.setXYZ(this.leaderVertices++, p.x, p.y, p.z);
    p.set(ndcX, ndcY, depth).unproject(this.game.camera);
    vertices.setXYZ(this.leaderVertices++, p.x, p.y, p.z);
  }

  update(): void {
    this.leaders.visible = false;
    this.occupied.clear();
    if (!this.game.cameraController?.isTacticalView) {
      for (const sprite of this.sprites.values()) sprite.visible = false;
      return;
    }

    const { camera, renderer } = this.game;
    const canvas = renderer.domElement;
    const viewportHeight = Math.max(1, canvas.clientHeight || canvas.height);
    const halfFov = THREE.MathUtils.degToRad(camera.getEffectiveFOV()) / 2;
    const height = (2 * Math.tan(halfFov) * ICON_SCREEN_HEIGHT) / viewportHeight;

    const groups = new Map<string, THREE.Sprite[]>();
    const point = new THREE.Vector3();
    const viewportWidth = canvas.clientWidth || viewportHeight * camera.aspect;
    const mouse = this.game.inputManager?.mousePosition;
    const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld,0);
    const up = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld,1);
    this.leaderVertices = 0;
    for (const [id, sprite] of this.sprites) {
      const unit = this.game.unitManager.getUnitById(id);
      if (!unit || unit.health <= 0 || !unit.mesh.visible || !this.game.fogOfWarManager.isUnitVisible(unit)) {
        sprite.visible = false;
        continue;
      }

      sprite.visible = true;
      sprite.position.copy(unit.mesh.position);
      sprite.position.y += 2;
      const aspect = 0.5 / sprite.center.x;
      sprite.scale.set(height * aspect, height, 1);
      if (unit.team !== 'player') continue;
      sprite.userData.count = 1;
      sprite.material = sprite.userData.baseMaterial;
      point.copy(sprite.position).project(camera);
      const x = (1+point.x)*viewportWidth/2;
      const y = (1-point.y)*viewportHeight/2;
      if (unit.ownerId === 'player') {
        this.placeShield(sprite, x, y, point.z, viewportWidth, viewportHeight);
        continue;
      }
      const cell = Math.floor(x / 42) + ',' + Math.floor(y / 42);
      const key = cell + ':' + sprite.userData.tacticalIcon.pictogram;
      const group = groups.get(key);
      if (group) group.push(sprite);
      else groups.set(key,[sprite]);
    }

    if (this.leaderVertices) {
      if (!this.leaders.parent) {
        this.leaders.layers.set(LAYERS.RENDER_ONLY);
        this.leaders.renderOrder = 1490;
        this.leaders.frustumCulled = false;
        this.scene.add(this.leaders);
      }
      this.leaders.visible = true;
      this.leaders.geometry.setDrawRange(0, this.leaderVertices);
      this.leaders.geometry.getAttribute('position').needsUpdate = true;
    }

    for (const group of groups.values()) {
      if (group.length < 2) continue;
      const first = group[0]!;
      point.copy(first.position).project(camera);
      const x = (1+point.x)*viewportWidth/2;
      const y = (1-point.y)*viewportHeight/2;
      if (mouse && Math.hypot(mouse.x-x,mouse.y-y) < 32) {
        const radius = height * camera.position.distanceTo(first.position) * Math.max(0.65, group.length / 5);
        const origin = first.position.clone();
        group.forEach((sprite,i) => {
          const angle = 2*Math.PI*i/group.length;
          sprite.position.copy(origin).addScaledVector(right,Math.cos(angle)*radius).addScaledVector(up,Math.sin(angle)*radius);
        });
      } else {
        const visual = this.getVisual(first.userData.tacticalIcon, TEAM_COLORS.ally, group.length);
        if (!visual) continue;
        first.material = visual.material;
        first.userData.count = group.length;
        for (let i=1; i<group.length; i++) group[i]!.visible = false;
      }
    }
  }

  dispose(): void {
    this.occupied.clear();
    this.scene.remove(this.leaders);
    this.leaders.geometry.dispose();
    this.leaders.material.dispose();
    for (const sprite of this.sprites.values()) this.scene.remove(sprite);
    this.sprites.clear();
    for (const { material } of this.visuals.values()) {
      material.map?.dispose();
      material.dispose();
    }
    this.visuals.clear();
  }

  private getVisual(icon: ReturnType<typeof resolveTacticalUnitIcon>, teamColor: string, count = 1): MarkerVisual | undefined {
    const key = `${icon.pictogram}:${icon.badge ?? ''}:${teamColor}:${count}`;
    const existing = this.visuals.get(key);
    if (existing) return existing;

    const canvas = document.createElement('canvas');
    canvas.height = ICON_TEXTURE_SIZE;
    canvas.width = Math.round(canvas.height * (icon.badge ? TACTICAL_ICON_ASPECT : 1));
    const context = canvas.getContext('2d');
    if (!context) return undefined;

    drawTacticalIcon(context, icon, teamColor);
    if (count > 1) {
      context.fillStyle = '#e8cf94';
      context.beginPath();
      context.arc(22,22,22,0,Math.PI*2);
      context.fill();
      context.font = 'bold 32px sans-serif';
      context.fillStyle = '#191712';
      context.textAlign = 'center';
      context.fillText(String(count),22,33,40);
    }
    if (teamColor === TEAM_COLORS.player) {
      context.fillStyle = teamColor;
      // Corner brackets distinguish owned units even without colour.
      for (const x of [2, 75]) {
        context.fillRect(x, 3, 19, 6);
        context.fillRect(x === 2 ? x : x + 13, 3, 6, 19);
      }
    }
    const texture = new THREE.CanvasTexture(canvas);
    texture.colorSpace = THREE.SRGBColorSpace;
    const material = new THREE.SpriteMaterial({
      map: texture,
      transparent: true,
      depthTest: false,
      depthWrite: false,
      sizeAttenuation: false,
      fog: false,
      toneMapped: false,
    });
    const visual = { material, aspect: canvas.width / canvas.height };
    this.visuals.set(key, visual);
    return visual;
  }
}
