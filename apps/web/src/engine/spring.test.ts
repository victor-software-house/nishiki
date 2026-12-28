import { describe, expect, it } from "vite-plus/test";
import { read, retarget, still } from "@/engine/spring";

describe("closed-form spring", () => {
  it("stays settled when created still", () => {
    const spring = still(42);
    const sample = read(spring, 100);
    expect(sample.value).toBe(42);
    expect(sample.speed).toBe(0);
    expect(sample.done).toBe(true);
  });

  it("converges smoothly to a new target and preserves velocity on retarget", () => {
    const initial = still(0);
    const moving = retarget(initial, 100, { period: 0.4, bounce: 0 }, 0);
    const mid = read(moving, 100);
    expect(mid.value).toBeGreaterThan(0);
    expect(mid.value).toBeLessThan(100);
    expect(mid.done).toBe(false);

    const reversed = retarget(moving, 0, { period: 0.4, bounce: 0 }, 100);
    expect(reversed.from).toBeCloseTo(mid.value, 6);
    expect(reversed.speed).toBeCloseTo(mid.speed, 6);

    const settled = read(reversed, 5000);
    expect(settled.value).toBe(0);
    expect(settled.done).toBe(true);
  });
});
