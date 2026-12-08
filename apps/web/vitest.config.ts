import { defineConfig } from "vitest/config";

/**
 * Runs the unit, Story and Scene tests under `src/` in happy-dom.
 *
 * Tests sit next to the module they test, as `<module>.test.ts`, `<component>.story.test.ts` or `<component>.scene.test.ts`.
 */
export default defineConfig({
  resolve: { tsconfigPaths: true },
  test: {
    environment: "happy-dom",
    include: ["src/**/*.test.ts"],
  },
});
