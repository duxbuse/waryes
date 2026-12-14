/** Rolling real frame intervals, sampled only when the performance overlay is open. */
export class FrameTimings {
  private readonly samples: Float32Array;
  private count = 0;

  constructor(capacity = 120) {
    this.samples = new Float32Array(capacity);
  }

  record(milliseconds: number): void {
    this.samples[this.count++ % this.samples.length] = milliseconds;
  }

  p95(): number {
    if (!this.count) return 0;
    const sorted = this.samples.slice(0, this.count).sort();
    return sorted[Math.ceil(sorted.length * 0.95) - 1]!;
  }
}
