import { Mount } from "@effect/ui";
import { Effect, Queue, Schema, Stream } from "effect";
import { isPhone } from "@/playground/bottom-sheet-mount";
import {
  caretAtPoint,
  lineColAt,
  readSelection,
  textOffsetOf,
  tokenSpanOf,
  writeSelection,
} from "@/playground/caret";
import type { TextSelection } from "@/playground/caret";
import { createEditHistory, inferEdit } from "@/playground/edit-history";
import type { EditSnapshot } from "@/playground/edit-history";
import type { EditorNodes } from "@/playground/editor-paint";
import { buildEditorNodes, paintGutter, paintTheme, paintWrap } from "@/playground/editor-paint";
import {
  clearCustomHighlights,
  renderWithCustomHighlightApi,
  setActiveTokenHighlight,
  setHoverTokenHighlight,
} from "@/playground/highlight-api";
import { findTokenAt, inspectedToken } from "@/playground/inspector";
import type { RenderMode } from "@/playground/persistence";
import {
  PlaygroundPanelMessage,
  RenderModeSchema,
  StabilitySchema,
  StreamSpeedSchema,
} from "@/playground/playground-model";
import { startStreamClock } from "@/playground/stream-clock";
import type { HighlightResponse, NishikiWasm, TokenInfo } from "@/wasm/nishiki-wasm";
import { loadNishikiWasm } from "@/wasm/nishiki-wasm";

const M = PlaygroundPanelMessage;

const EditorArgsSchema = Schema.Struct({
  code: Schema.String,
  language: Schema.String,
  theme: Schema.String,
  filename: Schema.String,
  renderMode: RenderModeSchema,
  stability: StabilitySchema,
  wrap: Schema.Boolean,
  streaming: Schema.Boolean,
  speedTps: StreamSpeedSchema,
  inspectorOpen: Schema.Boolean,
});
export type EditorArgs = typeof EditorArgsSchema.Type;

/** While streaming, the status facts update at most this often. */
const STREAM_FACTS_MS = 200;

/** Keys that move the caret or the selection, which the user means as picking a token. */
const NAVIGATION_KEYS = new Set([
  "ArrowLeft",
  "ArrowRight",
  "ArrowUp",
  "ArrowDown",
  "Home",
  "End",
  "PageUp",
  "PageDown",
]);

type Picked = { readonly lineIdx: number; readonly token: TokenInfo } | null;

interface EditorState {
  args: EditorArgs;
  wasm: NishikiWasm | null;
  result: HighlightResponse | null;
  renderedText: string;
  shownCode: string;
  sentEdits: Array<string>;
  caret: Picked;
  hover: Picked;
  stopStream: (() => void) | null;
  streamPos: number;
  lastFactsAt: number;
  navigationPending: boolean;
  hoverFrame: number;
  disposed: boolean;
}

function hasDraggedFiles(ev: DragEvent): boolean {
  return ev.dataTransfer?.types.includes("Files") === true;
}

/**
 * Runs the editor's hot path inside `host`.
 *
 * Highlights code with `nishiki.wasm` and paints via the CSS Custom Highlight API or HTML spans.
 * Also draws the gutter, follows the pointer once per frame, and streams text.
 * Reports edits, picked tokens, highlight facts, and dropped files through `emit`.
 */
function attachPlaygroundEditor(
  host: HTMLElement,
  initial: EditorArgs,
  emit: (message: PlaygroundPanelMessage) => void,
) {
  const nodes: EditorNodes = buildEditorNodes(host);
  const card = host.parentElement ?? host;
  const state: EditorState = {
    args: initial,
    wasm: null,
    result: null,
    renderedText: "",
    shownCode: initial.code,
    sentEdits: [],
    caret: null,
    hover: null,
    stopStream: null,
    streamPos: 0,
    lastFactsAt: 0,
    navigationPending: false,
    hoverFrame: 0,
    disposed: false,
  };
  const history = createEditHistory({ code: initial.code, selection: { start: 0, end: 0 } });
  let pendingBeforeSelection: TextSelection | null = null;

  const tokenAtOffset = (offset: number): Picked => {
    if (!state.result) {
      return null;
    }
    const pos = lineColAt(state.renderedText, offset);
    return findTokenAt(state.result, pos.lineIdx, pos.utf16Col);
  };
  const inspected = (picked: Picked) =>
    state.result ? inspectedToken(state.result, picked) : null;

  const drawMarks = () => {
    if (!state.result) {
      return;
    }
    const open = state.args.inspectorOpen;
    setHoverTokenHighlight(nodes.code, state.result, open ? tokenSpanOf(state.hover) : null);
    setActiveTokenHighlight(nodes.code, state.result, open ? tokenSpanOf(state.caret) : null);
  };

  const highlight = (code: string, provisional: boolean) => {
    const wasm = state.wasm;
    if (!wasm || state.disposed) {
      return;
    }
    const { args } = state;
    const t0 = performance.now();
    const res = wasm.highlight({
      code,
      language: args.language,
      theme: args.theme,
      filename: args.filename,
      stability: args.stability,
      provisional,
    });
    const elapsedMs = performance.now() - t0;
    state.result = res;
    paintTheme(nodes, res);
    const kept = document.activeElement === nodes.code ? readSelection(nodes.code) : null;
    const painted =
      args.renderMode === "highlight-api" && renderWithCustomHighlightApi(nodes.code, res);
    const renderer: RenderMode = painted ? "highlight-api" : "html";
    if (!painted) {
      clearCustomHighlights();
      nodes.code.innerHTML = res.html;
    }
    state.renderedText = res.lines.map((line) => line.text).join("\n");
    if (kept) {
      writeSelection(nodes.code, kept);
    }
    paintGutter(nodes, res, args.wrap);
    state.hover = null;
    if (kept) {
      state.caret = args.inspectorOpen || isPhone() ? tokenAtOffset(kept.start) : null;
    } else if (!args.inspectorOpen) {
      state.caret = null;
    }
    drawMarks();

    const now = performance.now();
    if (provisional && now - state.lastFactsAt < STREAM_FACTS_MS) {
      return;
    }
    state.lastFactsAt = now;
    const first = res.lines[0]?.tokens[0];
    emit(
      M.CompletedHighlight({
        facts: {
          language: res.resolvedLanguage,
          tier: res.tier,
          elapsedMs,
          lines: res.lines.length,
          tokens: res.tokenCount,
          renderer,
          spanCount:
            renderer === "html" ? res.spanCount : nodes.code.querySelectorAll("span").length,
        },
        badge: res.detection
          ? `Auto → ${res.detection.language} (${res.detection.source})`
          : args.filename,
        preview: inspected(first ? { lineIdx: 0, token: first } : null),
      }),
    );
    if (kept && args.inspectorOpen) {
      emit(M.MovedEditorCaret({ token: inspected(state.caret) }));
    }
  };

  const stopStreaming = () => {
    state.stopStream?.();
    state.stopStream = null;
  };

  const startStreaming = (from: number) => {
    stopStreaming();
    const full = state.shownCode;
    state.streamPos = from;
    state.stopStream = startStreamClock({
      from,
      length: full.length,
      tps: state.args.speedTps,
      onFrame: (pos, done) => {
        state.streamPos = pos;
        highlight(full.slice(0, pos), !done);
        if (done) {
          state.stopStream = null;
          emit(M.FinishedStreaming());
        }
      },
    });
  };

  const clearPicks = () => {
    state.caret = null;
    state.hover = null;
    drawMarks();
    const selection = document.getSelection();
    if (selection?.anchorNode && nodes.code.contains(selection.anchorNode)) {
      selection.removeAllRanges();
    }
  };

  /**
   * Reports the token at the caret.
   *
   * A click or tap opens the inspector on it, except on a phone,
   * where the inspector is a bottom sheet that only its Inspect button opens.
   */
  const pickFromSelection = (userDriven: boolean) => {
    const selection = readSelection(nodes.code);
    if (!selection) {
      return;
    }
    const hit = tokenAtOffset(selection.start);
    if (!state.args.inspectorOpen && isPhone()) {
      state.caret = hit;
      return;
    }
    if (userDriven) {
      state.caret = hit;
      drawMarks();
      emit(M.SelectedEditorToken({ token: inspected(hit) }));
      return;
    }
    if (state.args.inspectorOpen && hit?.token !== state.caret?.token) {
      state.caret = hit;
      drawMarks();
      emit(M.MovedEditorCaret({ token: inspected(hit) }));
    }
  };

  const update = (next: EditorArgs) => {
    const prev = state.args;
    state.args = next;
    const sent = state.sentEdits.indexOf(next.code);
    let replaced = false;
    if (sent >= 0) {
      state.sentEdits.splice(0, sent + 1);
    } else if (next.code !== state.shownCode) {
      state.shownCode = next.code;
      state.caret = null;
      history.reset({ code: next.code, selection: { start: 0, end: 0 } });
      replaced = true;
    }
    if (prev.wrap !== next.wrap) {
      paintWrap(nodes, next.wrap);
      paintGutter(nodes, state.result, next.wrap);
    }
    if (prev.inspectorOpen && !next.inspectorOpen) {
      clearPicks();
    } else if (!prev.inspectorOpen && next.inspectorOpen) {
      const selection = readSelection(nodes.code);
      if (selection) {
        state.caret = tokenAtOffset(selection.start);
      }
      drawMarks();
      if (state.caret) {
        emit(M.MovedEditorCaret({ token: inspected(state.caret) }));
      }
    }
    if (next.streaming && (!prev.streaming || prev.speedTps !== next.speedTps || replaced)) {
      startStreaming(prev.streaming && !replaced ? state.streamPos : 0);
      return;
    }
    if (!next.streaming && prev.streaming && state.stopStream) {
      stopStreaming();
      highlight(state.shownCode, false);
      return;
    }
    const restyled =
      prev.language !== next.language ||
      prev.theme !== next.theme ||
      prev.filename !== next.filename ||
      prev.stability !== next.stability ||
      prev.renderMode !== next.renderMode;
    if ((replaced || restyled) && !next.streaming) {
      highlight(state.shownCode, false);
    }
  };

  const applySnapshot = (snapshot: EditSnapshot | null) => {
    if (!snapshot) {
      return;
    }
    if (state.stopStream) {
      stopStreaming();
      emit(M.FinishedStreaming());
    }
    state.shownCode = snapshot.code;
    state.sentEdits.push(snapshot.code);
    emit(M.EditedCode({ code: snapshot.code }));
    highlight(snapshot.code, false);
    writeSelection(nodes.code, snapshot.selection);
    if (state.args.inspectorOpen) {
      pickFromSelection(false);
    }
  };

  const onBeforeInput = () => {
    pendingBeforeSelection = readSelection(nodes.code);
  };

  const onInput = () => {
    if (state.stopStream) {
      stopStreaming();
      highlight(state.shownCode, false);
      emit(M.FinishedStreaming());
      return;
    }
    const prevCode = state.shownCode;
    const afterSelection = readSelection(nodes.code) ?? { start: 0, end: 0 };
    nodes.code.normalize();
    const plain = [...nodes.code.childNodes].every((node) => node.nodeType === Node.TEXT_NODE);
    const text = (plain ? nodes.code.textContent : nodes.code.innerText).replaceAll("\r", "");
    const beforeSelection = pendingBeforeSelection ?? {
      start: prevCode.length,
      end: prevCode.length,
    };
    pendingBeforeSelection = null;
    const inferred = inferEdit(prevCode, text);
    history.record({
      beforeSelection,
      nextCode: text,
      nextSelection: afterSelection,
      kind: inferred.kind,
      changedText: inferred.changedText,
      now: performance.now(),
    });
    state.shownCode = text;
    state.sentEdits.push(text);
    emit(M.EditedCode({ code: text }));
    highlight(text, false);
  };

  const onKeyDown = (ev: KeyboardEvent) => {
    const mod = ev.metaKey || ev.ctrlKey;
    const key = ev.key.toLowerCase();
    if (mod && !ev.altKey && key === "z") {
      ev.preventDefault();
      applySnapshot(ev.shiftKey ? history.redo() : history.undo());
      return;
    }
    if (ev.ctrlKey && !ev.metaKey && !ev.altKey && !ev.shiftKey && key === "y") {
      ev.preventDefault();
      applySnapshot(history.redo());
      return;
    }
    if (ev.key === "Tab" && !ev.shiftKey) {
      ev.preventDefault();
      const sel = readSelection(nodes.code);
      if (!sel) {
        return;
      }
      const nextCode = `${state.shownCode.slice(0, sel.start)}  ${state.shownCode.slice(sel.end)}`;
      const nextSel: TextSelection = { start: sel.start + 2, end: sel.start + 2 };
      history.record({
        beforeSelection: sel,
        nextCode,
        nextSelection: nextSel,
        kind: "other",
        changedText: "  ",
        now: performance.now(),
      });
      applySnapshot({ code: nextCode, selection: nextSel });
      return;
    }
    state.navigationPending =
      NAVIGATION_KEYS.has(ev.key) || ((ev.metaKey || ev.ctrlKey) && ev.key === "a");
  };

  const onSelectionChange = () => {
    if (document.activeElement !== nodes.code) {
      return;
    }
    const userDriven = state.navigationPending;
    state.navigationPending = false;
    pickFromSelection(userDriven);
  };

  const onPointerDown = () => {
    state.navigationPending = true;
  };

  const onPointerUp = () => {
    pickFromSelection(true);
  };

  let hoverX = 0;
  let hoverY = 0;
  const onMouseMove = (ev: MouseEvent) => {
    if (!state.args.inspectorOpen) {
      return;
    }
    hoverX = ev.clientX;
    hoverY = ev.clientY;
    if (state.hoverFrame !== 0) {
      return;
    }
    state.hoverFrame = requestAnimationFrame(() => {
      state.hoverFrame = 0;
      if (state.disposed || !state.args.inspectorOpen) {
        return;
      }
      const point = caretAtPoint(hoverX, hoverY);
      const hit =
        point && nodes.code.contains(point.node)
          ? tokenAtOffset(textOffsetOf(nodes.code, point.node, point.offset))
          : null;
      if (hit?.token !== state.hover?.token) {
        state.hover = hit;
        drawMarks();
        emit(M.HoveredEditorToken({ token: inspected(hit) }));
      }
    });
  };

  const onMouseLeave = () => {
    if (state.hoverFrame !== 0) {
      cancelAnimationFrame(state.hoverFrame);
      state.hoverFrame = 0;
    }
    if (state.hover) {
      state.hover = null;
      drawMarks();
      emit(M.HoveredEditorToken({ token: null }));
    }
  };

  const onDragOver = (ev: DragEvent) => {
    if (!hasDraggedFiles(ev)) {
      return;
    }
    ev.preventDefault();
    card.style.outline = "2px dashed var(--fluid-accent)";
  };
  const onDragLeave = () => {
    card.style.outline = "";
  };
  const onDrop = (ev: DragEvent) => {
    card.style.outline = "";
    if (!hasDraggedFiles(ev)) {
      return;
    }
    ev.preventDefault();
    const file = ev.dataTransfer?.files[0];
    if (file) {
      emit(M.DroppedImportFile({ file }));
    }
  };

  nodes.code.addEventListener("beforeinput", onBeforeInput);
  nodes.code.addEventListener("input", onInput);
  nodes.code.addEventListener("keydown", onKeyDown);
  nodes.code.addEventListener("pointerdown", onPointerDown);
  nodes.code.addEventListener("pointerup", onPointerUp);
  nodes.code.addEventListener("mousemove", onMouseMove);
  nodes.code.addEventListener("mouseleave", onMouseLeave);
  document.addEventListener("selectionchange", onSelectionChange);
  card.addEventListener("dragover", onDragOver);
  card.addEventListener("dragleave", onDragLeave);
  card.addEventListener("drop", onDrop);
  const gutterWatch = new ResizeObserver(() => {
    if (state.args.wrap) {
      paintGutter(nodes, state.result, true);
    }
  });
  gutterWatch.observe(nodes.scroll);

  nodes.code.textContent = state.shownCode;
  paintWrap(nodes, state.args.wrap);
  paintGutter(nodes, null, state.args.wrap);
  void loadNishikiWasm()
    .then((wasm) => {
      if (state.disposed) {
        return;
      }
      state.wasm = wasm;
      const { languages, themes } = wasm.meta();
      emit(M.LoadedCatalog({ catalog: { languages, themes } }));
      highlight(state.shownCode, false);
    })
    .catch((error: unknown) => {
      emit(M.FailedLoadWasm({ reason: error instanceof Error ? error.message : String(error) }));
    });

  return {
    update,
    dispose: () => {
      state.disposed = true;
      if (state.hoverFrame !== 0) {
        cancelAnimationFrame(state.hoverFrame);
      }
      stopStreaming();
      gutterWatch.disconnect();
      document.removeEventListener("selectionchange", onSelectionChange);
      card.removeEventListener("dragover", onDragOver);
      card.removeEventListener("dragleave", onDragLeave);
      card.removeEventListener("drop", onDrop);
      clearCustomHighlights();
      host.replaceChildren();
    },
  };
}

/** Hosts the code editor and its hot path, and reports to the panel what the user did. */
export const MountPlaygroundEditor = Mount.makeStream(
  "MountPlaygroundEditor",
  { args: EditorArgsSchema.fields },
  (host: HTMLElement, args, changes) =>
    Stream.callback<PlaygroundPanelMessage>(
      Effect.fnUntraced(function* (queue) {
        const editor = yield* Effect.acquireRelease(
          Effect.sync(() =>
            attachPlaygroundEditor(host, args, (message) => {
              Queue.offerUnsafe(queue, message);
            }),
          ),
          (attached) => Effect.sync(() => attached.dispose()),
        );
        yield* Stream.runForEach(changes, (next) => Effect.sync(() => editor.update(next))).pipe(
          Effect.forkScoped,
        );
      }),
    ),
);
