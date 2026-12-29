import { defineConfig, devices } from '@playwright/test';
import * as folder from './folder.cjs';

// All tests use the whole website, served from the source folders. One project per part of it:
// `--project=demos` runs tests/demos.spec.ts.
const PORT = Number(process.env.E2E_PORT) || folder.PORT;
const PARTS = ['dimension', 'demos', 'editor', 'mathlib', 'pointsetregistration'];
// These draw with WebGPU. Without a graphics card, Playwright's Chromium can only check that the
// page says so. `BROWSER_CHANNEL=msedge` (or `chrome`) uses the browser of this computer, which draws.
const PARTS_3D = ['physics', 'render', 'kinematics', 'geometry'];
const channel = process.env.BROWSER_CHANNEL || undefined;

// Playwright downloads its own browser (`npx playwright install chromium`).
// Set CHROMIUM_PATH to use one that is already on this computer.
const executablePath = process.env.CHROMIUM_PATH || undefined;

export default defineConfig({
  testDir: './tests',
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  fullyParallel: true,
  // The demos compute all the time, so more pages at once would make each of them slow.
  workers: process.env.CI ? 2 : 4,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    ...devices['Desktop Chrome'],
    baseURL: `http://localhost:${PORT}`,
    trace: 'on-first-retry',
    screenshot: 'only-on-failure',
  },
  projects: [
    ...PARTS.map((name) => ({
      name,
      // The algorithm pages have one more file per topic.
      testMatch: name === 'demos' ? ['demos.spec.ts', 'topics/*.spec.ts'] : `${name}.spec.ts`,
      use: { launchOptions: { executablePath } },
    })),
    ...PARTS_3D.map((name) => ({
      name,
      testMatch: `${name}.spec.ts`,
      use: {
        channel,
        launchOptions: {
          args: ['--enable-unsafe-webgpu', '--ignore-gpu-blocklist'],
          executablePath: channel ? undefined : executablePath,
        },
      },
    })),
  ],
  webServer: {
    command: `node serve.mjs site ${PORT}`,
    // A server that is already running is only used if it serves this folder.
    url: `http://localhost:${PORT}${folder.SIGN}`,
    reuseExistingServer: !process.env.CI,
  },
});
