import { expect, test } from '@playwright/test';

test('boots the game and displays the guest main menu without startup errors', async ({ page, baseURL }) => {
  const startupErrors: string[] = [];
  const loopbackConfigWarning = `[Security] VITE_API_URL must use HTTPS in production. Current: ${baseURL}`;

  page.on('console', (message) => {
    // The production build uses HTTP for this loopback-only test server.
    if (message.type() === 'error' && message.text() !== loopbackConfigWarning) {
      startupErrors.push(message.text());
    }
  });
  page.on('pageerror', (error) => startupErrors.push(error.stack ?? error.message));

  await page.goto('/');

  const menu = page.locator('#main-menu-screen');
  await expect(page).toHaveTitle(/stellar/i);
  await expect(menu).toBeVisible();
  await expect(page.locator('#loading-screen')).toBeHidden();
  const canvas = page.locator('#game-canvas');
  await expect(canvas).toBeAttached();
  await expect(canvas).not.toHaveAttribute('data-engine');
  for (const name of [/skirmish/i, /join game/i, /armoury/i, /settings/i, /login/i, /quit/i]) {
    await expect(menu.getByRole('button', { name })).toBeVisible();
  }

  expect(startupErrors, 'The game should start without console errors or uncaught exceptions').toEqual([]);
});
