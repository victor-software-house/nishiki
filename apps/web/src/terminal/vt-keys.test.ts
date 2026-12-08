import { describe, expect, it } from "vitest";
import type { VtKeyInput } from "@/terminal/vt-keys";
import { keyEventToVt } from "@/terminal/vt-keys";

function key(k: string, mods: Partial<Omit<VtKeyInput, "key">> = {}): VtKeyInput {
  return {
    key: k,
    ctrlKey: mods.ctrlKey ?? false,
    altKey: mods.altKey ?? false,
    metaKey: mods.metaKey ?? false,
    shiftKey: mods.shiftKey ?? false,
  };
}

describe("keyEventToVt", () => {
  it("ignores meta shortcuts so browser hotkeys pass through", () => {
    expect(keyEventToVt(key("c", { metaKey: true }))).toBeNull();
    expect(keyEventToVt(key("Enter", { metaKey: true }))).toBeNull();
  });

  it("maps Ctrl+letter keys to ASCII control bytes", () => {
    expect(keyEventToVt(key("c", { ctrlKey: true }))).toBe("\u0003");
    expect(keyEventToVt(key("d", { ctrlKey: true }))).toBe("\u0004");
    expect(keyEventToVt(key("l", { ctrlKey: true }))).toBe("\u000c");
  });

  it("encodes navigation, editing, and Shift+Tab sequences", () => {
    expect(keyEventToVt(key("Enter"))).toBe("\r");
    expect(keyEventToVt(key("Backspace"))).toBe("\u007f");
    expect(keyEventToVt(key("Tab"))).toBe("\t");
    expect(keyEventToVt(key("Tab", { shiftKey: true }))).toBe("\u001b[Z");
    expect(keyEventToVt(key("Escape"))).toBe("\u001b");
    expect(keyEventToVt(key("ArrowUp"))).toBe("\u001b[A");
    expect(keyEventToVt(key("ArrowDown"))).toBe("\u001b[B");
    expect(keyEventToVt(key("ArrowRight"))).toBe("\u001b[C");
    expect(keyEventToVt(key("ArrowLeft"))).toBe("\u001b[D");
    expect(keyEventToVt(key("Home"))).toBe("\u001b[H");
    expect(keyEventToVt(key("End"))).toBe("\u001b[F");
    expect(keyEventToVt(key("Delete"))).toBe("\u001b[3~");
    expect(keyEventToVt(key("PageUp"))).toBe("\u001b[5~");
    expect(keyEventToVt(key("PageDown"))).toBe("\u001b[6~");
  });

  it("passes plain printable characters and ignores bare modifiers", () => {
    expect(keyEventToVt(key("a"))).toBe("a");
    expect(keyEventToVt(key("Z", { shiftKey: true }))).toBe("Z");
    expect(keyEventToVt(key("Shift", { shiftKey: true }))).toBeNull();
    expect(keyEventToVt(key("a", { altKey: true }))).toBeNull();
  });
});
