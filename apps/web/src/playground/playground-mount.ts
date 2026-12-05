import { Mount } from "@effect/ui";
import { Effect, Queue, Schema, Stream } from "effect";
import {
  clearActiveTokenHighlight,
  clearCustomHighlights,
  renderWithCustomHighlightApi,
  setActiveTokenHighlight,
  supportsCustomHighlightApi,
} from "@/playground/highlight-api";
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

function isHtmlElement(node: Node): node is HTMLElement {
  return node.nodeType === Node.ELEMENT_NODE && "classList" in node;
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

function resolveLineColFromPoint(
  preview: HTMLElement,
  clientX: number,
  clientY: number,
  renderMode: RenderMode,
): { readonly lineIdx: number; readonly utf16Col: number } | null {
  const caretDoc: CaretPointDocument = document;

  let node: Node | null = null;
  let offset = 0;
  if (typeof caretDoc.caretPositionFromPoint === "function") {
    const pos = caretDoc.caretPositionFromPoint(clientX, clientY);
    if (pos) {
      node = pos.offsetNode;
      offset = pos.offset;
    }
  } else if (typeof caretDoc.caretRangeFromPoint === "function") {
    const range = caretDoc.caretRangeFromPoint(clientX, clientY);
    if (range) {
      node = range.startContainer;
      offset = range.startOffset;
    }
  }

  if (!node || !preview.contains(node)) {
    return null;
  }

  if (renderMode === "highlight-api") {
    const text = preview.textContent ?? "";
    const clamped = Math.max(0, Math.min(text.length, offset));
    const before = text.slice(0, clamped);
    const lines = before.split("\n");
    const lineIdx = Math.max(0, lines.length - 1);
    const col = lines[lineIdx]?.length ?? 0;
    return { lineIdx, utf16Col: col };
  }

  let lineEl: HTMLElement | null = isHtmlElement(node) ? node : node.parentElement;
  while (lineEl && lineEl !== preview && !lineEl.classList.contains("line")) {
    lineEl = lineEl.parentElement;
  }
  if (!lineEl || !lineEl.classList.contains("line")) {
    return null;
  }

  const allLines = preview.querySelectorAll("span.line");
  let lineIdx = -1;
  for (let i = 0; i < allLines.length; i += 1) {
    if (allLines[i] === lineEl) {
      lineIdx = i;
      break;
    }
  }
  if (lineIdx < 0) {
    return null;
  }

  const range = document.createRange();
  range.selectNodeContents(lineEl);
  range.setEnd(node, offset);
  return { lineIdx, utf16Col: range.toString().length };
}

function buildInspectorContent(
  container: HTMLElement,
  result: HighlightResponse,
  picked: { readonly lineIdx: number; readonly token: TokenInfo } | null,
): void {
  container.replaceChildren();
  if (!picked) {
    const hintText = [
      "Hover or click any token in the preview to inspect its TextMate scope stack,",
      "winning theme selector, resolved colour, and interned Stack(u32) handle.",
    ].join(" ");
    const hint = el("div", "text-[11.5px] text-muted-foreground px-3.5 py-2.5 leading-5", hintText);
    container.append(hint);
    return;
  }

  const { lineIdx, token } = picked;
  const lineText = result.lines[lineIdx]?.text ?? "";
  const tokenText = lineText.slice(token.startUtf16, token.endUtf16);

  const head = el(
    "div",
    "flex flex-wrap items-center justify-between gap-2 border-b border-border px-3.5 py-1.5",
  );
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

  const grid = el("div", "grid grid-cols-1 gap-3 px-3.5 py-2.5 md:grid-cols-2");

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

function updateLineGutter(gutter: HTMLElement, lineCount: number): void {
  const count = Math.max(1, lineCount);
  const nums: Array<string> = [];
  for (let i = 1; i <= count; i += 1) {
    nums.push(String(i));
  }
  gutter.textContent = nums.join("\n");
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
  speedTps: number;
  streaming: boolean;
  streamPos: number;
}

export const MountPlayground = Mount.makeStream(
  "MountPlayground",
  { args: { uiMode: Schema.Literals(["dark", "light"]) } },
  (host: HTMLElement) =>
    Stream.callback<{ readonly _tag: "Ready" }>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          let disposed = false;
          let streamTimer: ReturnType<typeof setInterval> | null = null;
          let lastResult: HighlightResponse | null = null;
          let pinnedToken: { readonly lineIdx: number; readonly token: TokenInfo } | null = null;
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
            speedTps: 60,
            streaming: false,
            streamPos: 0,
          };

          const root = el("div", "flex min-h-0 flex-1 flex-col overflow-hidden bg-surface-1");

          // 1. Calm single-row control header (limn-inspired)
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

          // 2. Horizontal sample tab strip (limn-inspired)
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

          // 3. Split editor + line-numbered live preview
          const split = el(
            "div",
            "grid min-h-0 flex-1 grid-cols-1 gap-2.5 overflow-hidden p-2.5 lg:grid-cols-2",
          );

          const editorCard = el(
            "section",
            "flex min-h-0 flex-col overflow-hidden rounded-[9px] border border-border bg-surface-2",
          );
          const editorHead = el(
            "div",
            "flex flex-none items-center justify-between border-b border-border px-3 py-1.5 text-[11.5px]",
          );
          const editorTitle = el("span", "font-medium text-muted-foreground", "Source");
          const detectBadge = el(
            "span",
            "font-mono text-[11px] text-muted-foreground",
            "Loading nishiki.wasm…",
          );
          editorHead.append(editorTitle, detectBadge);

          const textarea = el(
            "textarea",
            [
              "min-h-0 flex-1 resize-none border-0 bg-transparent px-4 py-3.5",
              "font-mono text-[14.5px] leading-[1.65] text-foreground outline-none",
            ].join(" "),
          );
          textarea.spellcheck = false;
          textarea.value = state.code;
          editorCard.append(editorHead, textarea);

          const previewCard = el(
            "section",
            "flex min-h-0 flex-col overflow-hidden rounded-[9px] border border-border bg-surface-2",
          );
          const previewHead = el(
            "div",
            "flex flex-none items-center justify-between border-b border-border px-3 py-1.5 text-[11.5px]",
          );
          const previewTitle = el("span", "font-medium text-muted-foreground", "Preview");
          const dropBadge = el(
            "span",
            "font-mono text-[11px] text-muted-foreground",
            "Hover or click token to inspect · drop .json here",
          );
          previewHead.append(previewTitle, dropBadge);

          const previewScroll = el("div", "flex min-h-0 flex-1 overflow-auto");
          const gutter = el(
            "pre",
            [
              "m-0 flex-none select-none border-r border-border/70 px-3.5 py-3.5",
              "text-right font-mono text-[14.5px] leading-[1.65]",
              "text-muted-foreground/75 tabular-nums",
            ].join(" "),
          );
          const previewPre = el(
            "div",
            [
              "nk-preview m-0 min-w-0 flex-1 px-4 py-3.5 font-mono text-[14.5px]",
              "leading-[1.65] cursor-text select-text whitespace-pre",
            ].join(" "),
          );
          previewScroll.append(gutter, previewPre);
          previewCard.append(previewHead, previewScroll);

          split.append(editorCard, previewCard);

          // 4. Collapsible Scope-Stack Inspector panel
          const inspectorPanel = el(
            "section",
            "flex-none max-h-[172px] overflow-auto border-t border-border bg-surface-2",
          );

          // 5. Razor-thin limn-style bottom status bar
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

          root.append(toolbar, sampleStrip, split, inspectorPanel, statusBar);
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

          const applyActiveHighlight = (
            res: HighlightResponse,
            picked: { readonly lineIdx: number; readonly token: TokenInfo } | null,
          ) => {
            if (state.renderMode !== "highlight-api") {
              clearActiveTokenHighlight();
              return;
            }
            if (picked) {
              setActiveTokenHighlight(
                res,
                picked.lineIdx,
                picked.token.startUtf16,
                picked.token.endUtf16,
              );
            } else {
              clearActiveTokenHighlight();
            }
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

              previewScroll.style.backgroundColor = res.themeBg;
              previewPre.style.color = res.themeFg;
              updateLineGutter(gutter, res.lines.length);

              let domSpanCount: number;
              if (state.renderMode === "highlight-api") {
                const ok = renderWithCustomHighlightApi(previewPre, res);
                if (ok) {
                  domSpanCount = previewPre.querySelectorAll("span").length;
                } else {
                  previewPre.innerHTML = res.html;
                  domSpanCount = previewPre.querySelectorAll("span").length;
                }
              } else {
                clearCustomHighlights();
                previewPre.innerHTML = res.html;
                domSpanCount = res.spanCount;
              }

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

              const initialPick =
                pinnedToken ??
                (res.lines[0]?.tokens[0] ? { lineIdx: 0, token: res.lines[0].tokens[0] } : null);
              buildInspectorContent(inspectorPanel, res, initialPick);
              applyActiveHighlight(res, pinnedToken);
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
              dropBadge.textContent = `Invalid JSON: ${file.name}`;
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
                dropBadge.textContent = `Loaded grammar: ${res.name}`;
                persistAndRender();
              } else {
                dropBadge.textContent = `Grammar error: ${res.error ?? "unknown"}`;
              }
            } else {
              const res = wasm.registerTheme(baseName, text);
              if (res.ok && res.name) {
                meta = wasm.meta();
                state.theme = res.name;
                populateThemes();
                dropBadge.textContent = `Loaded theme: ${res.name}`;
                persistAndRender();
              } else {
                dropBadge.textContent = `Theme error: ${res.error ?? "unknown"}`;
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
              textarea.value = s.code;
              pinnedToken = null;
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
            pinnedToken = null;
            persistAndRender();
          });

          themeSelect.addEventListener("change", () => {
            state.theme = themeSelect.value;
            populateThemes();
            persistAndRender();
          });

          renderToggle.addEventListener("click", () => {
            if (state.renderMode === "html" && !supportsCustomHighlightApi()) {
              dropBadge.textContent = "CSS Custom Highlight API unsupported in this browser";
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

          textarea.addEventListener("input", () => {
            stopStreaming();
            state.code = textarea.value;
            pinnedToken = null;
            persistAndRender();
          });

          textarea.addEventListener("keydown", (ev) => {
            if (ev.key === "Tab") {
              ev.preventDefault();
              const start = textarea.selectionStart;
              const end = textarea.selectionEnd;
              const val = textarea.value;
              textarea.value = `${val.slice(0, start)}  ${val.slice(end)}`;
              textarea.selectionStart = start + 2;
              textarea.selectionEnd = start + 2;
              state.code = textarea.value;
              persistAndRender();
            }
          });

          previewPre.addEventListener("mousemove", (ev) => {
            if (!lastResult || pinnedToken || !state.inspectOpen) {
              return;
            }
            const pos = resolveLineColFromPoint(
              previewPre,
              ev.clientX,
              ev.clientY,
              state.renderMode,
            );
            if (!pos) {
              return;
            }
            const hit = findTokenAt(lastResult, pos.lineIdx, pos.utf16Col);
            if (hit) {
              buildInspectorContent(inspectorPanel, lastResult, hit);
              applyActiveHighlight(lastResult, hit);
            }
          });

          previewPre.addEventListener("click", (ev) => {
            if (!lastResult) {
              return;
            }
            const pos = resolveLineColFromPoint(
              previewPre,
              ev.clientX,
              ev.clientY,
              state.renderMode,
            );
            if (!pos) {
              pinnedToken = null;
              buildInspectorContent(inspectorPanel, lastResult, null);
              applyActiveHighlight(lastResult, null);
              return;
            }
            pinnedToken = findTokenAt(lastResult, pos.lineIdx, pos.utf16Col);
            if (!state.inspectOpen) {
              state.inspectOpen = true;
              inspectBtn.dataset["active"] = "true";
              inspectorPanel.classList.remove("hidden");
            }
            buildInspectorContent(inspectorPanel, lastResult, pinnedToken);
            applyActiveHighlight(lastResult, pinnedToken);
          });

          previewCard.addEventListener("dragover", (ev) => {
            ev.preventDefault();
            previewCard.style.outline = "2px dashed var(--fluid-accent)";
          });
          previewCard.addEventListener("dragleave", () => {
            previewCard.style.outline = "";
          });
          previewCard.addEventListener("drop", (ev) => {
            ev.preventDefault();
            previewCard.style.outline = "";
            const file = ev.dataTransfer?.files?.[0];
            if (file) {
              void handleJsonFile(file);
            }
          });

          updateRenderToggleLabel();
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
            clearCustomHighlights();
            host.replaceChildren();
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
);
