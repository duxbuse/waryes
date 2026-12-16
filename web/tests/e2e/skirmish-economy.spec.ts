import { expect, test, type Page } from '@playwright/test';
import { DEFAULT_MAP_SIZE, mapSizeLabel } from '../../../shared/src/data/mapSizes';
import type { Game } from '../../src/core/Game';

type GameWindow = Window & { game: Game };

async function clickDeploymentGround(page: Page, offsetX = 0) {
  const point = await page.evaluate((offset) => {
    const { game } = window as GameWindow;
    const zone = game.currentMap?.deploymentZones.find((candidate) => candidate.team === 'player');
    if (!zone) throw new Error('Missing player deployment zone');

    const x = (zone.minX + zone.maxX) / 2 + offset;
    const z = (zone.minZ + zone.maxZ) / 2;
    game.cameraController.setPosition(x, z, true);
    game.cameraController.update(4);
    game.camera.updateMatrixWorld();
    const projected = game.camera.position.clone().set(x, game.getElevationAt(x, z), z).project(game.camera);
    return { x: (projected.x + 1) * innerWidth / 2, y: (1 - projected.y) * innerHeight / 2 };
  }, offsetX);
  await page.mouse.click(point.x, point.y);
}

async function readCredits(page: Page) {
  return page.evaluate(() => {
    const { game } = window as GameWindow;
    return {
      shown: Number(document.getElementById('bar-credits-value')?.textContent),
      spendable: game.deploymentManager.getCredits(),
    };
  });
}

async function playerTroopers(page: Page) {
  return page.evaluate(() => {
    const { game } = window as GameWindow;
    return game.unitManager.getAllUnits('player')
      .filter((unit) => unit.ownerId === 'player' && unit.unitType === 'sdf_armored_transport' && unit.passengerTypes?.includes('sdf_trooper'))
      .map((unit) => unit.id);
  });
}

test('the first wave pays for a confirmed group and leaves the rest available to spend', async ({ page }) => {
  test.setTimeout(125_000);
  await page.goto('/');
  await page.getByRole('button', { name: /skirmish/i }).click();
  await expect(page.getByRole('button', { name: mapSizeLabel(DEFAULT_MAP_SIZE), exact: true })).toHaveAttribute('aria-pressed', 'true');
  await page.locator('#map-seed').fill('42');
  await page.locator('#map-seed').press('Tab');
  await page.locator('#your-deck-select').selectOption('starter_sdf_212th_heavy_armor');
  await page.locator('#skirmish-start-btn').click();
  await expect(page.locator('#phase-text')).toHaveText('DEPLOYMENT', { timeout: 25_000 });
  await expect(page.locator('#loading-screen')).toBeHidden();

  await page.locator('#battle-unit-tabs [data-category="TNK"]').click();
  const behemoth = page.locator('#battle-unit-cards [data-unit-type="sdf_behemoth"]');
  for (const offset of [-10, 0, 10]) {
    await behemoth.click();
    await clickDeploymentGround(page, offset);
  }
  await page.locator('#battle-unit-tabs [data-category="INF"]').click();
  const trooper = page.locator('#battle-unit-cards [data-unit-type="sdf_trooper"]');
  await expect(trooper.locator('.unit-carrier')).toContainText('Armored Transport');
  for (const offset of [-20,20,30]) {
    await trooper.click();
    await clickDeploymentGround(page, offset);
  }
  await expect.poll(() => readCredits(page)).toEqual({ shown: 30, spendable: 30 });
  await expect(trooper).toHaveClass(/too-expensive/);
  const deployedTroopers = await playerTroopers(page);
  expect(deployedTroopers).toHaveLength(3);

  await page.locator('#start-battle-btn').click();
  await page.locator('#plan-wave').click();
  for (const offset of [12, 16]) {
    await trooper.click();
    await clickDeploymentGround(page, offset);
  }
  await expect(page.locator('#wave-orders')).toContainText('80 cr · 1 wave · 150 left');
  await page.locator('#confirm-wave').click();
  await expect(page.locator('#wave-orders')).toContainText('Confirmed');
  await page.screenshot({ path: test.info().outputPath('confirmed-wave.png') });
  expect(await readCredits(page)).toEqual({ shown: 30, spendable: 30 });
  await expect(trooper).not.toHaveClass(/too-expensive/, { timeout: 95_000 });
  await expect.poll(() => readCredits(page)).toEqual({ shown: 150, spendable: 150 });
  await expect(page.locator('#wave-orders')).toHaveCount(0);
  await trooper.click();
  await clickDeploymentGround(page, 20);
  await expect(trooper.locator('.unit-count-badge')).toHaveText('x6');
  await expect.poll(() => readCredits(page)).toEqual({ shown: 110, spendable: 110 });
  await expect.poll(async () => (await playerTroopers(page)).some((id) => !deployedTroopers.includes(id))).toBe(true);
});
