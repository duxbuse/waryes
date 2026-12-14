import type { TerrainZoneShader } from './TerrainZoneShader';

type Side = 'player' | 'enemy';
type Owner = Side | null;
interface ZoneFillState {
  slot: number;
  pixels: Uint8Array;
  edgeAlpha: Float32Array;
  owner: Owner;
  capturingTeam: Owner;
  filled: number;
}

const size = 128;
const cells = size * size;
const colors = {
  player: [0, 170, 255, 200], enemy: [255, 68, 68, 200], neutral: [60, 60, 60, 80],
} as const;

// All zones use the same center-outward ordering. A snapshot changes only the
// pixels between the previous and current progress, independent of frame rate.
function makeFillOrder(): Uint16Array {
  const radii = new Float32Array(cells);
  for (let i = 0; i < cells; i++) {
    const x = i % size - size / 2;
    const y = Math.floor(i / size) - size / 2;
    radii[i] = x * x + y * y;
  }
  return Uint16Array.from({ length: cells }, (_, i) => i).sort((a, b) => radii[a]! - radii[b]!);
}
const fillOrder = makeFillOrder();

function paint(state: ZoneFillState, start: number, end: number, team: Owner): void {
  const [r, g, b, a] = colors[team ?? 'neutral'];
  for (let n = start; n < end; n++) {
    const i = fillOrder[n]!;
    const offset = i * 4;
    state.pixels[offset] = r;
    state.pixels[offset + 1] = g;
    state.pixels[offset + 2] = b;
    state.pixels[offset + 3] = Math.floor(a * state.edgeAlpha[i]!);
  }
}

/** Projects confirmed ownership and capture progress into the terrain atlas. */
export class ZoneFillRenderer {
  private readonly zones = new Map<string, ZoneFillState>();

  constructor(private readonly shader: TerrainZoneShader | null) {}

  initializeZone(zoneId: string, _centerX: number, _centerZ: number, width: number, height: number): void {
    const edgeAlpha = new Float32Array(cells);
    for (let i = 0; i < cells; i++) {
      const u = (i % size) / size;
      const v = Math.floor(i / size) / size;
      const edge = Math.min(Math.min(u, 1 - u) * width, Math.min(v, 1 - v) * height);
      edgeAlpha[i] = Math.min(1, edge / 5);
    }
    const state: ZoneFillState = {
      slot: this.zones.get(zoneId)?.slot ?? this.zones.size,
      pixels: new Uint8Array(cells * 4), edgeAlpha, owner: null, capturingTeam: null, filled: 0,
    };
    this.zones.set(zoneId, state);
    paint(state, 0, cells, null);
    this.shader?.updateFillAtlasSlot(state.slot, state.pixels);
  }

  applyAuthoritativeCapture(zoneId: string, owner: Owner, progress = 0, capturingTeam: Owner = null): void {
    const state = this.zones.get(zoneId);
    if (!state) return;

    const filled = capturingTeam ? Math.round(Math.max(0, Math.min(1, progress)) * cells) : 0;
    if (state.owner !== owner || state.capturingTeam !== capturingTeam) {
      paint(state, filled, cells, owner);
      paint(state, 0, filled, capturingTeam);
    } else if (filled > state.filled) {
      paint(state, state.filled, filled, capturingTeam);
    } else if (filled < state.filled) {
      paint(state, filled, state.filled, owner);
    } else {
      return;
    }

    state.owner = owner;
    state.capturingTeam = capturingTeam;
    state.filled = filled;
    this.shader?.updateFillAtlasSlot(state.slot, state.pixels);
  }

  getZoneFillState(zoneId: string) {
    const state = this.zones.get(zoneId);
    if (!state) return null;
    const fraction = state.filled / cells;
    const share = (team: Side) => (state.owner === team ? 1 - fraction : 0) + (state.capturingTeam === team ? fraction : 0);
    return {
      playerPercent: share('player'), enemyPercent: share('enemy'),
      isFullyFilled: state.owner !== null || fraction === 1,
      isCaptured: state.owner !== null, capturedBy: state.owner,
    };
  }

  clearZone(zoneId: string): void { this.applyAuthoritativeCapture(zoneId, null); }
  dispose(): void { this.zones.clear(); }
}
