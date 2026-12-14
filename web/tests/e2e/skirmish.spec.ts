import { expect, test, type Page } from '@playwright/test';
import type { Game } from '../../src/core/Game';

type GameWindow = Window & { game: Game };

async function openDeployment(page: Page): Promise<void> {
  await page.goto('/');
  await page.getByRole('button', { name: /skirmish/i }).click();
  await page.getByRole('button', { name: 'Small (300m)', exact: true }).click();
  await page.locator('#map-seed').fill('42');
  await page.locator('#map-seed').press('Tab');
  await page.locator('#skirmish-start-btn').click();
  await expect(page.locator('#phase-text')).toHaveText('DEPLOYMENT');
  await expect(page.locator('#loading-screen')).toBeHidden();
}

async function deployTrooper(page: Page): Promise<void> {
  await page.locator('#battle-unit-tabs [data-category="INF"]').click();
  await page.locator('#battle-unit-cards [data-unit-type="sdf_trooper"]').click();
  const point = await page.evaluate(() => {
    const { game } = window as GameWindow;
    const zone = game.currentMap!.deploymentZones.find((entry) => entry.team === 'player')!;
    const x = (zone.minX + zone.maxX) / 2;
    const z = (zone.minZ + zone.maxZ) / 2;
    game.cameraController.setPosition(x, z);
    game.cameraController.update(4);
    game.camera.updateMatrixWorld();
    const projected = game.camera.position.clone().set(x, game.getElevationAt(x, z), z).project(game.camera);
    return { x: Math.round((projected.x + 1) * innerWidth / 2), y: Math.round((1 - projected.y) * innerHeight / 2) };
  });
  const hit = await page.evaluate(({ x, y }) => document.elementFromPoint(x, y)?.id, point);
  expect(hit, 'The menu overlay must let ground clicks reach the battlefield').toBe('game-canvas');
  await page.mouse.click(point.x, point.y);
  await expect.poll(async () => (await readUnits(page)).filter((unit) => unit.owner === 'player')).toHaveLength(1);
}

function readUnits(page: Page): Promise<{ id: string; owner: string; team: string }[]> {
  return page.evaluate(() => (window as GameWindow).game.unitManager.getAllUnits().map((unit) => ({
    id: unit.id, owner: unit.ownerId, team: unit.team,
  })));
}

test('Settings returns to the paused skirmish and preserves its deployed units', async ({ page }) => {
  await openDeployment(page);
  await deployTrooper(page);
  await page.locator('#start-battle-btn').click();
  await expect(page.locator('#phase-text')).toHaveText('BATTLE');
  const playerUnits = (await readUnits(page)).filter((unit) => unit.owner === 'player');

  await page.keyboard.press('Escape');
  await page.locator('#pause-settings-btn').click();
  await expect(page.locator('#settings-screen')).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as GameWindow).game.isPaused)).toBe(true);
  await page.locator('#settings-back-btn').click();
  await expect(page.locator('#settings-screen')).toBeHidden();
  await expect(page.locator('#pause-menu')).toBeVisible();
  await expect(page.locator('#game-canvas')).toBeVisible();

  await page.locator('#pause-settings-btn').click();
  await page.keyboard.press('Escape');
  await expect(page.locator('#settings-screen')).toBeHidden();
  await expect(page.locator('#pause-menu')).toBeVisible();
  await page.locator('#pause-resume-btn').click();
  await expect(page.locator('#pause-menu')).toBeHidden();
  expect((await readUnits(page)).filter((unit) => unit.owner === 'player')).toEqual(playerUnits);
});

test('Play Again starts a fresh deployment with no survivors or control groups from the previous match', async ({ page }) => {
  await openDeployment(page);
  await deployTrooper(page);
  const firstArmy = await readUnits(page);
  const playerUnit = firstArmy.find((unit) => unit.owner === 'player')!;
  await page.keyboard.press('Control+a');
  await page.keyboard.press('Control+1');
  await page.locator('#start-battle-btn').click();
  await page.keyboard.press('Escape');
  await page.locator('#pause-surrender-btn').click();
  await page.getByRole('button', { name: 'Confirm', exact: true }).click();
  await expect(page.locator('#victory-text')).toHaveText('DEFEAT');
  await page.locator('#victory-play-again-btn').click();
  await expect(page.locator('#phase-text')).toBeVisible();
  await expect(page.locator('#phase-text')).toHaveText('DEPLOYMENT');

  const secondArmy = await readUnits(page);
  expect(secondArmy.some((unit) => unit.id === playerUnit.id || unit.owner === 'player')).toBe(false);
  expect(secondArmy.some((unit) => unit.team === 'enemy')).toBe(true);
  expect(secondArmy.some((unit) => firstArmy.some((previous) => previous.id === unit.id))).toBe(false);
  await page.keyboard.press('1');
  expect(await page.evaluate(() => (window as GameWindow).game.selectionManager.getSelectedUnits().length)).toBe(0);
  await expect(page.locator('#bar-credits-value')).toHaveText('1500');
  await deployTrooper(page);
});

test('starter group is paid, selected and playable in the tactical replay', async ({ page }) => {
  await openDeployment(page);
  await page.locator('#starter-group').click();
  await expect(page.locator('#starter-group')).toBeHidden();
  const units = (await readUnits(page)).filter(u => u.owner === 'player');
  expect(units.length).toBeGreaterThanOrEqual(3);
  expect(Number(await page.locator('#bar-credits-value').innerText())).toBeLessThan(1500);
  expect(await page.evaluate(() => (window as GameWindow).game.selectionManager.getSelectedUnits().length)).toBe(units.length);
  await page.locator('#start-battle-btn').click();
  await expect.poll(() => page.evaluate(() => (window as GameWindow).game.multiplayerBattleSync.getServerTick())).toBeGreaterThan(65);
  await page.keyboard.press('Escape');
  await page.locator('#pause-surrender-btn').click();
  await page.getByRole('button', { name: 'Confirm', exact: true }).click();
  await page.locator('#watch-replay').click();
  const replay = page.locator('#battle-replay');
  await expect(replay).toBeVisible();
  await expect(replay.locator('output')).toContainText('0:00');
  await replay.locator('[data-play]').click();
  await expect(replay.locator('input')).not.toHaveValue('0');
  await replay.getByRole('button', { name: 'Close' }).click();
  await expect(replay).toBeHidden();
});

test('deployment frames every objective without exposing CPU units or covering the scoreboard', async ({ page }) => {
  await openDeployment(page);
  await page.locator('#starter-group').click();
  const info = await page.evaluate(() => {
    const {game} = window as GameWindow;
    const notice = document.querySelector('#ui-notifications')!.getBoundingClientRect();
    const score = document.querySelector('#objective-status')!.getBoundingClientRect();
    const objectives = game.currentMap!.captureZones.map(zone => {
      const p = game.camera.position.clone().set(zone.x, game.getElevationAt(zone.x, zone.z), zone.z).project(game.camera);
      return Math.abs(p.x) < 0.9 && Math.abs(p.y) < 0.8;
    });
    return {objectives, clear:notice.top >= score.bottom,
      hidden:game.unitManager.getAllUnits('enemy').every(u=>!game.fogOfWarManager.isUnitVisible(u))};
  });
  expect(info).toEqual({objectives:[true,true,true],clear:true,hidden:true});
});
