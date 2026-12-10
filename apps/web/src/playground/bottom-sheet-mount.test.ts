import { describe, expect, it, vi } from "vitest";
import { attachBottomSheet, dragDismisses, PHONE_QUERY } from "@/playground/bottom-sheet-mount";

describe("bottom sheet", () => {
  it("dismisses after a long drag or a quick flick, and springs back otherwise", () => {
    expect(dragDismisses(130, 0, 400)).toBe(true);
    expect(dragDismisses(100, 0, 300)).toBe(true);
    expect(dragDismisses(80, 0, 400)).toBe(false);
    expect(dragDismisses(30, 0.8, 400)).toBe(true);
    expect(dragDismisses(20, 2, 400)).toBe(false);
    expect(dragDismisses(0, 0, 400)).toBe(false);
  });

  it("returns focus to the control that opened it when it closes", () => {
    const root = document.createElement("div");
    root.className = "nk-pg-root";
    const toggle = document.createElement("button");
    toggle.setAttribute("data-settings-toggle", "");
    const sheet = document.createElement("div");
    sheet.tabIndex = -1;
    const close = document.createElement("button");
    sheet.append(close);
    root.append(toggle, sheet);
    document.body.append(root);

    const args = { open: true, takesFocus: true, returnTo: "[data-settings-toggle]" };
    const attached = attachBottomSheet(sheet, args, () => undefined);
    close.focus();
    attached.update({ ...args, open: false });
    expect(document.activeElement).toBe(toggle);
    attached.dispose();
    root.remove();
  });

  it("on a phone, dismisses when focus leaves for anything but its opener", () => {
    vi.stubGlobal("matchMedia", (query: string) => ({ matches: query === PHONE_QUERY }));
    const root = document.createElement("div");
    root.className = "nk-pg-root";
    const toggle = document.createElement("button");
    toggle.setAttribute("data-settings-toggle", "");
    const sheet = document.createElement("div");
    const inner = document.createElement("button");
    sheet.append(inner);
    const covered = document.createElement("button");
    root.append(toggle, sheet, covered);
    document.body.append(root);

    let dismissals = 0;
    const args = { open: true, takesFocus: true, returnTo: "[data-settings-toggle]" };
    const attached = attachBottomSheet(sheet, args, () => {
      dismissals += 1;
    });
    inner.focus();
    toggle.focus();
    expect(dismissals).toBe(0);
    covered.focus();
    expect(dismissals).toBe(1);
    attached.dispose();
    root.remove();
    vi.unstubAllGlobals();
  });
});
