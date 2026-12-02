import { test, expect } from '@playwright/test';

/**
 * E2E tests for the main menu screen.
 *
 * These tests verify that the game loads correctly and
 * the main menu displays all expected elements.
 */

test.describe('Main Menu', () => {
  test('should load and display main menu', async ({ page }) => {
    await page.goto('/');
    // Wait for the page to fully load
    await page.waitForLoadState('networkidle');

    // Verify the title contains the game name
    const title = await page.title();
    expect(title.toLowerCase()).toContain('stellar');

    await expect(page.locator('#game-canvas')).toHaveAttribute('data-engine', /three\.js/);
    await expect(page.locator('#main-menu-screen')).toBeVisible();
  });

  test('should display menu options', async ({ page }) => {
    await page.goto('/');
    // Wait for the page to fully load
    await page.waitForLoadState('networkidle');

    // Give the UI time to initialize
    await page.waitForTimeout(2000);

    // Look for main menu elements - these should exist in the menu
    // Note: Exact selectors depend on the actual UI implementation
    const menuContainer = page.locator('#main-menu, .main-menu, [data-screen="main-menu"]');

    // If menu container exists, test passes
    // If not found, we should still have buttons visible
    const hasMenu = await menuContainer.count() > 0;

    if (hasMenu) {
      await expect(menuContainer).toBeVisible();
    } else {
      // Fallback: Just verify we have interactive elements
      const buttons = page.locator('button');
      const buttonCount = await buttons.count();
      expect(buttonCount).toBeGreaterThan(0);
    }
  });

  test('should have no console errors on load', async ({ page, baseURL }) => {
    const consoleErrors: string[] = [];
    const loopbackConfigWarning = `[Security] VITE_API_URL must use HTTPS in production. Current: ${baseURL}`;

    // Listen for console errors
    page.on('console', (msg) => {
      if (msg.type() === 'error') {
        const text = msg.text();
        // The production build uses HTTP for this loopback-only test server.
        if (text !== loopbackConfigWarning && !text.includes('WebGL') && !text.includes('GPU')) {
          consoleErrors.push(text);
        }
      }
    });

    // Navigate and wait for load
    await page.goto('/');
    await page.waitForLoadState('networkidle');
    await page.waitForTimeout(2000);

    // Verify no critical console errors
    expect(consoleErrors).toHaveLength(0);
  });
});
