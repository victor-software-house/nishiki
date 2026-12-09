import { describe, expect, it } from "vitest";
import type { BoxDrawingContext } from "@/terminal/box-drawing";
import { drawBoxDrawing } from "@/terminal/box-drawing";

interface RectCall {
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
}

interface FakeBoxCtx {
  readonly ctx: BoxDrawingContext;
  readonly rects: Array<RectCall>;
}

function fakeCtx(): FakeBoxCtx {
  const rects: Array<RectCall> = [];
  const ctx: BoxDrawingContext = {
    fillStyle: "#ffffff",
    strokeStyle: "#ffffff",
    lineWidth: 1,
    fillRect(x: number, y: number, w: number, h: number) {
      rects.push({ x, y, w, h });
    },
    save() {
      /* noop */
    },
    restore() {
      /* noop */
    },
    beginPath() {
      /* noop */
    },
    moveTo() {
      /* noop */
    },
    arcTo() {
      /* noop */
    },
    lineTo() {
      /* noop */
    },
    stroke() {
      /* noop */
    },
  };
  return { ctx, rects };
}

describe("drawBoxDrawing", () => {
  it("ignores non-box-drawing codepoints", () => {
    const { ctx, rects } = fakeCtx();
    expect(drawBoxDrawing(ctx, "A".charCodeAt(0), 0, 0, 8, 20)).toBe(false);
    expect(rects).toEqual([]);
  });

  it("spans full cell height for vertical tree branches with zero vertical gap", () => {
    const { ctx, rects } = fakeCtx();
    expect(drawBoxDrawing(ctx, 0x25_02, 0, 20, 8, 20)).toBe(true);
    expect(rects).toHaveLength(1);
    expect(rects[0]?.y).toBe(20);
    expect(rects[0]?.h).toBe(20);
  });

  it("draws tree tees, corners, ctl-core double header joins, and dashed dividers", () => {
    for (const ch of ["├", "└", "─", "┌", "┐", "┘", "╞", "═", "╪", "╡", "┆", "╭", "╯"]) {
      const { ctx, rects } = fakeCtx();
      expect(drawBoxDrawing(ctx, ch.charCodeAt(0), 0, 0, 8, 20)).toBe(true);
      if (ch !== "╭" && ch !== "╯") {
        expect(rects.length).toBeGreaterThan(0);
      }
    }
  });
});
