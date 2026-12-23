import { defineConfig } from '@playwright/test';

const baseURL = process.env.BASE_URL ?? 'http://127.0.0.1:8765';
const ci = Boolean(process.env.CI);

export default defineConfig({
  testDir: './tests',
  fullyParallel: true,
  forbidOnly: ci,
  retries: 0,
  workers: ci ? 4 : undefined,
  timeout: 60_000,
  outputDir: './out/test-results',
  reporter: ci
    ? [['list'], ['github'], ['json', { outputFile: 'out/e2e-results.json' }]]
    : [['list'], ['json', { outputFile: 'out/e2e-results.json' }]],
  use: {
    baseURL,
    screenshot: 'only-on-failure',
    trace: 'retain-on-failure',
  },
  webServer: process.env.BASE_URL
    ? undefined
    : {
        command: 'node serve.mjs',
        url: `${baseURL}/index.html`,
        reuseExistingServer: !ci,
        timeout: 15_000,
      },
});
