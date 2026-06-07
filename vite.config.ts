import path from "node:path";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
/// <reference types="vitest" />
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vite";

export default defineConfig({
  // `svelteTesting` adds the browser resolve condition + auto-cleanup that
  // @testing-library/svelte component mounting needs under vitest/jsdom.
  plugins: [svelte(), tailwindcss(), svelteTesting()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  envPrefix: ["VITE_", "TAURI_"],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.{test,spec}.{ts,svelte.ts}"],
    globals: false,
    setupFiles: ["./src/vitest-setup.ts"],
    coverage: {
      provider: "v8",
      reporter: ["lcov", "text-summary"],
      reportsDirectory: "./coverage/frontend",
      include: ["src/**/*.{ts,svelte,svelte.ts}"],
      exclude: ["src/bindings.ts", "src/vitest-setup.ts", "src/**/*.{test,spec}.{ts,svelte.ts}"],
    },
  },
});
