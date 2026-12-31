import { defineConfig } from 'vitest/config';

// Unit tests live under src/ (vitest). The e2e/ Playwright specs are run
// separately via `pnpm test:e2e` and must NOT be collected by vitest.
export default defineConfig({
  test: {
    // Project-level DOM env (t3code no-dom-test-environment) — do not set per-file.
    environment: 'jsdom',
    retry: 0,
    env: {
      HTTPS_PROXY: 'http://127.0.0.1:9',
      HTTP_PROXY: 'http://127.0.0.1:9',
      NO_PROXY: '127.0.0.1,localhost',
    },
    coverage: {
      provider: 'v8',
      reporter: ['text', 'json-summary'],
      include: ['src/**/*.{ts,tsx}'],
      exclude: ['src/**/*.test.{ts,tsx}', 'src/test-setup.ts', 'src/generated/**', 'src/paraglide/**', 'src/paraglide-input/**'],
      thresholds: {
        lines: 50,
      },
    },
    include: [
      'src/**/*.{test,spec}.{ts,tsx}',
      'e2e/lib/**/*.test.ts',
      'e2e/review/**/*.test.ts',
      'e2e/real-backend/**/*.test.ts',
    ],
    // Exclude the Playwright specs (e2e/*.spec.ts) but allow the pure unit-tested
    // e2e/lib helpers above to be collected by vitest.
    exclude: ['e2e/*.spec.ts', 'node_modules/**', 'dist/**'],
    setupFiles: ['src/test-setup.ts'],
  },
});
