import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // Small assets (the brand tile) would otherwise become data: URIs, which the window's CSP
  // (img-src falls back to default-src 'self') refuses. Every asset stays a file of the bundle.
  build: { assetsInlineLimit: 0 },
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});

