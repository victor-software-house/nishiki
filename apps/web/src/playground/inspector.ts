import type { InspectedToken } from "@/playground/playground-model";
import type { HighlightResponse, TokenInfo } from "@/wasm/nishiki-wasm";

/** The token inspector panel's id, which its toggle and its splitter name in `aria-controls`. */
export const INSPECTOR_ID = "nk-pg-inspector";

export const INSPECTOR_HINT = [
  "Hover a token, or put the caret on one, to see its TextMate scope stack,",
  "the theme rule that coloured it and its interned Stack(u32) handle.",
  "Drop a VS Code theme or TextMate grammar .json on the code to load it.",
].join(" ");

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

/** The token as the inspector shows it, with its text and the theme that coloured it. */
export function inspectedToken(
  result: HighlightResponse,
  picked: { readonly lineIdx: number; readonly token: TokenInfo } | null,
): InspectedToken | null {
  if (!picked) {
    return null;
  }
  const lineText = result.lines[picked.lineIdx]?.text ?? "";
  return {
    lineIdx: picked.lineIdx,
    text: lineText.slice(picked.token.startUtf16, picked.token.endUtf16),
    token: picked.token,
    themeBg: result.themeBg,
    themeName: result.themeName,
    themeScheme: result.themeScheme,
  };
}

/** The span line under the token chip: `Ln 1 · bytes [0, 3) · utf16 [0, 3) · Stack(7)`. */
export function tokenSpanSummary(inspected: InspectedToken): string {
  const { token } = inspected;
  return [
    `Ln ${inspected.lineIdx + 1}`,
    `bytes [${token.startByte}, ${token.endByte})`,
    `utf16 [${token.startUtf16}, ${token.endUtf16})`,
    `Stack(${token.stackId})`,
  ].join(" · ");
}

export function shortSampleLabel(label: string): string {
  const idx = label.indexOf(" (");
  return idx > 0 ? label.slice(0, idx) : label;
}
