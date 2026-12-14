/// <reference types="vitest" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { configDefaults } from "vitest/config";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig(() => ({
  plugins: [react()],

  // Shared stubs for browser APIs jsdom lacks (matchMedia, ResizeObserver);
  // see src/test/setup.ts. Applies to every test file, so the setup itself
  // must stay a no-op outside the jsdom environment.
  test: {
    setupFiles: ["src/test/setup.ts"],
    // tmp/wt/<task>/ and .agents/worktrees/ hold git worktrees; their test
    // files resolve against their own node_modules and fail with dual React.
    // target/ is the cargo workspace's build dir at the repo root — nothing in
    // it is a test file, but scanning it costs the whole tree.
    // Spread the defaults — a bare exclude array REPLACES them and drags
    // node_modules test files in (#259). Mirrors server.watch.ignored below.
    exclude: [
      ...configDefaults.exclude,
      "**/tmp/**",
      "**/.agents/**",
      "**/target/**",
      // E2E harness tests run under node --test, not vitest.
      "**/e2e/**",
    ],
  },

  // react-rnd's Draggable reads `process.env.DRAGGABLE_DEBUG` at render
  // time (its `log()` helper). The webview has no Node `process` global, so
  // the bare read throws ReferenceError and React unmounts the whole tree —
  // the app window goes blank the moment the preview dialog opens. Replace
  // the reference at bundle time: top-level `define` covers the production
  // Rollup build, `optimizeDeps.esbuildOptions.define` covers the dev
  // prebundle (esbuild does not apply top-level define to optimized deps).
  define: {
    "process.env.DRAGGABLE_DEBUG": "undefined",
  },
  optimizeDeps: {
    esbuildOptions: {
      define: {
        "process.env.DRAGGABLE_DEBUG": "undefined",
      },
    },
  },

  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Bind IPv4 explicitly: WebKitGTK resolves localhost to 127.0.0.1 while
    // Node/Vite can bind only ::1, which leaves the dev window blank.
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // tmp/ and .agents/worktrees/ hold worktrees and scratch dirs (VM disks,
      // xwin caches with symlink loops, agent checkouts with own node_modules)
      // — watching them once crashed the dev server with ELOOP on a recursive symlink.
      // target/ is the cargo workspace's build dir at the repo root; src-tauri/
      // watcher.
      ignored: [
        "**/src-tauri/**",
        "**/target/**",
        "**/tmp/**",
        "**/.agents/**",
      ],
    },
  },
}));
