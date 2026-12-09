import { describe, expect, it } from "vitest";
import { COALESCE_MS, createEditHistory, inferEdit } from "@/playground/edit-history";

function typeText(
  history: ReturnType<typeof createEditHistory>,
  initialCode: string,
  text: string,
  startAt: number,
  stepMs = 40,
): string {
  let code = initialCode;
  let caret = code.length;
  let now = startAt;
  for (const ch of text) {
    const next = code.slice(0, caret) + ch + code.slice(caret);
    history.record({
      beforeSelection: { start: caret, end: caret },
      nextCode: next,
      nextSelection: { start: caret + 1, end: caret + 1 },
      kind: "insert",
      changedText: ch,
      now,
    });
    code = next;
    caret += 1;
    now += stepMs;
  }
  return code;
}

describe("playground edit history", () => {
  it("coalesces word typing into word-level undo groups instead of character-by-character", () => {
    const history = createEditHistory({ code: "", selection: { start: 0, end: 0 } });
    const afterFirst = typeText(history, "", "hello ", 100);
    const afterSecond = typeText(history, afterFirst, "world", 400);
    expect(afterSecond).toBe("hello world");

    const step1 = history.undo();
    expect(step1).toEqual({ code: "hello ", selection: { start: 6, end: 6 } });

    const step2 = history.undo();
    expect(step2).toEqual({ code: "", selection: { start: 0, end: 0 } });
    expect(history.undo()).toBeNull();

    expect(history.redo()).toEqual({ code: "hello ", selection: { start: 6, end: 6 } });
    expect(history.redo()).toEqual({ code: "hello world", selection: { start: 11, end: 11 } });
    expect(history.redo()).toBeNull();
  });

  it("breaks undo groups across pauses and newlines", () => {
    const history = createEditHistory({ code: "", selection: { start: 0, end: 0 } });
    const first = typeText(history, "", "foo", 100);
    typeText(history, first, "bar", 100 + 3 * 40 + COALESCE_MS + 50);

    expect(history.undo()?.code).toBe("foo");
    expect(history.undo()?.code).toBe("");
  });

  it("clears redo stack on a new edit and resets cleanly on sample switch", () => {
    const history = createEditHistory({ code: "a", selection: { start: 1, end: 1 } });
    typeText(history, "a", "bc", 100);
    expect(history.undo()?.code).toBe("a");
    expect(history.canRedo()).toBe(true);

    typeText(history, "a", "z", 900);
    expect(history.canRedo()).toBe(false);

    history.reset({ code: "fresh", selection: { start: 0, end: 0 } });
    expect(history.canUndo()).toBe(false);
    expect(history.canRedo()).toBe(false);
  });

  it("infers single-char insert, delete, and multi-char paste edits accurately", () => {
    expect(inferEdit("let x", "let xy")).toEqual({ kind: "insert", changedText: "y" });
    expect(inferEdit("let xy", "let x")).toEqual({ kind: "delete", changedText: "y" });
    expect(inferEdit("let x", "let x = 42")).toEqual({ kind: "other", changedText: " = 42" });
  });
});
