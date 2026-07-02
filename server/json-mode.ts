import * as THREE from 'three';
import { mkdirSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline/promises';
import { dirname, isAbsolute, relative, resolve } from 'node:path';
import { GamePhase } from '@shared/core/GamePhase';
import type { CaptureZone, DeckData } from '@shared/data/types';
import { CommandType, type GameCommand } from '@shared/multiplayer/CommandProtocol';
import type { SimUnit } from '@shared/simulation/SimUnit';
import { ManualAuthoritativeSessionRunner } from './game/ManualAuthoritativeSessionRunner';
import { buildOpponentCommands } from './game/JsonModeOpponentAI';
import { getUnitById, loadGameData } from './game/ServerDataLoader';

type JsonModeAction =
  | 'help'
  | 'quit'
  | 'start_session'
  | 'create_lobby'
  | 'join_lobby'
  | 'set_player_ready'
  | 'start_multiplayer_session'
  | 'disconnect_player'
  | 'reconnect_player'
  | 'snapshot'
  | 'step'
  | 'wait'
  | 'queue_reinforcement'
  | 'move'
  | 'attack'
  | 'unload'
  | 'stop'
  | 'set_detail_profile'
  | 'raw_command';

type JsonModeProfile = 'summary' | 'gameplay' | 'diagnostic';
type JsonModeDetailCategory = 'combat' | 'movement' | 'economy' | 'visibility' | 'commands' | 'rng' | 'performance';
type JsonModeView = 'player' | 'observer' | 'omniscient';
type JsonModeSessionMode = 'agent-vs-ai' | 'two-agent';
type JsonModeMapSize = 'small' | 'medium' | 'large';
type JsonModeScenarioFixture = 'movement_ready' | 'attack_duel' | 'reinforcement_ready' | 'transport_loaded' | 'capture_zone_race' | 'near_victory' | 'reconnect_ready';

interface JsonModeMessage {
  requestId?: string;
  action?: string;
  playerId?: string;
}

interface JsonModeCliOptions {
  help: boolean;
  recordPath: string | null;
}

interface TranscriptStartedMessage {
  type: 'transcript_started';
  cwd: string;
  pid: number;
  recordPath: string;
  startedAt: string;
}

interface HelpResponse {
  type: 'help';
  requestId?: string;
  modes: readonly string[];
  observationViews: readonly string[];
  options: readonly string[];
  actions: readonly string[];
  scenarioFixtures: readonly string[];
  eventDetailProfiles: readonly string[];
  eventDetailCategories: readonly string[];
  requestCorrelation: string;
  rejectionBehavior: string;
  recording: string;
  examples: readonly string[];
}

interface SnapshotResponse {
  type: 'state_snapshot';
  requestId?: string;
  view: JsonModeView;
  playerId?: string;
  checksum?: number | null;
  [key: string]: unknown;
}

interface JsonModeLobbyPlayer {
  id: string;
  name: string;
  team: 'player' | 'enemy';
  deckId: string;
  isReady: boolean;
}

interface JsonModeLobbyState {
  lobbyCode: string;
  mapSize: JsonModeMapSize;
  mapSeed: number;
  players: Map<string, JsonModeLobbyPlayer>;
}

type SerializedUnit = {
  id: string;
  unitType: string;
  team: 'player' | 'enemy';
  ownerId: string;
  x: number;
  y: number;
  z: number;
  health: number;
  morale: number;
  rotationY: number;
};

interface SyntheticResupplyPoint {
  id: string;
  x: number;
  z: number;
  team: 'player' | 'enemy';
  radius: number;
  capacity: number;
  isActive: boolean;
  direction: number;
}

interface SyntheticScenarioSetup {
  playerPosition: { x: number; y: number; z: number };
  enemyPosition: { x: number; y: number; z: number };
  hiddenEnemyPosition: { x: number; y: number; z: number };
  resupplyPoints: readonly SyntheticResupplyPoint[];
  captureZone?: {
    owner: 'neutral' | 'player' | 'enemy';
    captureProgress: number;
    pointsPerTick: number;
  };
  score?: {
    player: number;
    enemy: number;
  };
}

interface SessionStartedResponse {
  type: 'session_started';
  requestId?: string;
  mode: JsonModeSessionMode;
  mapSize: JsonModeMapSize;
  seed: number;
  detail: {
    profile: JsonModeProfile;
    categories: readonly string[];
    scenario?: JsonModeScenarioFixture;
  };
  playerId: string;
  opponentId: string;
  lobbyCode?: string;
  snapshot: SnapshotResponse;
  playerSnapshots?: readonly SnapshotResponse[];
  players?: readonly JsonModeLobbyPlayer[];
  scenario?: JsonModeScenarioFixture;
  controlledUnitIds: readonly string[];
  enemyUnitIds: readonly string[];
  resupplyPointIds: readonly string[];
}

interface ActionAcceptedResponse {
  type: 'action_accepted';
  requestId?: string;
  tick: number;
  action: JsonModeAction;
}

interface StepCompletedResponse {
  type: 'step_completed' | 'wait_completed';
  requestId?: string;
  ticks: number;
  tick: number;
  phase: GamePhase;
  publicState: unknown;
  checksum: number | null;
}

interface DetailProfileResponse {
  type: 'detail_profile_set';
  requestId?: string;
  profile: JsonModeProfile;
  categories: readonly string[];
}

interface JsonModeStateDigest {
  tick: number;
  phase: GamePhase;
  score: { player: number; enemy: number };
  captureZones: Array<{
    id: string;
    owner: 'neutral' | 'player' | 'enemy';
    captureProgress: number;
    pointsPerTick: number;
    objectiveType?: string;
    isContested: boolean;
  }>;
  units: SerializedUnit[];
  economy: {
    playerCredits: number;
    enemyCredits: number;
  };
  rngState: number;
}

type StableCommandResult =
  | { accepted: GameCommand }
  | { rejected: string; message: string; tick: number };

const modes = ['agent-vs-ai', 'two-agent'] as const;
const observationViews = ['player', 'observer', 'omniscient'] as const;
const options = ['--help', '--record <path>'] as const;
const actions = [
  'help',
  'start_session',
  'create_lobby',
  'join_lobby',
  'set_player_ready',
  'start_multiplayer_session',
  'disconnect_player',
  'reconnect_player',
  'snapshot',
  'step',
  'wait',
  'queue_reinforcement',
  'move',
  'attack',
  'unload',
  'stop',
  'set_detail_profile',
  'raw_command',
  'quit',
] as const satisfies readonly JsonModeAction[];
const eventDetailProfiles = ['summary', 'gameplay', 'diagnostic'] as const;
const eventDetailCategories = ['combat', 'movement', 'economy', 'visibility', 'commands', 'rng', 'performance'] as const;
const scenarioFixtures = ['movement_ready', 'attack_duel', 'reinforcement_ready', 'transport_loaded', 'capture_zone_race', 'near_victory', 'reconnect_ready'] as const satisfies readonly JsonModeScenarioFixture[];
const examples = [
  'bun run json-mode -- --help',
  '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":12345}',
  '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0001","playerId":"host","playerName":"Host","mapSize":"small","seed":42}',
  '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0001","playerId":"guest","playerName":"Guest"}',
  '{"requestId":"ready-1","action":"set_player_ready","lobbyCode":"LIFE-0001","playerId":"host","ready":true}',
  '{"requestId":"start-2","action":"start_multiplayer_session","lobbyCode":"LIFE-0001","detail":{"profile":"gameplay","scenario":"movement_ready"}}',
  '{"requestId":"move-1","action":"move","unitIds":["unit_0"],"target":{"x":40,"z":12}}',
  '{"requestId":"snapshot-1","action":"snapshot","view":"player"}',
  'bun run json-mode -- --record .scratch/json-mode/runs/smoke.ndjson',
  '{"requestId":"quit-1","action":"quit"}',
] as const;

export const jsonModeHelpSpec = {
  modes,
  observationViews,
  options,
  actions,
  scenarioFixtures,
  eventDetailProfiles,
  eventDetailCategories,
  requestCorrelation: 'Every inbound action may include requestId, and two-agent command-bearing actions or lobby actions may also include playerId; direct responses echo requestId.',
  rejectionBehavior: 'Invalid or unauthorized actions emit action_rejected and keep the session alive.',
  recording: 'Stdout NDJSON is primary; use --record <path> for explicit transcript recording.',
  examples,
} as const;

let consoleLogRedirected = false;
let activeTranscriptRecorder: TranscriptRecorder | null = null;

class TranscriptRecorder {
  private readonly lines: string[] = [];

  constructor(readonly recordPath: string) {}

  append(serializedLine: string): void {
    this.lines.push(serializedLine);
  }

  finalize(): void {
    const output = this.lines.length > 0 ? `${this.lines.join('\n')}\n` : '';
    writeFileSync(this.recordPath, output, 'utf8');
  }
}

function redirectConsoleLogToStderr(): void {
  if (consoleLogRedirected) {
    return;
  }

  const stderrWrite = (prefix: string, args: unknown[]): void => {
    const rendered = args.map((arg) => {
      if (typeof arg === 'string') return arg;
      if (typeof arg === 'number' || typeof arg === 'boolean' || typeof arg === 'bigint') return String(arg);
      if (arg instanceof Error) return arg.stack ?? arg.message;
      try {
        return JSON.stringify(arg);
      } catch {
        return String(arg);
      }
    }).join(' ');

    process.stderr.write(`${prefix}${rendered}\n`);
  };

  console.log = (...args: unknown[]) => stderrWrite('', args);
  console.info = (...args: unknown[]) => stderrWrite('', args);
  consoleLogRedirected = true;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function getRequestId(message: JsonModeMessage): string | undefined {
  return typeof message.requestId === 'string' && message.requestId.length > 0
    ? message.requestId
    : undefined;
}

function writeLine(message: unknown): void {
  const serialized = JSON.stringify(message);
  activeTranscriptRecorder?.append(serialized);
  process.stdout.write(`${serialized}\n`);
}

function parseCliOptions(args: readonly string[]): JsonModeCliOptions {
  let help = false;
  let recordPath: string | null = null;

  for (let index = 0; index < args.length; index++) {
    const arg = args[index];
    if (arg === undefined) {
      continue;
    }

    if (arg === '--') {
      continue;
    }

    if (arg === '--help' || arg === '-h') {
      help = true;
      continue;
    }

    if (arg === '--record') {
      const next = args[index + 1];
      if (!next || next === '--' || next.startsWith('-')) {
        throw new Error('Missing path for --record');
      }

      recordPath = next;
      index += 1;
      continue;
    }

    if (arg.startsWith('--record=')) {
      const value = arg.slice('--record='.length);
      if (value.length === 0) {
        throw new Error('Missing path for --record');
      }

      recordPath = value;
      continue;
    }
  }

  return { help, recordPath };
}

function resolveRecordingPath(recordPath: string): string | null {
  const workspaceRoot = process.cwd();
  const resolvedPath = resolve(workspaceRoot, recordPath);
  const parentPath = dirname(resolvedPath);
  const relativeParent = relative(workspaceRoot, parentPath);

  if (resolvedPath === workspaceRoot) {
    return null;
  }

  if (relativeParent.startsWith('..') || isAbsolute(relativeParent)) {
    return null;
  }

  return resolvedPath;
}

function createTranscriptRecorder(recordPath: string): TranscriptRecorder {
  const resolvedPath = resolveRecordingPath(recordPath);
  if (!resolvedPath) {
    throw new Error(`Recording path must stay within the current workspace: ${recordPath}`);
  }

  mkdirSync(dirname(resolvedPath), { recursive: true });
  return new TranscriptRecorder(resolvedPath);
}

function emitTranscriptStarted(recordPath: string): void {
  const message: TranscriptStartedMessage = {
    type: 'transcript_started',
    cwd: process.cwd(),
    pid: process.pid,
    recordPath,
    startedAt: new Date().toISOString(),
  };

  writeLine(message);
}

function formatCliHelp(): string {
  return [
    'JSON Mode',
    'Usage: bun run json-mode [--help]',
    '',
    'Reads newline-delimited JSON actions from stdin and writes newline-delimited JSON responses to stdout.',
    '',
    'Supported modes:',
    `  - ${jsonModeHelpSpec.modes.join('\n  - ')}`,
    '',
    'Observation views:',
    `  - ${jsonModeHelpSpec.observationViews.join('\n  - ')}`,
    '',
    'Key options:',
    `  - ${jsonModeHelpSpec.options.join('\n  - ')}`,
    '',
    'Action vocabulary:',
    `  - ${jsonModeHelpSpec.actions.join('\n  - ')}`,
    '',
    'Scenario fixtures:',
    `  - ${jsonModeHelpSpec.scenarioFixtures.join('\n  - ')}`,
    '',
    'Event detail profiles:',
    `  - ${jsonModeHelpSpec.eventDetailProfiles.join('\n  - ')}`,
    '',
    'Event detail categories:',
    `  - ${jsonModeHelpSpec.eventDetailCategories.join('\n  - ')}`,
    '',
    'Request correlation:',
    `  - ${jsonModeHelpSpec.requestCorrelation}`,
    '',
    'Rejection behavior:',
    `  - ${jsonModeHelpSpec.rejectionBehavior}`,
    '',
    'Recording:',
    `  - ${jsonModeHelpSpec.recording}`,
    '',
    'Examples:',
    ...jsonModeHelpSpec.examples.map((example) => `  ${example}`),
  ].join('\n');
}

function buildHelpResponse(requestId?: string): HelpResponse {
  return {
    type: 'help',
    requestId,
    modes: jsonModeHelpSpec.modes,
    observationViews: jsonModeHelpSpec.observationViews,
    options: jsonModeHelpSpec.options,
    actions: jsonModeHelpSpec.actions,
    scenarioFixtures: jsonModeHelpSpec.scenarioFixtures,
    eventDetailProfiles: jsonModeHelpSpec.eventDetailProfiles,
    eventDetailCategories: jsonModeHelpSpec.eventDetailCategories,
    requestCorrelation: jsonModeHelpSpec.requestCorrelation,
    rejectionBehavior: jsonModeHelpSpec.rejectionBehavior,
    recording: jsonModeHelpSpec.recording,
    examples: jsonModeHelpSpec.examples,
  };
}

function buildRejectedResponse(
  requestId: string | undefined,
  code: string,
  message: string,
  tick: number,
): Record<string, unknown> {
  return {
    type: 'action_rejected',
    requestId,
    tick,
    code,
    message,
  };
}

function readString(value: unknown): string | undefined {
  return typeof value === 'string' && value.length > 0 ? value : undefined;
}

function readNumber(value: unknown): number | undefined {
  return typeof value === 'number' && Number.isFinite(value) ? value : undefined;
}

function readPositiveInteger(value: unknown): number | undefined {
  const numberValue = readNumber(value);
  return numberValue !== undefined && Number.isInteger(numberValue) && numberValue >= 0
    ? numberValue
    : undefined;
}

function readStringArray(value: unknown): string[] | undefined {
  if (!Array.isArray(value)) {
    return undefined;
  }

  const items: string[] = [];
  for (const entry of value) {
    if (typeof entry !== 'string' || entry.length === 0) {
      return undefined;
    }
    items.push(entry);
  }

  return items;
}

function readTargetPoint(value: unknown): { x: number; z: number } | undefined {
  if (!isRecord(value)) {
    return undefined;
  }

  const x = readNumber(value.x);
  const z = readNumber(value.z);
  if (x === undefined || z === undefined) {
    return undefined;
  }

  return { x, z };
}

function readProfile(value: unknown): JsonModeProfile | undefined {
  return value === 'summary' || value === 'gameplay' || value === 'diagnostic'
    ? value
    : undefined;
}

function readScenario(value: unknown): JsonModeScenarioFixture | undefined {
  return value === 'movement_ready' || value === 'attack_duel' || value === 'reinforcement_ready' || value === 'transport_loaded' || value === 'capture_zone_race' || value === 'near_victory' || value === 'reconnect_ready'
    ? value
    : undefined;
}

function readDetailCategories(value: unknown): JsonModeDetailCategory[] | undefined {
  if (!Array.isArray(value)) {
    return undefined;
  }

  const categories: JsonModeDetailCategory[] = [];
  for (const entry of value) {
    if (!eventDetailCategories.includes(entry as JsonModeDetailCategory)) {
      return undefined;
    }
    categories.push(entry as JsonModeDetailCategory);
  }

  return categories;
}

function readView(value: unknown): JsonModeView | undefined {
  return value === 'player' || value === 'observer' || value === 'omniscient'
    ? value
    : undefined;
}

function createDeck(id: string): DeckData {
  return {
    id,
    name: `${id} deck`,
    divisionId: 'division-alpha',
    activationPoints: 0,
    units: [],
  };
}

class JsonModeRuntime {
  private runner: ManualAuthoritativeSessionRunner | null = null;
  private activeLobby: JsonModeLobbyState | null = null;
  private broadcastCursor = 0;
  private lastStateDigest: JsonModeStateDigest | null = null;
  private detailProfile: JsonModeProfile = 'summary';
  private detailCategories: string[] = [];
  private scenario: JsonModeScenarioFixture | null = null;
  private sessionMode: JsonModeSessionMode | null = null;
  private startedLobbyCode: string | null = null;
  private reconnectPausedPlayerId: string | null = null;
  private controlledPlayerId = 'agent';
  private enemyPlayerId = 'enemy';
  private started = false;

  async handleLine(rawLine: string): Promise<boolean> {
    const line = rawLine.trim();
    if (line.length === 0) {
      return true;
    }

    let parsed: JsonModeMessage;
    try {
      parsed = JSON.parse(line) as JsonModeMessage;
    } catch {
      writeLine(buildRejectedResponse(undefined, 'invalid_json', 'Input line was not valid JSON', this.currentTick()));
      return true;
    }

    const action = parsed.action;
    const requestId = getRequestId(parsed);

    if (action === 'help') {
      writeLine(buildHelpResponse(requestId));
      return true;
    }

    if (action === 'quit') {
      this.dispose();
      writeLine({
        type: 'session_ended',
        requestId,
        tick: this.currentTick(),
        reason: 'quit',
      });
      return false;
    }

    if (action === 'start_session') {
      await this.handleStartSession(parsed, requestId);
      return true;
    }

    if (action === 'create_lobby') {
      this.handleCreateLobby(parsed, requestId);
      return true;
    }

    if (action === 'join_lobby') {
      this.handleJoinLobby(parsed, requestId);
      return true;
    }

    if (action === 'set_player_ready') {
      this.handleSetPlayerReady(parsed, requestId);
      return true;
    }

    if (action === 'start_multiplayer_session') {
      await this.handleStartMultiplayerSession(parsed, requestId);
      return true;
    }

    if (action === 'disconnect_player') {
      this.handleDisconnectPlayer(parsed, requestId);
      return true;
    }

    if (action === 'reconnect_player') {
      this.handleReconnectPlayer(parsed, requestId);
      return true;
    }

    if (action === 'snapshot') {
      this.handleSnapshot(parsed, requestId);
      return true;
    }

    if (action === 'step') {
      this.handleStep(parsed, requestId, 'step_completed');
      return true;
    }

    if (action === 'wait') {
      this.handleStep(parsed, requestId, 'wait_completed');
      return true;
    }

    if (action === 'queue_reinforcement') {
      this.handleQueueReinforcement(parsed, requestId);
      return true;
    }

    if (action === 'move') {
      this.handleMove(parsed, requestId);
      return true;
    }

    if (action === 'attack') {
      this.handleAttack(parsed, requestId);
      return true;
    }

    if (action === 'unload') {
      this.handleUnload(parsed, requestId);
      return true;
    }

    if (action === 'stop') {
      this.handleStop(parsed, requestId);
      return true;
    }

    if (action === 'set_detail_profile') {
      this.handleSetDetailProfile(parsed, requestId);
      return true;
    }

    if (action === 'raw_command') {
      this.handleRawCommand(parsed, requestId);
      return true;
    }

    writeLine(buildRejectedResponse(
      requestId,
      'unknown_action',
      typeof action === 'string' && action.length > 0
        ? `Unsupported action: ${action}`
        : 'Unsupported action: missing action',
      this.currentTick(),
    ));
    return true;
  }

  private async handleStartSession(message: JsonModeMessage, requestId?: string): Promise<void> {
    const raw = isRecord(message) ? message : {};
    if (this.started) {
      this.dispose();
    }
    this.activeLobby = null;
    this.startedLobbyCode = null;
    this.reconnectPausedPlayerId = null;
    this.controlledPlayerId = 'agent';
    this.enemyPlayerId = 'enemy';

    const mode = raw.mode;
    const mapSize = raw.mapSize;
    const seed = raw.seed;
    const detail = isRecord(raw.detail) ? raw.detail : undefined;
    const profile = detail ? readProfile(detail.profile) ?? 'summary' : 'summary';
    const categories = detail ? readDetailCategories(detail.categories) ?? [] : [];
    const scenario = detail ? readScenario(detail.scenario) : undefined;

    if (detail && detail.scenario !== undefined && !scenario) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'start_session requires a valid scenario fixture', this.currentTick()));
      return;
    }

    if (mode !== 'agent-vs-ai' && mode !== 'two-agent') {
      writeLine(buildRejectedResponse(requestId, 'invalid_mode', 'Unsupported session mode', this.currentTick()));
      return;
    }

    if (mapSize !== 'small' && mapSize !== 'medium' && mapSize !== 'large') {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'Session start requires a valid mapSize', this.currentTick()));
      return;
    }

    const seedValue = readNumber(seed);
    if (seedValue === undefined || !Number.isInteger(seedValue)) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'Session start requires an integer seed', this.currentTick()));
      return;
    }

    await loadGameData();

    const runner = new ManualAuthoritativeSessionRunner({
      lobbyCode: 'json-mode',
      mapSeed: seedValue,
      mapSize,
      players: [
        {
          id: this.controlledPlayerId,
          name: 'Agent',
          team: 'player',
          deckId: 'agent-deck',
          deck: createDeck('agent-deck'),
          ws: null,
          connected: true,
          lastSeen: Date.now(),
        },
        {
          id: this.enemyPlayerId,
          name: 'Enemy',
          team: 'enemy',
          deckId: 'enemy-deck',
          deck: createDeck('enemy-deck'),
          ws: null,
          connected: true,
          lastSeen: Date.now(),
        },
      ],
    });

    runner.start();
    this.runner = runner;
    this.broadcastCursor = 0;
    this.lastStateDigest = null;
    this.detailProfile = profile;
    this.detailCategories = [...categories];
    this.scenario = scenario ?? null;
    this.sessionMode = mode;
    this.started = true;

    this.ensureSyntheticSetup();
    this.flushBroadcasts({ reason: 'start_session', requestId, emitSummary: false });

    const snapshot = this.buildSnapshot('player', requestId);
    const response: SessionStartedResponse = {
      type: 'session_started',
      requestId,
      mode,
      mapSize,
      seed: seedValue,
      detail: {
        profile,
        categories,
        scenario: this.scenario ?? undefined,
      },
      playerId: this.controlledPlayerId,
      opponentId: this.enemyPlayerId,
      snapshot,
      controlledUnitIds: ['unit_0'],
      enemyUnitIds: ['unit_1'],
      resupplyPointIds: this.getResupplyPointIds(),
    };

    writeLine(response);
  }

  private handleCreateLobby(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    const lobbyCode = readString(raw.lobbyCode);
    const playerId = readString(raw.playerId);
    const playerName = readString(raw.playerName);
    const mapSize = raw.mapSize;
    const seed = readNumber(raw.seed);
    const deckId = readString(raw.deckId) ?? 'host-deck';

    if (!lobbyCode || !playerId || !playerName) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'create_lobby requires lobbyCode, playerId, and playerName', this.currentTick()));
      return;
    }

    if (mapSize !== 'small' && mapSize !== 'medium' && mapSize !== 'large') {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'create_lobby requires a valid mapSize', this.currentTick()));
      return;
    }

    if (seed === undefined || !Number.isInteger(seed)) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'create_lobby requires an integer seed', this.currentTick()));
      return;
    }

    this.dispose();
    this.controlledPlayerId = playerId;
    this.enemyPlayerId = 'enemy';
    this.activeLobby = {
      lobbyCode,
      mapSize,
      mapSeed: seed,
      players: new Map<string, JsonModeLobbyPlayer>([
        [playerId, {
          id: playerId,
          name: playerName,
          team: 'player',
          deckId,
          isReady: false,
        }],
      ]),
    };

    writeLine({
      type: 'action_accepted',
      requestId,
      tick: this.currentTick(),
      action: 'create_lobby',
      lobbyCode,
      players: this.serializeLobbyPlayers(),
    });
  }

  private handleJoinLobby(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    const lobby = this.ensureLobby(requestId);
    if (!lobby) {
      return;
    }

    const lobbyCode = readString(raw.lobbyCode);
    const playerId = readString(raw.playerId);
    const playerName = readString(raw.playerName);
    const deckId = readString(raw.deckId) ?? 'guest-deck';
    const team = raw.team === 'player' || raw.team === 'enemy'
      ? raw.team
      : 'enemy';

    if (lobbyCode !== lobby.lobbyCode) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'join_lobby requires the active lobbyCode', this.currentTick()));
      return;
    }

    if (!playerId || !playerName) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'join_lobby requires playerId and playerName', this.currentTick()));
      return;
    }

    if (lobby.players.has(playerId)) {
      writeLine(buildRejectedResponse(requestId, 'duplicate_player', `Lobby already contains player ${playerId}`, this.currentTick()));
      return;
    }

    if (lobby.players.size >= 2) {
      writeLine(buildRejectedResponse(requestId, 'lobby_full', 'The lobby already has two players', this.currentTick()));
      return;
    }

    lobby.players.set(playerId, {
      id: playerId,
      name: playerName,
      team,
      deckId,
      isReady: false,
    });

    this.enemyPlayerId = playerId;

    writeLine({
      type: 'action_accepted',
      requestId,
      tick: this.currentTick(),
      action: 'join_lobby',
      lobbyCode: lobby.lobbyCode,
      players: this.serializeLobbyPlayers(),
    });
  }

  private handleSetPlayerReady(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    const lobby = this.ensureLobby(requestId);
    if (!lobby) {
      return;
    }

    const lobbyCode = readString(raw.lobbyCode);
    const playerId = readString(raw.playerId);
    const ready = typeof raw.ready === 'boolean' ? raw.ready : true;
    const deckId = readString(raw.deckId);

    if (lobbyCode !== lobby.lobbyCode) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'set_player_ready requires the active lobbyCode', this.currentTick()));
      return;
    }

    if (!playerId) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'set_player_ready requires playerId', this.currentTick()));
      return;
    }

    const player = lobby.players.get(playerId);
    if (!player) {
      writeLine(buildRejectedResponse(requestId, 'unknown_player', `Unknown lobby player: ${playerId}`, this.currentTick()));
      return;
    }

    player.isReady = ready;
    if (deckId) {
      player.deckId = deckId;
    }

    writeLine({
      type: 'action_accepted',
      requestId,
      tick: this.currentTick(),
      action: 'set_player_ready',
      lobbyCode: lobby.lobbyCode,
      playerId,
      ready,
      players: this.serializeLobbyPlayers(),
    });
  }

  private async handleStartMultiplayerSession(message: JsonModeMessage, requestId?: string): Promise<void> {
    const raw = isRecord(message) ? message : {};
    const lobby = this.ensureLobby(requestId);
    if (!lobby) {
      return;
    }

    const lobbyCode = readString(raw.lobbyCode);
    const detail = isRecord(raw.detail) ? raw.detail : undefined;
    const profile = detail ? readProfile(detail.profile) ?? 'summary' : 'summary';
    const categories = detail ? readDetailCategories(detail.categories) ?? [] : [];
    const scenario = detail ? readScenario(detail.scenario) : undefined;

    if (detail && detail.scenario !== undefined && !scenario) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'start_multiplayer_session requires a valid scenario fixture', this.currentTick()));
      return;
    }

    if (lobbyCode !== lobby.lobbyCode) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'start_multiplayer_session requires the active lobbyCode', this.currentTick()));
      return;
    }

    if (lobby.players.size !== 2) {
      writeLine(buildRejectedResponse(requestId, 'lobby_incomplete', 'The lobby must have exactly two players before starting', this.currentTick()));
      return;
    }

    const players = this.serializeLobbyPlayers();
    if (players.some((player) => !player.isReady)) {
      writeLine(buildRejectedResponse(requestId, 'lobby_not_ready', 'Both lobby players must be ready before starting', this.currentTick()));
      return;
    }

    const [hostPlayer, guestPlayer] = players;
    if (!hostPlayer || !guestPlayer) {
      writeLine(buildRejectedResponse(requestId, 'lobby_incomplete', 'The lobby must have exactly two players before starting', this.currentTick()));
      return;
    }

    await loadGameData();

    const runner = new ManualAuthoritativeSessionRunner({
      lobbyCode: lobby.lobbyCode,
      mapSeed: lobby.mapSeed,
      mapSize: lobby.mapSize,
      players: players.map((player) => ({
        id: player.id,
        name: player.name,
        team: player.team,
        deckId: player.deckId,
        deck: createDeck(player.deckId),
        ws: null,
        connected: true,
        lastSeen: Date.now(),
      })),
    });

    runner.start();
    this.runner = runner;
    this.broadcastCursor = 0;
    this.lastStateDigest = null;
    this.detailProfile = profile;
    this.detailCategories = [...categories];
    this.scenario = scenario ?? null;
    this.sessionMode = 'two-agent';
    this.started = true;
    this.controlledPlayerId = hostPlayer.id;
    this.enemyPlayerId = guestPlayer.id;
    this.activeLobby = null;
    this.startedLobbyCode = lobby.lobbyCode;
    this.reconnectPausedPlayerId = null;

    this.ensureSyntheticSetup();
    if (profile === 'gameplay') {
      (runner.session.game as any).transitionToBattle();
    }
    this.flushBroadcasts({ reason: 'start_session', requestId, emitSummary: false });

    const hostSnapshot = this.buildSnapshot('player', requestId, hostPlayer.id);
    const guestSnapshot = this.buildSnapshot('player', requestId, guestPlayer.id);
    const response: SessionStartedResponse = {
      type: 'session_started',
      requestId,
      mode: 'two-agent',
      mapSize: lobby.mapSize,
      seed: lobby.mapSeed,
      detail: {
        profile,
        categories,
        scenario: this.scenario ?? undefined,
      },
      lobbyCode: lobby.lobbyCode,
      playerId: hostPlayer.id,
      opponentId: guestPlayer.id,
      snapshot: hostSnapshot,
      playerSnapshots: [hostSnapshot, guestSnapshot],
      players,
      controlledUnitIds: ['unit_0'],
      enemyUnitIds: ['unit_1'],
      resupplyPointIds: this.getResupplyPointIds(),
    };

    writeLine(response);
  }

  private handleSnapshot(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    const view = raw.view === undefined ? 'player' : readView(raw.view);
    if (!this.ensureSession(requestId)) {
      return;
    }

    if (!view) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'Snapshot requires a valid view', this.currentTick()));
      return;
    }

    if (view === 'player') {
      const playerId = this.resolvePlayerId(raw.playerId, requestId);
      if (!playerId) {
        return;
      }

      writeLine(this.buildSnapshot(view, requestId, playerId));
      return;
    }

    writeLine(this.buildSnapshot(view, requestId));
  }

  private handleStep(message: JsonModeMessage, requestId: string | undefined, responseType: 'step_completed' | 'wait_completed'): void {
    const raw = isRecord(message) ? message : {};
    if (!this.ensureSession(requestId)) {
      return;
    }

    if (this.reconnectPausedPlayerId) {
      writeLine(buildRejectedResponse(
        requestId,
        'session_paused',
        `Resume the match with reconnect_player before using ${responseType === 'step_completed' ? 'step' : 'wait'}`,
        this.currentTick(),
      ));
      return;
    }

    const ticks = responseType === 'step_completed'
      ? readPositiveInteger(raw.ticks)
      : readPositiveInteger(raw.ticks) ?? 0;

    if (ticks === undefined) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', `${responseType === 'step_completed' ? 'Step' : 'Wait'} requires ticks`, this.currentTick()));
      return;
    }

    this.advanceSimulation(ticks, responseType, requestId);
  }

  private advanceSimulation(
    ticks: number,
    responseType: 'step_completed' | 'wait_completed',
    requestId: string | undefined,
  ): void {
    const reason = responseType === 'step_completed' ? 'step' : 'wait';
    const startedAt = Date.now();

    if (ticks === 0) {
      this.flushBroadcasts({
        reason,
        requestId,
        ticks,
        elapsedMs: 0,
        emitSummary: true,
      });
      this.writeStepResponse(responseType, requestId, ticks);
      return;
    }

    for (let index = 0; index < ticks; index++) {
      this.issueOpponentCommands();
      this.runner?.advanceTicks(1);
      this.flushBroadcasts({
        reason,
        requestId: index === ticks - 1 ? requestId : undefined,
        ticks: 1,
        elapsedMs: index === ticks - 1 ? Date.now() - startedAt : undefined,
        emitSummary: index === ticks - 1,
      });
    }

    this.writeStepResponse(responseType, requestId, ticks);
  }

  private writeStepResponse(
    responseType: 'step_completed' | 'wait_completed',
    requestId: string | undefined,
    ticks: number,
  ): void {
    const snapshot = this.runner?.getSnapshot();
    const response: StepCompletedResponse = {
      type: responseType,
      requestId,
      ticks,
      tick: snapshot?.tick ?? this.currentTick(),
      phase: snapshot?.phase ?? GamePhase.Loading,
      publicState: snapshot?.publicState ?? null,
      checksum: snapshot?.checksum ?? null,
    };

    writeLine(response);
  }

  private issueOpponentCommands(): void {
    if (!this.runner || this.sessionMode !== 'agent-vs-ai') {
      return;
    }

    const commands = buildOpponentCommands(this.runner.session, this.enemyPlayerId);
    for (const command of commands) {
      this.submitCommand(command, this.enemyPlayerId);
    }
  }

  private handleMove(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    this.handleStableCommand('move', requestId, () => {
      const playerId = this.resolvePlayerId(raw.playerId, requestId);
      if (!playerId) {
        return null;
      }

      const unitIds = readStringArray(raw.unitIds);
      const target = readTargetPoint(raw.target);
      const queue = typeof raw.queue === 'boolean' ? raw.queue : false;

      if (!unitIds || !target) {
        return { rejected: 'invalid_payload', message: 'Move requires unitIds and target', tick: this.currentTick() } as const;
      }

      const validation = this.validateOwnedUnits(unitIds, playerId);
      if ('rejected' in validation) {
        return validation;
      }

      const command: GameCommand = {
        type: CommandType.Move,
        tick: this.currentTick(),
        playerId,
        unitIds,
        targetX: target.x,
        targetZ: target.z,
        queue,
      };

      return this.submitCommand(command, playerId)
        ? { accepted: command } as const
        : { rejected: 'authoritative_rejected', message: 'Authoritative game rejected move command', tick: this.currentTick() } as const;
    });
  }

  private handleAttack(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    this.handleStableCommand('attack', requestId, () => {
      const playerId = this.resolvePlayerId(raw.playerId, requestId);
      if (!playerId) {
        return null;
      }

      const unitIds = readStringArray(raw.unitIds);
      const targetUnitId = readString(raw.targetUnitId);

      if (!unitIds) {
        return { rejected: 'invalid_payload', message: 'Attack requires unitIds', tick: this.currentTick() } as const;
      }

      if (!targetUnitId) {
        return { rejected: 'missing_target', message: 'Attack requires targetUnitId', tick: this.currentTick() } as const;
      }

      const validation = this.validateOwnedUnits(unitIds, playerId);
      if ('rejected' in validation) {
        return validation;
      }

      const targetUnit = this.findUnit(targetUnitId);
      if (!targetUnit) {
        return { rejected: 'unknown_unit', message: `Unknown unit: ${targetUnitId}`, tick: this.currentTick() } as const;
      }

      const command: GameCommand = {
        type: CommandType.Attack,
        tick: this.currentTick(),
        playerId,
        unitIds,
        targetUnitId,
      };

      return this.submitCommand(command, playerId)
        ? { accepted: command } as const
        : { rejected: 'authoritative_rejected', message: 'Authoritative game rejected attack command', tick: this.currentTick() } as const;
    });
  }

  private handleStop(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    this.handleStableCommand('stop', requestId, () => {
      const playerId = this.resolvePlayerId(raw.playerId, requestId);
      if (!playerId) {
        return null;
      }

      const unitIds = readStringArray(raw.unitIds);

      if (!unitIds) {
        return { rejected: 'invalid_payload', message: 'Stop requires unitIds', tick: this.currentTick() } as const;
      }

      const validation = this.validateOwnedUnits(unitIds, playerId);
      if ('rejected' in validation) {
        return validation;
      }

      const command: GameCommand = {
        type: CommandType.Stop,
        tick: this.currentTick(),
        playerId,
        unitIds,
      };

      return this.submitCommand(command, playerId)
        ? { accepted: command } as const
        : { rejected: 'authoritative_rejected', message: 'Authoritative game rejected stop command', tick: this.currentTick() } as const;
    });
  }

  private handleUnload(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    this.handleStableCommand('unload', requestId, () => {
      const playerId = this.resolvePlayerId(raw.playerId, requestId);
      if (!playerId) {
        return null;
      }

      const unitIds = readStringArray(raw.unitIds);

      if (!unitIds) {
        return { rejected: 'invalid_payload', message: 'Unload requires unitIds', tick: this.currentTick() } as const;
      }

      const validation = this.validateOwnedUnits(unitIds, playerId);
      if ('rejected' in validation) {
        return validation;
      }

      const command: GameCommand = {
        type: CommandType.Unload,
        tick: this.currentTick(),
        playerId,
        unitIds,
      };

      return this.submitCommand(command, playerId)
        ? { accepted: command } as const
        : { rejected: 'authoritative_rejected', message: 'Authoritative game rejected unload command', tick: this.currentTick() } as const;
    });
  }

  private handleQueueReinforcement(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    this.handleStableCommand('queue_reinforcement', requestId, () => {
      const playerId = this.resolvePlayerId(raw.playerId, requestId);
      if (!playerId) {
        return null;
      }

      const entryPointId = readString(raw.entryPointId);
      const unitType = readString(raw.unitType);
      const target = readTargetPoint(raw.target);
      const moveType = typeof raw.moveType === 'string' ? raw.moveType : undefined;

      if (!entryPointId || !unitType || !target) {
        return { rejected: 'invalid_payload', message: 'Queue reinforcement requires entryPointId, unitType, and target', tick: this.currentTick() } as const;
      }

      if (moveType && !['normal', 'attack', 'reverse', 'fast'].includes(moveType)) {
        return { rejected: 'invalid_payload', message: 'Queue reinforcement moveType is invalid', tick: this.currentTick() } as const;
      }

      if (!this.hasResupplyPoint(entryPointId)) {
        return { rejected: 'unknown_unit', message: `Unknown resupply point: ${entryPointId}`, tick: this.currentTick() } as const;
      }

      const unitData = getUnitById(unitType);
      if (!unitData) {
        return { rejected: 'unknown_unit', message: `Unknown unit type: ${unitType}`, tick: this.currentTick() } as const;
      }

      const command: GameCommand = {
        type: CommandType.QueueReinforcement,
        tick: this.currentTick(),
        playerId,
        unitIds: [entryPointId],
        unitType,
        targetX: target.x,
        targetZ: target.z,
        moveType,
      };

      return this.submitCommand(command, playerId)
        ? { accepted: command } as const
        : { rejected: 'authoritative_rejected', message: 'Authoritative game rejected queue reinforcement command', tick: this.currentTick() } as const;
    });
  }

  private handleRawCommand(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    this.handleStableCommand('raw_command', requestId, () => {
      const playerId = this.resolvePlayerId(raw.playerId, requestId);
      if (!playerId) {
        return null;
      }

      const commandValue = raw.command;
      if (!isRecord(commandValue)) {
        return { rejected: 'invalid_payload', message: 'raw_command requires a command object', tick: this.currentTick() } as const;
      }

      const type = readNumber(commandValue.type);
      const tick = readNumber(commandValue.tick);
      const commandPlayerId = readString(commandValue.playerId) ?? playerId;
      const unitIds = readStringArray(commandValue.unitIds);

      if (type === undefined || tick === undefined || !unitIds) {
        return { rejected: 'invalid_payload', message: 'raw_command requires type, tick, playerId, and unitIds', tick: this.currentTick() } as const;
      }

      const command = commandValue as unknown as GameCommand;
      if (!this.isKnownPlayer(commandPlayerId)) {
        return { rejected: 'invalid_ownership', message: `Unknown player: ${commandPlayerId}`, tick: this.currentTick() } as const;
      }

      if (!this.submitCommand({ ...command, playerId: commandPlayerId }, commandPlayerId)) {
        return { rejected: 'authoritative_rejected', message: 'Authoritative game rejected raw command', tick: this.currentTick() } as const;
      }

      return { accepted: { ...command, playerId: commandPlayerId } } as const;
    });
  }

  private handleSetDetailProfile(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    if (!this.ensureSession(requestId)) {
      return;
    }

    const profile = readProfile(raw.profile);
    const categories = readDetailCategories(raw.categories) ?? [];
    if (!profile) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'set_detail_profile requires a valid profile', this.currentTick()));
      return;
    }

    this.detailProfile = profile;
    this.detailCategories = [...categories];
    writeLine({
      type: 'detail_profile_set',
      requestId,
      ...this.getDetailState(),
    } satisfies DetailProfileResponse);
  }

  private handleDisconnectPlayer(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    if (!this.ensureSession(requestId)) {
      return;
    }

    const runner = this.runner;
    if (!runner) {
      return;
    }

    if (this.sessionMode !== 'two-agent' || !this.startedLobbyCode) {
      writeLine(buildRejectedResponse(requestId, 'invalid_mode', 'disconnect_player requires an active multiplayer session', this.currentTick()));
      return;
    }

    if (this.reconnectPausedPlayerId) {
      writeLine(buildRejectedResponse(requestId, 'session_paused', 'A player is already disconnected', this.currentTick()));
      return;
    }

    const lobbyCode = readString(raw.lobbyCode) ?? this.startedLobbyCode;
    if (lobbyCode !== this.startedLobbyCode) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'disconnect_player requires the active lobbyCode', this.currentTick()));
      return;
    }

    const playerId = this.resolvePlayerId(raw.playerId, requestId);
    if (!playerId) {
      return;
    }

    if (!runner.session.getPlayer(playerId)) {
      writeLine(buildRejectedResponse(requestId, 'unknown_player', `Unknown session player: ${playerId}`, this.currentTick()));
      return;
    }

    runner.session.handleDisconnect(playerId);
    this.reconnectPausedPlayerId = playerId;

    writeLine({
      type: 'action_accepted',
      requestId,
      tick: this.currentTick(),
      action: 'disconnect_player',
      lobbyCode,
      playerId,
      reconnectWindow: 30,
    });

    this.flushBroadcasts({ reason: 'wait', requestId, emitSummary: false });
  }

  private handleReconnectPlayer(message: JsonModeMessage, requestId?: string): void {
    const raw = isRecord(message) ? message : {};
    if (!this.ensureSession(requestId)) {
      return;
    }

    const runner = this.runner;
    if (!runner) {
      return;
    }

    if (this.sessionMode !== 'two-agent' || !this.startedLobbyCode) {
      writeLine(buildRejectedResponse(requestId, 'invalid_mode', 'reconnect_player requires an active multiplayer session', this.currentTick()));
      return;
    }

    const lobbyCode = readString(raw.lobbyCode) ?? this.startedLobbyCode;
    if (lobbyCode !== this.startedLobbyCode) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', 'reconnect_player requires the active lobbyCode', this.currentTick()));
      return;
    }

    const playerId = readString(raw.playerId) ?? this.reconnectPausedPlayerId;
    if (!playerId) {
      writeLine(buildRejectedResponse(requestId, 'reconnect_unavailable', 'No disconnected player is available to reconnect', this.currentTick()));
      return;
    }

    if (this.reconnectPausedPlayerId !== playerId) {
      writeLine(buildRejectedResponse(requestId, 'reconnect_unavailable', `Player ${playerId} is not waiting to reconnect`, this.currentTick()));
      return;
    }

    if (!runner.session.getPlayer(playerId)) {
      writeLine(buildRejectedResponse(requestId, 'unknown_player', `Unknown session player: ${playerId}`, this.currentTick()));
      return;
    }

    this.reconnectPausedPlayerId = null;

    writeLine({
      type: 'action_accepted',
      requestId,
      tick: this.currentTick(),
      action: 'reconnect_player',
      lobbyCode,
      playerId,
    });

    writeLine({
      type: 'game_event',
      eventType: 'reconnect_resumed',
      playerId,
      publicState: runner.session.game.getPublicMatchState(),
    });

    writeLine(this.buildSnapshot('player', requestId, playerId));
  }

  private handleStableCommand(
    action: Exclude<JsonModeAction, 'help' | 'quit' | 'start_session' | 'snapshot' | 'step' | 'wait' | 'set_detail_profile'>,
    requestId: string | undefined,
    builder: () => StableCommandResult | null,
  ): void {
    if (!this.ensureSession(requestId)) {
      return;
    }

    if (this.reconnectPausedPlayerId) {
      writeLine(buildRejectedResponse(
        requestId,
        'session_paused',
        'Resume the match with reconnect_player before issuing gameplay actions',
        this.currentTick(),
      ));
      return;
    }

    const result = builder();
    if (!result) {
      return;
    }

    if ('rejected' in result) {
      writeLine(buildRejectedResponse(requestId, result.rejected, result.message, result.tick));
      return;
    }

    const acceptedCommand = result.accepted;
    if (!acceptedCommand) {
      writeLine(buildRejectedResponse(requestId, 'invalid_payload', `${action} payload was not valid`, this.currentTick()));
      return;
    }

    writeLine({
      type: 'action_accepted',
      requestId,
      tick: this.currentTick(),
      action,
    } satisfies ActionAcceptedResponse);
  }

  private validateOwnedUnits(unitIds: readonly string[], playerId: string): StableCommandResult | { tick: number } {
    for (const unitId of unitIds) {
      const unit = this.findUnit(unitId);
      if (!unit) {
        return { rejected: 'unknown_unit', message: `Unknown unit: ${unitId}`, tick: this.currentTick() };
      }

      if (unit.ownerId !== playerId) {
        return { rejected: 'invalid_ownership', message: `Unit ${unitId} is not controlled by player ${playerId}`, tick: this.currentTick() };
      }
    }

    return { tick: this.currentTick() };
  }

  private submitCommand(command: GameCommand, playerId: string): boolean {
    if (!this.runner) {
      return false;
    }

    return this.runner.session.handleCommand(playerId, command);
  }

  private ensureSession(requestId?: string): boolean {
    if (this.runner) {
      return true;
    }

    writeLine(buildRejectedResponse(requestId, 'session_not_started', 'Start a session before issuing gameplay actions', this.currentTick()));
    return false;
  }

  private currentTick(): number {
    return this.runner?.session.game.getTick() ?? 0;
  }

  private findUnit(unitId: string): { id: string; ownerId: string; team: 'player' | 'enemy' } | null {
    const unit = this.findSimUnit(unitId);
    return unit
      ? {
          id: unit.id,
          ownerId: unit.ownerId,
          team: unit.team,
        }
      : null;
  }

  private findSimUnit(unitId: string): SimUnit | null {
    if (!this.runner) {
      return null;
    }

    const units = [
      ...this.runner.session.game.getAllUnits('player'),
      ...this.runner.session.game.getAllUnits('enemy'),
    ];

    return units.find((entry) => entry.id === unitId) ?? null;
  }

  private hasResupplyPoint(entryPointId: string): boolean {
    const map = this.runner?.session.game.currentMap;
    if (!map) {
      return false;
    }

    return map.resupplyPoints.some((point) => point.id === entryPointId);
  }

  private getResupplyPointIds(): string[] {
    const map = this.runner?.session.game.currentMap;
    if (!map) {
      return [];
    }

    return map.resupplyPoints.map((point) => point.id);
  }

  private getSyntheticScenarioSetup(): SyntheticScenarioSetup | null {
    switch (this.scenario) {
      case 'movement_ready':
        return {
          playerPosition: { x: 0, y: 0, z: 0 },
          enemyPosition: { x: 80, y: 0, z: 0 },
          hiddenEnemyPosition: { x: 160, y: 0, z: 120 },
          resupplyPoints: [],
        };
      case 'attack_duel':
        return {
          playerPosition: { x: -12, y: 0, z: 0 },
          enemyPosition: { x: 12, y: 0, z: 0 },
          hiddenEnemyPosition: { x: 160, y: 0, z: 120 },
          resupplyPoints: [],
        };
      case 'reinforcement_ready':
        return {
          playerPosition: { x: -8, y: 0, z: 0 },
          enemyPosition: { x: 80, y: 0, z: 0 },
          hiddenEnemyPosition: { x: 160, y: 0, z: 120 },
          resupplyPoints: [
            {
              id: 'test-resupply-point',
              x: 0,
              z: 0,
              team: 'player',
              radius: 12,
              capacity: 1,
              isActive: true,
              direction: 0,
            },
          ],
        };
      case 'transport_loaded':
        return {
          playerPosition: { x: 0, y: 0, z: 0 },
          enemyPosition: { x: 80, y: 0, z: 0 },
          hiddenEnemyPosition: { x: 160, y: 0, z: 120 },
          resupplyPoints: [],
        };
      case 'capture_zone_race':
        return {
          playerPosition: { x: 0, y: 0, z: 0 },
          enemyPosition: { x: 120, y: 0, z: 0 },
          hiddenEnemyPosition: { x: 220, y: 0, z: 120 },
          resupplyPoints: [],
          captureZone: {
            owner: 'neutral',
            captureProgress: 0,
            pointsPerTick: 5,
          },
        };
      case 'near_victory':
        return {
          playerPosition: { x: 0, y: 0, z: 0 },
          enemyPosition: { x: 120, y: 0, z: 0 },
          hiddenEnemyPosition: { x: 220, y: 0, z: 120 },
          resupplyPoints: [],
          captureZone: {
            owner: 'player',
            captureProgress: 100,
            pointsPerTick: 5,
          },
          score: {
            player: 1999,
            enemy: 0,
          },
        };
      case 'reconnect_ready':
        return {
          playerPosition: { x: -16, y: 0, z: 0 },
          enemyPosition: { x: 16, y: 0, z: 0 },
          hiddenEnemyPosition: { x: 140, y: 0, z: 120 },
          resupplyPoints: [],
        };
      default:
        return null;
    }
  }

  private ensureScenarioCaptureZone(map: { captureZones: CaptureZone[] }): CaptureZone {
    const existingZone = map.captureZones[0];
    if (existingZone) {
      return existingZone;
    }

    const captureZone: CaptureZone = {
      id: 'json-mode-capture-zone',
      name: 'JSON Mode Capture Zone',
      x: 0,
      z: 0,
      width: 40,
      height: 40,
      pointsPerTick: 5,
      owner: 'neutral',
      captureProgress: 0,
    };

    map.captureZones.push(captureZone);
    return captureZone;
  }

  private serializeUnits(units: readonly {
    id: string;
    unitType: string;
    team: 'player' | 'enemy';
    ownerId: string;
    simPosition: { x: number; y: number; z: number };
    health: number;
    morale: number;
    simRotationY: number;
  }[]): SerializedUnit[] {
    return units
      .filter((unit) => unit.health > 0)
      .map((unit) => ({
        id: unit.id,
        unitType: unit.unitType,
        team: unit.team,
        ownerId: unit.ownerId,
        x: unit.simPosition.x,
        y: unit.simPosition.y,
        z: unit.simPosition.z,
        health: unit.health,
        morale: unit.morale,
        rotationY: unit.simRotationY,
      }));
  }

  private buildSuggestedActions(
    ownedUnits: readonly SerializedUnit[],
    visibleEnemyUnits: readonly SerializedUnit[],
  ): string[] {
    const suggestions = new Set<string>(['step', 'wait', 'snapshot']);

    if (ownedUnits.length > 0) {
      suggestions.add('move');
      suggestions.add('attack');
    }

    if (visibleEnemyUnits.length > 0) {
      suggestions.add('attack');
    }

    if (this.getResupplyPointIds().length > 0) {
      suggestions.add('queue_reinforcement');
    }

    if (ownedUnits.some((unit) => this.hasMountedPassengers(unit.id))) {
      suggestions.add('unload');
    }

    return Array.from(suggestions);
  }

  private hasMountedPassengers(unitId: string): boolean {
    const transport = this.findSimUnit(unitId);
    if (!transport || !this.runner) {
      return false;
    }

    return this.runner.session.game.getAllUnits(transport.team)
      .some((unit) => unit.mountedIn?.id === transport.id);
  }

  private isVisibleToPlayer(
    unit: { simPosition: { x: number; y: number; z: number } },
    ownedUnits: readonly SerializedUnit[],
  ): boolean {
    if (ownedUnits.length === 0) {
      return false;
    }

    const visibilityRadius = 50;
    return ownedUnits.some((ownedUnit) => {
      const dx = ownedUnit.x - unit.simPosition.x;
      const dy = ownedUnit.y - unit.simPosition.y;
      const dz = ownedUnit.z - unit.simPosition.z;
      return Math.sqrt(dx * dx + dy * dy + dz * dz) <= visibilityRadius;
    });
  }

  private getVisibleEnemyUnits(team: 'player' | 'enemy', ownedUnits: readonly SerializedUnit[]): SerializedUnit[] {
    if (!this.runner) {
      return [];
    }

    return this.serializeUnits(this.runner.session.game.getAllUnits(this.getOpposingTeam(team)))
      .filter((unit) => this.isVisibleToPlayer(
        { simPosition: { x: unit.x, y: unit.y, z: unit.z } },
        ownedUnits,
      ));
  }

  private ensureSyntheticSetup(): void {
    if (!this.runner) {
      return;
    }

    const map = this.runner.session.game.currentMap;
    if (!map) {
      return;
    }

    const syntheticScenario = this.getSyntheticScenarioSetup();
    if (syntheticScenario) {
      map.resupplyPoints.splice(0, map.resupplyPoints.length, ...syntheticScenario.resupplyPoints);
    } else if (!map.resupplyPoints.some((point) => point.id === 'test-resupply-point')) {
      map.resupplyPoints.unshift({
        id: 'test-resupply-point',
        x: 0,
        z: 0,
        team: 'player',
        radius: 12,
        capacity: 1,
        isActive: true,
        direction: 0,
      });
    }

    const captureZone = syntheticScenario?.captureZone ? this.ensureScenarioCaptureZone(map) : null;
    if (captureZone && syntheticScenario?.captureZone) {
      captureZone.owner = syntheticScenario.captureZone.owner;
      captureZone.captureProgress = syntheticScenario.captureZone.captureProgress;
      captureZone.pointsPerTick = syntheticScenario.captureZone.pointsPerTick;
    }

    const playerUnitData = this.scenario === 'movement_ready'
      ? getUnitById('sdf_trooper')
      : this.scenario === 'transport_loaded'
        ? getUnitById('sdf_wheeled_apc_mk1')
        : getUnitById('sdf_bastion_mbt') ?? getUnitById('sdf_trooper');
    const enemyUnitData = getUnitById('sdf_trooper') ?? playerUnitData;
    if (!playerUnitData || !enemyUnitData) {
      return;
    }

    const playerPosition = captureZone
      ? { x: captureZone.x, y: 0, z: captureZone.z }
      : syntheticScenario?.playerPosition ?? { x: -12, y: 0, z: 0 };
    const enemyPosition = syntheticScenario?.enemyPosition ?? { x: 12, y: 0, z: 0 };
    const hiddenEnemyPosition = syntheticScenario?.hiddenEnemyPosition ?? { x: 140, y: 0, z: 120 };

    if (syntheticScenario?.score) {
      const economyManager = this.runner.session.game as unknown as { economyManager: { score: { player: number; enemy: number } } };
      economyManager.economyManager.score = { ...syntheticScenario.score };
    }

    if (syntheticScenario?.captureZone) {
      const economyManager = this.runner.session.game as unknown as { economyManager: { tickTimer: number } };
      economyManager.economyManager.tickTimer = 3.99;
    }

    if (!this.findUnit('unit_0')) {
      this.runner.session.game.spawnUnit({
        id: 'unit_0',
        name: playerUnitData.name,
        unitType: playerUnitData.id,
        team: 'player',
        ownerId: this.controlledPlayerId,
        position: new THREE.Vector3(playerPosition.x, playerPosition.y, playerPosition.z),
        maxHealth: playerUnitData.health,
        speed: playerUnitData.speed.offRoad,
        rotationSpeed: playerUnitData.speed.rotation,
        unitData: playerUnitData,
      });
    }

    if (!this.findUnit('unit_1')) {
      this.runner.session.game.spawnUnit({
        id: 'unit_1',
        name: enemyUnitData.name,
        unitType: enemyUnitData.id,
        team: 'enemy',
        ownerId: this.enemyPlayerId,
        position: new THREE.Vector3(enemyPosition.x, enemyPosition.y, enemyPosition.z),
        maxHealth: enemyUnitData.health,
        speed: enemyUnitData.speed.offRoad,
        rotationSpeed: enemyUnitData.speed.rotation,
        unitData: enemyUnitData,
      });
    }

    if (!this.findUnit('unit_hidden')) {
      this.runner.session.game.spawnUnit({
        id: 'unit_hidden',
        name: enemyUnitData.name,
        unitType: enemyUnitData.id,
        team: 'enemy',
        ownerId: this.enemyPlayerId,
        position: new THREE.Vector3(hiddenEnemyPosition.x, hiddenEnemyPosition.y, hiddenEnemyPosition.z),
        maxHealth: enemyUnitData.health,
        speed: enemyUnitData.speed.offRoad,
        rotationSpeed: enemyUnitData.speed.rotation,
        unitData: enemyUnitData,
      });
    }

    if (this.scenario === 'transport_loaded') {
      const passengerData = getUnitById('sdf_trooper');
      if (!passengerData) {
        return;
      }

      if (!this.findUnit('unit_2')) {
        this.runner.session.game.spawnUnit({
          id: 'unit_2',
          name: passengerData.name,
          unitType: passengerData.id,
          team: 'player',
          ownerId: this.controlledPlayerId,
          position: new THREE.Vector3(playerPosition.x + 2, playerPosition.y, playerPosition.z),
          maxHealth: passengerData.health,
          speed: passengerData.speed.offRoad,
          rotationSpeed: passengerData.speed.rotation,
          unitData: passengerData,
        });
      }

      const transport = this.findSimUnit('unit_0');
      const passenger = this.findSimUnit('unit_2');
      if (transport && passenger && passenger.mountedIn?.id !== transport.id) {
        this.runner.session.game.tryMount(passenger, transport);
      }
    }
  }

  private buildSnapshot(view: JsonModeView, requestId?: string, playerId = this.controlledPlayerId): SnapshotResponse {
    if (!this.runner) {
      return {
        type: 'state_snapshot',
        requestId,
        view,
        checksum: null,
      };
    }

    const publicState = this.runner.session.game.getPublicMatchState();

    if (view === 'observer' || view === 'omniscient') {
      const snapshot = this.runner.session.game.getStateSnapshot() as Record<string, unknown>;
      return {
        type: 'state_snapshot',
        requestId,
        view,
        checksum: this.runner.getSnapshot().checksum,
        tick: snapshot.tick ?? publicState.tick,
        phase: publicState.phase,
        score: publicState.score,
        publicState,
        ...snapshot,
      };
    }

    const playerTeam = this.getPlayerTeam(playerId) ?? 'player';
    const ownedUnits = this.serializeUnits(this.runner.session.game.getAllUnits(playerTeam));
    const visibleEnemyUnits = this.getVisibleEnemyUnits(playerTeam, ownedUnits);
    return {
      type: 'state_snapshot',
      requestId,
      view,
      playerId,
      team: playerTeam,
      checksum: this.runner.getSnapshot().checksum,
      tick: publicState.tick,
      phase: publicState.phase,
      score: publicState.score,
      publicState,
      ownedUnits,
      visibleEnemyUnits,
      visibleUnits: [...ownedUnits, ...visibleEnemyUnits],
      suggestedActions: this.buildSuggestedActions(ownedUnits, visibleEnemyUnits),
    };
  }

  dispose(): void {
    if (!this.runner) {
      this.started = false;
      this.activeLobby = null;
      this.startedLobbyCode = null;
      this.reconnectPausedPlayerId = null;
      return;
    }

    this.runner.session.dispose();
    this.runner = null;
    this.activeLobby = null;
    this.broadcastCursor = 0;
    this.lastStateDigest = null;
    this.detailProfile = 'summary';
    this.detailCategories = [];
    this.scenario = null;
    this.sessionMode = null;
    this.startedLobbyCode = null;
    this.reconnectPausedPlayerId = null;
    this.started = false;
  }

  private getDetailState(): { profile: JsonModeProfile; categories: readonly string[] } {
    return {
      profile: this.detailProfile,
      categories: [...this.detailCategories],
    };
  }

  private ensureLobby(requestId?: string): JsonModeLobbyState | null {
    if (this.activeLobby) {
      return this.activeLobby;
    }

    writeLine(buildRejectedResponse(requestId, 'lobby_not_started', 'Create a lobby before using lobby actions', this.currentTick()));
    return null;
  }

  private serializeLobbyPlayers(): JsonModeLobbyPlayer[] {
    if (!this.activeLobby) {
      return [];
    }

    return Array.from(this.activeLobby.players.values()).map((player) => ({
      id: player.id,
      name: player.name,
      team: player.team,
      deckId: player.deckId,
      isReady: player.isReady,
    }));
  }

  private resolvePlayerId(rawPlayerId: unknown, requestId?: string): string | null {
    const playerId = readString(rawPlayerId) ?? this.controlledPlayerId;
    if (!this.isKnownPlayer(playerId)) {
      writeLine(buildRejectedResponse(requestId, 'invalid_ownership', `Unknown player: ${playerId}`, this.currentTick()));
      return null;
    }

    return playerId;
  }

  private getPlayerTeam(playerId: string): 'player' | 'enemy' | null {
    return this.runner?.session.getPlayer(playerId)?.team ?? null;
  }

  private getOpposingTeam(team: 'player' | 'enemy'): 'player' | 'enemy' {
    return team === 'player' ? 'enemy' : 'player';
  }

  private collectBroadcastMessages(): readonly Record<string, unknown>[] {
    if (!this.runner) {
      return [];
    }

    const messages = this.runner.getBroadcastMessages();
    const pending = messages.slice(this.broadcastCursor);
    this.broadcastCursor = messages.length;
    return pending.map((message) => message as unknown as Record<string, unknown>);
  }

  private buildStateDigest(): JsonModeStateDigest | null {
    if (!this.runner) {
      return null;
    }

    const publicState = this.runner.session.game.getPublicMatchState();
    const fullSnapshot = this.runner.session.game.getStateSnapshot() as {
      economy?: {
        playerCredits: number;
        enemyCredits: number;
      };
    };

    return {
      tick: publicState.tick,
      phase: publicState.phase as GamePhase,
      score: publicState.score,
      captureZones: publicState.captureZones.map((zone) => ({
        id: zone.id,
        owner: zone.owner,
        captureProgress: zone.captureProgress,
        pointsPerTick: zone.pointsPerTick,
        objectiveType: zone.objectiveType,
        isContested: zone.isContested,
      })),
      units: this.serializeUnits([
        ...this.runner.session.game.getAllUnits('player'),
        ...this.runner.session.game.getAllUnits('enemy'),
      ]),
      economy: {
        playerCredits: fullSnapshot.economy?.playerCredits ?? 0,
        enemyCredits: fullSnapshot.economy?.enemyCredits ?? 0,
      },
      rngState: this.runner.session.game.rng.getState(),
    };
  }

  private buildStepSummaryEvent(
    requestId: string | undefined,
    current: JsonModeStateDigest,
    rawMessages: readonly Record<string, unknown>[],
    elapsedMs?: number,
  ): Record<string, unknown> {
    const commandsApplied = rawMessages.reduce((count, message) => {
      if (message.type !== 'tick_update' || !Array.isArray(message.commands)) {
        return count;
      }

      return count + message.commands.length;
    }, 0);

    return {
      type: 'step_summary',
      requestId,
      profile: this.detailProfile,
      categories: [...this.detailCategories],
      tick: current.tick,
      phase: current.phase,
      score: current.score,
      commandsApplied,
      unitCount: current.units.length,
      captureZoneCount: current.captureZones.length,
      elapsedMs: elapsedMs ?? null,
    };
  }

  private buildStateDiffEvents(
    previous: JsonModeStateDigest | null,
    current: JsonModeStateDigest,
    requestId: string | undefined,
  ): Record<string, unknown>[] {
    const events: Record<string, unknown>[] = [];
    const previousUnits = new Map(previous?.units.map((unit) => [unit.id, unit]) ?? []);
    const currentUnits = new Map(current.units.map((unit) => [unit.id, unit]));

    for (const unit of current.units) {
      const prior = previousUnits.get(unit.id);
      if (!prior) {
        events.push({
          type: 'unit_spawned',
          requestId,
          tick: current.tick,
          unit,
        });
        continue;
      }

      if (unit.health < prior.health) {
        events.push({
          type: 'unit_damaged',
          requestId,
          tick: current.tick,
          unitId: unit.id,
          ownerId: unit.ownerId,
          previousHealth: prior.health,
          health: unit.health,
          damage: prior.health - unit.health,
        });
      }

      if (unit.x !== prior.x || unit.y !== prior.y || unit.z !== prior.z) {
        events.push({
          type: 'unit_moved',
          requestId,
          tick: current.tick,
          unitId: unit.id,
          ownerId: unit.ownerId,
          from: { x: prior.x, y: prior.y, z: prior.z },
          to: { x: unit.x, y: unit.y, z: unit.z },
        });
      }
    }

    if (previous) {
      for (const unit of previous.units) {
        if (!currentUnits.has(unit.id)) {
          events.push({
            type: 'unit_destroyed',
            requestId,
            tick: current.tick,
            unitId: unit.id,
            ownerId: unit.ownerId,
            previousHealth: unit.health,
          });
        }
      }

      for (const zone of current.captureZones) {
        const prior = previous.captureZones.find((entry) => entry.id === zone.id);
        if (!prior) {
          continue;
        }

        if (zone.owner !== prior.owner || zone.captureProgress !== prior.captureProgress || zone.isContested !== prior.isContested) {
          events.push({
            type: 'capture_zone_changed',
            requestId,
            tick: current.tick,
            captureZone: zone,
            previousCaptureZone: prior,
          });
        }
      }

      if (current.score.player !== previous.score.player || current.score.enemy !== previous.score.enemy) {
        events.push({
          type: 'score_changed',
          requestId,
          tick: current.tick,
          score: current.score,
          previousScore: previous.score,
        });
      }
    }

    if (!previous) {
      events.push({
        type: 'state_ready',
        requestId,
        tick: current.tick,
        unitCount: current.units.length,
        score: current.score,
      });
    }

    return events;
  }

  private buildDiagnosticEvents(
    requestId: string | undefined,
    current: JsonModeStateDigest,
    rawMessages: readonly Record<string, unknown>[],
    elapsedMs?: number,
  ): Record<string, unknown>[] {
    const categories = new Set(this.detailCategories);
    const events: Record<string, unknown>[] = [];

    if (categories.has('commands')) {
      for (const message of rawMessages) {
        if (message.type !== 'tick_update' || !Array.isArray(message.commands) || message.commands.length === 0) {
          continue;
        }

        events.push({
          type: 'command_trace',
          requestId,
          tick: current.tick,
          commandCount: message.commands.length,
          commands: message.commands,
        });
      }
    }

    if (categories.has('visibility')) {
      const ownedUnits = current.units.filter((unit) => unit.team === 'player');
      const visibleEnemyUnits = this.getVisibleEnemyUnits('player', ownedUnits);
      events.push({
        type: 'visibility_summary',
        requestId,
        tick: current.tick,
        ownedUnitCount: ownedUnits.length,
        visibleEnemyUnitCount: visibleEnemyUnits.length,
        hiddenEnemyUnitCount: current.units.filter((unit) => unit.team === 'enemy').length - visibleEnemyUnits.length,
      });
    }

    if (categories.has('economy')) {
      events.push({
        type: 'economy_summary',
        requestId,
        tick: current.tick,
        score: current.score,
        economy: current.economy,
      });
    }

    if (categories.has('movement')) {
      const previous = this.lastStateDigest;
      if (previous) {
        const movedUnits = current.units.filter((unit) => {
          const prior = previous.units.find((entry) => entry.id === unit.id);
          return prior !== undefined && (prior.x !== unit.x || prior.y !== unit.y || prior.z !== unit.z);
        });

        events.push({
          type: 'movement_summary',
          requestId,
          tick: current.tick,
          movedUnitCount: movedUnits.length,
        });
      }
    }

    if (categories.has('combat')) {
      const combatEvents = this.buildStateDiffEvents(this.lastStateDigest, current, requestId)
        .filter((event) => event.type === 'unit_damaged' || event.type === 'unit_destroyed');

      events.push({
        type: 'combat_summary',
        requestId,
        tick: current.tick,
        affectedUnitCount: combatEvents.length,
      });
    }

    if (categories.has('rng')) {
      events.push({
        type: 'rng_state',
        requestId,
        tick: current.tick,
        state: current.rngState,
      });
    }

    if (categories.has('performance')) {
      events.push({
        type: 'step_performance',
        requestId,
        tick: current.tick,
        elapsedMs: elapsedMs ?? null,
      });
    }

    return events;
  }

  private flushBroadcasts(context: { reason: 'start_session' | 'step' | 'wait'; requestId?: string; ticks?: number; elapsedMs?: number; emitSummary?: boolean }): void {
    if (!this.runner) {
      return;
    }

    const rawMessages = this.collectBroadcastMessages();
    const currentState = this.buildStateDigest();
    if (!currentState) {
      return;
    }

    const previousState = this.lastStateDigest;
    const requestId = context.requestId;
    const shouldEmitSummary = context.emitSummary ?? (context.reason === 'step' || context.reason === 'wait');

    if (this.detailProfile === 'summary') {
      if (shouldEmitSummary) {
        writeLine(this.buildStepSummaryEvent(requestId, currentState, rawMessages, context.elapsedMs));
      }

      this.lastStateDigest = currentState;
      return;
    }

    for (const message of rawMessages) {
      if (message.type === 'phase_change' || message.type === 'game_event' || message.type === 'tick_update') {
        writeLine(message);
      }
    }

    for (const event of this.buildStateDiffEvents(previousState, currentState, requestId)) {
      if (event.type !== 'state_ready') {
        writeLine(event);
      }
    }

    if (shouldEmitSummary) {
      writeLine(this.buildStepSummaryEvent(requestId, currentState, rawMessages, context.elapsedMs));
    }

    if (this.detailProfile === 'diagnostic') {
      for (const event of this.buildDiagnosticEvents(requestId, currentState, rawMessages, context.elapsedMs)) {
        writeLine(event);
      }
    }

    this.lastStateDigest = currentState;
  }

  private isKnownPlayer(playerId: string): boolean {
    if (playerId === this.controlledPlayerId || playerId === this.enemyPlayerId) {
      return true;
    }

    if (this.runner?.session.getPlayer(playerId)) {
      return true;
    }

    return this.activeLobby?.players.has(playerId) ?? false;
  }
}

async function runJsonMode(): Promise<void> {
  const reader = createInterface({
    input: process.stdin,
    crlfDelay: Infinity,
    terminal: false,
  });

  const runtime = new JsonModeRuntime();

  try {
    for await (const line of reader) {
      const shouldContinue = await runtime.handleLine(line);
      if (!shouldContinue) {
        reader.close();
        break;
      }
    }
  } finally {
    runtime.dispose();
    activeTranscriptRecorder?.finalize();
  }
}

function main(): void {
  redirectConsoleLogToStderr();

  const args = process.argv.slice(2);
  const parsed = parseCliOptions(args);

  if (parsed.help) {
    process.stdout.write(`${formatCliHelp()}\n`);
    return;
  }

  try {
    activeTranscriptRecorder = parsed.recordPath ? createTranscriptRecorder(parsed.recordPath) : null;
    if (activeTranscriptRecorder) {
      emitTranscriptStarted(activeTranscriptRecorder.recordPath);
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    process.stderr.write(`${message}\n`);
    process.exitCode = 1;
    return;
  }

  void runJsonMode().catch((error) => {
    const message = error instanceof Error ? error.stack ?? error.message : String(error);
    process.stderr.write(`${message}\n`);
    process.exitCode = 1;
  });
}

if (import.meta.main) {
  main();
}
