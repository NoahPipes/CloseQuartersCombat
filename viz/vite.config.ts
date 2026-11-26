import { defineConfig } from 'vite';

// `base` is relative so the built site works from GitHub Pages sub-paths and local files.
export default defineConfig({
  base: './',
  build: { target: 'es2022', outDir: 'dist', chunkSizeWarningLimit: 2000 },
  server: { fs: { allow: ['..'] } },
  test: {
    include: ['tests/unit/**/*.test.ts'],
    environment: 'node',
  },
} as never);
