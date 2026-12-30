/**
 * Shiki v4-compatible HAST builder, transformer pipeline, and HTML serializer.
 */

import { formatSingleTokenStyle, resolveMultiTheme } from "./dual-theme.ts";
import type {
  CodeToHastOptions,
  HastChild,
  HastElement,
  HastPropertyValue,
  HastRoot,
  NishikiTransformer,
  NishikiTransformerContext,
  ThemedToken,
  TokensResult,
} from "./types.ts";

const VOID_ELEMENTS = new Set([
  "area",
  "base",
  "br",
  "col",
  "embed",
  "hr",
  "img",
  "input",
  "link",
  "meta",
  "param",
  "source",
  "track",
  "wbr",
]);

/**
 * Adds one or more CSS class names to a HAST element without duplicates.
 * Matches Shiki v4's `this.addClassToHast(node, className)` helper.
 */
export function addClassToHast(
  node: HastElement,
  className: string | ReadonlyArray<string>,
): HastElement {
  const existingProp = node.properties["class"];
  const classes: Array<string> = [];

  if (typeof existingProp === "string") {
    for (const part of existingProp.split(/\s+/)) {
      if (part.length > 0 && !classes.includes(part)) {
        classes.push(part);
      }
    }
  } else if (Array.isArray(existingProp)) {
    for (const part of existingProp) {
      const value = String(part).trim();
      if (value.length > 0 && !classes.includes(value)) {
        classes.push(value);
      }
    }
  }

  const incoming = typeof className === "string" ? className.split(/\s+/) : className;
  for (const part of incoming) {
    const trimmed = part.trim();
    if (trimmed.length > 0 && !classes.includes(trimmed)) {
      classes.push(trimmed);
    }
  }

  node.properties["class"] = classes.join(" ");
  return node;
}

function escapeHtmlText(value: string): string {
  return value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function escapeHtmlAttr(value: string): string {
  return escapeHtmlText(value).replaceAll('"', "&quot;");
}

function serializeProperty(name: string, value: HastPropertyValue): string {
  if (value === undefined || value === null || value === false) {
    return "";
  }
  const attrName = name === "className" ? "class" : name;
  if (value === true) {
    return ` ${attrName}`;
  }
  if (Array.isArray(value)) {
    return ` ${attrName}="${escapeHtmlAttr(value.join(" "))}"`;
  }
  return ` ${attrName}="${escapeHtmlAttr(String(value))}"`;
}

function serializeChild(node: HastChild): string {
  if (node.type === "text") {
    return escapeHtmlText(node.value);
  }
  let attrs = "";
  for (const [key, value] of Object.entries(node.properties)) {
    attrs += serializeProperty(key, value);
  }
  if (VOID_ELEMENTS.has(node.tagName)) {
    return `<${node.tagName}${attrs}>`;
  }
  let inner = "";
  for (const child of node.children) {
    inner += serializeChild(child);
  }
  return `<${node.tagName}${attrs}>${inner}</${node.tagName}>`;
}

/**
 * Serializes a HAST root or child node into an HTML string.
 */
export function hastToHtml(node: HastRoot | HastChild): string {
  if (node.type === "root") {
    let html = "";
    for (const child of node.children) {
      html += serializeChild(child);
    }
    return html;
  }
  return serializeChild(node);
}

export interface BuildHastOutput {
  readonly root: HastRoot;
  readonly context: NishikiTransformerContext;
}

interface AlignedTokenStyle {
  readonly style: string;
  readonly color: string | undefined;
  readonly bgColor: string | undefined;
  readonly fontStyle: number;
}

interface AlignedTokenStyleRange extends AlignedTokenStyle {
  readonly start: number;
  readonly end: number;
}

function resolveAlignedStyle(
  token: ThemedToken,
  entry: AlignedTokenStyle | undefined,
): string | undefined {
  if (entry === undefined) {
    return undefined;
  }
  if (
    entry.color !== token.color ||
    entry.bgColor !== token.bgColor ||
    entry.fontStyle !== token.fontStyle
  ) {
    return undefined;
  }
  return entry.style;
}

function findAlignedStyleByRange(
  token: ThemedToken,
  ranges: ReadonlyArray<AlignedTokenStyleRange>,
): string | undefined {
  if (ranges.length === 0) {
    return undefined;
  }
  let lo = 0;
  let hi = ranges.length - 1;
  let idx = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >>> 1;
    const midEntry = ranges[mid];
    if (midEntry !== undefined && midEntry.start <= token.offset) {
      idx = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  const tokenEnd = token.offset + token.content.length;
  for (let i = idx; i >= 0; i -= 1) {
    const entry = ranges[i];
    if (entry === undefined) {
      continue;
    }
    if (token.offset >= entry.end && token.offset > entry.start) {
      break;
    }
    const covers =
      token.offset === entry.start ||
      (token.offset > entry.start && token.offset < entry.end && tokenEnd <= entry.end);
    if (covers) {
      const matched = resolveAlignedStyle(token, entry);
      if (matched !== undefined) {
        return matched;
      }
    }
  }
  return undefined;
}

/**
 * Runs the Shiki v4 transformer pipeline (`preprocess`, `tokens`, `span`,
 * `line`, `code`, `pre`, `root`) and returns the resulting HAST tree.
 */
export function buildHast(
  initialCode: string,
  options: CodeToHastOptions,
  tokenize: (code: string, lang: string, theme: string) => TokensResult,
): BuildHastOutput {
  const transformers: ReadonlyArray<NishikiTransformer> = options.transformers ?? [];
  let source = initialCode;
  let currentTokens: Array<Array<ThemedToken>> = [];

  const context: NishikiTransformerContext = {
    get source() {
      return source;
    },
    options,
    get tokens() {
      return currentTokens;
    },
    addClassToHast,
  };

  for (const transformer of transformers) {
    const next = transformer.preprocess?.call(context, source, options);
    if (typeof next === "string") {
      source = next;
    }
  }

  let preClass: string;
  let preStyle: string;
  const tokenStyles = new WeakMap<ThemedToken, AlignedTokenStyle>();
  const hasTokensTransformer = transformers.some((t) => t.tokens !== undefined);
  const alignedStyleRanges: Array<AlignedTokenStyleRange> = [];

  if (options.themes !== undefined) {
    const resolved = resolveMultiTheme(source, options, tokenize);
    preClass = resolved.preClass;
    preStyle = resolved.preStyle;
    currentTokens = resolved.primaryTokens;
    let prevStart = -1;
    let needsSort = false;
    for (const line of resolved.alignedLines) {
      for (const item of line) {
        const entry: AlignedTokenStyle = {
          style: item.style,
          color: item.primary.color,
          bgColor: item.primary.bgColor,
          fontStyle: item.primary.fontStyle,
        };
        tokenStyles.set(item.primary, entry);
        if (hasTokensTransformer) {
          const start = item.primary.offset;
          if (start < prevStart) {
            needsSort = true;
          }
          prevStart = start;
          alignedStyleRanges.push({
            ...entry,
            start,
            end: start + item.primary.content.length,
          });
        }
      }
    }
    if (needsSort) {
      alignedStyleRanges.sort((a, b) => a.start - b.start);
    }
  } else {
    const result = tokenize(source, options.lang, options.theme);
    preClass = `shiki ${result.themeName}`;
    preStyle = `background-color:${result.bg};color:${result.fg}`;
    currentTokens = result.lines.map((line) => [...line]);
  }

  for (const transformer of transformers) {
    const next = transformer.tokens?.call(context, currentTokens);
    if (next !== undefined) {
      currentTokens = next;
    }
  }

  const codeChildren: Array<HastChild> = [];
  for (let lineIdx = 0; lineIdx < currentTokens.length; lineIdx += 1) {
    if (lineIdx > 0) {
      codeChildren.push({ type: "text", value: "\n" });
    }
    const lineTokens = currentTokens[lineIdx] ?? [];
    const lineNum = lineIdx + 1;

    let lineEl: HastElement = {
      type: "element",
      tagName: "span",
      properties: { class: "line" },
      children: [],
    };

    let col = 0;
    for (const token of lineTokens) {
      const style =
        resolveAlignedStyle(token, tokenStyles.get(token)) ??
        findAlignedStyleByRange(token, alignedStyleRanges) ??
        formatSingleTokenStyle(token);
      let spanEl: HastElement = {
        type: "element",
        tagName: "span",
        properties: style.length > 0 ? { style } : {},
        children: [{ type: "text", value: token.content }],
      };

      for (const transformer of transformers) {
        const replaced = transformer.span?.call(context, spanEl, lineNum, col, lineEl, token);
        if (replaced !== undefined) {
          spanEl = replaced;
        }
      }

      lineEl.children.push(spanEl);
      col += token.content.length;
    }

    for (const transformer of transformers) {
      const replaced = transformer.line?.call(context, lineEl, lineNum);
      if (replaced !== undefined) {
        lineEl = replaced;
      }
    }

    codeChildren.push(lineEl);
  }

  if (source.endsWith("\n") && currentTokens.length > 0) {
    codeChildren.push({ type: "text", value: "\n" });
  }

  let codeEl: HastElement = {
    type: "element",
    tagName: "code",
    properties: {},
    children: codeChildren,
  };
  for (const transformer of transformers) {
    const replaced = transformer.code?.call(context, codeEl);
    if (replaced !== undefined) {
      codeEl = replaced;
    }
  }

  const preProperties: Record<string, HastPropertyValue> = {
    class: preClass,
  };
  if (options.rootStyle === undefined) {
    if (preStyle.length > 0) {
      preProperties["style"] = preStyle;
    }
  } else if (options.rootStyle !== false && options.rootStyle.length > 0) {
    preProperties["style"] = options.rootStyle;
  }
  if (options.tabindex === undefined) {
    preProperties["tabindex"] = "0";
  } else if (options.tabindex !== false && options.tabindex !== null) {
    preProperties["tabindex"] = String(options.tabindex);
  }

  let preEl: HastElement = {
    type: "element",
    tagName: "pre",
    properties: preProperties,
    children: [codeEl],
  };
  for (const transformer of transformers) {
    const replaced = transformer.pre?.call(context, preEl);
    if (replaced !== undefined) {
      preEl = replaced;
    }
  }

  let root: HastRoot = {
    type: "root",
    children: [preEl],
  };
  for (const transformer of transformers) {
    const replaced = transformer.root?.call(context, root);
    if (replaced !== undefined) {
      root = replaced;
    }
  }

  return { root, context };
}

/** Runs `postprocess` hooks from `options.transformers` over serialized HTML. */
export function applyPostprocess(
  html: string,
  options: CodeToHastOptions,
  context: NishikiTransformerContext,
): string {
  let output = html;
  for (const transformer of options.transformers ?? []) {
    const next = transformer.postprocess?.call(context, output, options);
    if (typeof next === "string") {
      output = next;
    }
  }
  return output;
}
