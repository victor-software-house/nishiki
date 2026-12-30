/**
 * Public types for `@victor-software-house/nishiki` Shiki v4 parity APIs.
 */

/** Decoded syntax token compatible with Shiki v4 `ThemedToken` workflows. */
export interface ThemedToken {
  readonly content: string;
  readonly offset: number;
  readonly byteStart: number;
  readonly byteEnd: number;
  readonly color?: string;
  readonly bgColor?: string;
  readonly fgRgba: number;
  readonly bgRgba: number;
  readonly fontStyle: number;
  readonly hasBg: boolean;
}

/** Result returned by `codeToTokens`. */
export interface TokensResult {
  readonly tokens: ReadonlyArray<ReadonlyArray<ThemedToken>>;
  readonly lines: ReadonlyArray<ReadonlyArray<ThemedToken>>;
  readonly fg: string;
  readonly bg: string;
  readonly themeName: string;
  readonly lang: string;
  readonly trailingNewline?: boolean;
}

/** Options for `codeToTokens`. */
export interface CodeToTokensOptions {
  readonly lang: string;
  readonly theme: string;
}

/** Single-theme selection matching Shiki v4 `{ theme }`. */
export interface SingleThemeOptions {
  readonly theme: string;
  readonly themes?: undefined;
  readonly defaultColor?: undefined;
  readonly cssVariablePrefix?: undefined;
}

/** Multi-theme / dual-theme selection matching Shiki v4 `{ themes, defaultColor }`. */
export interface MultiThemeOptions {
  readonly theme?: undefined;
  readonly themes: Readonly<Record<string, string | undefined>>;
  readonly defaultColor?: string | false | "light-dark()";
  readonly cssVariablePrefix?: string;
}

/** Theme selection accepted by `codeToHast` and `codeToHtml`. */
export type ThemeOptions = SingleThemeOptions | MultiThemeOptions;

/** Allowed property values on a HAST element node. */
export type HastPropertyValue =
  | string
  | number
  | boolean
  | ReadonlyArray<string | number>
  | null
  | undefined;

/** Mutable attribute/property map on a HAST element node. */
export type HastProperties = Record<string, HastPropertyValue>;

/** HAST text node. */
export interface HastText {
  readonly type: "text";
  value: string;
}

/** HAST element node. */
export interface HastElement {
  readonly type: "element";
  tagName: string;
  properties: HastProperties;
  children: Array<HastChild>;
}

/** Child node inside a HAST element or root. */
export type HastChild = HastElement | HastText;

/** Top-level HAST root node returned by `codeToHast`. */
export interface HastRoot {
  readonly type: "root";
  children: Array<HastChild>;
}

/** Context bound to `this` inside every `NishikiTransformer` hook. */
export interface NishikiTransformerContext {
  readonly source: string;
  readonly options: CodeToHastOptions;
  readonly tokens: ReadonlyArray<ReadonlyArray<ThemedToken>>;
  addClassToHast(node: HastElement, className: string | ReadonlyArray<string>): HastElement;
}

/**
 * Shiki v4-compatible transformer hooks for customizing code, tokens, HAST,
 * and final HTML output.
 */
export interface NishikiTransformer {
  readonly name?: string;
  preprocess?: (
    this: NishikiTransformerContext,
    code: string,
    options: CodeToHastOptions,
  ) => string | undefined | void;
  tokens?: (
    this: NishikiTransformerContext,
    tokens: Array<Array<ThemedToken>>,
  ) => Array<Array<ThemedToken>> | undefined | void;
  pre?: (this: NishikiTransformerContext, hast: HastElement) => HastElement | undefined | void;
  code?: (this: NishikiTransformerContext, hast: HastElement) => HastElement | undefined | void;
  line?: (
    this: NishikiTransformerContext,
    hast: HastElement,
    line: number,
  ) => HastElement | undefined | void;
  span?: (
    this: NishikiTransformerContext,
    hast: HastElement,
    line: number,
    col: number,
    lineElement: HastElement,
    token: ThemedToken,
  ) => HastElement | undefined | void;
  root?: (this: NishikiTransformerContext, hast: HastRoot) => HastRoot | undefined | void;
  postprocess?: (
    this: NishikiTransformerContext,
    html: string,
    options: CodeToHastOptions,
  ) => string | undefined | void;
}

/** Options for `codeToHast`. */
export type CodeToHastOptions = ThemeOptions & {
  readonly lang: string;
  readonly transformers?: ReadonlyArray<NishikiTransformer>;
  readonly rootStyle?: string | false;
  readonly tabindex?: number | string | false | null;
};

/** Options for `codeToHtml`. */
export type CodeToHtmlOptions = CodeToHastOptions;

/** Options for `codeToAnsi`. */
export interface CodeToAnsiOptions {
  readonly lang: string;
  readonly theme: string;
  readonly includeBackground?: boolean;
}
