import { describe, expect, it } from "vitest";
import { CHARS_PER_TOKEN, streamPosAt } from "@/playground/stream-clock";

describe("stream clock", () => {
  it("writes tps tokens of characters each second", () => {
    expect(streamPosAt(1000, 60, 10_000)).toBe(60 * CHARS_PER_TOKEN);
    expect(streamPosAt(500, 150, 10_000)).toBe(75 * CHARS_PER_TOKEN);
  });

  it("reaches 2000 tok/s, past what a timer per chunk could", () => {
    expect(streamPosAt(250, 2000, 10_000)).toBe(500 * CHARS_PER_TOKEN);
  });

  it("stays between 0 and the length", () => {
    expect(streamPosAt(-5, 400, 100)).toBe(0);
    expect(streamPosAt(60_000, 400, 100)).toBe(100);
  });
});
