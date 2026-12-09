import { beforeEach, describe, expect, it } from "vitest";
import {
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
