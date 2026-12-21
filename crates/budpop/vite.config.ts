import { fileURLToPath, URL } from "node:url";
import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

const page = (file: string) => fileURLToPath(new URL(file, import.meta.url));

// https://vite.dev/config/
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    target: "es2022",
    // three.js is bundled locally; the app never loads it over the network.
    chunkSizeWarningLimit: 900,
    rollupOptions: {
      input: {
        main: page("./index.html"),
        popup: page("./popup.html"),
        flyout: page("./flyout.html"),
      },
    },
  },
});
