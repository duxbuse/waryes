/** Accumulate integer tick fractions, dropping excessive backlog after a suspended tab. */
export class FixedClock {
  private remainder = 0;
  private paused = false;

  constructor(private lastMs: number) {}

  advance(nowMs: number): number {
    const elapsed = Math.max(0, Math.min(200, nowMs - this.lastMs));
    this.lastMs = nowMs;
    if (this.paused) return 0;
    this.remainder += elapsed * 60;
    const ticks = Math.floor(this.remainder / 1000);
    this.remainder -= ticks * 1000;
    return ticks;
  }

  setPaused(paused: boolean, nowMs: number): void {
    this.paused = paused;
    this.lastMs = nowMs;
  }
}
