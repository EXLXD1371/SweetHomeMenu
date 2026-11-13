import { defineConfig, loadEnv } from 'vite'
import vue from '@vitejs/plugin-vue'
export default defineConfig(({ mode }) => ({
  plugins: [vue()],
  clearScreen: false,
  server: {
    host: loadEnv(mode, '.', 'TAURI_').TAURI_DEV_HOST || '127.0.0.1',
    port: 5173,
    strictPort: true,
    watch: { ignored: ['**/target/**', '**/src-tauri/**', '**/backend/**', '**/.tools/**', '**/.runtime/**'] },
  },
}))
