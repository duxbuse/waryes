import { expect, test } from '@playwright/test';
import { PLAYABLE_MAP_SIZES, mapSizeLabel } from '../../../shared/src/data/mapSizes';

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
  await expect(page.locator('.size-btn')).toHaveText(PLAYABLE_MAP_SIZES.map(mapSizeLabel));
  await expect(page.locator('#skirmish-start-btn')).toBeEnabled({ timeout: 20000 });
  expect(scripts.some(path => path.includes('mapGeneratorWorker'))).toBe(true);
  expect(scripts.filter(path => /\/(three|shaders|terrain|startRuntime|battleWorker)-/.test(path))).toEqual([]);
  await page.locator('#skirmish-start-btn').click();
  await expect(page.locator('#phase-text')).toHaveText('DEPLOYMENT', { timeout: 25_000 });
  await expect(page.locator('#game-canvas')).toHaveAttribute('data-engine', /three\.js/);
  await expect(page.locator('#loading-screen')).toBeHidden();
  await page.keyboard.press('F3');
  const device = page.locator('#debug-panel .graphics-device');
  await expect(device).toBeVisible();
  const renderer = await page.locator('#game-canvas').evaluate((canvas: HTMLCanvasElement) => {
    const gl = canvas.getContext('webgl2')!;
    const info = gl.getExtension('WEBGL_debug_renderer_info');
    return info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : 'GPU model unavailable';
  });
  await expect(device).toHaveText(renderer);
  await test.info().attach('WebGL renderer', { body: renderer, contentType: 'text/plain' });
  await page.locator('#debug-panel input').last().click();
  await page.keyboard.press('F3');
  await expect(device).toBeHidden();
});
