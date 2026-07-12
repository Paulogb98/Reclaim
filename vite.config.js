import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Electron loads the built app from a file:// URL, so assets must use
// relative paths instead of the default absolute "/".
export default defineConfig({
  base: './',
  plugins: [react()],
  server: {
    port: process.env.PORT ? Number(process.env.PORT) : 5173,
    strictPort: false,
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
  },
});
