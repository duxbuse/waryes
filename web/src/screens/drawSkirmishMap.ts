import type { GameMap } from '../data/types';
import { traceUrbanRiver } from '../game/map/urban/traceUrbanRiver';

const ink = '#382817';
const paper = '#d7be8c';
const water = '#667e7a';
const deployment = { player: '#154966', enemy: '#882e20' };
const farmland = { pasture: '#b9ae81', cereal: '#d4b77b', hay: '#cdb682', tilled: '#ac8960' };
const margin = 36;
type Context = CanvasRenderingContext2D;
type Point = { x: number; z: number };

function line(ctx: Context, x1: number, y1: number, x2: number, y2: number): void {
  ctx.moveTo(x1, y1);
  ctx.lineTo(x2, y2);
}

// Forest marks can vary without advancing generation or gameplay random streams.
function fleck(x: number, y: number): number {
  let n = Math.imul(x, 374761393) + Math.imul(y, 668265263);
  n = Math.imul(n ^ (n >>> 13), 1274126177);
  return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
}

/** The same paper border is left free on all four edges for the scale strokes. */
function surveyGrid(ctx: Context, size: number): void {
  const side = size - 2 * margin;
  ctx.fillStyle = paper;
  for (const y of [0, size - margin]) {
    ctx.fillRect(0, y, size, margin);
    ctx.fillRect(y, 0, margin, size);
  }
  ctx.beginPath();
  for (let i = 1; i < 8; i++) {
    const at = margin + i * side / 8;
    line(ctx, at, margin, at, size - margin);
    line(ctx, margin, at, size - margin, at);
  }
  ctx.strokeStyle = '#301e0e4a';
  ctx.lineWidth = 1.4;
  ctx.stroke();
  ctx.strokeStyle = ink;
  ctx.lineWidth = 2.5;
  ctx.strokeRect(margin, margin, side, side);
  ctx.lineWidth = 1.2;
  ctx.strokeRect(margin - 7, margin - 7, side + 14, side + 14);
  ctx.strokeRect(10, 10, size - 20, size - 20);
  ctx.beginPath();
  for (let i = 0; i <= 64; i++) {
    const at = margin + i * side / 64;
    const tick = i % 8 === 0 ? 17 : i % 4 === 0 ? 10 : 5;
    for (const direction of [1, -1]) {
      const edge = direction === 1 ? margin : size - margin;
      line(ctx, edge - direction * tick, at, edge, at);
      line(ctx, at, edge - direction * tick, at, edge);
    }
  }
  ctx.stroke();
  ctx.fillStyle = ink;
  for (const x of [20, size - 20]) {
    for (const y of [20, size - 20]) {
      ctx.beginPath();
      ctx.arc(x, y, 5, 0, Math.PI * 2);
      ctx.fill();
    }
  }
}

/** Interpolate elevation crossings between cell centres so contours follow slopes. */
function contours(ctx: Context, map: GameMap, scale: number): void {
  const step = map.size === 'small' ? 2 : 6;
  const cell = map.cellSize * scale;
  ctx.beginPath();
  for (let j = 1; j < map.terrain.length; j++) {
    const above = map.terrain[j - 1]!;
    const row = map.terrain[j]!;
    for (let i = 1; i < row.length; i++) {
      const a = above[i - 1]!.elevation;
      const b = above[i]!.elevation;
      const c = row[i]!.elevation;
      const d = row[i - 1]!.elevation;
      const first = Math.ceil(Math.min(a, b, c, d) / step) * step;
      const last = Math.max(a, b, c, d);
      const x = margin + (i - 0.5) * cell;
      const y = margin + (j - 0.5) * cell;
      for (let level = first; level < last; level += step) {
        // Each crossing starts or ends a segment, including the four-crossing saddle case.
        let penDown = false;
        const mark = (dx: number, dy: number) => {
          if (penDown) ctx.lineTo(x + dx * cell, y + dy * cell);
          else ctx.moveTo(x + dx * cell, y + dy * cell);
          penDown = !penDown;
        };
        if ((a > level) !== (b > level)) mark((level - a) / (b - a), 0);
        if ((b > level) !== (c > level)) mark(1, (level - b) / (c - b));
        if ((d > level) !== (c > level)) mark((level - d) / (c - d), 1);
        if ((a > level) !== (d > level)) mark(0, (level - a) / (d - a));
      }
    }
  }
  ctx.strokeStyle = '#643b1b69';
  ctx.lineWidth = 1.4;
  ctx.stroke();
}

/** Ink the forest as a stand of irregular conifers. */
function woodland(ctx: Context, map: GameMap, scale: number): void {
  const step = 12;
  ctx.beginPath();
  for (let y = 0; y < map.height * scale; y += step) {
    const row = map.terrain[Math.floor(y / (scale * map.cellSize))];
    for (let x = 0; x < map.width * scale; x += step) {
      if (row?.[Math.floor(x / (scale * map.cellSize))]?.type !== 'forest') continue;
      const dx = margin + x + 10 * fleck(x, y);
      const dy = margin + y + 9 * fleck(y, x);
      const h = 9 + 6 * fleck(x + 12, y);
      ctx.moveTo(dx - 5, dy + 4);
      ctx.lineTo(dx, dy + 4 - h);
      ctx.lineTo(dx + 5, dy + 4);
      ctx.lineTo(dx, dy);
      ctx.closePath();
      line(ctx, dx, dy, dx, dy + 7);
    }
  }
  ctx.fillStyle = '#605a35ad';
  ctx.strokeStyle = '#3d392cbd';
  ctx.lineWidth = 1.2;
  ctx.fill();
  ctx.stroke();
}

function deploymentBox(ctx: Context, x: number, y: number, w: number, h: number, color: string): void {
  ctx.fillStyle = color + '42';
  ctx.fillRect(x, y, w, h);
  ctx.beginPath();
  for (let d = 0; d < w + h; d += 12) {
    line(ctx, x + Math.max(d - h, 0), y + Math.min(d, h), x + Math.min(d, w), y + Math.max(d - w, 0));
  }
  ctx.strokeStyle = color + 'b0';
  ctx.lineWidth = 2;
  ctx.stroke();
  ctx.strokeStyle = color;
  ctx.lineWidth = 4;
  ctx.strokeRect(x, y, w, h);
}

function objective(ctx: Context, x: number, y: number, w: number, h: number, label: string): void {
  ctx.fillStyle = '#efca7f86';
  ctx.fillRect(x - w / 2, y - h / 2, w, h);
  ctx.strokeStyle = ink;
  ctx.lineWidth = 2.5;
  ctx.strokeRect(x - w / 2, y - h / 2, w, h);
  const radius = Math.max(16, Math.min(24, w * 0.4));
  ctx.beginPath();
  ctx.arc(x, y, radius, 0, Math.PI * 2);
  ctx.fillStyle = ink;
  ctx.fill();
  ctx.strokeStyle = '#ffdc96';
  ctx.lineWidth = 3;
  ctx.stroke();
  ctx.fillStyle = '#fff0c9';
  ctx.font = 'bold ' + (radius * 1.38) + 'px serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(label, x, y + 2);
}

/** Project the actual battlefield as an engraved survey sheet. Called once per accepted map. */
export function drawSkirmishMap(ctx: Context, map: GameMap): void {
  const size = ctx.canvas.width;
  const scale = (size - margin * 2) / map.width;
  const sx = (x: number) => size / 2 + x * scale;
  const sy = (z: number) => size / 2 + z * scale;
  const trace = (points: readonly Point[]) => {
    ctx.beginPath();
    for (let i = 0; i < points.length; i++) {
      const p = points[i]!;
      if (!i) ctx.moveTo(sx(p.x), sy(p.z));
      else ctx.lineTo(sx(p.x), sy(p.z));
    }
  };

  ctx.save();
  ctx.fillStyle = paper;
  ctx.fillRect(0, 0, size, size);
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';

  if (map.countryside) {
    const { paddocks, river } = map.countryside;
    for (const { points, landUse } of paddocks) {
      trace(points);
      ctx.closePath();
      ctx.fillStyle = landUse ? farmland[landUse] : paper;
      ctx.fill();
      ctx.strokeStyle = '#634e326e';
      ctx.lineWidth = 0.7;
      ctx.stroke();
    }
    ctx.beginPath();
    for (const [index, { z, west }] of river.entries()) {
      if (!index) ctx.moveTo(sx(west), sy(z));
      else ctx.lineTo(sx(west), sy(z));
    }
    for (let i = river.length - 1; i >= 0; i--) {
      const { z, east } = river[i]!;
      ctx.lineTo(sx(east), sy(z));
    }
    ctx.closePath();
    ctx.fillStyle = water;
    ctx.fill();
  } else {
    contours(ctx, map, scale);
    woodland(ctx, map, scale);
    for (const feature of map.terrainFeatures ?? []) {
      if (feature.type !== 'mountain' && feature.type !== 'plateau') continue;
      const x = sx(feature.x);
      const y = sy(feature.z);
      const r = Math.max(10, Math.min(34, feature.params.radius * scale));
      const top = feature.type === 'plateau' ? r * 0.65 : 0;
      ctx.beginPath();
      ctx.moveTo(x - r, y + r / 2);
      ctx.lineTo(x - top, y - r / 2);
      ctx.lineTo(x + top, y - r / 2);
      ctx.lineTo(x + r, y + r / 2);
      ctx.lineTo(x, y + r / 6);
      ctx.closePath();
      ctx.fillStyle = '#866745';
      ctx.strokeStyle = ink;
      ctx.fill();
      ctx.stroke();
    }
    for (const body of map.waterBodies) {
      if (map.urban?.river && body.type === 'river') continue;
      trace(body.points);
      ctx.strokeStyle = '#394846';
      if (body.type === 'river') {
        const width = Math.max(3, body.width * scale);
        ctx.lineWidth = width + 5;
        ctx.stroke();
        ctx.lineWidth = width;
        ctx.strokeStyle = water;
        ctx.stroke();
        ctx.strokeStyle = '#c9ceac99';
        ctx.lineWidth = 1.6;
        ctx.stroke();
      } else {
        ctx.closePath();
        ctx.lineWidth = 2;
        ctx.fillStyle = water;
        ctx.fill();
        ctx.stroke();
      }
    }
    if (map.urban?.river) {
      traceUrbanRiver(ctx, map.urban.river, sx, sy);
      ctx.fillStyle = water;
      ctx.fill();
      ctx.lineWidth = 3;
      ctx.strokeStyle = '#394846';
      ctx.stroke();
    }
  }

  // Separate outline and fill passes let crossing roads meet without seams.
  for (const outline of [true, false]) {
    for (const road of map.roads) {
      trace(road.points);
      const width = Math.max(1, Math.min(13, road.width * scale * 0.6));
      ctx.lineWidth = width + (outline ? Math.min(width, 3.2) : 0);
      ctx.strokeStyle = outline ? '#62492e' : road.type === 'dirt' ? '#c2a369' : '#f5deaf';
      ctx.stroke();
    }
  }
  for (const { x, z, angle, length, width } of map.bridges ?? []) {
    const dx = Math.cos(angle) * length / 2;
    const dz = Math.sin(angle) * length / 2;
    ctx.beginPath();
    line(ctx, sx(x - dx), sy(z - dz), sx(x + dx), sy(z + dz));
    ctx.lineCap = 'butt';
    ctx.strokeStyle = ink;
    ctx.lineWidth = Math.max(6, Math.min(20, width * scale));
    ctx.stroke();
    ctx.strokeStyle = '#ddbd7d';
    ctx.lineWidth -= 4;
    ctx.stroke();
  }
  ctx.fillStyle = '#53432f';
  ctx.strokeStyle = '#edcf9e';
  ctx.lineWidth = 1.2;
  for (const building of map.buildings) {
    const w = Math.max(2, building.width * scale);
    const h = Math.max(2, building.depth * scale);
    const x = sx(building.x) - w / 2;
    const y = sy(building.z) - h / 2;
    ctx.fillRect(x, y, w, h);
    if (w > 5) ctx.strokeRect(x, y, w, h);
  }

  surveyGrid(ctx, size);
  for (const d of map.deploymentZones) {
    deploymentBox(ctx, sx(d.minX), sy(d.minZ), (d.maxX - d.minX) * scale, (d.maxZ - d.minZ) * scale, deployment[d.team]);
  }
  for (const point of map.resupplyPoints) {
    ctx.save();
    ctx.translate(sx(point.x), sy(point.z));
    ctx.rotate(-point.direction);
    ctx.beginPath();
    ctx.moveTo(-14, -12);
    ctx.lineTo(0, -4);
    ctx.lineTo(14, -12);
    ctx.lineTo(14, 7);
    ctx.lineTo(0, 21);
    ctx.lineTo(-14, 7);
    ctx.closePath();
    ctx.strokeStyle = paper;
    ctx.lineWidth = 4;
    ctx.stroke();
    ctx.fillStyle = deployment[point.team];
    ctx.fill();
    ctx.restore();
  }
  for (const zone of map.captureZones) {
    const label = zone.id.startsWith('zone_') ? zone.id.slice(5) : zone.name[0]!;
    objective(ctx, sx(zone.x), sy(zone.z), zone.width * scale, zone.height * scale, label);
  }
  ctx.restore();
}
