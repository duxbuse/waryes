interface Bucket {
  tokens: number;
  lastRefill: number;
}

/** One token bucket per identifier. Idle buckets are removed once fully refilled. */
export class RateLimiter {
  private readonly buckets = new Map<string, Bucket>();
  private readonly refillRate: number;
  private readonly sweepInterval: ReturnType<typeof setInterval>;

  constructor(
    private readonly capacity: number,
    windowMs: number,
    private readonly now = Date.now,
  ) {
    this.refillRate = capacity / windowMs;
    this.sweepInterval = setInterval(() => {
      const cutoff = this.now() - windowMs;
      for (const [id, bucket] of this.buckets) {
        if (bucket.lastRefill <= cutoff) this.clear(id);
      }
    }, 300_000);
  }

  private available(identifier: string, now: number): number {
    const bucket = this.buckets.get(identifier);
    if (!bucket) return this.capacity;
    return Math.min(this.capacity, bucket.tokens + (now - bucket.lastRefill) * this.refillRate);
  }

  tryConsume(identifier: string): boolean {
    const now = this.now();
    const tokens = this.available(identifier, now);
    const allowed = tokens >= 1;
    this.buckets.set(identifier, { tokens: allowed ? tokens - 1 : tokens, lastRefill: now });
    return allowed;
  }

  /** Milliseconds to wait before retrying. */
  getRetryAfter(identifier: string): number {
    const tokens = this.available(identifier, this.now());
    return tokens >= 1 ? 0 : Math.ceil((1 - tokens) / this.refillRate);
  }

  clear(identifier: string): void {
    this.buckets.delete(identifier);
  }

  dispose(): void {
    clearInterval(this.sweepInterval);
    this.buckets.clear();
  }
}

/** Each family shares a quota. Unknown messages use the lobby allowance. */
export class ConnectionLimits {
  private readonly groups;

  constructor(now = Date.now) {
    this.groups = {
      game: new RateLimiter(60, 60_000, now),
      state: new RateLimiter(30, 60_000, now),
      lobby: new RateLimiter(10, 60_000, now),
      host: new RateLimiter(5, 60_000, now),
    };
  }

  private group(messageType: string) {
    switch (messageType) {
      case 'game_command':
        return this.groups.game;
      case 'update_state':
      case 'game_state_update':
      case 'deployment_ready':
        return this.groups.state;
      case 'kick_player':
      case 'start_game':
        return this.groups.host;
      case 'reconnect':
        return null;
      default:
        return this.groups.lobby;
    }
  }

  check(connectionId: string, messageType: string) {
    const group = this.group(messageType);
    if (!group || group.tryConsume(connectionId)) return;
    return { type: 'rate_limit_exceeded', messageType, retryAfter: group.getRetryAfter(connectionId) };
  }

  clear(connectionId: string): void {
    for (const group of Object.values(this.groups)) group.clear(connectionId);
  }

  dispose(): void {
    for (const group of Object.values(this.groups)) group.dispose();
  }
}
