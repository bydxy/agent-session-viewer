import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import { fileURLToPath } from 'node:url';

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      '@asv/ui/timeline3d': fileURLToPath(new URL('../../packages/ui/src/timeline3d/index.ts', import.meta.url)),
      '@asv/ui': fileURLToPath(new URL('../../packages/ui/src/index.ts', import.meta.url)),
    },
  },
  server: { host: '127.0.0.1', port: 4173 },
});
