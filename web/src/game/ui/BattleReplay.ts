import { tacticalInks } from '../rendering/tacticalPalette';
import type { GameMap } from '@shared/data/types';
import type { AuthoritativeStateSnapshot } from '@shared/multiplayer/AuthoritativeState';

interface Sample {
  tick: number;
  blue: number;
  red: number;
  zones: string[];
  units: Float32Array;
}
const colors = [tacticalInks.player, tacticalInks.ally, tacticalInks.enemy];

function terrainLayer(map: GameMap, size: number): HTMLCanvasElement {
  const layer = document.createElement('canvas');
  layer.width = layer.height = size;
  const ctx = layer.getContext('2d')!;
  ctx.fillStyle = '#15120e';
  ctx.fillRect(0, 0, size, size);
  const palette = {
    field: '#514334',
    road: '#9d825a',
    forest: '#292d23',
    building: '#776650',
    hill: '#69523e',
    water: '#23333b',
    river: '#23333b',
  };
  const stride = Math.max(1, Math.ceil(map.terrain.length / size));
  const scale = (map.cellSize * size) / map.width;
  for (let z = 0; z < map.terrain.length; z += stride) {
    const row = map.terrain[z]!;
    for (let x = 0; x < row.length; x += stride) {
      ctx.fillStyle = palette[row[x]!.type];
      ctx.fillRect(x * scale, z * scale, Math.ceil(stride * scale), Math.ceil(stride * scale));
    }
  }
  return layer;
}

/** One compact player-view sample per second. Hidden opponents are never recorded. */
export class BattleReplay {
  readonly samples: Sample[] = [];
  leadChanges = 0;
  firstOrder: number | undefined;
  firstContest: number | undefined;
  private leader = 0;
  private timer: number | undefined;

  order(tick: number): void {
    this.firstOrder ??= Math.max(0, Math.floor((tick - 1) / 60));
  }

  record({ tick, publicState, visibleUnits, result }: AuthoritativeStateSnapshot): void {
    if (this.firstContest === undefined && publicState.captureZones.some((z) => z.isContested)) {
      this.firstContest = Math.max(0, Math.floor((tick - 1) / 60));
    }
    const last = this.samples.at(-1);
    if (last && tick - last.tick < 60 && !result) return;
    const { player: blue, enemy: red } = publicState.score;
    const leader = Math.sign(blue - red);
    if (leader && this.leader && leader !== this.leader) this.leadChanges++;
    if (leader) this.leader = leader;
    const units = new Float32Array(visibleUnits.length * 3);
    visibleUnits.forEach((u, i) => {
      units[3 * i] = u.x;
      units[3 * i + 1] = u.z;
      units[3 * i + 2] = u.team === 'enemy' ? 2 : u.ownerId === 'player' ? 0 : 1;
    });
    this.samples.push({ tick, blue, red, units, zones: publicState.captureZones.map((z) => z.owner) });
  }

  show(map: GameMap): void {
    const button = document.querySelector<HTMLButtonElement>('#watch-replay');
    const dialog = document.querySelector<HTMLDialogElement>('#battle-replay');
    if (!button || !dialog || !this.samples.length) return;
    const slider = dialog.querySelector('input')!;
    const play = dialog.querySelector<HTMLButtonElement>('[data-play]')!;
    const output = dialog.querySelector('output')!;
    const canvas = dialog.querySelector('canvas')!;
    const ctx = canvas.getContext('2d')!;
    const terrain = terrainLayer(map, canvas.width);
    const scale = canvas.width / map.width;
    const center = canvas.width / 2;
    slider.max = String(this.samples.length - 1);
    const draw = () => {
      const frame = this.samples[slider.valueAsNumber]!;
      const seconds = Math.floor((frame.tick - 1) / 60);
      output.textContent =
        Math.floor(seconds / 60) +
        ':' +
        String(seconds % 60).padStart(2, '0') +
        '   ·   Blue ' +
        frame.blue +
        '   /   Red ' +
        frame.red;
      ctx.drawImage(terrain, 0, 0);
      ctx.strokeStyle = 'rgba(232,208,151,.14)';
      for (let i = 0; i < canvas.width; i += 40) {
        ctx.beginPath();
        ctx.moveTo(i, 0);
        ctx.lineTo(i, canvas.height);
        ctx.moveTo(0, i);
        ctx.lineTo(canvas.width, i);
        ctx.stroke();
      }
      map.captureZones.forEach((zone, i) => {
        const x = center + zone.x * scale,
          z = center + zone.z * scale;
        const width = Math.max(zone.width * scale, 14),
          height = Math.max(zone.height * scale, 14);
        ctx.fillStyle =
          frame.zones[i] === 'player' ? '#244457' : frame.zones[i] === 'enemy' ? '#76271f' : '#322c21';
        ctx.fillRect(x - width / 2, z - height / 2, width, height);
        ctx.strokeStyle = '#c9a068';
        ctx.strokeRect(x - width / 2, z - height / 2, width, height);
        ctx.fillStyle = '#ffe6b5';
        ctx.font = '700 13px Cinzel, serif';
        ctx.textAlign = 'center';
        ctx.fillText(zone.name, Math.min(canvas.width - 40, Math.max(40, x)), Math.max(14, z - height / 2 - 5));
      });
      for (let i = 0; i < frame.units.length; i += 3) {
        ctx.fillStyle = colors[frame.units[i + 2]!]!;
        ctx.fillRect(center + frame.units[i]! * scale - 3, center + frame.units[i + 1]! * scale - 3, 6, 6);
      }
    };
    const stop = () => {
      window.clearInterval(this.timer);
      this.timer = undefined;
      play.textContent = 'Play 8×';
    };
    slider.oninput = draw;
    play.onclick = () => {
      if (this.timer !== undefined) return stop();
      if (slider.value === slider.max) slider.value = '0';
      draw();
      play.textContent = 'Pause';
      this.timer = window.setInterval(() => {
        slider.stepUp();
        draw();
        if (slider.value === slider.max) stop();
      }, 125);
    };
    dialog.onclose = stop;
    button.hidden = false;
    button.onclick = () => {
      slider.value = '0';
      dialog.showModal();
      draw();
    };
    const markers = ['Your view', 'Blue marks your units', this.leadChanges + ' lead changes'];
    if (this.firstOrder !== undefined) markers.push('First order ' + this.firstOrder + 's');
    if (this.firstContest !== undefined) markers.push('First contest ' + this.firstContest + 's');
    dialog.querySelector('small')!.textContent = markers.join(' · ');
  }

  clear(): void {
    window.clearInterval(this.timer);
    this.timer = undefined;
    this.samples.length = 0;
    this.leader = 0;
    this.leadChanges = 0;
    this.firstOrder = undefined;
    this.firstContest = undefined;
    const button = document.querySelector<HTMLButtonElement>('#watch-replay');
    if (button) {
      button.hidden = true;
      button.onclick = null;
    }
    const dialog = document.querySelector<HTMLDialogElement>('#battle-replay');
    if (dialog) {
      if (dialog.open) dialog.close();
      dialog.onclose = null;
      dialog.querySelector('input')!.oninput = null;
      dialog.querySelector<HTMLButtonElement>('[data-play]')!.onclick = null;
    }
  }
}
