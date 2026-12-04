import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// The backend serves the OTel .proto files under /proto and the trace API under
// /api. Proxy both to it in dev so the app runs same-origin.
export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      '/api': 'http://127.0.0.1:4747',
      '/proto': 'http://127.0.0.1:4747',
    },
  },
})
