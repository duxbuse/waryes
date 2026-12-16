import { defineConfig, devices } from '@playwright/test';
import { graphicsLaunch } from './scripts/graphicsLaunch.mjs';

/**
 * Playwright configuration for Stellar Siege E2E testing.
 *
 * Features:
 * - Builds the client and serves it from the game server before tests
 * - Screenshots on failure for debugging
 * - Sensible timeouts for game loading
 * - Chromium-only for game testing (WebGL)
 */
const port = '5174';
const origin = `http://127.0.0.1:${port}`;

export default defineConfig({
  // Test directory for E2E tests
  testDir: './tests/e2e',

  // Maximum time one test can run
  timeout: 30_000,

  // Maximum time for expect() assertions
  expect: {
    timeout: 10_000,
  },

  // Run tests in parallel (set to false if tests interfere with each other)
  fullyParallel: true,

  // Fail the build on CI if you accidentally left test.only in the source code
  forbidOnly: !!process.env.CI,

  // Retry failed tests on CI only
  retries: process.env.CI ? 2 : 0,

  // Limit parallel workers on CI to avoid resource contention
  workers: process.env.CI ? 1 : undefined,

  // Reporter configuration
  reporter: [
    ['list'],
    ['html', { open: 'never' }],
  ],

  // Shared settings for all projects
  use: {
    // Base URL for navigation
    baseURL: origin,

    // Capture screenshot on failure
    screenshot: 'only-on-failure',

    // Capture trace on failure for debugging
    trace: 'on-first-retry',

    // Video recording (disabled by default, enable for debugging)
    video: 'off',

    // Viewport size suitable for game testing
    viewport: { width: 1280, height: 720 },

    // Ignore HTTPS errors (not relevant for local dev)
    ignoreHTTPSErrors: true,
  },

  // Configure projects for different browsers
  projects: [
    {
      name: 'chromium',
      use: {
        ...devices['Desktop Chrome'],
        // Allow software fallback on CI workers without hardware WebGL.
        launchOptions: {
          executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
          env: { ...process.env, ...graphicsLaunch() },
          args: ['--enable-gpu', '--enable-unsafe-swiftshader'],
        },
      },
    },
    // Firefox and WebKit can be added for cross-browser testing
    // but are disabled by default since game uses WebGL features
    // that work best in Chromium
    //
    // {
    //   name: 'firefox',
    //   use: { ...devices['Desktop Firefox'] },
    // },
    // {
    //   name: 'webkit',
    //   use: { ...devices['Desktop Safari'] },
    // },
  ],

  webServer: {
    command: 'bun run build --mode e2e && cd ../server && exec bun start',
    url: `${origin}/health`,
    env: {
      SERVER_HOST: '127.0.0.1',
      PORT: port,
      ALLOWED_ORIGIN: origin,
      VITE_API_URL: origin,
      VITE_WS_URL: `ws://127.0.0.1:${port}`,
      // Guest starter decks should work without PostgreSQL or Redis.
      DATABASE_URL: 'postgres://playwright:playwright@127.0.0.1:1/playwright',
      JWT_SECRET: 'playwright-local-fixture',
      REDIS_URL: '',
      // Give the reloaded software-rendered guest time to resume and issue a move.
      VICTORY_POINTS: '30',
      BATTLE_TIME_LIMIT_SECONDS: '180',
    },
    timeout: 120_000,
    stdout: 'pipe',
    stderr: 'pipe',
  },

  // Output directory for test artifacts (screenshots, traces, videos)
  outputDir: './test-results',
});
