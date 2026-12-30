import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import { fileURLToPath } from 'node:url';

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      '@asv/ui/timeline3d': fileURLToPath(new URL('./packages/ui/src/timeline3d/index.ts', import.meta.url)),
      '@asv/ui': fileURLToPath(new URL('./packages/ui/src/index.ts', import.meta.url)),
    },
  },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./packages/ui/src/tests/setup.ts'],
    include: [
      'packages/ui/src/**/*.test.{ts,tsx}',
      'apps/web/src/**/*.test.{ts,tsx}',
    ],
    css: true,
  },
});
