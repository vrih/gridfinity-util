import { defineConfig } from 'vite';

// Relative base so the built site works from any folder or GitHub Pages path.
export default defineConfig({
  base: './',
  build: { target: 'es2022', chunkSizeWarningLimit: 2000 },
});
