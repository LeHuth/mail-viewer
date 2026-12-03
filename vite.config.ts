import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

// In a plain browser the UI talks to the Rust dev server (`npm run dev-server`) through this proxy.
// Ports differ from boxoffice-viewer's so both can run at once.
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: {
    port: 1430,
    strictPort: true,
    proxy: { "/api": "http://127.0.0.1:8797" },
  },
  build: { target: "es2022" },
});
