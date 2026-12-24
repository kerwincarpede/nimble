import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
    restoreMocks: true,
    // One process for each worker, and a context of its own for every file. A
    // process for each file takes half as long again.
    pool: "vmForks",
    // The longest page journeys take 2 to 5 seconds on an idle machine, and a
    // coverage run on a busy one stretches them past the 5-second default.
    testTimeout: 15_000,
    benchmark: { include: ["benchmarks/**/*.bench.{ts,tsx}"] },
    coverage: {
      provider: "v8",
      include: ["src/**/*.{ts,tsx}"],
      exclude: ["src/**/*.test.{ts,tsx}", "src/test/**", "src/main.tsx", "src/vite-env.d.ts"],
      reporter: ["text-summary", "html", "lcov"],
      thresholds: { lines: 90, branches: 83 },
    },
  },
});
