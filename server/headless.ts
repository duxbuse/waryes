import { closeSync, openSync, realpathSync, writeFileSync } from 'node:fs';
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { parseArgs } from 'node:util';
import { createInterface } from 'node:readline';
import { z } from 'zod';
import { GamePhase } from '@shared/core/GamePhase';
import { getMatchRules } from '@shared/simulation/MatchRules';
import { STARTER_DECKS } from '@shared/data/starterDecks';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import type { SkirmishSimulation } from '@shared/simulation/SkirmishSimulation';
import { benchmark } from './headless/benchmark';
import { validateMaps } from './headless/maps';
import { loadGameData } from './game/ServerDataLoader';
import { createHeadlessSkirmish, deckId, mapSize, matchRequest, positive, request, runMatch, seed, sessionRequest } from './headless/match';
import { runTournament, tournamentRequest } from './headless/tournament';

// SpawnUnit belongs to deployment. DigIn has no handler in the simulation.
const battleCommands = Object.values(CommandType).filter((id): id is CommandType =>
  typeof id === 'number' && id !== CommandType.SpawnUnit && id !== CommandType.DigIn);

const help = `Headless Mode · bun run headless
Send one JSON object per line. Each reply echoes the optional requestId.
Run bun run headless -- --record orders.ndjson to save inputs to a new file.
Replay with bun run headless < orders.ndjson and redirect stdout to save replies.

start_session auto-deploys both decks. The battle starts at tick 1.
Defaults are seed 42, mapSize xl, mode agent-vs-ai and difficulty Medium.
Conquest sizes are large (10 km), xl (100 km) and xxl (125 km).
A held zone earns pointsPerTick VP every map.tickSeconds.
Use objectiveX and objectiveZ to reach its flag. The rectangle is centred on x and z.
Legacy small and medium fixtures are still accepted. AI difficulty is Easy, Medium or Hard.
Set playerDeck and enemyDeck to default_deck or one of
${STARTER_DECKS.map(d => d.id).join(', ')}.

For custom decks, supply an Armoury deck object instead of an ID in playerDeck,
enemyDeck or the tournament decks array. Give each deck a distinct, non-starter ID.
  {"action":"run_match","playerDeck":{"id":"watch","name":"Watch","divisionId":"sdf_101st_airborne","units":[{"unitId":"sdf_stormtrooper","veterancy":1,"quantity":6,"transportId":"sdf_transport_truck"}]}}

Set transportId on each squad to a mount allowed by its division. A single card
provides the squad and vehicle together. The squad arrives aboard the vehicle.
Use passengerTypes in the owner snapshot and Unload on the vehicle ID.
SellTransport returns an empty unarmed vehicle to a friendly entry for a refund.
Stop cancels its return. Friendly units share sight of detected enemies.

Use two-agent to control both sides or ai-vs-ai to observe them.
Set playerId to player (default) or enemy on command, step or snapshot.
Steps advance the whole battle.
Commands go into the next tick. Omit command.tick or pass the current tick.
Inspect the snapshot after stepping for outcomes.
Use GameCommand fields from shared/src/multiplayer/CommandProtocol.ts.
${battleCommands.map(id => id + ' ' + CommandType[id]).join(', ')}

{"action":"start_session","seed":42}
{"action":"command","command":{"type":1,"unitIds":["player_0"],"targetX":0,"targetZ":0}}
{"action":"step","ticks":60}
{"action":"snapshot"}
{"action":"quit"}

Independent jobs leave any open session unchanged.
  {"action":"run_match","seed":42,"count":2,"ticks":600,"playerDifficulty":"Easy","enemyDifficulty":"Hard"}
  {"action":"tournament","seeds":[42,43],"workers":4}
  {"action":"validate_maps","mapSize":"large","count":10}
  {"action":"benchmark","local":true}

run_match plays AI vs AI until the map’s time limit plus overtime by default. Each side can override
difficulty. A count above 1 runs consecutive seeds and adds a batch summary.
tournament mirrors each starter pairing on each seed with Medium AI. Supply decks
to limit the field. Up to four workers run by default, capped by available CPUs.
Save the tournament output and set resume to that file path to continue.
The match_completed lines are followed by tournament_completed standings.
Exit status 1 flags win rates below 33% or map issues. Invalid jobs exit 2.`;

const playerId = z.enum(['player', 'enemy']).default('player');
const action = z.discriminatedUnion('action', [
  sessionRequest, tournamentRequest, matchRequest.extend({ count: positive.default(1) }),
  request.extend({ action: z.literal('benchmark'), local: z.boolean().default(false) }),
  request.extend({ action: z.literal('validate_maps'), mapSize, seed: seed.default(42), count: positive.default(1) }),
  request.extend({ action: z.literal('snapshot'), playerId }),
  request.extend({ action: z.literal('step'), ticks: positive, playerId }),
  request.extend({
    action: z.literal('command'), playerId,
    command: z.object({
      type: z.nativeEnum(CommandType).refine(id => battleCommands.includes(id), 'Unsupported battle command'),
      unitIds: z.array(z.string().min(1)).nonempty(),
      playerId: z.string().optional(), tick: z.number().int().optional(), queue: z.boolean().optional(),
    }).passthrough(),
  }),
  request.extend({ action: z.literal('help') }),
  request.extend({ action: z.literal('quit') }),
]);

function reject(message: string) {
  return { type: 'action_rejected', message };
}

class Session {
  match?: SkirmishSimulation;
  private mode?: z.infer<typeof sessionRequest>['mode'];

  async handle(input: z.infer<typeof action>, emit: (message: object) => void) {
    if (input.action === 'help') return { type: 'help', help };
    if (input.action === 'quit') return { type: 'session_ended' };
    if (input.action === 'benchmark') return { type: 'benchmark_completed', samples: benchmark(input.local) };
    if (input.action === 'validate_maps')
      return { type: 'maps_validated', reports: validateMaps(input.mapSize, input.count, input.seed) };
    if (input.action === 'tournament') return runTournament(input, emit);
    if (input.action === 'run_match') {
      if (input.count === 1) return runMatch(input);
      if (!Number.isSafeInteger(input.seed + (input.count - 1))) return reject('Invalid seed range');
      const outcomes: Record<string, number> = {};
      for (let i = 0; i < input.count; i++) {
        const report = await runMatch({ ...input, seed: input.seed + i });
        outcomes[report.outcome] = (outcomes[report.outcome] ?? 0) + 1;
        emit(report);
      }
      return { type: 'batch_completed', outcomes };
    }
    if (input.action === 'start_session') {
      const { match, map, players } = await createHeadlessSkirmish(input);
      this.match?.game.dispose();
      this.match = match;
      this.mode = input.mode;
      const { width, height, biome, captureZones, resupplyPoints } = map;
      const rules = getMatchRules(map.size, {}, captureZones);
      return {
        type: 'session_started', seed: map.seed, mapSize: map.size, mode: input.mode,
        playerDeck: deckId(input.playerDeck), enemyDeck: deckId(input.enemyDeck), difficulty: input.difficulty,
        playerDifficulty: players[0]!.difficulty, enemyDifficulty: players[1]!.difficulty,
        map: { width, height, biome, captureZones, resupplyPoints,
          tickSeconds: rules.tickSeconds, victoryPoints: rules.victoryPoints }, snapshot: match.snapshot(),
      };
    }

    const match = this.match;
    if (!match) return reject('Start a session first');
    const { playerId } = input;
    if (playerId === 'enemy' && this.mode === 'agent-vs-ai') return reject('Enemy is controlled by the AI');
    if (input.action === 'snapshot') return match.snapshot(playerId);
    const tick = match.game.getTick();
    if (input.action === 'step') {
      match.step(input.ticks);
      const snapshot = match.snapshot(playerId);
      return { type: 'step_completed', ticks: snapshot.tick - tick, tick: snapshot.tick, snapshot };
    }

    if (this.mode === 'ai-vs-ai') return reject('Both sides are controlled by AI');
    const { command } = input;
    if (command.playerId !== undefined && command.playerId !== playerId) return reject('Conflicting playerId');
    if (command.tick !== undefined && command.tick !== tick) return reject('Current tick is ' + tick);
    if (match.game.phase !== GamePhase.Battle || !match.game.receiveCommand({ ...command, playerId, tick })) {
      return reject('Command rejected by simulation');
    }
    return { type: 'command_queued', tick, playerId };
  }
}

function openRecording(path: string) {
  const file = resolve(path);
  const parent = realpathSync(dirname(file));
  const fromRoot = relative(process.cwd(), parent);
  if (fromRoot === '..' || fromRoot.startsWith('..' + sep) || isAbsolute(fromRoot)) {
    throw new Error('The recording must be inside the current workspace');
  }
  return openSync(join(parent, basename(file)), 'wx', 0o600);
}

async function run(record?: string) {
  const fd = record === undefined ? undefined : openRecording(record);
  await loadGameData();
  const session = new Session();
  const reader = createInterface({ input: process.stdin, crlfDelay: Infinity, terminal: false });
  try {
    for await (const line of reader) {
      if (!line.trim()) continue;
      if (fd !== undefined) writeFileSync(fd, line + '\n');
      let raw;
      try {
        raw = JSON.parse(line);
      } catch {
        process.stdout.write(JSON.stringify(reject('Invalid JSON')) + '\n');
        continue;
      }
      const requestId = typeof raw?.requestId === 'string' ? raw.requestId : undefined;
      const emit = (message: object) => process.stdout.write(JSON.stringify({ ...message, requestId }) + '\n');
      const parsed = action.safeParse(raw);
      const reply = parsed.success ? await session.handle(parsed.data, emit) : reject(parsed.error.issues[0]!.message);
      emit(reply);
      if (reply.type === 'action_rejected' && ['tournament', 'run_match', 'validate_maps', 'benchmark'].includes(raw?.action))
        process.exitCode = 2;
      if (('standings' in reply && reply.standings.some(row => row.belowFloor)) ||
          ('reports' in reply && reply.reports?.some(report => report.issues.length))) process.exitCode ||= 1;
      if (reply.type === 'session_ended') break;
    }
  } finally {
    if (fd !== undefined) closeSync(fd);
    reader.close();
    session.match?.game.dispose();
  }
}

if (import.meta.main) {
  console.log = console.info = console.error;
  const args = process.argv.slice(2);
  if (args[0] === '--') args.shift();
  const { values } = parseArgs({ args, options: {
    help: { type: 'boolean', short: 'h' }, record: { type: 'string' },
  } });
  if (values.help) process.stdout.write(help + '\n');
  else await run(values.record);
}
