import { defineConfig } from 'vitest/config';

// Port fixe : Tauri l'attend (voir src-tauri/tauri.conf.json).
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  build: { target: 'es2022' },
  test: { setupFiles: ['tests/setup.ts'] },
});
