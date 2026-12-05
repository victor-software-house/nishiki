import { Mount } from "@effect/ui";
import { Effect, Queue, Schema, Stream } from "effect";
import {
  clearCustomHighlights,
  renderWithCustomHighlightApi,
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
    // Ignore quota / privacy mode errors.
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

  // HTML mode: walk up to `<span class="line">` and measure UTF-16 offset within it.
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
      "Hover or click any token in the preview to inspect its full TextMate scope stack,",
      "winning VS Code theme selector, resolved colour, and interned Stack(u32) handle.",
    ].join(" ");
    const hint = el("div", "text-[11px] text-muted-foreground p-3 leading-5", hintText);
    container.append(hint);
    return;
  }

  const { lineIdx, token } = picked;
  const lineText = result.lines[lineIdx]?.text ?? "";
  const tokenText = lineText.slice(token.startUtf16, token.endUtf16);

  const head = el(
    "div",
    "flex flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-2",
  );
  const tokenCode = el(
    "code",
    "rounded bg-surface-3 px-1.5 py-0.5 font-mono text-[12px] font-semibold",
    JSON.stringify(tokenText),
  );
  tokenCode.style.color = token.fg;
  const spanSummary = [
    `L${lineIdx + 1}`,
    `bytes [${token.startByte}, ${token.endByte})`,
    `utf16 [${token.startUtf16}, ${token.endUtf16})`,
    `Stack(${token.stackId})`,
  ].join(" · ");
  const metaRight = el(
    "span",
    "font-mono text-[10.5px] text-muted-foreground tabular-nums",
    spanSummary,
  );
  head.append(tokenCode, metaRight);
  container.append(head);

  const grid = el("div", "grid grid-cols-1 gap-3 p-3 md:grid-cols-2");

  // Left: hierarchical TextMate scope stack (innermost first)
  const scopeBox = el("div", "flex flex-col gap-1");
  scopeBox.append(
    el(
      "div",
      "text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
      "TextMate Scope Stack (innermost first)",
    ),
  );
  const scopeList = el("ol", "m-0 flex flex-col gap-0.5 pl-4 font-mono text-[11px]");
  for (let i = 0; i < token.scopes.length; i += 1) {
    const li = el(
      "li",
      i === 0 ? "text-foreground font-semibold" : "text-muted-foreground",
      token.scopes[i] ?? "",
    );
    scopeList.append(li);
  }
  scopeBox.append(scopeList);

  // Right: winning VS Code theme selector & resolved style
  const styleBox = el("div", "flex flex-col gap-1.5");
  styleBox.append(
    el(
      "div",
      "text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
      "Winning VS Code Theme Rule (Theme::explain)",
    ),
  );

  const fgRow = el("div", "flex items-center gap-2 font-mono text-[11px]");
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
    const bgRow = el("div", "flex items-center gap-2 font-mono text-[11px]");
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
        "font-mono text-[11px] text-muted-foreground",
        `font: ${token.font.join(", ")} ← ${token.fontSelector ?? "(default)"}`,
      ),
    );
  }

  styleBox.append(
    el(
      "div",
      "font-mono text-[10.5px] text-muted-foreground",
      `styleId: nk-s-${token.styleId} · theme: ${result.themeName} (${result.themeScheme})`,
    ),
  );

  grid.append(scopeBox, styleBox);
  container.append(grid);
}

function buildPaletteSwatches(theme: ThemeEntry): HTMLElement {
  const wrap = el("span", "inline-flex items-center gap-0.5");
  for (const hex of theme.swatches) {
    const dot = el("span", "inline-block h-2.5 w-2.5 rounded-full border border-black/20");
    dot.style.backgroundColor = hex;
    wrap.append(dot);
  }
  return wrap;
}

interface PlaygroundRuntimeState {
  sampleId: string;
  filename: string;
  language: string;
  theme: string;
  renderMode: RenderMode;
  stability: StabilityMode;
  code: string;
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
            theme: saved?.theme ?? "github-dark",
            renderMode:
              saved?.renderMode ?? (supportsCustomHighlightApi() ? "highlight-api" : "html"),
            stability: saved?.stability ?? "zero-flicker",
            code: saved?.code ?? defaultSample?.code ?? "",
            speedTps: 60,
            streaming: false,
            streamPos: 0,
          };

          const root = el("div", "flex min-h-0 flex-1 flex-col overflow-hidden");
          const toolbar = el(
            "div",
            "flex flex-none flex-wrap items-center gap-2 border-b border-border bg-surface-1 px-3 py-1.5",
          );
          const metricsBar = el(
            "div",
            [
              "flex flex-none flex-wrap items-center justify-between gap-2",
              "border-b border-border bg-surface-2 px-3 py-1 font-mono text-[11px]",
              "text-muted-foreground",
            ].join(" "),
          );
          const metricsLeft = el("div", "flex flex-wrap items-center gap-2");
          const metricsRight = el("div", "flex flex-wrap items-center gap-2");
          metricsBar.append(metricsLeft, metricsRight);

          // Sample selector
          const sampleSelect = el(
            "select",
            "h-7 rounded-md border border-border bg-surface-2 px-2 text-[11.5px] text-foreground",
          );
          sampleSelect.setAttribute("aria-label", "Curated sample");
          for (const s of PLAYGROUND_SAMPLES) {
            const opt = document.createElement("option");
            opt.value = s.id;
            opt.textContent = s.label;
            sampleSelect.append(opt);
          }
          sampleSelect.value = state.sampleId;

          // Language selector with search filter
          const langWrap = el("div", "flex items-center gap-1");
          const langFilter = el(
            "input",
            "h-7 w-24 rounded-md border border-border bg-surface-2 px-2 text-[11.5px] text-foreground",
          );
          langFilter.placeholder = "Filter lang…";
          langFilter.setAttribute("aria-label", "Filter languages");
          const langSelect = el(
            "select",
            "h-7 max-w-[175px] rounded-md border border-border bg-surface-2 px-2 text-[11.5px] text-foreground",
          );
          langSelect.setAttribute("aria-label", "Language");
          langWrap.append(langFilter, langSelect);

          // Theme selector + swatches
          const themeWrap = el("div", "flex items-center gap-1.5");
          const themeSelect = el(
            "select",
            "h-7 max-w-[175px] rounded-md border border-border bg-surface-2 px-2 text-[11.5px] text-foreground",
          );
          themeSelect.setAttribute("aria-label", "Theme");
          const swatchSlot = el("span", "inline-flex items-center");
          themeWrap.append(themeSelect, swatchSlot);

          // Render mode toggle (HTML vs CSS Custom Highlight API)
          const renderToggle = el(
            "button",
            [
              "h-7 cursor-pointer rounded-md border border-border bg-surface-2 px-2.5",
              "font-mono text-[11px] font-medium text-foreground hover:bg-hover",
            ].join(" "),
          );
          renderToggle.type = "button";

          // Stability selector
          const stabilitySelect = el(
            "select",
            "h-7 rounded-md border border-border bg-surface-2 px-2 text-[11.5px] text-foreground",
          );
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

          // Stream replay button
          const streamBtn = el(
            "button",
            "h-7 cursor-pointer rounded-md border border-border bg-[var(--fluid-accent)] px-2.5 text-[11.5px] font-medium text-white",
            "▶ Stream 60 tok/s",
          );
          streamBtn.type = "button";

          // Custom JSON asset upload button
          const uploadInput = document.createElement("input");
          uploadInput.type = "file";
          uploadInput.accept = ".json,application/json";
          uploadInput.className = "hidden";
          const uploadBtn = el(
            "button",
            [
              "h-7 cursor-pointer rounded-md border border-border bg-surface-2 px-2",
              "text-[11.5px] text-muted-foreground hover:bg-hover hover:text-foreground",
            ].join(" "),
            "+ Theme / Grammar JSON",
          );
          uploadBtn.type = "button";

          toolbar.append(
            sampleSelect,
            langWrap,
            themeWrap,
            renderToggle,
            stabilitySelect,
            streamBtn,
            uploadBtn,
            uploadInput,
          );

          // Main split workspace: Editor (left) + Highlighted Preview (right)
          const split = el(
            "div",
            "grid min-h-0 flex-1 grid-cols-1 gap-2.5 overflow-hidden p-2.5 lg:grid-cols-2",
          );

          const editorCard = el(
            "section",
            "flex min-h-0 flex-col overflow-hidden rounded-[10px] border border-border bg-surface-2",
          );
          const editorHead = el(
            "div",
            "flex flex-none items-center justify-between border-b border-border px-3 py-1.5 text-[11.5px] font-semibold",
          );
          const editorTitle = el("span", "", "Source Input (persisted in localStorage)");
          const detectBadge = el(
            "span",
            "rounded bg-surface-3 px-1.5 py-0.5 font-mono text-[10.5px] text-muted-foreground",
            "Loading nishiki.wasm…",
          );
          editorHead.append(editorTitle, detectBadge);

          const textarea = el(
            "textarea",
            "min-h-0 flex-1 resize-none border-0 bg-transparent p-3 font-mono text-[12.5px] leading-[1.6] text-foreground outline-none",
          );
          textarea.spellcheck = false;
          textarea.value = state.code;
          editorCard.append(editorHead, textarea);

          const previewCard = el(
            "section",
            "flex min-h-0 flex-col overflow-hidden rounded-[10px] border border-border bg-surface-2",
          );
          const previewHead = el(
            "div",
            "flex flex-none items-center justify-between border-b border-border px-3 py-1.5 text-[11.5px] font-semibold",
          );
          const previewTitle = el("span", "", "Live Preview · Hover / Click Any Token");
          const dropBadge = el(
            "span",
            "font-mono text-[10.5px] text-muted-foreground",
            "Drop .json theme or grammar anywhere here",
          );
          previewHead.append(previewTitle, dropBadge);

          const previewPre = el(
            "pre",
            "m-0 min-h-0 flex-1 overflow-auto p-3 font-mono text-[12.5px] leading-[1.6] cursor-text select-text whitespace-pre",
          );
          previewCard.append(previewHead, previewPre);

          split.append(editorCard, previewCard);

          // Bottom bidirectional Scope-Stack Inspector panel
          const inspectorPanel = el(
            "section",
            "flex-none max-h-[195px] overflow-auto border-t border-border bg-surface-2",
          );

          root.append(toolbar, metricsBar, split, inspectorPanel);
          host.replaceChildren(root);

          const populateLanguages = (filterText: string) => {
            if (!meta) {
              return;
            }
            const q = filterText.trim().toLowerCase();
            langSelect.replaceChildren();
            const autoOpt = document.createElement("option");
            autoOpt.value = "auto";
            autoOpt.textContent = "Auto (nishiki-detect)";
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

          const populateThemes = () => {
            if (!meta) {
              return;
            }
            themeSelect.replaceChildren();
            for (const t of meta.themes) {
              const opt = document.createElement("option");
              opt.value = t.name;
              opt.textContent = `${t.name} (${t.scheme})`;
              themeSelect.append(opt);
            }
            themeSelect.value = state.theme;
            const current = meta.themes.find((t) => t.name === state.theme);
            swatchSlot.replaceChildren();
            if (current) {
              swatchSlot.append(buildPaletteSwatches(current));
            }
          };

          const updateRenderToggleLabel = () => {
            renderToggle.textContent =
              state.renderMode === "highlight-api"
                ? "Mode: CSS.highlights (0 spans)"
                : "Mode: Coalesced <span> HTML";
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

              previewPre.style.backgroundColor = res.themeBg;
              previewPre.style.color = res.themeFg;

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
                const margin = det.margin.toFixed(2);
                detectBadge.textContent = `Auto → ${det.language} (${det.source}, margin ${margin})`;
              } else {
                detectBadge.textContent = `${res.resolvedLanguage} · ${res.tier}`;
              }

              metricsLeft.replaceChildren(
                el("span", "text-foreground font-semibold", `${elapsedMs.toFixed(2)} ms`),
                el("span", "", `· ${res.tokenCount} tokens`),
                el("span", "", `· ${res.uniqueStacks} unique Stacks`),
                el("span", "", `· ${res.styles.length} styles`),
              );
              const spanPill = el(
                "span",
                domSpanCount === 0
                  ? "rounded bg-[var(--good-bg)] px-1.5 py-0.5 font-semibold text-[var(--good)]"
                  : "rounded bg-surface-3 px-1.5 py-0.5 text-foreground",
                `DOM <span>s: ${domSpanCount}`,
              );
              metricsRight.replaceChildren(spanPill, el("span", "", `theme: ${res.themeName}`));

              if (!pinnedToken && res.lines[0]?.tokens[0]) {
                buildInspectorContent(inspectorPanel, res, {
                  lineIdx: 0,
                  token: res.lines[0].tokens[0],
                });
              } else {
                buildInspectorContent(inspectorPanel, res, pinnedToken);
              }
            });
          };

          const stopStreaming = () => {
            if (streamTimer !== null) {
              clearInterval(streamTimer);
              streamTimer = null;
            }
            state.streaming = false;
            streamBtn.textContent = "▶ Stream 60 tok/s";
          };

          const startStreaming = () => {
            stopStreaming();
            state.streaming = true;
            state.streamPos = 0;
            streamBtn.textContent = "■ Stop stream";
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
                dropBadge.textContent = `Loaded grammar: ${res.name} (${res.scope ?? ""})`;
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

          sampleSelect.addEventListener("change", () => {
            stopStreaming();
            const found = PLAYGROUND_SAMPLES.find((s) => s.id === sampleSelect.value);
            if (!found) {
              return;
            }
            state.sampleId = found.id;
            state.filename = found.filename;
            state.code = found.code;
            textarea.value = found.code;
            pinnedToken = null;
            persistAndRender();
          });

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
            if (!lastResult || pinnedToken) {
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
              return;
            }
            pinnedToken = findTokenAt(lastResult, pos.lineIdx, pos.utf16Col);
            buildInspectorContent(inspectorPanel, lastResult, pinnedToken);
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
