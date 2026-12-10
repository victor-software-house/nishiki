import { beforeEach, describe, expect, it } from "vitest";
import {
  DEFAULT_LAYOUT,
  layoutOf,
  loadPersisted,
  MAX_STORAGE_BYTES,
  savePersisted,
  STORAGE_KEY,
} from "@/playground/persistence";

describe("playground persistence", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("round-trips a valid persisted playground state", () => {
    const state = {
      sampleId: "rust-stream",
      language: "rust",
      theme: "tokyo-night",
      renderMode: "highlight-api",
      stability: "zero-flicker",
      code: "fn main() {}",
    } as const;
    savePersisted(state);
    expect(loadPersisted()).toEqual(state);
  });

  it("decodes an entry saved before the layout keys, with the layout defaults", () => {
    const old = {
      sampleId: "rust-stream",
      language: "rust",
      theme: "tokyo-night",
      renderMode: "html",
      stability: "balanced",
      code: "fn main() {}",
    };
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(old));
    const saved = loadPersisted();
    expect(saved).toEqual(old);
    expect(layoutOf(saved)).toEqual({
      wrap: true,
      speedTps: 150,
      inspectorOpen: true,
      inspectorWidth: 300,
    });
    expect(layoutOf(null)).toEqual(DEFAULT_LAYOUT);
  });

  it("round-trips the layout keys", () => {
    const state = {
      sampleId: "rust-stream",
      language: "rust",
      theme: "tokyo-night",
      renderMode: "highlight-api",
      stability: "zero-flicker",
      code: "fn main() {}",
      wrap: false,
      speedTps: 2000,
      inspectorOpen: false,
      inspectorWidth: 412,
    } as const;
    savePersisted(state);
    expect(layoutOf(loadPersisted())).toEqual({
      wrap: false,
      speedTps: 2000,
      inspectorOpen: false,
      inspectorWidth: 412,
    });
  });

  it("clamps out-of-range persisted inspector widths", () => {
    const base = {
      sampleId: "rust-stream",
      language: "rust",
      theme: "tokyo-night",
      renderMode: "highlight-api",
      stability: "zero-flicker",
      code: "fn main() {}",
    } as const;
    expect(layoutOf({ ...base, inspectorWidth: 40 }).inspectorWidth).toBe(220);
    expect(layoutOf({ ...base, inspectorWidth: 9999 }).inspectorWidth).toBe(520);
  });

  it("returns null for an unknown stream speed", () => {
    window.localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        sampleId: "x",
        language: "auto",
        theme: "t",
        renderMode: "html",
        stability: "fast",
        code: "",
        speedTps: 61,
      }),
    );
    expect(loadPersisted()).toBeNull();
  });

  it("returns null for malformed JSON or schema mismatches", () => {
    window.localStorage.setItem(STORAGE_KEY, "{not valid");
    expect(loadPersisted()).toBeNull();

    window.localStorage.setItem(STORAGE_KEY, JSON.stringify({ sampleId: "x", renderMode: "bad" }));
    expect(loadPersisted()).toBeNull();
  });

  it("skips writing payloads larger than MAX_STORAGE_BYTES", () => {
    savePersisted({
      sampleId: "huge",
      language: "rust",
      theme: "monokai",
      renderMode: "html",
      stability: "fast",
      code: "x".repeat(MAX_STORAGE_BYTES + 1),
    });
    expect(window.localStorage.getItem(STORAGE_KEY)).toBeNull();
  });
});
