import { expect, test, type Page } from '@playwright/test';
import { DEFAULT_MAP_SIZE, mapSizeLabel } from '../../../shared/src/data/mapSizes';
import type { Game } from '../../src/core/Game';
import type { AuthoritativeStateSnapshot } from '../../../shared/src/multiplayer/AuthoritativeState';
import { CommandType, type GameCommand } from '../../../shared/src/multiplayer/CommandProtocol';
import { tacticalInks } from '../../src/game/rendering/tacticalPalette';

interface MatchStart {
  type: 'game_starting';
  lobbyCode: string;
  mapSeed: number;
  mapSize: string;
  session: { players: { team: string; deckId: string }[] };
}

interface WorldPoint { x: number; z: number }

interface MatchEvent {
  type: 'game_event';
  eventType: string;
  lobbyCode: string;
  playerId?: string;
  unitId?: string;
  tick?: number;
  winner?: 'player' | 'enemy';
  score?: AuthoritativeStateSnapshot['publicState']['score'];
  duration?: number;
  reason?: string;
}

function observeMatch(page: Page) {
  const matches: MatchStart[] = [];
  const snapshots: AuthoritativeStateSnapshot[] = [];
  const commands: GameCommand[] = [];
  const events: MatchEvent[] = [];
  const reconnects: { code: string; playerId?: string; hasSeatCredential: boolean }[] = [];
  page.on('websocket', (socket) => {
    socket.on('framereceived', ({ payload }) => {
      if (typeof payload !== 'string') return;
      const message = JSON.parse(payload) as { type: string };
      if (message.type === 'game_starting') matches.push(message as MatchStart);
      if (message.type === 'state_snapshot') snapshots.push(message as AuthoritativeStateSnapshot);
      if (message.type === 'game_event') events.push(message as MatchEvent);
    });
    socket.on('framesent', ({ payload }) => {
      if (typeof payload !== 'string') return;
      const message = JSON.parse(payload) as { type: string; command?: string; code?: string; playerId?: string; resumeToken?: string };
      if (message.type === 'reconnect' && message.code) {
        reconnects.push({ code: message.code, playerId: message.playerId,
          hasSeatCredential: typeof message.resumeToken === 'string' && message.resumeToken.length >= 32 });
      }
      if (message.type !== 'game_command' || !message.command) return;
      commands.push(JSON.parse(message.command) as GameCommand);
    });
  });
  return { matches, snapshots, commands, events, reconnects };
}

async function deploymentPoint(page: Page, team: 'player' | 'enemy'): Promise<WorldPoint> {
  return page.evaluate((side) => {
    const { game } = window as Window & { game: Game };
    const zone = game.currentMap?.deploymentZones.find((entry) => entry.team === side);
    if (!zone) throw new Error(`Missing deployment zone for ${side}`);
    return { x: (zone.minX + zone.maxX) / 2, z: (zone.minZ + zone.maxZ) / 2 };
  }, team);
}

async function focusCamera(page: Page, target: WorldPoint) {
  const viewport = page.viewportSize()!;
  await page.mouse.move(viewport.width / 2, viewport.height / 2);
  await page.evaluate(({ x, z }) => {
    const { game } = window as Window & { game: Game };
    game.cameraController.setPosition(x, z);
    // Settle the smooth camera pan before using screen coordinates for a real mouse click.
    game.cameraController.update(4);
    game.camera.updateMatrixWorld();
  }, target);
}

async function clickGround(page: Page, target: WorldPoint, button: 'left' | 'right' = 'left', drift = 0) {
  await focusCamera(page, target);
  let position = { x: 0, y: 0 };
  await expect.poll(async () => {
    const projection = await page.evaluate(({ x, z }) => {
      const { game } = window as Window & { game: Game };
      const projected = game.camera.position.clone().set(x, game.getElevationAt(x, z), z).project(game.camera);
      const pixel = { x: Math.round((projected.x + 1) * innerWidth / 2), y: Math.round((1 - projected.y) * innerHeight / 2) };
      // Leave the unit bar, minimap and screen-edge camera controls outside the click area.
      const central = Math.abs(projected.x) < 0.5 && Math.abs(projected.y) < 0.5;
      const onCanvas = document.elementFromPoint(pixel.x, pixel.y)?.id === 'game-canvas';
      const hit = central && onCanvas ? game.screenToWorld(pixel.x, pixel.y) : null;
      return { pixel, distance: hit ? Math.hypot(hit.x - x, hit.z - z) : Number.MAX_VALUE };
    }, target);
    position = projection.pixel;
    return projection.distance;
  }, { message: 'The requested world position is clickable on the battle canvas' }).toBeLessThan(3);
  await page.mouse.move(position.x - drift, position.y);
  await page.mouse.down({ button });
  if (drift) await page.mouse.move(position.x, position.y);
  await page.mouse.up({ button });
}

async function orderTransport(page: Page, target: WorldPoint, passenger = 'sdf_trooper') {
  await page.locator('#battle-unit-tabs [data-category="INF"]').click();
  await page.locator(`#battle-unit-cards [data-unit-type="${passenger}"]`).click();
  await clickGround(page, target);
}

async function clickUnit(page: Page, unitId: string, button: 'left' | 'right') {
  const position = await page.evaluate((id) => {
    const { game } = window as Window & { game: Game };
    const { x, z } = game.unitManager.getUnitById(id)!.position;
    return { x, z };
  }, unitId);
  await focusCamera(page, position);

  let point = { x: 0, y: 0 };
  await expect.poll(async () => {
    const projected = await page.evaluate((id) => {
      const { game } = window as Window & { game: Game };
      const unit = game.unitManager.getUnitById(id)!;
      const center = unit.mesh.children[0]!.getWorldPosition(unit.position.clone()).project(game.camera);
      const x = Math.round((center.x + 1) * innerWidth / 2);
      const y = Math.round((1 - center.y) * innerHeight / 2);
      const hit = game.getUnitsAtScreen(x, y)[0];
      return { x, y, ready: document.elementFromPoint(x, y)?.id === 'game-canvas' && hit?.parent?.userData.unitId === id };
    }, unitId);
    point = projected;
    return projected.ready;
  }, { message: `The camera settles and the canvas click hits ${unitId}` }).toBe(true);
  await page.mouse.click(point.x, point.y, { button });
}

type CombatPage = Window & { game: Game; combatHealthSamples?: number[] };

async function sampleRenderedHealth(page: Page, unitId: string) {
  await page.evaluate((id) => {
    const { game } = window as CombatPage;
    const health: number[] = [];
    (window as CombatPage).combatHealthSamples = health;
    const unit = game.unitManager.getUnitById(id)!;
    // Several network updates can arrive between animation frames on a
    // software renderer. Observe each update to the visible client model.
    const apply = unit.applyAuthoritativeState.bind(unit);
    unit.applyAuthoritativeState = (...args) => {
      apply(...args);
      if (unit.mesh.visible && unit.health !== health.at(-1)) health.push(unit.health);
    };
  }, unitId);
}

async function captureDestination(page: Page, occupied: WorldPoint[]) {
  return page.evaluate((positions) => {
    const { game } = window as Window & { game: Game };
    const map = game.currentMap!;
    const entries = map.resupplyPoints.filter((point) => point.team === 'enemy' && point.isActive);
    // A two-point side site leaves fifteen scoring ticks for the reconnect check.
    const zones = map.captureZones.filter((zone) => zone.owner !== 'enemy' && zone.pointsPerTick === 2 &&
      positions.every(({ x, z }) => Math.abs(x - zone.x) > zone.width / 2 || Math.abs(z - zone.z) > zone.height / 2));
    const route = zones.flatMap((zone) => entries.map((entry) => ({
      zone, distance: Math.hypot(entry.x - zone.x, entry.z - zone.z),
    }))).sort((left, right) => left.distance - right.distance)[0];
    if (!route) throw new Error('Expected an unoccupied capture zone and an active Team 2 resupply point');
    const { id, x, z } = route.zone;
    return { id, x, z, entries };
  }, occupied);
}

async function captureDisplay(page: Page, zoneId: string) {
  return page.evaluate((id) => {
    const { game } = window as Window & { game: Game };
    const zone = game.currentMap?.captureZones.find((entry) => entry.id === id);
    const flag = game.scene.getObjectByName(`capture-zone-${id}`)?.children.find((child) => child.userData.isFlag) as
      { material?: { color?: { getHex(): number } } } | undefined;
    return {
      owner: zone?.owner,
      progress: zone?.captureProgress,
      flagColor: flag?.material?.color?.getHex(),
      redFill: game.mapRenderer?.getZoneFillState(id)?.enemyPercent,
    };
  }, zoneId);
}

async function displayedScore(page: Page) {
  return page.evaluate(() => ({
    player: Number(document.getElementById('score-blue')?.textContent),
    enemy: Number(document.getElementById('score-red')?.textContent),
  }));
}

async function renderedUnit(page: Page, unitId: string) {
  return page.evaluate((id) => {
    const { game } = window as Window & { game: Game };
    const unit = game.unitManager.getUnitById(id);
    if (!unit) return null;
    const { x, y, z } = unit.mesh.position;
    return { x, y, z, visible: unit.mesh.visible, ground: game.getElevationAt(x, z) };
  }, unitId);
}

test('two guests see the same transport, combat, capture, and reconnect outcomes', async ({ page: host, browser, baseURL }) => {
  test.setTimeout(240_000);

  const guestContext = await browser.newContext({ baseURL });
  try {
    const guest = await guestContext.newPage();
    const { matches: hostMatches, snapshots: hostSnapshots, events: hostEvents } = observeMatch(host);
    const { matches: guestMatches, snapshots: guestSnapshots, commands: guestCommands, events: guestEvents, reconnects } = observeMatch(guest);
    const hostDeck = 'starter_sdf_45th_siege';
    const guestDeck = 'guest_watch';
    const divisionId = 'sdf_7th_mechanized';
    const passengerType = 'sdf_trooper';
    // A low-suppression squad and an unarmoured truck allow both clients to
    // observe intermediate health before destruction without triggering a rout.
    const attackerType = 'sdf_militia';
    const hostPassenger = 'sdf_hwt_heavy_bolter';
    const transportType = 'sdf_armored_transport';
    const saved = {id:guestDeck, name:'Guest Watch', divisionId, activationPoints:0, units:[
      {unitId:passengerType, veterancy:0, quantity:8, transportId:transportType},
      {unitId:attackerType, veterancy:0, quantity:4, transportId:'sdf_transport_truck'},
    ]};
    await guest.addInitScript(deck => localStorage.setItem('stellarSiege_decks', JSON.stringify([deck])), saved);
    // This open approach keeps both units in view through the transport checks.
    const mapSeed = 410665;

    await host.goto('/?fixture=compact');
    await host.getByRole('button', { name: /skirmish/i }).click();
    await expect(host.getByRole('button', { name: '300 m', exact: true })).toHaveAttribute('aria-pressed', 'true');
    await host.locator('#map-seed').fill(String(mapSeed));
    await host.locator('#map-seed').press('Tab');
    await host.getByRole('button', { name: /host online/i }).click();

    const hostCode = host.locator('#lobby-code-value');
    await expect(hostCode).toBeVisible();
    await expect(hostCode).toHaveText(/^[A-Z]{4}-\d{4}$/);
    const lobbyCode = await hostCode.innerText();

    await guest.goto('/');
    await guest.getByRole('button', { name: /join game/i }).click();
    const joinCode = guest.getByPlaceholder('XXXX-NNNN');
    await joinCode.fill(lobbyCode);
    await joinCode.press('Enter');
    await expect(guest.locator('#lobby-code-value')).toHaveText(lobbyCode);

    await host.getByLabel('Team', { exact: true }).selectOption('team1');
    await guest.getByLabel('Team', { exact: true }).selectOption('team2');
    await host.getByLabel('Deck', { exact: true }).selectOption(hostDeck);
    await guest.getByLabel('Deck', { exact: true }).selectOption(guestDeck);
    await expect(host.locator('#lobby-team2-slots')).toContainText(saved.name);
    await expect(guest.getByLabel('Deck', { exact: true })).toHaveValue(guestDeck);
    await expect(host.locator('#lobby-team1-slots .lobby-player-slot.is-you')).toBeVisible();
    await expect(guest.locator('#lobby-team2-slots .lobby-player-slot.is-you')).toBeVisible();

    const start = host.getByRole('button', { name: /start game/i });
    await expect(start).toBeDisabled();
    await host.getByRole('button', { name: /ready/i }).click();
    await expect(guest.locator('#lobby-team1-slots .lobby-player-slot.ready')).toBeVisible();
    await expect(start).toBeDisabled();
    await guest.getByRole('button', { name: /ready/i }).click();
    await expect(host.locator('#lobby-team2-slots .lobby-player-slot.ready')).toBeVisible();
    await start.click();

    const expectedMatch = {
      lobbyCode,
      mapSize: 'small',
      mapSeed,
      session: {
        players: expect.arrayContaining([
          expect.objectContaining({ team: 'player', deckId: hostDeck }),
          expect.objectContaining({ team: 'enemy', deckId: guestDeck }),
        ]),
      },
    };
    await expect.poll(() => hostMatches[0]).toMatchObject(expectedMatch);
    await expect.poll(() => guestMatches[0]).toMatchObject(expectedMatch);

    await Promise.all([host, guest].map(async (page) => {
      await expect(page.locator('#phase-text')).toHaveText('DEPLOYMENT', { timeout: 25_000 });
      await expect(page.locator('#phase-text')).toBeVisible();
      await expect(page.locator('#starter-group')).toBeHidden();
      await page.locator('#battle-unit-tabs [data-category="INF"]').click();
    }));
    await expect(host.locator(`#battle-unit-cards [data-unit-type="${hostPassenger}"]`)).toBeVisible();
    await expect(guest.locator('#battle-unit-cards').getByText('Trooper', { exact: true })).toBeVisible();
    await expect(guest.locator(`#battle-unit-cards [data-unit-type="${hostPassenger}"]`)).toHaveCount(0);

    const [hostPosition, guestPosition] = await Promise.all([
      deploymentPoint(host, 'player'), deploymentPoint(guest, 'enemy'),
    ]);
    await orderTransport(host, hostPosition, hostPassenger);
    const hostTransport = () => hostSnapshots.at(-1)?.visibleUnits.find((unit) =>
      unit.ownerId === hostSnapshots.at(-1)?.playerId && unit.unitType === 'sdf_transport_truck');
    await expect.poll(hostTransport, { message: 'The server confirms the host deployment' }).toBeDefined();
    const deployed = hostTransport()!;
    await expect.poll(() => renderedUnit(host, deployed.id)).toMatchObject({ visible: true });

    await orderTransport(guest, guestPosition);
    await expect.poll(() => {
      const snapshot = guestSnapshots.at(-1);
      return snapshot?.visibleUnits.length === 1 && snapshot.visibleUnits[0]?.ownerId === snapshot.playerId;
    }).toBe(true);
    const carrierId = guestSnapshots.at(-1)!.visibleUnits[0]!.id;
    await expect.poll(() => renderedUnit(guest, deployed.id)).toBeNull();

    expect(guestSnapshots.at(-1)!.visibleUnits[0]).toMatchObject({passengerCount:1, passengerTypes:[passengerType]});
    await expect(guest.locator('#battle-unit-cards [data-unit-type="sdf_armored_transport"]')).toHaveCount(0);
    await guest.locator('#battle-unit-tabs [data-category="INF"]').click();
    await guest.locator(`#battle-unit-cards [data-unit-type="${attackerType}"]`).click();
    await clickGround(guest, { x: guestPosition.x + 4, z: guestPosition.z - 24 });
    const attacker = () => guestSnapshots.at(-1)?.visibleUnits.find((unit) =>
      unit.ownerId === guestSnapshots.at(-1)?.playerId && unit.unitType === attackerType);
    const passenger = () => guestSnapshots.at(-1)?.visibleUnits.find((unit) =>
      unit.ownerId === guestSnapshots.at(-1)?.playerId && unit.unitType === passengerType);
    await expect.poll(() => guestSnapshots.at(-1)?.visibleUnits.some(unit => unit.passengerTypes?.includes(attackerType))).toBe(true);
    expect(passenger()).toBeUndefined();
    expect(attacker()).toBeUndefined();

    await host.getByRole('button', { name: /^start battle$/i }).click({ timeout: 10_000 });
    await expect(host.getByRole('button', { name: /waiting for opponent/i })).toBeDisabled();
    await expect(host.locator('#phase-text')).toHaveText('DEPLOYMENT');
    await guest.getByRole('button', { name: /^start battle$/i }).click({ timeout: 10_000 });
    for (const page of [host, guest]) {
      await expect(page.locator('#phase-text')).toHaveText('BATTLE');
      await expect(page.locator('#battle-clock')).toHaveText(/^Time left 0[0-3]:[0-5]\d$/);
    }
    await expect.poll(() => guestSnapshots.at(-1)?.publicState.phase).toBe('battle');
    expect(guestSnapshots.at(-1)?.visibleUnits.some((unit) => unit.id === deployed.id)).toBe(false);
    await guest.keyboard.press('Control+a');
    await guest.locator('#unload-transport').click();
    await expect.poll(attacker, { message: 'The guest dismounts the combat unit' }).toBeDefined();
    await expect.poll(passenger, { message: 'The guest dismounts the trooper' }).toBeDefined();
    const attackerId = attacker()!.id;
    const passengerId = passenger()!.id;

    // Idle units now engage visible opponents. Keep both sides on return fire
    // through the transport checks, then issue the explicit attack order below.
    await Promise.all([host, guest].map(async (page) => {
      await page.keyboard.press('Control+a');
      await page.keyboard.press('z');
    }));
    for (const snapshots of [hostSnapshots, guestSnapshots]) {
      await expect.poll(() => snapshots.at(-1)?.visibleUnits.every(unit => unit.returnFireOnly)).toBe(true);
    }

    await host.keyboard.press('Escape');
    await host.locator('#pause-settings-btn').click();
    await expect(host.locator('#settings-screen')).toBeVisible();
    const guestTick = guestSnapshots.at(-1)!.tick;
    await expect.poll(() => guestSnapshots.at(-1)!.tick).toBeGreaterThan(guestTick);
    await host.locator('#settings-back-btn').click();
    await expect(host.locator('#pause-menu')).toBeVisible();
    await host.locator('#pause-resume-btn').click();
    await expect(host.locator('#game-canvas')).toBeVisible();

    await host.keyboard.press('Control+a');
    await expect.poll(() => host.evaluate(() => {
      const { game } = window as Window & { game: Game };
      return game.selectionManager.getSelectedUnits().map((unit) => unit.id);
    })).toEqual([deployed.id]);
    // Finish the visibility check inside the guest deployment zone, away from capture objectives.
    const target = { x: guestPosition.x, z: guestPosition.z - 12 };
    await clickGround(host, target, 'right', 7);

    const guestObservations = () => guestSnapshots.flatMap(({ tick, visibleUnits }) =>
      visibleUnits.filter((unit) => unit.id === deployed.id).map((unit) => ({ tick, unit })));
    await expect.poll(() => {
      const observations = guestObservations();
      const first = observations[0]?.unit;
      const last = observations.at(-1)?.unit;
      return first && last ? Math.hypot(last.x - first.x, last.z - first.z) : 0;
    }, { message: 'The guest sees the transport move after it enters vision', timeout: 30_000 }).toBeGreaterThan(8);

    await expect.poll(() => {
      const unit = hostTransport();
      const previous = hostSnapshots.at(-2)?.visibleUnits.find((entry) => entry.id === deployed.id);
      return unit && previous?.x === unit.x && previous.z === unit.z
        ? Math.hypot(unit.x - target.x, unit.z - target.z) : Number.MAX_VALUE;
    }, { timeout: 20_000 }).toBeLessThan(5);

    const guestObservation = guestObservations().at(-1)!;
    expect(guestObservation.unit.returnFireOnly).toBeUndefined();
    await expect.poll(() => hostSnapshots.find((snapshot) => snapshot.tick === guestObservation.tick)
      ?.visibleUnits.find((unit) => unit.id === deployed.id))
      .toEqual({ ...guestObservation.unit, passengerCount: 1, passengerTypes:[hostPassenger], returnFireOnly: true });
    for (const page of [host, guest]) {
      await expect.poll(async () => {
        const unit = await renderedUnit(page, deployed.id);
        return unit?.visible && Math.abs(unit.y - unit.ground) < 0.02
          ? Math.hypot(unit.x - target.x, unit.z - target.z) : Number.MAX_VALUE;
      }).toBeLessThan(5);
    }

    await test.info().attach('authoritative-movement', {
      contentType: 'application/json',
      body: JSON.stringify({
        lobbyCode,
        mapSeed: hostMatches[0]?.mapSeed,
        deployed,
        firstSeenByGuest: guestObservations()[0],
        lastSeenByBoth: guestObservation,
      }, null, 2),
    });

    const visibleUnit = (snapshot: AuthoritativeStateSnapshot | undefined, id: string) =>
      snapshot?.visibleUnits.find((unit) => unit.id === id);
    for (const page of [host, guest]) {
      await expect.poll(() => renderedUnit(page, passengerId)).toMatchObject({ visible: true });
      await expect.poll(() => renderedUnit(page, carrierId)).toMatchObject({ visible: true });
    }
    const beforeBoard = guestSnapshots.at(-1)!;
    await clickUnit(guest, passengerId, 'left');
    const boardOrderIndex = guestCommands.length;
    await clickUnit(guest, carrierId, 'right');
    await expect.poll(() => guestCommands[boardOrderIndex], { message: 'Right-clicking a friendly transport sends a boarding order' })
      .toMatchObject({ type: CommandType.Mount, playerId: beforeBoard.playerId, unitIds: [passengerId], targetUnitId: carrierId });

    const boarded = () => guestSnapshots.find((snapshot) => snapshot.tick > beforeBoard.tick &&
      visibleUnit(snapshot, carrierId)?.passengerCount === 1 && !visibleUnit(snapshot, passengerId));
    await expect.poll(boarded, { message: 'The server puts the infantry aboard the transport', timeout: 20_000 }).toBeDefined();
    const board = boarded()!;
    await expect.poll(() => {
      const observed = hostSnapshots.find(({ tick }) => tick === board.tick);
      return !!visibleUnit(observed, carrierId) && !visibleUnit(observed, passengerId);
    }, { message: 'The observer sees the infantry disappear into the still-visible transport at the same tick' }).toBe(true);
    expect(visibleUnit(hostSnapshots.find(({ tick }) => tick === board.tick), carrierId)?.passengerCount).toBeUndefined();
    for (const page of [host, guest]) await expect.poll(() => renderedUnit(page, passengerId)).toBeNull();

    await clickUnit(guest, carrierId, 'left');
    await expect(guest.locator('#selection-stats')).toContainText('Trooper · 1/15');
    await expect(guest.locator('#sell-transport')).toHaveCount(0);
    const originalCarrier = visibleUnit(board, carrierId)!;
    // A 23 m ride that stays inside the observing truck’s 20 m vision circle.
    const dropPoint = { x: guestPosition.x + 10, z: guestPosition.z - 21 };
    await clickGround(guest, dropPoint, 'right');
    const carried = () => guestSnapshots.find((snapshot) => {
      const carrier = visibleUnit(snapshot, carrierId);
      return snapshot.tick > board.tick && carrier?.passengerCount === 1 && !visibleUnit(snapshot, passengerId) &&
        Math.hypot(carrier.x - dropPoint.x, carrier.z - dropPoint.z) < 4;
    });
    await expect.poll(carried, { message: 'The transport carries its passenger to a new position' }).toBeDefined();
    const trip = carried()!;
    const arrival = visibleUnit(trip, carrierId)!;
    expect(Math.hypot(arrival.x - originalCarrier.x, arrival.z - originalCarrier.z)).toBeGreaterThan(15);
    await expect.poll(() => {
      const observed = hostSnapshots.find(({ tick }) => tick === trip.tick);
      const carrier = visibleUnit(observed, carrierId);
      return !!carrier && carrier.x === arrival.x && carrier.z === arrival.z && !visibleUnit(observed, passengerId);
    }, { message: 'The observer sees the same move without seeing the passenger through the carrier' }).toBe(true);
    await test.info().attach('transport-loaded', { contentType: 'image/jpeg', body: await guest.screenshot({ type: 'jpeg' }) });

    const beforeUnload = guestSnapshots.at(-1)!;
    const unloadOrderIndex = guestCommands.length;
    await guest.keyboard.press('e');
    await expect.poll(() => guestCommands[unloadOrderIndex], { message: 'E sends the selected transport’s unload order' })
      .toMatchObject({ type: CommandType.Unload, playerId: beforeUnload.playerId, unitIds: [carrierId] });
    const unloaded = () => guestSnapshots.find((snapshot) => snapshot.tick > beforeUnload.tick &&
      visibleUnit(snapshot, carrierId)?.passengerCount === 0 && visibleUnit(snapshot, passengerId));
    await expect.poll(unloaded, { message: 'The server unloads the same infantry unit' }).toBeDefined();
    const disembarked = unloaded()!;
    const exiting = visibleUnit(disembarked, passengerId)!;
    const dropCarrier = visibleUnit(disembarked, carrierId)!;
    const exitDistance = Math.hypot(exiting.x - dropCarrier.x, exiting.z - dropCarrier.z);
    expect(exitDistance).toBeGreaterThan(1);
    expect(exitDistance).toBeLessThan(8);
    const { returnFireOnly, ...observedPassenger } = exiting;
    expect(returnFireOnly).toBe(true);
    await expect.poll(() => visibleUnit(hostSnapshots.find(({ tick }) => tick === disembarked.tick), passengerId))
      .toEqual(observedPassenger);
    for (const page of [host, guest]) {
      await expect.poll(() => renderedUnit(page, passengerId)).toMatchObject({ visible: true });
    }
    await expect(guest.locator('#selection-stats')).toContainText('Passengers · 0/15');
    await expect(guest.locator('#sell-transport')).toContainText('20 cr');
    await test.info().attach('transport-unloaded', { contentType: 'image/jpeg', body: await guest.screenshot({ type: 'jpeg' }) });
    await test.info().attach('authoritative-transport', {
      contentType: 'application/json',
      body: JSON.stringify({
        lobbyCode, mapSeed, boardOrder: guestCommands[boardOrderIndex], unloadOrder: guestCommands[unloadOrderIndex],
        passenger: visibleUnit(beforeBoard, passengerId), boardTick: board.tick, originalCarrier, tripTick: trip.tick, arrival,
        unloadTick: disembarked.tick, dropCarrier, exiting, exitDistance,
      }, null, 2),
    });

    const beforeAttack = hostSnapshots.at(-1)!;
    await Promise.all([host, guest].map((page) => sampleRenderedHealth(page, deployed.id)));
    await clickUnit(guest, attackerId, 'left');
    await expect.poll(() => guest.evaluate(() => (window as CombatPage).game.selectionManager.getSelectedUnits()
      .map((unit) => unit.id))).toEqual([attackerId]);
    const attackOffset = guestCommands.length;
    await clickUnit(guest, deployed.id, 'right');
    await expect.poll(() => guestCommands[attackOffset], { message: 'Right-clicking the visible enemy sends an attack order to the server' })
      .toMatchObject({ type: CommandType.Attack, playerId: guestSnapshots.at(-1)?.playerId,
        unitIds: [attackerId], targetUnitId: deployed.id });

    const wounded = () => guestObservations().find(({ tick, unit }) => tick > beforeAttack.tick &&
      unit.health > 0 && unit.health < deployed.health);
    await expect.poll(wounded, { message: 'The server reports damage to the transport while it is still visible' }).toBeDefined();
    const damage = wounded()!;
    await expect.poll(() => hostSnapshots.find(({ tick }) => tick === damage.tick)?.visibleUnits
      .find((unit) => unit.id === deployed.id)).toEqual({ ...damage.unit, passengerCount: 1, passengerTypes:[hostPassenger], returnFireOnly: true });

    const destroyed = (events: MatchEvent[]) => events.find((event) => event.eventType === 'unit_destroyed' &&
      event.lobbyCode === lobbyCode && event.unitId === deployed.id);
    await expect.poll(() => destroyed(guestEvents), { message: 'The server confirms the visible transport was destroyed', timeout: 20_000 })
      .toBeDefined();
    await expect.poll(() => destroyed(hostEvents)).toEqual(destroyed(guestEvents));
    const death = destroyed(guestEvents)!;
    expect(death.tick).toBeGreaterThan(damage.tick);
    for (const snapshots of [hostSnapshots, guestSnapshots]) {
      await expect.poll(() => snapshots.find(({ tick }) => tick === death.tick)?.visibleUnits
        .some((unit) => unit.id === deployed.id), { message: 'The destruction tick removes the same unit from both views' })
        .toBe(false);
    }
    const [hostHealth, guestHealth] = await Promise.all([host, guest].map(async (page) => {
      await expect.poll(() => renderedUnit(page, deployed.id)).toBeNull();
      return page.evaluate(() => (window as CombatPage).combatHealthSamples ?? []);
    })) as [number[], number[]];
    const matchingDamage = hostHealth.filter((health) => health > 0 && health < deployed.health && guestHealth.includes(health));
    expect(matchingDamage, `Rendered health on host ${hostHealth} and guest ${guestHealth}`).not.toEqual([]);
    await test.info().attach('authoritative-combat', {
      contentType: 'application/json',
      body: JSON.stringify({
        lobbyCode, mapSeed, attack: guestCommands[attackOffset], target: deployed, damage, death,
        renderedHealth: { host: hostHealth, guest: guestHealth, shared: matchingDamage },
      }, null, 2),
    });

    const occupied = [...(hostSnapshots.at(-1)?.visibleUnits ?? []), ...(guestSnapshots.at(-1)?.visibleUnits ?? [])];
    const objective = await captureDestination(guest, occupied.map(({ x, z }) => ({ x, z })));
    const stock = (snapshot: AuthoritativeStateSnapshot | undefined) => snapshot?.reinforcement?.remainingByUnitType[passengerType];
    await expect.poll(() => stock(guestSnapshots.at(-1))).toBeGreaterThan(0);
    const before = guestSnapshots.at(-1)!;
    expect(before.reinforcement?.remainingByUnitType).not.toHaveProperty(transportType);
    const remainingAfterOrder = stock(before)! - 1;
    const previousIds = new Set(before.visibleUnits.map((unit) => unit.id));
    await orderTransport(guest, { x: objective.x, z: objective.z });
    const reinforcementOrder = () => guestCommands.find((command) => command.type === CommandType.QueueReinforcement);
    await expect.poll(reinforcementOrder, { message: 'The guest sends a reinforcement order to the server' })
      .toMatchObject({ playerId: before.playerId, unitType: passengerType });
    const order = reinforcementOrder()!;
    const entry = objective.entries.find((candidate) => candidate.id === order.unitIds[0]);
    expect(entry, 'The order uses a friendly resupply point').toBeDefined();

    const accepted = () => guestSnapshots.find((snapshot) => snapshot.tick > before.tick && stock(snapshot) === remainingAfterOrder);
    await expect.poll(accepted, { message: 'The server reserves one card copy before spawning' }).toBeDefined();
    await expect(guest.locator(`#battle-unit-cards [data-unit-type="${passengerType}"] .unit-count-badge`))
      .toHaveText(`x${remainingAfterOrder}`);
    await expect.poll(async () => Number(await guest.locator('#bar-credits-value').textContent()) ===
      guestSnapshots.at(-1)?.reinforcement?.credits).toBe(true);

    const reinforcement = () => guestSnapshots.at(-1)?.visibleUnits.find((unit) =>
      unit.ownerId === before.playerId && unit.team === 'enemy' && unit.unitType === transportType &&
      !previousIds.has(unit.id));
    await expect.poll(reinforcement, { message: 'The server spawns a new Team 2 transport', timeout: 20_000 }).toBeDefined();
    const reinforcedId = reinforcement()!.id;
    const firstSpawn = guestSnapshots.find((snapshot) => snapshot.visibleUnits.some((unit) => unit.id === reinforcedId))!;
    const arrivingUnit = firstSpawn.visibleUnits.find((unit) => unit.id === reinforcedId)!;
    expect(arrivingUnit).toMatchObject({ passengerCount:1, passengerTypes:[passengerType] });
    expect(firstSpawn.tick - accepted()!.tick).toBeGreaterThanOrEqual(180);
    expect(Math.hypot(arrivingUnit.x - entry!.x, arrivingUnit.z - entry!.z)).toBeLessThan(3);
    await expect.poll(() => renderedUnit(guest, reinforcedId)).toMatchObject({ visible: true });

    const capture = () => guestSnapshots.find(({ tick, publicState }) => tick > before.tick &&
      publicState.score.enemy > before.publicState.score.enemy &&
      publicState.captureZones.some((zone) => zone.id === objective.id && zone.owner === 'enemy' && zone.captureProgress === 100));
    await expect.poll(capture, { message: 'The reinforcement captures the objective and Team 2 scores', timeout: 30_000 }).toBeDefined();
    const captured = capture()!;
    await expect.poll(() => hostSnapshots.find((snapshot) => snapshot.tick === captured.tick)?.publicState)
      .toEqual(captured.publicState);

    for (const page of [host, guest]) {
      await expect.poll(() => captureDisplay(page, objective.id)).toEqual({
        owner: 'enemy', progress: 100, flagColor: parseInt(tacticalInks.enemy.slice(1), 16), redFill: 1,
      });
      await expect(page.locator('#score-red')).toBeVisible();
    }
    await expect.poll(async () => {
      const [hostScore, guestScore] = await Promise.all([displayedScore(host), displayedScore(guest)]);
      const score = guestSnapshots.at(-1)?.publicState.score;
      return !!score && score.enemy >= captured.publicState.score.enemy &&
        hostScore.player === score.player && guestScore.player === score.player &&
        hostScore.enemy === score.enemy && guestScore.enemy === score.enemy;
    }, { message: 'Both score displays agree with the server' }).toBe(true);

    await test.info().attach('authoritative-capture', {
      contentType: 'application/json',
      body: JSON.stringify({
        lobbyCode,
        mapSeed: hostMatches[0]?.mapSeed,
        order,
        unit: reinforcement(),
        stockBefore: stock(before),
        accepted: accepted()?.reinforcement,
        acceptedTick: accepted()?.tick,
        spawnedTick: firstSpawn.tick,
        before: before.publicState,
        captured: captured.publicState,
        zoneId: objective.id,
      }, null, 2),
    });

    const beforeReload = guestSnapshots.at(-1)!;
    const previousSnapshotCount = guestSnapshots.length;
    const hostEventOffset = hostEvents.length;
    await guest.reload({ waitUntil: 'domcontentloaded' });

    const hostReconnectEvent = (type: string) => hostEvents.slice(hostEventOffset).find((event) =>
      event.eventType === type && event.lobbyCode === lobbyCode && event.playerId === beforeReload.playerId);
    await expect.poll(() => hostReconnectEvent('pause_for_reconnect'), { message: 'The server pauses on guest disconnect' }).toBeDefined();
    await expect.poll(() => reconnects.at(-1), { message: 'Reload reconnects to the same lobby and player slot', timeout: 25_000 })
      .toEqual({ code: lobbyCode, playerId: beforeReload.playerId, hasSeatCredential: true });
    await expect.poll(() => hostReconnectEvent('reconnect_resumed'), { message: 'The server resumes the original match' }).toBeDefined();

    const afterReload = () => guestSnapshots.slice(previousSnapshotCount).find((snapshot) =>
      snapshot.lobbyCode === lobbyCode && snapshot.playerId === beforeReload.playerId &&
      snapshot.team === 'enemy' && snapshot.tick > beforeReload.tick && snapshot.publicState.phase === 'battle' &&
      snapshot.visibleUnits.some((unit) => unit.id === reinforcedId));
    await expect.poll(afterReload, { message: 'The guest receives the original match and deployed unit IDs' }).toBeDefined();
    expect(afterReload()!.reinforcement?.remainingByUnitType).toEqual(beforeReload.reinforcement?.remainingByUnitType);
    // Reload reconstructs the world and compiles its shaders before resuming.
    await expect(guest.locator('#phase-text')).toHaveText('BATTLE', { timeout: 35_000 });
    await expect(guest.locator('#game-canvas')).toBeVisible();
    await expect.poll(() => guest.evaluate(() => (window as Window & { game?: Game }).game?.currentMap?.seed)).toBe(mapSeed);
    await expect(host.locator('#pause-menu')).toBeHidden();
    await expect.poll(() => renderedUnit(guest, reinforcedId)).toMatchObject({ visible: true });
    await expect.poll(() => captureDisplay(guest, objective.id)).toMatchObject({ owner: 'enemy', progress: 100 });
    await expect.poll(() => displayedScore(guest).then((score) => score.enemy)).toBeGreaterThanOrEqual(beforeReload.publicState.score.enemy);

    await guest.keyboard.press('Control+a');
    await expect.poll(() => guest.evaluate(() => {
      const { game } = window as Window & { game: Game };
      return game.selectionManager.getSelectedUnits().map((unit) => unit.id);
    })).toContain(reinforcedId);
    const restoredUnit = afterReload()!.visibleUnits.find((unit) => unit.id === reinforcedId)!;
    const moveIndex = guestCommands.length;
    await clickGround(guest, { x: objective.x + 14, z: objective.z }, 'right');
    await expect.poll(() => guestCommands[moveIndex]).toMatchObject({
      type: CommandType.Move, playerId: beforeReload.playerId, unitIds: expect.arrayContaining([reinforcedId]),
    });
    await expect.poll(() => {
      const unit = guestSnapshots.at(-1)?.visibleUnits.find((entry) => entry.id === reinforcedId);
      return unit ? Math.hypot(unit.x - restoredUnit.x, unit.z - restoredUnit.z) : 0;
    }, { message: 'An order from the reloaded browser moves its original unit', timeout: 12_000 }).toBeGreaterThan(6);

    const result = () => hostEvents.find((event) => event.eventType === 'victory' && event.lobbyCode === lobbyCode);
    await expect.poll(result, { message: 'The captured zone earns a server victory for Team 2', timeout: 65_000 })
      .toMatchObject({ winner: 'enemy', score: { player: 0, enemy: 30 }, duration: expect.any(Number) });
    const final = result()!;
    await expect.poll(() => guestEvents.find((event) => event.eventType === 'victory' && event.lobbyCode === lobbyCode))
      .toMatchObject({ winner: final.winner, score: final.score, duration: final.duration });
    for (const snapshots of [hostSnapshots, guestSnapshots]) {
      await expect.poll(() => snapshots.at(-1)?.publicState).toMatchObject({
        phase: 'victory', victory: final.winner, score: final.score,
      });
    }
    await expect(host.locator('#victory-screen')).toBeVisible();
    await expect(guest.locator('#victory-screen')).toBeVisible();
    await expect(host.locator('#victory-text')).toHaveText('DEFEAT');
    await expect(guest.locator('#victory-text')).toHaveText('VICTORY!');
    const seconds = Math.floor(final.duration!);
    const duration = [Math.floor(seconds / 60), seconds % 60].map((part) => String(part).padStart(2, '0')).join(':');
    for (const page of [host, guest]) {
      await expect(page.locator('#victory-score-blue')).toHaveText(String(final.score!.player));
      await expect(page.locator('#victory-score-red')).toHaveText(String(final.score!.enemy));
      await expect(page.locator('#victory-time')).toHaveText(duration);
      await expect(page.locator('#victory-details')).toBeHidden();
      await expect(page.locator('#victory-main-menu-btn')).toBeVisible();
    }

    for (const [role, page] of [['host', host], ['guest', guest]] as const) {
      await test.info().attach(`${role}-match-result`, {
        contentType: 'image/jpeg',
        body: await page.screenshot({ type: 'jpeg', quality: 85 }),
      });
    }

    await test.info().attach('reconnect-and-match-results', {
      contentType: 'application/json',
      body: JSON.stringify({
        lobbyCode,
        mapSeed,
        paused: hostReconnectEvent('pause_for_reconnect'),
        resumed: hostReconnectEvent('reconnect_resumed'),
        beforeReload,
        restored: afterReload(),
        final,
        hostResult: await host.locator('#victory-text').textContent(),
        guestResult: await guest.locator('#victory-text').textContent(),
      }, null, 2),
    });
  } finally {
    await guestContext.close();
  }
});

async function startLifecycleMatch(host: Page, guest: Page): Promise<string> {
  await host.getByRole('button', { name: /skirmish/i }).click();
  await expect(host.getByRole('button', { name: mapSizeLabel(DEFAULT_MAP_SIZE), exact: true })).toHaveAttribute('aria-pressed', 'true');
  await host.locator('#map-seed').fill('410675');
  await host.locator('#map-seed').press('Tab');
  await host.locator('#biome-select').selectOption('tundra');
  await host.getByRole('button', { name: /host online/i }).click();
  const hostCode = host.locator('#lobby-code-value');
  await expect(hostCode).toBeVisible();
  const code = await hostCode.innerText();

  await guest.getByRole('button', { name: /join game/i }).click();
  const joinCode = guest.getByPlaceholder('XXXX-NNNN');
  await joinCode.fill(code);
  await joinCode.press('Enter');
  await expect(guest.locator('#lobby-code-value')).toHaveText(code);

  await guest.getByLabel('Team', { exact: true }).selectOption('team2');
  await host.getByRole('button', { name: /ready/i }).click();
  await guest.getByRole('button', { name: /ready/i }).click();
  await host.getByRole('button', { name: /start game/i }).click();

  for (const page of [host, guest]) {
    await expect(page.locator('#phase-text')).toHaveText('DEPLOYMENT', { timeout: 25_000 });
    expect(await page.evaluate(() => {
      const map = (window as Window & { game: Game }).game.currentMap!;
      return { size: map.size, biome: map.biome };
    })).toEqual({ size: DEFAULT_MAP_SIZE, biome: 'tundra' });
    await page.getByRole('button', { name: /^start battle$/i }).click();
  }
  for (const page of [host, guest]) await expect(page.locator('#phase-text')).toHaveText('BATTLE');
  return code;
}

test('voluntary forfeit gives both guests the same result and releases them to play again', async ({ page: host, browser, baseURL }) => {
  test.setTimeout(100_000);
  const guestContext = await browser.newContext({ baseURL });
  try {
    const guest = await guestContext.newPage();
    const hostMatch = observeMatch(host);
    const guestMatch = observeMatch(guest);
    await host.goto('/');
    await expect(host.locator('#main-menu-screen')).toBeVisible();
    await guest.goto('/');
    const firstCode = await startLifecycleMatch(host, guest);

    const verifyForfeit = async (code: string, loser: Page, winner: Page, winningTeam: 'player' | 'enemy') => {
      const outcomes = (match: ReturnType<typeof observeMatch>) => match.events.filter((event) =>
        event.lobbyCode === code && event.eventType === 'game_ended');
      for (const match of [hostMatch, guestMatch]) {
        await expect.poll(() => outcomes(match), {
          message: 'Both browsers receive one authoritative forfeit result',
        }).toEqual([expect.objectContaining({ reason: 'forfeit', winner: winningTeam, score: { player: 0, enemy: 0 } })]);
        await expect.poll(() => match.snapshots.at(-1)?.result).toMatchObject({ reason: 'forfeit', winner: winningTeam });
      }
      expect(outcomes(hostMatch)).toEqual(outcomes(guestMatch));
      await expect(loser.locator('#victory-text')).toHaveText('DEFEAT');
      await expect(winner.locator('#victory-text')).toHaveText('VICTORY!');
      await expect(loser.locator('#victory-subtitle')).toHaveText('You forfeited the match.');
      await expect(winner.locator('#victory-subtitle')).toHaveText('Your opponent forfeited the match.');
      await expect(loser.locator('#victory-screen')).toBeVisible();
      await expect(winner.locator('#victory-screen')).toBeVisible();
    };

    await guest.keyboard.press('Escape');
    await guest.getByRole('button', { name: 'Quit to Menu', exact: true }).click();
    await guest.getByRole('button', { name: 'Confirm', exact: true }).click();
    await verifyForfeit(firstCode, guest, host, 'player');

    for (const [role, page] of [['host', host], ['guest', guest]] as const) {
      await test.info().attach(`${role}-forfeit-result`, {
        contentType: 'image/jpeg',
        body: await page.screenshot({ type: 'jpeg', quality: 85 }),
      });
      await page.locator('#victory-main-menu-btn').click();
      await expect(page.locator('#main-menu-screen')).toBeVisible();
    }

    const secondCode = await startLifecycleMatch(host, guest);
    expect(secondCode).not.toBe(firstCode);
    for (const match of [hostMatch, guestMatch]) {
      const firstPlayerId = match.snapshots.find((snapshot) => snapshot.lobbyCode === firstCode)?.playerId;
      expect(firstPlayerId).toBeDefined();
      await expect.poll(() => match.snapshots.at(-1)).toMatchObject({
        lobbyCode: secondCode, playerId: firstPlayerId, publicState: { phase: 'battle' },
      });
    }

    await host.keyboard.press('Escape');
    await host.getByRole('button', { name: 'Surrender', exact: true }).click();
    await host.getByRole('button', { name: 'Confirm', exact: true }).click();
    await verifyForfeit(secondCode, host, guest, 'enemy');
    await test.info().attach('authoritative-forfeit', {
      contentType: 'application/json',
      body: JSON.stringify({ firstCode, secondCode, results: hostMatch.events.filter((event) => event.reason === 'forfeit') }, null, 2),
    });
  } finally {
    await guestContext.close();
  }
});
