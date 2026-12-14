import { expect, it } from 'bun:test';
import { existsSync, mkdtempSync, readFileSync, rmSync, symlinkSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join } from 'node:path';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import type { AuthoritativeStateSnapshot } from '@shared/multiplayer/AuthoritativeState';

const start = { action: 'start_session', mode: 'agent-vs-ai', mapSize: 'small', seed: 42 };
const step = (ticks: number) => ({ action: 'step', ticks });
const move = (playerId = 'player') => ({
  action: 'command', playerId,
  command: { type: CommandType.Move, unitIds: [playerId + '_0'], targetX: 0, targetZ: 0 },
});

async function run(input: (object | string)[], args: string[] = []) {
  const proc = Bun.spawn([process.execPath, 'headless.ts', ...args], {
    cwd: import.meta.dir + '/..',
    stdin: new Blob(input.map(line => (typeof line === 'string' ? line : JSON.stringify(line)) + '\n')),
    stdout: 'pipe', stderr: 'pipe',
  });
  const [code, stdout, stderr] = await Promise.all([
    proc.exited, new Response(proc.stdout).text(), new Response(proc.stderr).text(),
  ]);
  return { code, stdout, stderr };
}

async function play(input: (object | string)[], args?: string[]) {
  const { code, stdout, stderr } = await run(input, args);
  expect(code, stderr).toBe(0);
  const replies = stdout.trim().split('\n').map(line => JSON.parse(line));
  expect(replies).toHaveLength(input.length);
  return replies;
}

function distanceToTarget(snapshot: AuthoritativeStateSnapshot) {
  const { x, z } = snapshot.visibleUnits.find(u => u.id === snapshot.playerId + '_0')!;
  return Math.hypot(x, z);
}

it('starts in live battle, moves a deployed unit and lets the skirmish AI capture and score', async () => {
  const [opened, queued, moved, end, stopped, denied] = await play([
    start, move(), step(60), step(40000), step(1), move(),
  ]);
  expect(opened.snapshot).toMatchObject({ tick: 1, publicState: { phase: 'battle' }, playerId: 'player' });
  expect(queued).toMatchObject({ type: 'command_queued', tick: 1 });
  expect(moved).toMatchObject({ ticks: 60, tick: 61 });
  expect(distanceToTarget(moved.snapshot)).toBeLessThan(distanceToTarget(opened.snapshot) - 5);
  expect(end.ticks).toBe(end.tick - moved.tick);
  expect(end.snapshot.result).toMatchObject({ winner: 'enemy', reason: 'time_limit', duration: 600 });
  expect(end.snapshot.publicState.score.enemy).toBeGreaterThan(0);
  expect(stopped.ticks).toBe(0);
  expect(stopped.snapshot).toEqual(end.snapshot);
  expect(denied.type).toBe('action_rejected');
}, 30000);

const manual = { ...start, mode: 'two-agent' };
const enemyView = { action: 'snapshot', playerId: 'enemy' };

it('uses the requested decks and keeps both agents in control of their own side', async () => {
  const enemyDeck = 'starter_vanguard_1st_veteran';
  const [opened, before, idle, waiting, one, two, after, enemy] = await play([
    { ...manual, enemyDeck }, enemyView, step(1200), enemyView, move(), move('enemy'), step(60), enemyView,
  ]);
  expect(opened.snapshot.visibleUnits.every((u: { team: string }) => u.team === 'player')).toBe(true);
  expect(before).toMatchObject({ type: 'state_snapshot', playerId: 'enemy', team: 'enemy' });
  expect(before.visibleUnits.every((u: { team: string }) => u.team === 'enemy')).toBe(true);
  expect(before.reinforcement.remainingByUnitType).not.toEqual(opened.snapshot.reinforcement.remainingByUnitType);
  expect(idle.snapshot.publicState.score).toEqual({ player: 0, enemy: 0 });
  expect(one).toMatchObject({ type: 'command_queued', playerId: 'player' });
  expect(two).toMatchObject({ type: 'command_queued', playerId: 'enemy' });
  expect(distanceToTarget(after.snapshot)).toBeLessThan(distanceToTarget(idle.snapshot) - 5);
  expect(distanceToTarget(enemy)).toBeLessThan(distanceToTarget(waiting) - 5);
});

it('rejects invalid inputs, hidden targets and attempts to control the AI without advancing time', async () => {
  const bad = [
    'not JSON', 'null', { action: 'create_lobby' }, step(-1), step(1.5), { ...start, playerDeck: 'missing' },
    { ...move(), command: { ...move().command, tick: 90 } },
    move('enemy'), enemyView, { ...move(), command: { ...move('enemy').command, playerId: 'enemy' } },
    ...[
      { type: CommandType.DigIn, unitIds: ['player_0'] },
      { type: 999, unitIds: ['player_0'] }, { type: CommandType.Move, unitIds: ['player_0'] },
      { type: CommandType.Stop, unitIds: ['enemy_0'] }, { type: CommandType.Stop, unitIds: [] },
      { type: CommandType.Attack, unitIds: ['player_0'], targetUnitId: 'enemy_0' },
    ].map(command => ({ action: 'command', command })),
  ];
  const replies = await play([start, ...bad, { action: 'snapshot', requestId: 'still-playing' }, { action: 'quit' }]);
  expect(replies.slice(1, -2).map(r => r.type)).toEqual(bad.map(() => 'action_rejected'));
  expect(replies.at(-2)).toEqual({ ...replies[0].snapshot, requestId: 'still-playing' });
  expect(replies.at(-1).type).toBe('session_ended');
});

it('spends real stock and delivers the reinforcement only after its travel delay', async () => {
  const order = (point: string) => ({
    action: 'command', command: {
      type: CommandType.QueueReinforcement, unitIds: [point], unitType: 'sdf_trooper',
    },
  });
  const [opened, funded, denied, queued, paid, waiting, delivered] = await play([
    manual, step(600), order('enemy_resupply_0'), order('player_resupply_0'), step(1), step(179), step(1),
  ]);
  expect(opened.map.resupplyPoints).toContainEqual(expect.objectContaining({ id: 'player_resupply_0', team: 'player' }));
  expect(denied.type).toBe('action_rejected');
  expect(queued.type).toBe('command_queued');
  const wallet = funded.snapshot.reinforcement;
  expect(paid.snapshot.reinforcement.credits).toBeLessThan(wallet.credits);
  expect(paid.snapshot.reinforcement.remainingByUnitType.sdf_trooper).toBe(wallet.remainingByUnitType.sdf_trooper - 1);
  const original = opened.snapshot.visibleUnits.map((u: { id: string }) => u.id);
  expect(waiting.snapshot.visibleUnits.map((u: { id: string }) => u.id)).toEqual(original);
  expect(delivered.snapshot.visibleUnits.filter((u: { id: string }) => !original.includes(u.id)))
    .toMatchObject([{ unitType: 'sdf_trooper', ownerId: 'player' }]);
});

it('replays a recorded input stream with identical snapshots and replies', async () => {
  const root = mkdtempSync(join(import.meta.dir, 'headless-record-'));
  const path = join(root, 'orders.ndjson');
  try {
    const input = [start, move(), step(600), { action: 'snapshot' }, { action: 'quit' }];
    const first = await play(input, ['--record', path]);
    const lines = readFileSync(path, 'utf8').trim().split('\n');
    expect(lines.map(line => JSON.parse(line))).toEqual(input);
    expect(await play(lines)).toEqual(first);
    expect((await run([], ['--record', path])).code).not.toBe(0);
    expect(readFileSync(path, 'utf8').trim().split('\n')).toEqual(lines);
  } finally {
    rmSync(root, { recursive: true });
  }
}, 15000);

it('blocks recording outside the workspace, including through a directory symlink', async () => {
  const outside = mkdtempSync(join(tmpdir(), 'headless-record-'));
  const root = mkdtempSync(join(import.meta.dir, 'headless-record-'));
  try {
    symlinkSync(outside, join(root, 'link'));
    for (const dir of [outside, join(root, 'link')]) {
      const { code, stderr } = await run([], ['--record', join(dir, 'out.ndjson')]);
      expect(code).not.toBe(0);
      expect(stderr).toContain('workspace');
      expect(existsSync(join(outside, 'out.ndjson'))).toBe(false);
    }
  } finally {
    rmSync(root, { recursive: true });
    rmSync(outside, { recursive: true });
  }
});

it('prints runnable examples for the current protocol', async () => {
  const { stdout, code } = await run([], ['--help']);
  expect(code).toBe(0);
  const examples = stdout.split('\n').filter(line => line.startsWith('{'));
  expect(examples.length).toBeGreaterThan(3);
  const replies = await play(examples);
  expect(replies.map(reply => reply.type)).toEqual([
    'session_started', 'command_queued', 'step_completed', 'state_snapshot', 'session_ended',
  ]);
});

it('runs both AI commanders with their own budgets and permits observation without taking control', async () => {
  const settings = { seed: 42, playerDifficulty: 'Easy', enemyDifficulty: 'Hard' };
  const [opened, other, denied, blocked, advanced, report, again] = await play([
    { ...start, ...settings, mode: 'ai-vs-ai' }, enemyView, move(), move('enemy'), step(600),
    { action: 'run_match', ...settings, ticks: 600, requestId: 'same' }, { action: 'snapshot' },
  ]);
  expect(opened.mode).toBe('ai-vs-ai');
  expect(other.team).toBe('enemy');
  expect([denied.type, blocked.type]).toEqual(['action_rejected', 'action_rejected']);
  expect(report).toMatchObject({
    type: 'match_completed', requestId: 'same', seed: 42, ticks: 600, seconds: 10,
    finished: false, outcome: 'budget', invalidPositionTicks: 0,
    player: { difficulty: 'Easy' }, enemy: { difficulty: 'Hard' },
  });
  expect(report.player.openingCost + report.player.openingCredits).toBe(600);
  expect(report.enemy.openingCost + report.enemy.openingCredits).toBe(1000);
  expect(report.player.deployed).toBe(opened.snapshot.visibleUnits.length);
  expect(report.enemy.deployed).toBe(other.visibleUnits.length);
  expect(report.score).toEqual(advanced.snapshot.publicState.score);
  expect(report.player.credits).toBe(advanced.snapshot.reinforcement.credits);
  expect(again).toEqual(advanced.snapshot);
}, 15000);

it('reports a repeatable range of AI matches and keeps unfinished games separate from draws', async () => {
  const match = { action: 'run_match', seed: 45, ticks: 300, enemyDeck: 'starter_vanguard_1st_veteran' };
  const { stdout, code, stderr } = await run([{ ...match, count: 2, requestId: 'batch' }, match]);
  expect(code, stderr).toBe(0);
  const [first, second, total, replay] = stdout.trim().split('\n').map(line => JSON.parse(line));
  expect(first).toMatchObject({
    seed: 45, ticks: 300, seconds: 5, finished: false, outcome: 'budget', requestId: 'batch',
    player: { difficulty: 'Medium', deck: 'default_deck' }, enemy: { difficulty: 'Medium', deck: match.enemyDeck },
  });
  expect(second).toMatchObject({ seed: 46, requestId: 'batch' });
  expect(total).toMatchObject({ type: 'batch_completed', outcomes: { budget: 2 }, requestId: 'batch' });
  expect({ ...replay, requestId: 'batch' }).toEqual(first);
}, 20000);

it('rejects invalid batches and tournament settings before starting simulations', async () => {
  const bad = [
    ...[{ count: -1 }, { seed: Number.MAX_SAFE_INTEGER, count: 2 }, { enemyDifficulty: 'bad' }, { playerDeck: 'bad' }]
      .map(args => ({ action: 'run_match', ticks: 1, ...args })),
    ...[{}, { seeds: [] }, { seeds: [1, 1] }, { seeds: ['1'] }, { seeds: [1], mapSize: 'huge' },
      { seeds: [1], workers: 0 }, { seeds: [1], decks: ['bad', 'bad'] }].map(args => ({ action: 'tournament', ...args })),
  ];
  const { code, stdout } = await run([...bad, { action: 'quit' }]);
  expect(code).toBe(2);
  expect(stdout.trim().split('\n').map(line => JSON.parse(line).type))
    .toEqual([...bad.map(() => 'action_rejected'), 'session_ended']);
});

it('plays both sides in parallel, streams reusable results and checks the 33% floor on resume', async () => {
  const decks = ['starter_sdf_7th_mechanized', 'starter_vanguard_1st_veteran'];
  const tournament = { action: 'tournament', seeds: [42], decks, workers: 2, requestId: 'duel' };
  const { stdout, code, stderr } = await run([tournament]);
  const rows = stdout.trim().split('\n').map(line => JSON.parse(line));
  expect(rows, stderr).toHaveLength(3);
  const summary = rows.pop();
  expect(summary).toMatchObject({
    type: 'tournament_completed', matches: 2, workers: Math.min(2, availableParallelism()), resumed: 0,
  });
  expect(rows.map(r => [r.player.deck, r.enemy.deck])).toEqual([decks, [...decks].reverse()]);
  for (const row of rows) expect(row).toMatchObject({ type: 'match_completed', finished: true, requestId: 'duel' });
  expect(summary.standings.map((row: { played: number }) => row.played)).toEqual([2, 2]);
  expect(code).toBe(summary.standings.some((row: { belowFloor: boolean }) => row.belowFloor) ? 1 : 0);

  const dir = mkdtempSync(join(tmpdir(), 'headless-duel-'));
  const resume = join(dir, 'matches.ndjson');
  try {
    const job = { ...tournament, resume };
    expect((await run([job])).code).toBe(2);
    for (const resumed of [2, 1]) {
      const saved = resumed === 2 ? stdout + '{"type":"session_ended"}\n' : JSON.stringify({ ...rows[1], type: undefined, requestId: undefined });
      await Bun.write(resume, saved);
      const replay = await run([job]);
      expect(replay.code).toBe(code);
      expect(replay.stdout.trim().split('\n').map(line => JSON.parse(line)))
        .toEqual([...rows, { ...summary, workers: 2 - resumed, resumed }]);
    }
  } finally {
    rmSync(dir, { recursive: true });
  }
}, 60000);

it('audits the same seed sample and benchmarks local and server ticks through Headless Mode', async () => {
  const [maps, local, server] = await play([
    { action: 'validate_maps', count: 2 }, { action: 'benchmark', local: true }, { action: 'benchmark' },
  ]);
  expect(maps.reports).toMatchObject([{ seed: 42, issues: [] }, { seed: 79235, issues: [] }]);
  expect(local.samples).toHaveLength(5);
  const checks = (s: { checksum: number; visible: number }) => [s.checksum, s.visible];
  expect(local.samples.map(checks)).toEqual(server.samples.map(checks));
  expect(local.samples[0].visible).toBeGreaterThan(0);
}, 20000);
