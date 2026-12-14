import { expect, test } from '@playwright/test';

test('the battle renderer first loads at deployment, after the menu and map preview', async ({ page }) => {
  const scripts: string[] = [];
  page.on('request', request => {
    const url = new URL(request.url());
    if (url.pathname.startsWith('/assets/') && url.pathname.endsWith('.js')) scripts.push(url.pathname);
  });
  await page.goto('/');
  await expect(page.locator('#btn-skirmish')).toBeVisible();
  expect(scripts).toHaveLength(1);
  await page.locator('#btn-auth').click();
  await page.locator('#btn-guest').click();
  await page.locator('#btn-join-game').click();
  await expect(page.locator('#join-game-screen')).toBeVisible();
  await page.getByRole('button', { name: /back to menu/i }).click();
  await page.locator('#btn-skirmish').click();
  await page.getByRole('button', { name: 'Small (300m)', exact: true }).click();
  await expect(page.locator('#skirmish-start-btn')).toBeEnabled({ timeout: 20000 });
  expect(scripts.some(path => path.includes('mapGeneratorWorker'))).toBe(true);
  expect(scripts.filter(path => /\/(three|shaders|terrain|startRuntime|battleWorker)-/.test(path))).toEqual([]);
  await page.locator('#skirmish-start-btn').click();
  await expect(page.locator('#phase-text')).toHaveText('DEPLOYMENT');
  await expect(page.locator('#game-canvas')).toHaveAttribute('data-engine', /three\.js/);
});
