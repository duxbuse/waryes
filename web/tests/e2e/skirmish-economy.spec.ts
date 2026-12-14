import { expect, test, type Page } from '@playwright/test';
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
      .filter((unit) => unit.ownerId === 'player' && unit.unitType === 'sdf_trooper')
      .map((unit) => unit.id);
  });
}

test('skirmish income unlocks and pays for a reinforcement', async ({ page }) => {
  test.setTimeout(50_000);
  await page.goto('/');
  await page.getByRole('button', { name: /skirmish/i }).click();
  await page.getByRole('button', { name: 'Small (300m)', exact: true }).click();
  await page.locator('#map-seed').fill('42');
  await page.locator('#map-seed').press('Tab');
  await page.locator('#your-deck-select').selectOption('starter_sdf_212th_heavy_armor');
  await page.locator('#skirmish-start-btn').click();
  await expect(page.locator('#phase-text')).toHaveText('DEPLOYMENT');
  await expect(page.locator('#loading-screen')).toBeHidden();

  await page.locator('#battle-unit-tabs [data-category="TNK"]').click();
  const behemoth = page.locator('#battle-unit-cards [data-unit-type="sdf_behemoth"]');
  for (const offset of [-10, 0, 10]) {
    await behemoth.click();
    await clickDeploymentGround(page, offset);
  }
  await page.locator('#battle-unit-cards [data-unit-type="sdf_bastion_mbt"]').click();
  await clickDeploymentGround(page, -20);

  await page.locator('#battle-unit-tabs [data-category="INF"]').click();
  const trooper = page.locator('#battle-unit-cards [data-unit-type="sdf_trooper"]');
  await trooper.click();
  await clickDeploymentGround(page, 20);
  await expect.poll(() => readCredits(page)).toEqual({ shown: 10, spendable: 10 });
  await expect(trooper).toHaveClass(/too-expensive/);
  const deployedTroopers = await playerTroopers(page);
  expect(deployedTroopers).toHaveLength(1);

  await page.locator('#start-battle-btn').click();
  await expect(trooper).not.toHaveClass(/too-expensive/, { timeout: 20_000 });
  await trooper.click();
  const beforePurchase = await readCredits(page);
  expect(beforePurchase.shown).toBeGreaterThanOrEqual(20);
  expect(beforePurchase.spendable).toBe(beforePurchase.shown);

  await clickDeploymentGround(page, 20);
  await expect(trooper.locator('.unit-count-badge')).toHaveText('x10');
  const afterPurchase = await readCredits(page);
  expect(afterPurchase.shown).toBeLessThan(beforePurchase.shown);
  expect(afterPurchase.spendable).toBe(afterPurchase.shown);
  await expect.poll(async () => (await playerTroopers(page)).some((id) => !deployedTroopers.includes(id))).toBe(true);
});
