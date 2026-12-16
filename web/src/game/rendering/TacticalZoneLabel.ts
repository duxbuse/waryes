import * as THREE from 'three';
import { GAME_CONSTANTS, type CaptureZone } from '@shared/data/types';
import { LAYERS } from '../utils/LayerConstants';
import { tacticalInks } from './tacticalPalette';

const width = 384;
const height = 160;

/** A fixed-size enamel standard. Repaint on ownership changes, never on every frame. */
export class TacticalZoneLabel extends THREE.Sprite {
  private readonly context: CanvasRenderingContext2D;
  private readonly title: string;
  private readonly payout: string;
  private readonly shortTitle: string;
  private readonly code: string;
  private compact = false;
  private owner: CaptureZone['owner'] = 'neutral';
  private contested = false;

  constructor(zone: Pick<CaptureZone, 'name' | 'pointsPerTick' | 'objectiveType'> & { id?: string },
    caption?: string) {
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const texture = new THREE.CanvasTexture(canvas);
    texture.colorSpace = THREE.SRGBColorSpace;
    texture.minFilter = THREE.LinearMipmapNearestFilter;
    super(new THREE.SpriteMaterial({
      map: texture,
      transparent: true,
      depthTest: false,
      depthWrite: false,
      sizeAttenuation: false,
      fog: false,
      toneMapped: false,
    }));
    this.layers.set(LAYERS.RENDER_ONLY);
    this.scale.set(0.18, 0.075, 1);
    this.center.y = 0.22;
    this.renderOrder = 1200;
    this.userData.isZoneLabel = true;
    this.context = canvas.getContext('2d')!;
    this.title = zone.name.toUpperCase();
    const second = this.title.split(' ')[1];
    this.code = second && !zone.id?.startsWith('zone_') ? this.title.slice(0, 2) + second[0] : this.title.slice(0, 1);
    this.shortTitle = `${this.code} +${zone.pointsPerTick}`;
    this.payout = caption ?? `+${zone.pointsPerTick} VP/${GAME_CONSTANTS.TICK_DURATION}s`;
    this.paint();
  }

  setCompact(compact: boolean): void {
    if (this.compact === compact) return;
    this.compact = compact;
    // Uncover the perimeter when the entire area is only a few pixels wide.
    this.center.y = compact ? -0.18 : 0.22;
    this.scale.set(compact ? (this.code.length > 1 ? 0.098 : 0.074) : 0.18, compact ? 0.046 : 0.075, 1);
    this.updateMatrixWorld(true);
    this.paint();
  }

  setOwner(owner: CaptureZone['owner'], contested: boolean): void {
    if (this.owner === owner && this.contested === contested) return;
    this.owner = owner;
    this.contested = contested;
    this.paint();
  }

  private paint(): void {
    const { owner, contested } = this;
    const ctx = this.context;
    const ink = tacticalInks[owner];
    const center = width / 2;
    ctx.clearRect(0, 0, width, height);
    ctx.beginPath();
    ctx.moveTo(20, 5);
    ctx.lineTo(width - 20, 5);
    ctx.lineTo(width - 5, 20);
    ctx.lineTo(width - 5, 101);
    ctx.lineTo(width - 20, 116);
    ctx.lineTo(center + 28, 116);
    ctx.lineTo(center, 153);
    ctx.lineTo(center - 28, 116);
    ctx.lineTo(20, 116);
    ctx.lineTo(5, 101);
    ctx.lineTo(5, 20);
    ctx.closePath();
    ctx.fillStyle = '#14110eec';
    ctx.fill();
    ctx.strokeStyle = '#0e0906';
    ctx.lineWidth = 10;
    ctx.stroke();
    ctx.strokeStyle = ink;
    ctx.lineWidth = 3;
    ctx.stroke();

    // Team-coloured cap and narrow anchor stay clear of the payout text.
    ctx.fillStyle = ink;
    ctx.beginPath();
    ctx.moveTo(24, 4);
    ctx.lineTo(width - 24, 4);
    ctx.lineTo(width - 36, 11);
    ctx.lineTo(36, 11);
    ctx.closePath();
    ctx.moveTo(center - 14, 117);
    ctx.lineTo(center, 136);
    ctx.lineTo(center + 14, 117);
    ctx.fill();

    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    if (this.compact) {
      ctx.fillStyle = contested ? '#ffc066' : ink;
      ctx.font = '700 94px Cinzel, serif';
      ctx.fillText(contested ? this.code + ' !' : this.shortTitle, center, 66, width - 36);
      this.material.map!.needsUpdate = true;
      return;
    }
    ctx.fillStyle = owner === 'neutral' ? '#fff1d6' : ink;
    ctx.font = '700 46px Cinzel, serif';
    ctx.fillText(this.title, center, 45, width - 54);
    ctx.fillStyle = contested ? '#ffc066' : '#edd9ae';
    ctx.font = '600 39px "Crimson Pro", serif';
    ctx.fillText(contested ? 'CONTESTED' : this.payout, center, 89, width - 39);
    this.material.map!.needsUpdate = true;
  }
}
