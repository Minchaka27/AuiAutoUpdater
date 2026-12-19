import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

// Configuration Vite d'AuiUpdater (frontend Tauri).
// - base './' : chemins relatifs, requis pour le protocole d'assets de Tauri en production.
// - port 1420 : port attendu côté Tauri (devUrl du dev server).
// - watch.ignored : évite les rechargements en boucle pendant la compilation Rust.
// - test : configuration Vitest (tests unitaires des helpers purs de src/lib).
export default defineConfig({
  plugins: [react()],
  base: './',
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: {
    target: 'es2021',
    outDir: 'dist',
    sourcemap: false,
    chunkSizeWarningLimit: 900,
  },
  test: {
    environment: 'node',
    include: ['src/**/*.test.ts'],
  },
});
