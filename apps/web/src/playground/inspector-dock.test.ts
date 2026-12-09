import { describe, expect, it } from "vitest";
import {
  clampInspectorWidth,
  INSPECTOR_MAX_PX,
  INSPECTOR_MIN_PX,
  inspectorMaxWidth,
  widthForKey,
} from "@/playground/inspector-dock";
import type { SplitterReport } from "@/playground/splitter-mount";
import { attachInspectorSplitter } from "@/playground/splitter-mount";

describe("inspector dock", () => {
  it("caps the inspector at 520 px and at 55% of the body", () => {
    expect(inspectorMaxWidth(2000)).toBe(INSPECTOR_MAX_PX);
    expect(inspectorMaxWidth(700)).toBe(385);
    expect(inspectorMaxWidth(300)).toBe(INSPECTOR_MIN_PX);
    expect(inspectorMaxWidth(Number.POSITIVE_INFINITY)).toBe(INSPECTOR_MAX_PX);
  });

  it("clamps a chosen width between the bounds", () => {
    expect(clampInspectorWidth(100, 1200)).toBe(INSPECTOR_MIN_PX);
    expect(clampInspectorWidth(9000, 1200)).toBe(INSPECTOR_MAX_PX);
    expect(clampInspectorWidth(300.4, 1200)).toBe(300);
    expect(clampInspectorWidth(500, 700)).toBe(385);
  });

  it("moves the splitter with the arrows, Home, End and Enter", () => {
    expect(widthForKey("ArrowLeft", false, 300, 1200)).toBe(316);
    expect(widthForKey("ArrowRight", false, 300, 1200)).toBe(284);
    expect(widthForKey("ArrowLeft", true, 300, 1200)).toBe(348);
    expect(widthForKey("ArrowRight", true, 240, 1200)).toBe(INSPECTOR_MIN_PX);
    expect(widthForKey("Home", false, 400, 1200)).toBe(INSPECTOR_MIN_PX);
    expect(widthForKey("End", false, 300, 1200)).toBe(INSPECTOR_MAX_PX);
    expect(widthForKey("Enter", false, 480, 1200)).toBe(300);
    expect(widthForKey("a", false, 300, 1200)).toBeNull();
  });

  it("writes the width and the separator values, and reports key presses", () => {
    const body = document.createElement("div");
    const handle = document.createElement("div");
    handle.className = "nk-pg-splitter";
    const cell = document.createElement("div");
    cell.className = "nk-pg-inspector-cell";
    body.append(handle, cell);
    document.body.append(body);
    const reports: Array<SplitterReport> = [];
    const splitter = attachInspectorSplitter(body, { open: true, width: 340 }, (next) => {
      reports.push(next);
    });
    expect(body.style.getPropertyValue("--nk-inspector-w")).toBe("340px");
    expect(handle.getAttribute("aria-valuenow")).toBe("340");

    handle.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true }));
    expect(handle.getAttribute("aria-valuenow")).toBe("356");
    expect(reports.at(-1)).toEqual({ _tag: "Moved", width: 356 });

    handle.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    expect(reports.at(-1)).toEqual({ _tag: "Moved", width: 300 });

    splitter.update({ open: false, width: 300 });
    expect(body.dataset["resizing"]).toBeUndefined();
    splitter.dispose();
    body.remove();
  });
});
