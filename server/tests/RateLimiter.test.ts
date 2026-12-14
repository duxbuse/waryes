import { afterEach, beforeEach, describe, expect, it } from 'bun:test';
import { ConnectionLimits } from '../RateLimiter';

describe('WebSocket rate limiting', () => {
  let limits: ConnectionLimits;
  let now: number;

  beforeEach(() => {
    now = 0;
    limits = new ConnectionLimits(() => now);
  });
  afterEach(() => {
    limits.dispose();
  });

  it.each([
    [10, ['create_lobby', 'join_lobby', 'leave_lobby', 'forfeit_match', 'unknown']],
    [60, ['game_command']],
    [30, ['update_state', 'deployment_ready', 'game_state_update']],
    [5, ['kick_player', 'start_game']],
  ] as const)('shares the %i/minute allowance across the same message group', (quota, types) => {
    for (let i = 0; i < quota; i++) expect(limits.check('host', types[0])).toBeUndefined();
    for (const messageType of types) {
      expect(limits.check('host', messageType)).toEqual({
        type: 'rate_limit_exceeded', messageType, retryAfter: 60_000 / quota,
      });
    }
    expect(limits.check('guest', types[0])).toBeUndefined();
    expect(limits.check('host', 'reconnect')).toBeUndefined();
    limits.clear('host');
    expect(limits.check('host', types[0])).toBeUndefined();
  });

  it('admits normal traffic, separates unrelated actions and refills on the advertised boundary', () => {
    for (let i = 0; i < 10; i++) expect(limits.check('host', 'create_lobby')).toBeUndefined();
    expect(limits.check('host', 'create_lobby')?.retryAfter).toBe(6000);
    expect(limits.check('host', 'game_command')).toBeUndefined();
    now = 3000;
    expect(limits.check('host', 'create_lobby')?.retryAfter).toBe(3000);
    now = 6000;
    expect(limits.check('host', 'create_lobby')).toBeUndefined();
    expect(limits.check('host', 'create_lobby')?.retryAfter).toBe(6000);
  });
});
