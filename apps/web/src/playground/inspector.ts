import type { HighlightResponse, ThemeEntry, TokenInfo } from "@/wasm/nishiki-wasm";

/** Marks a playground part to compose in, this many milliseconds after the tab shows. */
export function composeIn<T extends HTMLElement>(node: T, delayMs: number): T {
  node.classList.add("cv");
  node.style.setProperty("--d", String(delayMs));
  return node;
}

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) {
    node.className = className;
  }
  if (text !== undefined) {
    node.textContent = text;
  }
  return node;
}

export function findTokenAt(
  result: HighlightResponse,
  lineIdx: number,
  utf16Col: number,
): { readonly lineIdx: number; readonly token: TokenInfo } | null {
  const line = result.lines[lineIdx];
  if (!line || line.tokens.length === 0) {
    return null;
  }
  for (const tok of line.tokens) {
    if (utf16Col >= tok.startUtf16 && utf16Col < tok.endUtf16) {
      return { lineIdx, token: tok };
    }
  }
  const last = line.tokens.at(-1);
  return last ? { lineIdx, token: last } : null;
}

export function buildInspectorContent(
  container: HTMLElement,
  result: HighlightResponse,
  picked: { readonly lineIdx: number; readonly token: TokenInfo } | null,
): void {
  container.replaceChildren();
  if (!picked) {
    const hintText = [
      "Hover a token, or put the caret on one, to see its TextMate scope stack,",
      "the theme rule that coloured it and its interned Stack(u32) handle.",
      "Drop a VS Code theme or TextMate grammar .json on the code to load it.",
    ].join(" ");
    const hint = el("div", "text-[11.5px] text-muted-foreground px-3.5 py-2.5 leading-5", hintText);
    container.append(hint);
    return;
  }

  const { lineIdx, token } = picked;
  const lineText = result.lines[lineIdx]?.text ?? "";
  const tokenText = lineText.slice(token.startUtf16, token.endUtf16);

  const head = el("div", "flex flex-col items-start gap-1.5 border-b border-border px-3.5 py-2.5");
  const tokenCode = el(
    "code",
    "rounded border border-border px-1.5 py-0.5 font-mono text-[12px] font-semibold",
    JSON.stringify(tokenText),
  );
  tokenCode.style.color = token.fg;
  tokenCode.style.backgroundColor = result.themeBg;
  const spanSummary = [
    `Ln ${lineIdx + 1}`,
    `bytes [${token.startByte}, ${token.endByte})`,
    `utf16 [${token.startUtf16}, ${token.endUtf16})`,
    `Stack(${token.stackId})`,
  ].join(" · ");
  const metaRight = el(
    "span",
    "font-mono text-[11px] text-muted-foreground tabular-nums",
    spanSummary,
  );
  head.append(tokenCode, metaRight);
  container.append(head);

  const grid = el("div", "flex flex-col gap-4 px-3.5 py-3");

  const scopeBox = el("div", "flex flex-col gap-1");
  scopeBox.append(
    el(
      "div",
      "text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
      "TextMate Scope Stack",
    ),
  );
  const scopeList = el("ol", "m-0 flex flex-col gap-0.5 pl-4 font-mono text-[11.5px]");
  for (let i = 0; i < token.scopes.length; i += 1) {
    const li = el(
      "li",
      i === 0 ? "text-foreground font-semibold" : "text-muted-foreground",
      token.scopes[i] ?? "",
    );
    scopeList.append(li);
  }
  scopeBox.append(scopeList);

  const styleBox = el("div", "flex flex-col gap-1.5");
  styleBox.append(
    el(
      "div",
      "text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
      "Theme::explain",
    ),
  );

  const fgRow = el("div", "flex items-center gap-2 font-mono text-[11.5px]");
  const swatch = el("span", "inline-block h-3 w-3 rounded-sm border border-border");
  swatch.style.backgroundColor = token.fg;
  const fgLabel = el(
    "span",
    "text-foreground",
    `${token.fg} ← ${token.fgSelector ?? "(theme default)"}`,
  );
  fgRow.append(swatch, fgLabel);
  styleBox.append(fgRow);

  if (token.bg !== null) {
    const bgRow = el("div", "flex items-center gap-2 font-mono text-[11.5px]");
    const bgSwatch = el("span", "inline-block h-3 w-3 rounded-sm border border-border");
    bgSwatch.style.backgroundColor = token.bg;
    bgRow.append(
      bgSwatch,
      el("span", "text-muted-foreground", `bg ${token.bg} ← ${token.bgSelector ?? "(rule)"}`),
    );
    styleBox.append(bgRow);
  }

  if (token.font.length > 0) {
    styleBox.append(
      el(
        "div",
        "font-mono text-[11.5px] text-muted-foreground",
        `font: ${token.font.join(", ")} ← ${token.fontSelector ?? "(default)"}`,
      ),
    );
  }

  styleBox.append(
    el(
      "div",
      "font-mono text-[11px] text-muted-foreground",
      `style: nk-s-${token.styleId} · ${result.themeName} (${result.themeScheme})`,
    ),
  );

  grid.append(scopeBox, styleBox);
  container.append(grid);
}

export function buildPaletteDots(theme: ThemeEntry): HTMLElement {
  const wrap = el("span", "inline-flex items-center gap-1");
  const colors = [theme.fg, ...theme.swatches];
  for (const hex of colors) {
    const dot = el("span", "inline-block h-2 w-2 rounded-full");
    dot.style.backgroundColor = hex;
    wrap.append(dot);
  }
  return wrap;
}

export function shortSampleLabel(label: string): string {
  const idx = label.indexOf(" (");
  return idx > 0 ? label.slice(0, idx) : label;
}
