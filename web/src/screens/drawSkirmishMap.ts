import { isWideMap } from '@shared/data/mapSizes';
import type { GameMap } from '../data/types';
import { traceUrbanRiver } from '../game/map/urban/traceUrbanRiver';

const ink = '#382817';
const paper = '#d7be8c';
const water = '#667e7a';
const deployment = { player: '#154966', enemy: '#882e20' };
const farmland = { pasture: '#b9ae81', cereal: '#d4b77b', hay: '#cdb682', tilled: '#ac8960' };
const surveyRoads = { edge: '#62492e', arterial: '#fff0bd', street: '#f5deaf', dirt: '#c2a369', major: 3.6, minor: 1.6 };
const tacticalRoads = { edge: '#231e18', arterial: '#ac9470', street: '#89765c', dirt: '#716046', major: 1.1, minor: 0.55 };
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

/** One shaded pixel per terrain sample, then let the canvas interpolate between samples. */
function relief(ctx: Context, map: GameMap, scale: number, preview: boolean): number {
  const { terrain } = map;
  const cols = terrain[0]?.length ?? 0, rows = terrain.length;
  if (!cols) return 6;
  const layer = document.createElement('canvas');
  layer.width = cols;
  layer.height = rows;
  const surface = layer.getContext('2d')!;
  const image = surface.createImageData(cols, rows);
  let low = Infinity, high = -Infinity;
  for (const row of terrain) for (const cell of row) {
    low = Math.min(low, cell.elevation);
    high = Math.max(high, cell.elevation);
  }
  // A low north-west light exposes the direction of ridges at every map scale.
  const span = Math.max(1, high - low);
  const vertical = 5 * span / Math.max(rows, cols);
  const tone = preview ? 1 : 0.39;
  const vectorRiver = map.waterBodies.some(body => body.type === 'river');
  const field = [193, 170, 127] as const;
  const woods = [105, 106, 70] as const;
  const lakeInk = preview ? [84, 116, 115] as const : [22, 47, 55] as const;
  for (let z = 0, i = 0; z < rows; z++) {
    const row = terrain[z]!;
    const north = terrain[z-1] ?? row, south = terrain[z+1] ?? row;
    for (let x = 0; x < cols; x++) {
      const cell = row[x]!;
      const dx = (row[x+1] ?? cell).elevation - (row[x-1] ?? cell).elevation;
      const dz = south[x]!.elevation - north[x]!.elevation;
      const sun = (0.8 * dx + 0.6 * dz) / Math.sqrt(dx*dx + dz*dz + vertical*vertical);
      const height = (cell.elevation - low) / span;
      const forest = cell.type === 'forest';
      const lake = (cell.type === 'water' || (cell.type === 'river' && !vectorRiver)) && !map.urban?.river && !map.countryside;
      const light = (height - 0.45) * 48 + sun * (forest ? 40 : 66);
      const land = forest ? woods : field;
      image.data[i++] = lake ? lakeInk[0] : (land[0] + light) * tone;
      image.data[i++] = lake ? lakeInk[1] : (land[1] + light) * tone;
      image.data[i++] = lake ? lakeInk[2] : (land[2] + light) * tone;
      image.data[i++] = 255;
    }
  }
  surface.putImageData(image, 0, 0);
  const inset = preview ? margin : 0;
  ctx.drawImage(layer, inset, inset, cols * map.cellSize * scale, rows * map.cellSize * scale);
  return span / 14;
}

/** Interpolate elevation crossings between cell centres so contours follow slopes. */
function contours(ctx: Context, map: GameMap, scale: number, step: number): void {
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
  ctx.strokeStyle = isWideMap(map.size) ? '#39291752' : '#643b1b69';
  ctx.lineWidth = isWideMap(map.size) ? 1.1 : 1.4;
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

function objectives(ctx: Context, map: GameMap, scale: number, sx: (x: number) => number, sy: (z: number) => number) {
  const flags = map.captureZones.map(zone => ({
    zone, x: sx(zone.objectiveX ?? zone.x), y: sy(zone.objectiveZ ?? zone.z),
  }));
  // The footprint may extend farther to one side of the flag than the other.
  ctx.fillStyle = '#ffda823d';
  ctx.strokeStyle = '#412916b0';
  ctx.lineWidth = 2;
  for (const { zone } of flags) {
    const w = zone.width * scale, h = zone.height * scale;
    if (w < 5 || h < 5) continue;
    const x = sx(zone.x) - w / 2, y = sy(zone.z) - h / 2;
    ctx.fillRect(x, y, w, h);
    ctx.strokeRect(x, y, w, h);
  }
  // Keep flags anchored. Only the attached value can move to avoid a neighbour.
  const taken = flags.map(({ x, y }) => ({ x, y }));
  const edge = ctx.canvas.width - margin - 14;
  for (const { x, y, zone } of flags) {
    const options = [{ x: x+30, y }, { x: x-30, y }, { x, y: y+30 }, { x, y: y-30 }];
    const tab = options.find(p => p.x >= margin+14 && p.x <= edge && p.y >= margin+14 && p.y <= edge &&
      taken.every(other => (other.x === x && other.y === y) || Math.abs(other.x-p.x) > 35 || Math.abs(other.y-p.y) > 35)) ?? options[0]!;
    taken.push(tab);
    const label = zone.id.startsWith('zone_') ? zone.id.slice(5) : zone.name[0]!;
    objective(ctx, x, y, label, tab, zone.pointsPerTick);
  }
}

function objective(ctx: Context, x: number, y: number, label: string, tab: { x: number; y: number }, value: number) {
  ctx.fillStyle = '#f1cf8c';
  ctx.strokeStyle = ink;
  ctx.lineWidth = 3;
  ctx.fillRect(tab.x - 15, tab.y - 15, 30, 30);
  ctx.strokeRect(tab.x - 15, tab.y - 15, 30, 30);
  ctx.beginPath();
  ctx.arc(x, y, 19, 0, Math.PI * 2);
  ctx.fillStyle = ink;
  ctx.fill();
  ctx.strokeStyle = '#ffdc96';
  ctx.lineWidth = 3;
  ctx.stroke();
  ctx.fillStyle = '#fff0c9';
  ctx.font = 'bold 26px serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(label, x, y + 2);
  ctx.fillStyle = ink;
  ctx.font = 'bold 24px sans-serif';
  ctx.fillText(String(value), tab.x, tab.y + 1);
}

/** The briefing and tactical map use the same static geography, at different ink densities. */
export function drawAtlasTerrain(ctx: Context, map: GameMap, scale: number, preview: boolean): void {
  const wide = isWideMap(map.size);
  const inset = preview ? margin : 0;
  const sx = (x: number) => inset + (x + map.width / 2) * scale;
  const sy = (z: number) => inset + (z + map.height / 2) * scale;
  const riverInk = !preview ? '#204658' : wide ? '#42666c' : water;
  const roads = preview ? surveyRoads : tacticalRoads;
  const trace = (points: readonly Point[]) => {
    ctx.beginPath();
    let lastX = 0, lastY = 0;
    for (let i = 0; i < points.length; i++) {
      const p = points[i]!;
      const x = sx(p.x), y = sy(p.z);
      if (!i) ctx.moveTo(x, y);
      else {
        // Urban streets contain long runs of collinear and subpixel samples.
        const next = points[i+1];
        if (next) {
          if (Math.abs(x - lastX) < 0.4 && Math.abs(y - lastY) < 0.4) continue;
          const prev = points[i-1]!;
          const ax = p.x - prev.x, az = p.z - prev.z;
          const bx = next.x - p.x, bz = next.z - p.z;
          if (ax * bz === az * bx && ax * bx + az * bz > 0) continue;
        }
        ctx.lineTo(x, y);
      }
      lastX = x;
      lastY = y;
    }
  };

  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  const interval = wide ? relief(ctx, map, scale, preview) : map.size === 'small' ? 2 : 6;

  if (map.countryside) {
    const { paddocks, river } = map.countryside;
    ctx.save();
    ctx.globalAlpha = preview ? 0.42 : 0.09;
    for (const { points, landUse } of paddocks) {
      trace(points);
      ctx.closePath();
      ctx.fillStyle = landUse ? farmland[landUse] : paper;
      ctx.fill();
      ctx.strokeStyle = '#634e326e';
      ctx.lineWidth = 0.7;
      ctx.stroke();
    }
    ctx.restore();
    if (preview) contours(ctx, map, scale, interval);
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
    ctx.fillStyle = riverInk;
    ctx.fill();
  } else {
    if (preview) {
      contours(ctx, map, scale, interval);
      woodland(ctx, map, scale);
    }
    for (const feature of map.terrainFeatures ?? []) {
      if (feature.type !== 'mountain' && feature.type !== 'plateau') continue;
      const x = sx(feature.x);
      const y = sy(feature.z);
      const r = wide ? preview ? 10 : 2.5 : Math.max(10, Math.min(34, feature.params.radius * scale));
      const top = feature.type === 'plateau' ? r * 0.65 : 0;
      ctx.beginPath();
      ctx.moveTo(x - r, y + r / 2);
      ctx.lineTo(x - top, y - r / 2);
      ctx.lineTo(x + top, y - r / 2);
      ctx.lineTo(x + r, y + r / 2);
      ctx.lineTo(x, y + r / 6);
      ctx.closePath();
      ctx.fillStyle = preview ? '#866745' : '#aa9a75';
      ctx.strokeStyle = preview ? ink : '#1a1612';
      ctx.lineWidth = preview ? 1.5 : 0.7;
      ctx.fill();
      ctx.stroke();
    }
    for (const body of map.waterBodies) {
      if (map.urban?.river && body.type === 'river') continue;
      ctx.strokeStyle = preview ? '#2c4141' : '#0e212a';
      if (body.type === 'river') {
        const width = Math.max(preview ? 5 : 1.5, body.width * scale);
        if (body.sectionStep) {
          // These river sections measure width parallel to Z, even around tight bends.
          ctx.beginPath();
          for (const [index, p] of body.points.entries()) {
            if (index) ctx.lineTo(sx(p.x), sy(p.z) - width / 2);
            else ctx.moveTo(sx(p.x), sy(p.z) - width / 2);
          }
          for (let i = body.points.length - 1; i >= 0; i--) {
            const p = body.points[i]!;
            ctx.lineTo(sx(p.x), sy(p.z) + width / 2);
          }
          ctx.closePath();
          ctx.lineWidth = preview ? 2.6 : 0.8;
          ctx.stroke();
          ctx.fillStyle = riverInk;
          ctx.fill();
          continue;
        }
        trace(body.points);
        ctx.lineWidth = width + (preview ? 4 : 1);
        ctx.stroke();
        ctx.lineWidth = width;
        ctx.strokeStyle = riverInk;
        ctx.stroke();
        if (!preview) continue;
        ctx.strokeStyle = '#c9ceac99';
        ctx.lineWidth = 1.6;
        ctx.stroke();
      } else {
        trace(body.points);
        ctx.closePath();
        ctx.lineWidth = preview ? 2 : 0.8;
        ctx.fillStyle = riverInk;
        ctx.fill();
        ctx.stroke();
      }
    }
    if (map.urban?.river) {
      traceUrbanRiver(ctx, map.urban.river, sx, sy);
      ctx.fillStyle = riverInk;
      ctx.fill();
      ctx.lineWidth = preview ? 3 : 0.9;
      ctx.strokeStyle = '#394846';
      ctx.stroke();
    }
  }

  // Separate outline and fill passes let crossing roads meet without seams.
  for (const outline of [true, false]) {
    for (const road of map.roads) {
      trace(road.points);
      const main = road.type === 'highway' || road.type === 'interstate';
      const minWidth = !wide ? 1 : main ? roads.major : roads.minor;
      const width = Math.max(minWidth, Math.min(13, road.width * scale * 0.6));
      ctx.lineWidth = width + (outline ? Math.min(width, preview ? 3.2 : 0.85) : 0);
      const face = main ? roads.arterial : road.type === 'dirt' ? roads.dirt : roads.street;
      ctx.strokeStyle = outline ? roads.edge : face;
      ctx.stroke();
    }
  }
  for (const { x, z, angle, length, width } of map.bridges ?? []) {
    const halfLength = Math.max(length / 2, (preview ? 5 : 1) / scale);
    const dx = Math.cos(angle) * halfLength;
    const dz = Math.sin(angle) * halfLength;
    ctx.beginPath();
    line(ctx, sx(x - dx), sy(z - dz), sx(x + dx), sy(z + dz));
    ctx.lineCap = 'butt';
    ctx.strokeStyle = ink;
    ctx.lineWidth = Math.max(preview ? 6 : 2.3, Math.min(20, width * scale));
    ctx.stroke();
    ctx.strokeStyle = '#ddbd7d';
    ctx.lineWidth -= preview ? 4 : 1;
    ctx.stroke();
  }
  ctx.fillStyle = preview ? '#53432f' : '#a3947c';
  ctx.strokeStyle = '#edcf9e';
  ctx.lineWidth = 1.2;
  for (const building of map.buildings) {
    const w = Math.max(preview ? 2 : 0.8, building.width * scale);
    const h = Math.max(preview ? 2 : 0.8, building.depth * scale);
    const x = sx(building.x) - w / 2;
    const y = sy(building.z) - h / 2;
    ctx.fillRect(x, y, w, h);
    if (w > 5) ctx.strokeRect(x, y, w, h);
  }
  if (!wide) return;

  // Mark towns even when individual buildings shrink to a fraction of a pixel.
  const reserved = map.captureZones.map(c => ({ x: sx(c.objectiveX ?? c.x), y: sy(c.objectiveZ ?? c.z), halfWidth: 48 }));
  ctx.font = 'bold italic 19px serif';
  ctx.textBaseline = 'middle';
  ctx.textAlign = 'center';
  for (const town of map.settlements) {
    if (town.size !== 'town' && town.size !== 'city') continue;
    const x = sx(town.position.x), y = sy(town.position.z);
    const r = preview ? 5 : 1.7;
    ctx.fillStyle = preview ? ink : '#bdac8a';
    ctx.fillRect(x - r, y - r, 2 * r, 2 * r);
    if (!preview) continue;
    const halfWidth = ctx.measureText(town.name).width / 2 + 6;
    if (x - halfWidth < inset || x + halfWidth > sx(map.width / 2) || y - 34 < inset) continue;
    if (reserved.some(p => Math.abs(p.x-x) < p.halfWidth + halfWidth && Math.abs(p.y-y) < 48)) continue;
    ctx.strokeStyle = '#e6cea1';
    ctx.lineWidth = 5;
    ctx.strokeText(town.name, x, y - 19);
    ctx.fillText(town.name, x, y - 19);
    reserved.push({ x, y, halfWidth });
  }
}

/** Project the actual battlefield as an engraved survey sheet. Called once per accepted map. */
export function drawSkirmishMap(ctx: Context, map: GameMap): void {
  const size = ctx.canvas.width;
  const scale = (size - margin * 2) / map.width;
  const sx = (x: number) => size / 2 + x * scale;
  const sy = (z: number) => size / 2 + z * scale;
  ctx.save();
  ctx.fillStyle = paper;
  ctx.fillRect(0, 0, size, size);
  drawAtlasTerrain(ctx, map, scale, true);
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
  objectives(ctx, map, scale, sx, sy);
  ctx.restore();
}
