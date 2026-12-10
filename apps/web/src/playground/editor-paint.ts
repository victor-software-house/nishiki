import { wrappedRows } from "@/playground/caret";
import { textCursor } from "@/playground/highlight-api";
import { hexRgb, isLight } from "@/stage/colour";
import type { HighlightResponse } from "@/wasm/nishiki-wasm";

/** The editor's DOM: a scrolling region with the line-number gutter beside the code. */
export interface EditorNodes {
  readonly scroll: HTMLElement;
  readonly rows: HTMLElement;
  readonly gutter: HTMLElement;
  readonly code: HTMLElement;
}

const GUTTER_CLASS = [
  "nk-pg-gutter sticky left-0 z-[1] m-0 flex-none select-none border-r border-border/70",
  "px-3.5 py-3.5 text-right font-mono text-[14.5px] leading-[1.65]",
  "text-muted-foreground/75 tabular-nums whitespace-pre",
].join(" ");

const CODE_CLASS = [
  "nk-preview nk-pg-code m-0 min-w-0 flex-1 px-4 py-3.5 font-mono text-[14.5px]",
  "leading-[1.65] whitespace-pre outline-none",
].join(" ");

/** Builds the editor inside `host`, which the view leaves empty for it. */
export function buildEditorNodes(host: HTMLElement): EditorNodes {
  const scroll = document.createElement("div");
  scroll.className = "min-h-0 flex-1 overflow-auto";
  scroll.tabIndex = 0;
  scroll.setAttribute("role", "region");
  scroll.setAttribute("aria-label", "Code editor viewport");
  const gutter = document.createElement("div");
  gutter.className = GUTTER_CLASS;
  gutter.setAttribute("aria-hidden", "true");
  const code = document.createElement("div");
  code.className = CODE_CLASS;
  code.contentEditable = "plaintext-only";
  code.spellcheck = false;
  code.setAttribute("role", "textbox");
  code.setAttribute("aria-multiline", "true");
  code.setAttribute("aria-label", "Code");
  const rows = document.createElement("div");
  rows.className = "flex min-h-full min-w-full";
  rows.append(gutter, code);
  scroll.append(rows);
  host.replaceChildren(scroll);
  return { scroll, rows, gutter, code };
}

/** Translucent tinted background matching the editor canvas for both dark and light themes. */
export function editorSurfaceBg(themeBg: string): string {
  const light = isLight(hexRgb(themeBg));
  return `color-mix(in srgb, ${themeBg} ${light ? 80 : 40}%, transparent)`;
}

/** Tints the scroll region, the gutter and the caret with the theme's colours. */
export function paintTheme(nodes: EditorNodes, result: HighlightResponse): void {
  const light = isLight(hexRgb(result.themeBg));
  nodes.scroll.style.backgroundColor = editorSurfaceBg(result.themeBg);
  nodes.gutter.style.backgroundColor = `color-mix(in srgb, ${result.themeBg} ${light ? 86 : 88}%, transparent)`;
  nodes.gutter.style.color = `color-mix(in srgb, ${result.themeFg} 42%, transparent)`;
  nodes.code.style.color = result.themeFg;
  nodes.code.style.caretColor = result.themeFg;
}

/**
 * Writes the line numbers.
 *
 * Unwrapped lines take one row each.
 * A wrapped line's number row is as tall as the rows its text draws.
 */
export function paintGutter(
  nodes: EditorNodes,
  result: HighlightResponse | null,
  wrap: boolean,
): void {
  const lines = result?.lines ?? [];
  if (!wrap) {
    const count = Math.max(1, lines.length);
    nodes.gutter.textContent = Array.from({ length: count }, (_, i) => String(i + 1)).join("\n");
    return;
  }
  const style = getComputedStyle(nodes.code);
  const lineHeight =
    Number.parseFloat(style.lineHeight) || Number.parseFloat(style.fontSize) * 1.65;
  const range = document.createRange();
  const at = textCursor(nodes.code);
  const rows: Array<HTMLElement> = [];
  let offset = 0;
  for (const [i, line] of lines.entries()) {
    const start = at(offset);
    const end = at(offset + line.text.length);
    range.setStart(start.node, start.offset);
    range.setEnd(end.node, end.offset);
    const row = document.createElement("div");
    row.textContent = String(i + 1);
    row.style.height = `${(line.text.length > 0 ? wrappedRows(range) : 1) * lineHeight}px`;
    rows.push(row);
    offset += line.text.length + 1;
  }
  nodes.gutter.replaceChildren(...rows);
}

/** Switches the code between wrapped lines and one long row per line. */
export function paintWrap(nodes: EditorNodes, wrap: boolean): void {
  nodes.code.style.whiteSpace = wrap ? "pre-wrap" : "pre";
  nodes.code.style.overflowWrap = wrap ? "break-word" : "normal";
  nodes.scroll.style.overflowX = wrap ? "hidden" : "auto";
  nodes.rows.style.width = wrap ? "100%" : "max-content";
}
