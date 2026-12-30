/**
 * 24-bit truecolor ANSI terminal renderer for `@victor-software-house/nishiki`.
 */

import type { ThemedToken, TokensResult } from "./types.ts";
import {
  STYLE_FLAG_BOLD,
  STYLE_FLAG_ITALIC,
  STYLE_FLAG_STRIKETHROUGH,
  STYLE_FLAG_UNDERLINE,
} from "./wasm.ts";

const ESC = "\u001b[";
const ANSI_RESET = `${ESC}0m`;

interface RgbTuple {
  readonly r: number;
  readonly g: number;
  readonly b: number;
}

function unpackRgba(rgba: number): RgbTuple {
  const unsigned = rgba >>> 0;
  return {
    r: (unsigned >>> 24) & 0xff,
    g: (unsigned >>> 16) & 0xff,
    b: (unsigned >>> 8) & 0xff,
  };
}

function parseHexRgb(hex: string): RgbTuple | undefined {
  const raw = hex.startsWith("#") ? hex.slice(1) : hex;
  if (raw.length !== 6 && raw.length !== 8) {
    return undefined;
  }
  const r = Number.parseInt(raw.slice(0, 2), 16);
  const g = Number.parseInt(raw.slice(2, 4), 16);
  const b = Number.parseInt(raw.slice(4, 6), 16);
  if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) {
    return undefined;
  }
  return { r, g, b };
}

function resolveTokenRgb(rgba: number, cssHex: string | undefined): RgbTuple | undefined {
  if (rgba >>> 0 !== 0) {
    return unpackRgba(rgba);
  }
  if (cssHex !== undefined) {
    return parseHexRgb(cssHex);
  }
  return undefined;
}

function formatTokenAnsi(token: ThemedToken, includeBackground: boolean): string {
  if (token.content.length === 0) {
    return "";
  }

  let prefix = "";
  const fg = resolveTokenRgb(token.fgRgba, token.color);
  if (fg !== undefined) {
    prefix += `${ESC}38;2;${fg.r};${fg.g};${fg.b}m`;
  }

  if (includeBackground) {
    const bg = resolveTokenRgb(token.bgRgba, token.bgColor);
    if (bg !== undefined) {
      prefix += `${ESC}48;2;${bg.r};${bg.g};${bg.b}m`;
    }
  }

  if ((token.fontStyle & STYLE_FLAG_BOLD) !== 0) {
    prefix += `${ESC}1m`;
  }
  if ((token.fontStyle & STYLE_FLAG_ITALIC) !== 0) {
    prefix += `${ESC}3m`;
  }
  if ((token.fontStyle & STYLE_FLAG_UNDERLINE) !== 0) {
    prefix += `${ESC}4m`;
  }
  if ((token.fontStyle & STYLE_FLAG_STRIKETHROUGH) !== 0) {
    prefix += `${ESC}9m`;
  }

  if (prefix.length === 0) {
    return token.content;
  }
  return `${prefix}${token.content}${ANSI_RESET}`;
}

/**
 * Renders tokenized lines into a 24-bit truecolor ANSI string.
 */
export function tokensToAnsi(
  result: TokensResult,
  options?: { readonly includeBackground?: boolean; readonly trailingNewline?: boolean },
): string {
  const includeBackground = options?.includeBackground ?? true;
  const trailingNewline = options?.trailingNewline ?? result.trailingNewline ?? false;
  const renderedLines: Array<string> = [];

  for (const line of result.lines) {
    let rendered = "";
    for (const token of line) {
      rendered += formatTokenAnsi(token, includeBackground);
    }
    renderedLines.push(rendered);
  }

  const output = renderedLines.join("\n");
  return trailingNewline && renderedLines.length > 0 ? `${output}\n` : output;
}
