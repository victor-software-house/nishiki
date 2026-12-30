/**
 * Dual-theme and multi-theme token alignment and CSS variable generation
 * matching Shiki v4's `themes` + `defaultColor` API.
 */

import type { MultiThemeOptions, ThemedToken, TokensResult } from "./types.ts";
import {
  STYLE_FLAG_BOLD,
  STYLE_FLAG_ITALIC,
  STYLE_FLAG_STRIKETHROUGH,
  STYLE_FLAG_UNDERLINE,
} from "./wasm.ts";

export interface ThemeEntry {
  readonly key: string;
  readonly themeName: string;
  readonly result: TokensResult;
}

export interface AlignedToken {
  readonly primary: ThemedToken;
  readonly style: string;
}

export interface ResolvedMultiTheme {
  readonly entries: ReadonlyArray<ThemeEntry>;
  readonly defaultColor: string | false | "light-dark()";
  readonly cssVariablePrefix: string;
  readonly preClass: string;
  readonly preStyle: string;
  readonly alignedLines: ReadonlyArray<ReadonlyArray<AlignedToken>>;
  readonly primaryTokens: Array<Array<ThemedToken>>;
}

const DEFAULT_CSS_VAR_PREFIX = "--shiki-";

/** Formats font-style CSS declarations for a single token's style flags. */
export function formatFontStyleDecls(fontStyle: number, varPrefix?: string): Array<string> {
  const decls: Array<string> = [];
  const p = varPrefix ?? "";
  if ((fontStyle & STYLE_FLAG_ITALIC) !== 0) {
    decls.push(`${p}font-style:italic`);
  }
  if ((fontStyle & STYLE_FLAG_BOLD) !== 0) {
    decls.push(`${p}font-weight:bold`);
  }
  const decorations: Array<string> = [];
  if ((fontStyle & STYLE_FLAG_UNDERLINE) !== 0) {
    decorations.push("underline");
  }
  if ((fontStyle & STYLE_FLAG_STRIKETHROUGH) !== 0) {
    decorations.push("line-through");
  }
  if (decorations.length > 0) {
    decls.push(`${p}text-decoration:${decorations.join(" ")}`);
  }
  return decls;
}

/** Formats inline CSS declarations for a single-theme token. */
export function formatSingleTokenStyle(token: ThemedToken): string {
  const decls: Array<string> = [];
  if (token.color !== undefined) {
    decls.push(`color:${token.color}`);
  }
  if (token.bgColor !== undefined) {
    decls.push(`background-color:${token.bgColor}`);
  }
  decls.push(...formatFontStyleDecls(token.fontStyle));
  return decls.join(";");
}

function findEntryByKey(entries: ReadonlyArray<ThemeEntry>, key: string): ThemeEntry | undefined {
  for (const entry of entries) {
    if (entry.key === key) {
      return entry;
    }
  }
  return undefined;
}

function resolveDefaultColor(
  entries: ReadonlyArray<ThemeEntry>,
  requested: string | false | "light-dark()" | undefined,
): string | false | "light-dark()" {
  if (requested === false) {
    return false;
  }
  if (requested === "light-dark()") {
    if (findEntryByKey(entries, "light") === undefined) {
      throw new Error('defaultColor "light-dark()" requires a "light" theme in options.themes');
    }
    if (findEntryByKey(entries, "dark") === undefined) {
      throw new Error('defaultColor "light-dark()" requires a "dark" theme in options.themes');
    }
    return "light-dark()";
  }
  if (requested !== undefined) {
    if (findEntryByKey(entries, requested) === undefined) {
      throw new Error(`Unknown defaultColor theme key: "${requested}"`);
    }
    return requested;
  }
  if (findEntryByKey(entries, "light") !== undefined) {
    return "light";
  }
  const first = entries[0];
  if (first === undefined) {
    throw new Error("At least one theme must be provided in options.themes");
  }
  return first.key;
}

function buildMultiPreStyle(
  entries: ReadonlyArray<ThemeEntry>,
  defaultColor: string | false | "light-dark()",
  prefix: string,
): string {
  const decls: Array<string> = [];

  if (defaultColor === "light-dark()") {
    const light = findEntryByKey(entries, "light");
    const dark = findEntryByKey(entries, "dark");
    if (light !== undefined && dark !== undefined) {
      decls.push(
        `background-color:light-dark(${light.result.bg},${dark.result.bg})`,
        `color:light-dark(${light.result.fg},${dark.result.fg})`,
      );
    }
    for (const entry of entries) {
      if (entry.key !== "light" && entry.key !== "dark") {
        decls.push(
          `${prefix}${entry.key}:${entry.result.fg}`,
          `${prefix}${entry.key}-bg:${entry.result.bg}`,
        );
      }
    }
    return decls.join(";");
  }

  if (defaultColor === false) {
    for (const entry of entries) {
      decls.push(
        `${prefix}${entry.key}:${entry.result.fg}`,
        `${prefix}${entry.key}-bg:${entry.result.bg}`,
      );
    }
    return decls.join(";");
  }

  const def = findEntryByKey(entries, defaultColor);
  if (def !== undefined) {
    decls.push(`background-color:${def.result.bg}`, `color:${def.result.fg}`);
  }
  for (const entry of entries) {
    if (entry.key !== defaultColor) {
      decls.push(
        `${prefix}${entry.key}:${entry.result.fg}`,
        `${prefix}${entry.key}-bg:${entry.result.bg}`,
      );
    }
  }
  return decls.join(";");
}

function findCoveringToken(
  line: ReadonlyArray<ThemedToken>,
  sliceStart: number,
  sliceEnd: number,
): ThemedToken | undefined {
  for (const tok of line) {
    const tokEnd = tok.offset + tok.content.length;
    if (tok.offset <= sliceStart && tokEnd >= sliceEnd) {
      return tok;
    }
  }
  return undefined;
}

function buildAlignedTokenStyle(
  entries: ReadonlyArray<ThemeEntry>,
  tokensPerTheme: ReadonlyArray<ThemedToken | undefined>,
  defaultColor: string | false | "light-dark()",
  prefix: string,
): string {
  const decls: Array<string> = [];

  if (defaultColor === "light-dark()") {
    const lightIdx = entries.findIndex((e) => e.key === "light");
    const darkIdx = entries.findIndex((e) => e.key === "dark");
    const lightEntry = entries[lightIdx];
    const darkEntry = entries[darkIdx];
    const lightTok = tokensPerTheme[lightIdx];
    const darkTok = tokensPerTheme[darkIdx];

    const lightFg = lightTok?.color ?? lightEntry?.result.fg;
    const darkFg = darkTok?.color ?? darkEntry?.result.fg;
    if (lightFg !== undefined && darkFg !== undefined) {
      decls.push(`color:light-dark(${lightFg},${darkFg})`);
    }
    if (lightTok?.bgColor !== undefined || darkTok?.bgColor !== undefined) {
      const lBg = lightTok?.bgColor ?? "transparent";
      const dBg = darkTok?.bgColor ?? "transparent";
      decls.push(`background-color:light-dark(${lBg},${dBg})`);
    }
    if (lightTok !== undefined) {
      decls.push(...formatFontStyleDecls(lightTok.fontStyle));
    }
    for (let i = 0; i < entries.length; i += 1) {
      const entry = entries[i];
      const tok = tokensPerTheme[i];
      if (entry === undefined || entry.key === "light" || entry.key === "dark") {
        continue;
      }
      decls.push(`${prefix}${entry.key}:${tok?.color ?? entry.result.fg}`);
      if (tok?.bgColor !== undefined) {
        decls.push(`${prefix}${entry.key}-bg:${tok.bgColor}`);
      }
      if (tok !== undefined) {
        decls.push(...formatFontStyleDecls(tok.fontStyle, `${prefix}${entry.key}-`));
      }
    }
    return decls.join(";");
  }

  if (defaultColor === false) {
    for (let i = 0; i < entries.length; i += 1) {
      const entry = entries[i];
      const tok = tokensPerTheme[i];
      if (entry === undefined) {
        continue;
      }
      decls.push(`${prefix}${entry.key}:${tok?.color ?? entry.result.fg}`);
      if (tok?.bgColor !== undefined) {
        decls.push(`${prefix}${entry.key}-bg:${tok.bgColor}`);
      }
      if (tok !== undefined) {
        decls.push(...formatFontStyleDecls(tok.fontStyle, `${prefix}${entry.key}-`));
      }
    }
    return decls.join(";");
  }

  const defIdx = entries.findIndex((e) => e.key === defaultColor);
  const defTok = tokensPerTheme[defIdx];
  if (defTok !== undefined) {
    const defStyle = formatSingleTokenStyle(defTok);
    if (defStyle.length > 0) {
      decls.push(defStyle);
    }
  }
  for (let i = 0; i < entries.length; i += 1) {
    const entry = entries[i];
    const tok = tokensPerTheme[i];
    if (entry === undefined || i === defIdx) {
      continue;
    }
    decls.push(`${prefix}${entry.key}:${tok?.color ?? entry.result.fg}`);
    if (tok?.bgColor !== undefined) {
      decls.push(`${prefix}${entry.key}-bg:${tok.bgColor}`);
    }
    if (tok !== undefined) {
      decls.push(...formatFontStyleDecls(tok.fontStyle, `${prefix}${entry.key}-`));
    }
  }
  return decls.join(";");
}

function alignMultiThemeLine(
  entries: ReadonlyArray<ThemeEntry>,
  lineIdx: number,
  primaryIdx: number,
  defaultColor: string | false | "light-dark()",
  prefix: string,
): Array<AlignedToken> {
  const boundarySet = new Set<number>();
  for (const entry of entries) {
    const line = entry.result.lines[lineIdx] ?? [];
    for (const tok of line) {
      boundarySet.add(tok.offset);
      boundarySet.add(tok.offset + tok.content.length);
    }
  }

  const boundaries = Array.from(boundarySet).sort((a, b) => a - b);
  if (boundaries.length < 2) {
    return [];
  }

  const aligned: Array<AlignedToken> = [];
  for (let b = 0; b + 1 < boundaries.length; b += 1) {
    const start = boundaries[b];
    const end = boundaries[b + 1];
    if (start === undefined || end === undefined || end <= start) {
      continue;
    }

    const tokensPerTheme: Array<ThemedToken | undefined> = [];
    for (const entry of entries) {
      const line = entry.result.lines[lineIdx] ?? [];
      tokensPerTheme.push(findCoveringToken(line, start, end));
    }

    const primaryBase = tokensPerTheme[primaryIdx] ?? tokensPerTheme.find((t) => t !== undefined);
    if (primaryBase === undefined) {
      continue;
    }
    const sliceOffset = start - primaryBase.offset;
    const content = primaryBase.content.slice(sliceOffset, sliceOffset + (end - start));
    const primary: ThemedToken = {
      ...primaryBase,
      content,
      offset: start,
    };

    const style = buildAlignedTokenStyle(entries, tokensPerTheme, defaultColor, prefix);
    aligned.push({ primary, style });
  }

  return aligned;
}

/**
 * Tokenizes `code` across every theme in `options.themes`, aligns token
 * boundaries across themes, and produces CSS variable / `light-dark()` styles.
 */
export function resolveMultiTheme(
  code: string,
  options: MultiThemeOptions & { readonly lang: string },
  tokenize: (code: string, lang: string, theme: string) => TokensResult,
): ResolvedMultiTheme {
  const entries: Array<ThemeEntry> = [];
  for (const [key, themeName] of Object.entries(options.themes)) {
    if (themeName !== undefined) {
      entries.push({
        key,
        themeName,
        result: tokenize(code, options.lang, themeName),
      });
    }
  }
  if (entries.length === 0) {
    throw new Error("At least one theme must be provided in options.themes");
  }

  const defaultColor = resolveDefaultColor(entries, options.defaultColor);
  const cssVariablePrefix = options.cssVariablePrefix ?? DEFAULT_CSS_VAR_PREFIX;
  const themeNames = entries.map((e) => e.themeName);
  const preClass = `shiki shiki-themes ${themeNames.join(" ")}`;
  const preStyle = buildMultiPreStyle(entries, defaultColor, cssVariablePrefix);

  const primaryIdx =
    defaultColor === "light-dark()"
      ? Math.max(
          0,
          entries.findIndex((e) => e.key === "light"),
        )
      : defaultColor === false
        ? 0
        : Math.max(
            0,
            entries.findIndex((e) => e.key === defaultColor),
          );

  const maxLines = entries.reduce((max, e) => Math.max(max, e.result.lines.length), 0);
  const alignedLines: Array<Array<AlignedToken>> = [];
  const primaryTokens: Array<Array<ThemedToken>> = [];

  for (let lineIdx = 0; lineIdx < maxLines; lineIdx += 1) {
    const lineAligned = alignMultiThemeLine(
      entries,
      lineIdx,
      primaryIdx,
      defaultColor,
      cssVariablePrefix,
    );
    alignedLines.push(lineAligned);
    primaryTokens.push(lineAligned.map((a) => a.primary));
  }

  return {
    entries,
    defaultColor,
    cssVariablePrefix,
    preClass,
    preStyle,
    alignedLines,
    primaryTokens,
  };
}
