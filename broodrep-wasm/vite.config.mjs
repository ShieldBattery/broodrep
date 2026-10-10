import { defineConfig } from 'vite'

export default defineConfig({
  root: 'examples',
  // wasm-pack's web target loads WASM through explicit async init(); no Vite plugins needed.
  server: {
    port: 3000,
    open: true,
    fs: {
      allow: ['..'],
    },
  },
})
