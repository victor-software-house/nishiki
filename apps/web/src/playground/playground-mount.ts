import { Mount } from "@effect/ui";
import { Effect, Queue, Schema, Stream } from "effect";
import {
  clearCustomHighlights,
  pointAt,
  renderWithCustomHighlightApi,
  setActiveTokenHighlight,
  setHoverTokenHighlight,
  supportsCustomHighlightApi,
  textCursor,
} from "@/playground/highlight-api";
import type { TextPoint, TokenSpan } from "@/playground/highlight-api";
import { PLAYGROUND_SAMPLES } from "@/playground/samples";
import type {
  HighlightResponse,
  LanguageEntry,
  MetaResponse,
  ThemeEntry,
  TokenInfo,
} from "@/wasm/nishiki-wasm";
import { loadNishikiWasm } from "@/wasm/nishiki-wasm";

const STORAGE_KEY = "nishiki.playground.v1";
const MAX_STORAGE_BYTES = 200 * 1024;

type RenderMode = "html" | "highlight-api";
type StabilityMode = "fast" | "balanced" | "zero-flicker";

interface PersistedState {
  readonly sampleId: string;
  readonly language: string;
  readonly theme: string;
  readonly renderMode: RenderMode;
  readonly stability: StabilityMode;
  readonly code: string;
}

const PersistedSchema = Schema.Struct({
  sampleId: Schema.String,
  language: Schema.String,
  theme: Schema.String,
  renderMode: Schema.Literals(["html", "highlight-api"]),
  stability: Schema.Literals(["fast", "balanced", "zero-flicker"]),
  code: Schema.String,
});

function loadPersisted(): PersistedState | null {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) {
      return null;
    }
    const parsed: unknown = JSON.parse(raw);
    return Schema.decodeUnknownSync(PersistedSchema)(parsed);
  } catch {
    return null;
  }
}

function savePersisted(state: PersistedState): void {
  try {
    const encoded = JSON.stringify(state);
    if (encoded.length <= MAX_STORAGE_BYTES) {
      window.localStorage.setItem(STORAGE_KEY, encoded);
    }
  } catch {
    // Ignore quota or privacy mode errors.
  }
}

/** Marks a playground part to compose in, this many milliseconds after the tab shows. */
function composeIn<T extends HTMLElement>(node: T, delayMs: number): T {
  node.classList.add("cv");
  node.style.setProperty("--d", String(delayMs));
  return node;
}

function el<K extends keyof HTMLElementTagNameMap>(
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

function findTokenAt(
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

interface LegacyCaretRange {
  readonly startContainer: Node;
  readonly startOffset: number;
}

interface CaretPointDocument {
  readonly caretPositionFromPoint?: (
    x: number,
    y: number,
  ) => {
    readonly offsetNode: Node;
    readonly offset: number;
  } | null;
  readonly caretRangeFromPoint?: (x: number, y: number) => LegacyCaretRange | null;
}

/** The text node and offset under a point on the screen. */
function caretAtPoint(clientX: number, clientY: number): TextPoint | null {
  const caretDoc: CaretPointDocument = document;
  if (typeof caretDoc.caretPositionFromPoint === "function") {
    const pos = caretDoc.caretPositionFromPoint(clientX, clientY);
    return pos ? { node: pos.offsetNode, offset: pos.offset } : null;
  }
  if (typeof caretDoc.caretRangeFromPoint === "function") {
    const range = caretDoc.caretRangeFromPoint(clientX, clientY);
    return range ? { node: range.startContainer, offset: range.startOffset } : null;
  }
  return null;
}

/** The character offset of a DOM point into the text of `root`. */
function textOffsetOf(root: HTMLElement, node: Node, offset: number): number {
  const range = document.createRange();
  range.selectNodeContents(root);
  range.setEnd(node, offset);
  return range.toString().length;
}

/** The line and the UTF-16 column of a character offset into `text`. */
/** A line and a UTF-16 column in it. */
interface LineCol {
  readonly lineIdx: number;
  readonly utf16Col: number;
}

function lineColAt(text: string, offset: number): LineCol {
  const before = text.slice(0, Math.max(0, Math.min(text.length, offset)));
  let lineIdx = 0;
  for (let at = before.indexOf("\n"); at >= 0; at = before.indexOf("\n", at + 1)) {
    lineIdx += 1;
  }
  return { lineIdx, utf16Col: before.length - (before.lastIndexOf("\n") + 1) };
}

/** A selection as character offsets into the text of the editor. */
interface TextSelection {
  readonly start: number;
  readonly end: number;
}

/** The character range of a picked token, for the highlight marks. */
function span(
  picked: { readonly lineIdx: number; readonly token: TokenInfo } | null,
): TokenSpan | null {
  return picked
    ? {
        lineIdx: picked.lineIdx,
        startUtf16: picked.token.startUtf16,
        endUtf16: picked.token.endUtf16,
      }
    : null;
}

function readSelection(root: HTMLElement): TextSelection | null {
  const selection = document.getSelection();
  const range = selection && selection.rangeCount > 0 ? selection.getRangeAt(0) : null;
  if (!range || !root.contains(range.startContainer) || !root.contains(range.endContainer)) {
    return null;
  }
  return {
    start: textOffsetOf(root, range.startContainer, range.startOffset),
    end: textOffsetOf(root, range.endContainer, range.endOffset),
  };
}

function writeSelection(root: HTMLElement, selection: TextSelection): void {
  const start = pointAt(root, selection.start);
  const end = pointAt(root, selection.end);
  document.getSelection()?.setBaseAndExtent(start.node, start.offset, end.node, end.offset);
}

/**
 * Whether a `#rrggbb` colour is light, by its relative luminance.
 *
 * Over the dark glass, a light theme's background needs to stay nearly opaque, or its colours lose their contrast.
 */
function isLightColour(hex: string): boolean {
  const value = Number.parseInt(hex.replace("#", "").slice(0, 6), 16);
  if (Number.isNaN(value)) {
    return false;
  }
  const channel = (shift: number) => {
    const c = ((value >> shift) & 0xff) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0) > 0.4;
}

/** The rows a wrapped line takes, from the line boxes its text draws. */
function wrappedRows(range: Range): number {
  const tops = new Set<number>();
  for (const rect of range.getClientRects()) {
    if (rect.width > 0) {
      tops.add(Math.round(rect.top));
    }
  }
  return Math.max(1, tops.size);
}

function buildInspectorContent(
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

function buildPaletteDots(theme: ThemeEntry): HTMLElement {
  const wrap = el("span", "inline-flex items-center gap-1");
  const colors = [theme.fg, ...theme.swatches];
  for (const hex of colors) {
    const dot = el("span", "inline-block h-2 w-2 rounded-full");
    dot.style.backgroundColor = hex;
    wrap.append(dot);
  }
  return wrap;
}

function shortSampleLabel(label: string): string {
  const idx = label.indexOf(" (");
  return idx > 0 ? label.slice(0, idx) : label;
}

interface PlaygroundRuntimeState {
  sampleId: string;
  filename: string;
  language: string;
  theme: string;
  renderMode: RenderMode;
  stability: StabilityMode;
  code: string;
  inspectOpen: boolean;
  wrap: boolean;
  speedTps: number;
  streaming: boolean;
  streamPos: number;
}

export const MountPlayground = Mount.makeStream(
  "MountPlayground",
  { args: {} },
  (host: HTMLElement) =>
    Stream.callback<{ readonly _tag: "Ready" }>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          let disposed = false;
          let streamTimer: ReturnType<typeof setInterval> | null = null;
          let lastResult: HighlightResponse | null = null;
          let caretToken: { readonly lineIdx: number; readonly token: TokenInfo } | null = null;
          let hoverToken: { readonly lineIdx: number; readonly token: TokenInfo } | null = null;
          let renderedText = "";
          let meta: MetaResponse | null = null;

          const defaultSample = PLAYGROUND_SAMPLES[0];
          const saved = loadPersisted();
          const savedSample = PLAYGROUND_SAMPLES.find((s) => s.id === saved?.sampleId);
          const state: PlaygroundRuntimeState = {
            sampleId: saved?.sampleId ?? defaultSample?.id ?? "markdown-llm",
            filename: savedSample?.filename ?? defaultSample?.filename ?? "reply.md",
            language: saved?.language ?? "auto",
            theme: saved?.theme ?? "github-dark-default",
            renderMode:
              saved?.renderMode ?? (supportsCustomHighlightApi() ? "highlight-api" : "html"),
            stability: saved?.stability ?? "zero-flicker",
            code: saved?.code ?? defaultSample?.code ?? "",
            inspectOpen: true,
            wrap: false,
            speedTps: 60,
            streaming: false,
            streamPos: 0,
          };

          const root = el("div", "flex min-h-0 flex-1 flex-col overflow-hidden bg-surface-1");

          const toolbar = el(
            "div",
            "flex flex-none flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2 px-3 py-1.5",
          );
          const toolbarLeft = el("div", "flex flex-wrap items-center gap-1.5");
          const toolbarRight = el("div", "flex flex-wrap items-center gap-1.5");

          const langFilter = el(
            "input",
            [
              "h-[27px] w-24 rounded-md border border-transparent bg-surface-1 px-2",
              "text-[11.5px] text-foreground placeholder:text-muted-foreground",
              "focus:border-border",
            ].join(" "),
          );
          langFilter.placeholder = "Filter lang…";
          langFilter.setAttribute("aria-label", "Filter languages");

          const langSelect = el("select", "nk-pg-select max-w-[165px]");
          langSelect.setAttribute("aria-label", "Language");

          const sep1 = el("span", "mx-0.5 h-3.5 w-px bg-border");
          const themeDotsSlot = el("span", "inline-flex items-center pl-1");
          const themeSelect = el("select", "nk-pg-select max-w-[175px]");
          themeSelect.setAttribute("aria-label", "Theme");

          toolbarLeft.append(langFilter, langSelect, sep1, themeDotsSlot, themeSelect);

          const renderToggle = el("button", "ff-btn");
          renderToggle.type = "button";
          renderToggle.dataset["variant"] = "ghost";

          const stabilitySelect = el("select", "nk-pg-select");
          stabilitySelect.setAttribute("aria-label", "Streaming stability");
          for (const [val, label] of [
            ["zero-flicker", "ZeroFlicker"],
            ["balanced", "Balanced"],
            ["fast", "Fast"],
          ] as const) {
            const opt = document.createElement("option");
            opt.value = val;
            opt.textContent = label;
            stabilitySelect.append(opt);
          }
          stabilitySelect.value = state.stability;

          const inspectBtn = el("button", "ff-btn", "Inspect");
          inspectBtn.type = "button";
          inspectBtn.dataset["variant"] = "ghost";
          inspectBtn.dataset["active"] = "true";

          const streamBtn = el("button", "ff-btn", "▶ Stream");
          streamBtn.type = "button";
          streamBtn.dataset["variant"] = "primary";

          const uploadInput = document.createElement("input");
          uploadInput.type = "file";
          uploadInput.accept = ".json,application/json";
          uploadInput.className = "hidden";
          const uploadBtn = el("button", "ff-btn", "+ JSON");
          uploadBtn.type = "button";
          uploadBtn.dataset["variant"] = "ghost";
          uploadBtn.title = "Load VS Code theme or TextMate grammar JSON";

          toolbarRight.append(
            renderToggle,
            stabilitySelect,
            inspectBtn,
            streamBtn,
            uploadBtn,
            uploadInput,
          );
          toolbar.append(toolbarLeft, toolbarRight);

          const sampleStrip = el(
            "div",
            "flex flex-none items-center gap-0.5 overflow-x-auto border-b border-border bg-surface-1 px-2.5",
          );
          const sampleButtons = new Map<string, HTMLButtonElement>();
          for (const s of PLAYGROUND_SAMPLES) {
            const btn = el("button", "nk-sample-tab", shortSampleLabel(s.label));
            btn.type = "button";
            btn.dataset["active"] = s.id === state.sampleId ? "true" : "false";
            btn.title = s.label;
            sampleButtons.set(s.id, btn);
            sampleStrip.append(btn);
          }

          const body = el(
            "div",
            "grid min-h-0 flex-1 grid-cols-1 gap-2.5 overflow-hidden p-2.5 min-[880px]:grid-cols-[minmax(0,1fr)_340px]",
          );

          const editorCard = el(
            "section",
            "flex min-h-0 flex-col overflow-hidden rounded-[9px] border border-border",
          );
          const editorHead = el(
            "div",
            "flex flex-none items-center justify-between gap-2 border-b border-border py-1 pr-1.5 pl-3 text-[11.5px]",
          );
          const detectBadge = el(
            "span",
            "font-mono text-[11px] text-muted-foreground",
            "Loading nishiki.wasm…",
          );
          const headRight = el("div", "flex items-center gap-2");
          const notice = el("span", "font-mono text-[11px] text-muted-foreground");
          const wrapBtn = el("button", "nk-pg-icon");
          wrapBtn.type = "button";
          wrapBtn.title = "Wrap lines";
          wrapBtn.setAttribute("aria-label", "Wrap lines");
          wrapBtn.setAttribute("aria-pressed", "false");
          wrapBtn.append(el("span", "ic ic-wrap"));
          headRight.append(notice, wrapBtn);
          editorHead.append(detectBadge, headRight);

          const editorScroll = el("div", "min-h-0 flex-1 overflow-auto");
          const gutter = el(
            "div",
            [
              "nk-pg-gutter sticky left-0 z-[1] m-0 flex-none select-none border-r border-border/70",
              "px-3.5 py-3.5 text-right font-mono text-[14.5px] leading-[1.65]",
              "text-muted-foreground/75 tabular-nums whitespace-pre",
            ].join(" "),
          );
          const editor = el(
            "div",
            [
              "nk-preview nk-pg-code m-0 min-w-0 flex-1 px-4 py-3.5 font-mono text-[14.5px]",
              "leading-[1.65] whitespace-pre outline-none",
            ].join(" "),
          );
          editor.contentEditable = "plaintext-only";
          editor.spellcheck = false;
          editor.setAttribute("role", "textbox");
          editor.setAttribute("aria-multiline", "true");
          editor.setAttribute("aria-label", "Code");
          const editorRows = el("div", "flex min-h-full min-w-full");
          editorRows.append(gutter, editor);
          editorScroll.append(editorRows);
          editorCard.append(editorHead, editorScroll);

          const inspectorPanel = el(
            "aside",
            "min-h-0 overflow-auto rounded-[9px] border border-border",
          );
          body.append(editorCard, inspectorPanel);

          const statusBar = el(
            "footer",
            [
              "flex flex-none flex-wrap items-center justify-between gap-2",
              "border-t border-border bg-surface-2 px-3.5 py-1.5 font-mono",
              "text-[12px] text-foreground/85 tabular-nums",
            ].join(" "),
          );
          const statusLeft = el("div", "flex flex-wrap items-center gap-2.5");
          const statusRight = el("div", "flex flex-wrap items-center gap-2.5");
          statusBar.append(statusLeft, statusRight);

          root.append(
            composeIn(toolbar, 120),
            composeIn(sampleStrip, 190),
            composeIn(body, 260),
            composeIn(statusBar, 360),
          );
          host.replaceChildren(root);

          const populateLanguages = (filterText: string) => {
            if (!meta) {
              return;
            }
            const q = filterText.trim().toLowerCase();
            langSelect.replaceChildren();
            const autoOpt = document.createElement("option");
            autoOpt.value = "auto";
            autoOpt.textContent = "Auto";
            langSelect.append(autoOpt);

            const filtered = meta.languages.filter((l: LanguageEntry) => {
              if (!q) {
                return true;
              }
              return (
                l.id.toLowerCase().includes(q) || l.aliases.some((a) => a.toLowerCase().includes(q))
              );
            });
            for (const l of filtered) {
              const opt = document.createElement("option");
              opt.value = l.id;
              const tierTag = l.tier === "compiled" ? "" : ` [${l.tier}]`;
              opt.textContent = `${l.id}${tierTag}`;
              langSelect.append(opt);
            }
            langSelect.value = state.language;
          };

          const currentThemeEntry = (): ThemeEntry | undefined =>
            meta?.themes.find((t) => t.name === state.theme);

          const populateThemes = () => {
            if (!meta) {
              return;
            }
            themeSelect.replaceChildren();
            for (const t of meta.themes) {
              const opt = document.createElement("option");
              opt.value = t.name;
              opt.textContent = t.name;
              themeSelect.append(opt);
            }
            themeSelect.value = state.theme;
            const current = currentThemeEntry();
            themeDotsSlot.replaceChildren();
            if (current) {
              themeDotsSlot.append(buildPaletteDots(current));
            }
          };

          const updateRenderToggleLabel = () => {
            renderToggle.textContent =
              state.renderMode === "highlight-api"
                ? "CSS.highlights · 0 spans"
                : "Coalesced <span> HTML";
          };

          const showInspector = () => {
            if (!lastResult) {
              return;
            }
            buildInspectorContent(inspectorPanel, lastResult, hoverToken ?? caretToken);
            setHoverTokenHighlight(editor, lastResult, span(hoverToken));
            setActiveTokenHighlight(editor, lastResult, span(caretToken));
          };

          const tokenAtOffset = (offset: number) => {
            if (!lastResult) {
              return null;
            }
            const pos = lineColAt(renderedText, offset);
            return findTokenAt(lastResult, pos.lineIdx, pos.utf16Col);
          };

          const renderGutter = () => {
            const lines = lastResult?.lines.length ?? 1;
            if (!state.wrap) {
              const nums: Array<string> = [];
              for (let i = 1; i <= Math.max(1, lines); i += 1) {
                nums.push(String(i));
              }
              gutter.textContent = nums.join("\n");
              return;
            }
            const style = getComputedStyle(editor);
            const lineHeight =
              Number.parseFloat(style.lineHeight) || Number.parseFloat(style.fontSize) * 1.65;
            const range = document.createRange();
            const rows: Array<HTMLElement> = [];
            const at = textCursor(editor);
            let offset = 0;
            for (const [i, line] of (lastResult?.lines ?? []).entries()) {
              const start = at(offset);
              const end = at(offset + line.text.length);
              range.setStart(start.node, start.offset);
              range.setEnd(end.node, end.offset);
              const row = el("div", "", String(i + 1));
              row.style.height = `${(line.text.length > 0 ? wrappedRows(range) : 1) * lineHeight}px`;
              rows.push(row);
              offset += line.text.length + 1;
            }
            gutter.replaceChildren(...rows);
          };

          const applyWrap = () => {
            editor.style.whiteSpace = state.wrap ? "pre-wrap" : "pre";
            editor.style.overflowWrap = state.wrap ? "anywhere" : "normal";
            editorScroll.style.overflowX = state.wrap ? "hidden" : "auto";
            editorRows.style.width = state.wrap ? "100%" : "max-content";
            wrapBtn.setAttribute("aria-pressed", String(state.wrap));
            renderGutter();
          };

          const runHighlight = (codeText: string, provisional: boolean) => {
            void loadNishikiWasm().then((wasm) => {
              if (disposed) {
                return;
              }
              const t0 = performance.now();
              const res = wasm.highlight({
                code: codeText,
                language: state.language,
                theme: state.theme,
                filename: state.filename,
                stability: state.stability,
                provisional,
              });
              const elapsedMs = performance.now() - t0;
              lastResult = res;

              const light = isLightColour(res.themeBg);
              editorScroll.style.backgroundColor = `color-mix(in srgb, ${res.themeBg} ${light ? 96 : 40}%, transparent)`;
              gutter.style.backgroundColor = `color-mix(in srgb, ${res.themeBg} ${light ? 100 : 88}%, transparent)`;
              gutter.style.color = `color-mix(in srgb, ${res.themeFg} 42%, transparent)`;
              editor.style.color = res.themeFg;
              editor.style.caretColor = res.themeFg;

              const kept = document.activeElement === editor ? readSelection(editor) : null;
              let domSpanCount: number;
              if (state.renderMode === "highlight-api") {
                const ok = renderWithCustomHighlightApi(editor, res);
                if (!ok) {
                  editor.innerHTML = res.html;
                }
                domSpanCount = editor.querySelectorAll("span").length;
              } else {
                clearCustomHighlights();
                editor.innerHTML = res.html;
                domSpanCount = res.spanCount;
              }
              renderedText = res.lines.map((line) => line.text).join("\n");
              if (kept) {
                writeSelection(editor, kept);
              }
              renderGutter();

              if (res.detection) {
                const det = res.detection;
                detectBadge.textContent = `Auto → ${det.language} (${det.source})`;
              } else {
                detectBadge.textContent = `${res.resolvedLanguage} · ${res.tier}`;
              }

              const themeObj = currentThemeEntry();
              const leftItems: Array<HTMLElement> = [];
              if (themeObj) {
                leftItems.push(buildPaletteDots(themeObj));
              }
              leftItems.push(
                el("span", "text-foreground font-medium", `${elapsedMs.toFixed(2)} ms`),
                el("span", "", `${res.resolvedLanguage} (${res.tier})`),
                el("span", "", `${res.styles.length} styles`),
              );
              statusLeft.replaceChildren(...leftItems);

              const spanPill = el(
                "span",
                domSpanCount === 0 ? "text-[var(--good)] font-semibold" : "text-foreground",
                `DOM <span>s: ${domSpanCount}`,
              );
              statusRight.replaceChildren(
                spanPill,
                el("span", "", `${res.lines.length} lines`),
                el("span", "", `${res.tokenCount} tokens`),
                el("span", "", `${res.uniqueStacks} Stacks`),
                el("span", "", res.themeName),
              );

              hoverToken = null;
              if (kept) {
                caretToken = tokenAtOffset(kept.start);
              }
              const first = res.lines[0]?.tokens[0];
              buildInspectorContent(
                inspectorPanel,
                res,
                caretToken ?? (first ? { lineIdx: 0, token: first } : null),
              );
              setHoverTokenHighlight(editor, res, null);
              setActiveTokenHighlight(editor, res, span(caretToken));
            });
          };

          const stopStreaming = () => {
            if (streamTimer !== null) {
              clearInterval(streamTimer);
              streamTimer = null;
            }
            state.streaming = false;
            streamBtn.textContent = "▶ Stream";
          };

          const startStreaming = () => {
            stopStreaming();
            state.streaming = true;
            state.streamPos = 0;
            streamBtn.textContent = "■ Stop";
            const full = state.code;
            streamTimer = setInterval(
              () => {
                if (disposed) {
                  stopStreaming();
                  return;
                }
                state.streamPos = Math.min(full.length, state.streamPos + 4);
                const done = state.streamPos >= full.length;
                runHighlight(full.slice(0, state.streamPos), !done);
                if (done) {
                  stopStreaming();
                }
              },
              Math.round(1000 / state.speedTps),
            );
          };

          const persistAndRender = () => {
            savePersisted({
              sampleId: state.sampleId,
              language: state.language,
              theme: state.theme,
              renderMode: state.renderMode,
              stability: state.stability,
              code: state.code,
            });
            runHighlight(state.code, false);
          };

          const handleJsonFile = async (file: File) => {
            const text = await file.text();
            const baseName = file.name.replace(/\.json$/i, "");
            const wasm = await loadNishikiWasm();
            let parsed: unknown;
            try {
              parsed = JSON.parse(text);
            } catch {
              notice.textContent = `Invalid JSON: ${file.name}`;
              return;
            }
            const isGrammar =
              typeof parsed === "object" && parsed !== null && "scopeName" in parsed;
            if (isGrammar) {
              const res = wasm.registerGrammar(baseName, text);
              if (res.ok && res.name) {
                meta = wasm.meta();
                state.language = res.name;
                populateLanguages(langFilter.value);
                notice.textContent = `Loaded grammar: ${res.name}`;
                persistAndRender();
              } else {
                notice.textContent = `Grammar error: ${res.error ?? "unknown"}`;
              }
            } else {
              const res = wasm.registerTheme(baseName, text);
              if (res.ok && res.name) {
                meta = wasm.meta();
                state.theme = res.name;
                populateThemes();
                notice.textContent = `Loaded theme: ${res.name}`;
                persistAndRender();
              } else {
                notice.textContent = `Theme error: ${res.error ?? "unknown"}`;
              }
            }
          };

          for (const s of PLAYGROUND_SAMPLES) {
            const btn = sampleButtons.get(s.id);
            btn?.addEventListener("click", () => {
              stopStreaming();
              state.sampleId = s.id;
              state.filename = s.filename;
              state.code = s.code;
              caretToken = null;
              hoverToken = null;
              for (const [id, b] of sampleButtons) {
                b.dataset["active"] = id === s.id ? "true" : "false";
              }
              persistAndRender();
            });
          }

          langFilter.addEventListener("input", () => {
            populateLanguages(langFilter.value);
          });

          langSelect.addEventListener("change", () => {
            stopStreaming();
            state.language = langSelect.value;
            caretToken = null;
            persistAndRender();
          });

          themeSelect.addEventListener("change", () => {
            state.theme = themeSelect.value;
            populateThemes();
            persistAndRender();
          });

          renderToggle.addEventListener("click", () => {
            if (state.renderMode === "html" && !supportsCustomHighlightApi()) {
              notice.textContent = "CSS Custom Highlight API unsupported in this browser";
              return;
            }
            state.renderMode = state.renderMode === "html" ? "highlight-api" : "html";
            updateRenderToggleLabel();
            persistAndRender();
          });

          inspectBtn.addEventListener("click", () => {
            state.inspectOpen = !state.inspectOpen;
            inspectBtn.dataset["active"] = state.inspectOpen ? "true" : "false";
            inspectorPanel.classList.toggle("hidden", !state.inspectOpen);
            body.style.gridTemplateColumns = state.inspectOpen ? "" : "minmax(0, 1fr)";
          });

          wrapBtn.addEventListener("click", () => {
            state.wrap = !state.wrap;
            applyWrap();
          });

          stabilitySelect.addEventListener("change", () => {
            const v = stabilitySelect.value;
            state.stability = v === "fast" || v === "balanced" ? v : "zero-flicker";
            persistAndRender();
          });

          streamBtn.addEventListener("click", () => {
            if (state.streaming) {
              stopStreaming();
              runHighlight(state.code, false);
            } else {
              startStreaming();
            }
          });

          uploadBtn.addEventListener("click", () => uploadInput.click());
          uploadInput.addEventListener("change", () => {
            const file = uploadInput.files?.[0];
            if (file) {
              void handleJsonFile(file);
            }
            uploadInput.value = "";
          });

          editor.addEventListener("input", () => {
            const streaming = state.streaming;
            stopStreaming();
            if (streaming) {
              runHighlight(state.code, false);
              return;
            }
            editor.normalize();
            const plain = [...editor.childNodes].every((node) => node.nodeType === Node.TEXT_NODE);
            state.code = (plain ? editor.textContent : editor.innerText).replaceAll("\r", "");
            persistAndRender();
          });

          editor.addEventListener("keydown", (ev) => {
            if (ev.key === "Tab" && !ev.shiftKey) {
              ev.preventDefault();
              document.execCommand("insertText", false, "  ");
            }
          });

          editor.addEventListener("mousemove", (ev) => {
            const point = caretAtPoint(ev.clientX, ev.clientY);
            const hit =
              point && editor.contains(point.node)
                ? tokenAtOffset(textOffsetOf(editor, point.node, point.offset))
                : null;
            if (hit?.token !== hoverToken?.token) {
              hoverToken = hit;
              showInspector();
            }
          });

          editor.addEventListener("mouseleave", () => {
            if (hoverToken) {
              hoverToken = null;
              showInspector();
            }
          });

          const onSelection = () => {
            const selection = readSelection(editor);
            if (!selection) {
              return;
            }
            const hit = tokenAtOffset(selection.start);
            if (hit?.token !== caretToken?.token) {
              caretToken = hit;
              showInspector();
            }
          };
          document.addEventListener("selectionchange", onSelection);

          const gutterWatch = new ResizeObserver(() => {
            if (state.wrap) {
              renderGutter();
            }
          });
          gutterWatch.observe(editorScroll);

          editorCard.addEventListener("dragover", (ev) => {
            ev.preventDefault();
            editorCard.style.outline = "2px dashed var(--fluid-accent)";
          });
          editorCard.addEventListener("dragleave", () => {
            editorCard.style.outline = "";
          });
          editorCard.addEventListener("drop", (ev) => {
            ev.preventDefault();
            editorCard.style.outline = "";
            const file = ev.dataTransfer?.files?.[0];
            if (file) {
              void handleJsonFile(file);
            }
          });

          updateRenderToggleLabel();
          applyWrap();
          void loadNishikiWasm()
            .then((wasm) => {
              if (disposed) {
                return;
              }
              meta = wasm.meta();
              populateLanguages("");
              populateThemes();
              runHighlight(state.code, false);
              Queue.offerUnsafe(queue, { _tag: "Ready" });
            })
            .catch((error: unknown) => {
              const msg = error instanceof Error ? error.message : String(error);
              detectBadge.textContent = `WASM load error: ${msg}`;
            });

          return () => {
            disposed = true;
            stopStreaming();
            gutterWatch.disconnect();
            document.removeEventListener("selectionchange", onSelection);
            clearCustomHighlights();
            host.replaceChildren();
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
);
