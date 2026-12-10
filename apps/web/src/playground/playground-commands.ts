import { Command } from "@effect/ui";
import { HtmlFiles } from "@effect/ui/html";
import { Duration, Effect, Layer, Schema } from "effect";
import { supportsCustomHighlightApi } from "@/playground/highlight-api";
import type { PersistedState } from "@/playground/persistence";
import { loadPersisted, PersistedSchema, savePersisted } from "@/playground/persistence";
import { PlaygroundPanelMessage } from "@/playground/playground-model";
import type { PlaygroundPanelModel } from "@/playground/playground-model";
import type { NishikiWasm } from "@/wasm/nishiki-wasm";
import { loadNishikiWasm } from "@/wasm/nishiki-wasm";

const M = PlaygroundPanelMessage;

/** The saved state of a Model: what a reload restores. */
export function persistedOf(model: PlaygroundPanelModel): PersistedState {
  return {
    sampleId: model.sampleId,
    language: model.language,
    theme: model.theme,
    renderMode: model.renderMode,
    stability: model.stability,
    code: model.code,
    wrap: model.wrap,
    speedTps: model.speedTps,
    inspectorOpen: model.savedInspectorOpen,
    inspectorWidth: model.inspectorWidth,
  };
}

/** What a dropped or chosen `.json` file does: load a grammar, load a theme, or fail. */
export function importJsonText(
  wasm: Pick<NishikiWasm, "meta" | "registerGrammar" | "registerTheme">,
  fileName: string,
  text: string,
): PlaygroundPanelMessage {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return M.FailedImportPlaygroundJson({ notice: `Invalid JSON: ${fileName}` });
  }
  const baseName = fileName.replace(/\.json$/i, "");
  const isGrammar = typeof parsed === "object" && parsed !== null && "scopeName" in parsed;
  const registered = isGrammar
    ? wasm.registerGrammar(baseName, text)
    : wasm.registerTheme(baseName, text);
  const kind = isGrammar ? "grammar" : "theme";
  if (!registered.ok || registered.name === null) {
    const label = isGrammar ? "Grammar" : "Theme";
    return M.FailedImportPlaygroundJson({
      notice: `${label} error: ${registered.error ?? "unknown"}`,
    });
  }
  const { languages, themes } = wasm.meta();
  return M.SucceededImportPlaygroundJson({
    kind,
    name: registered.name,
    catalog: { languages, themes },
  });
}

export class LoadPlaygroundState extends Command.Service<LoadPlaygroundState>()(
  "playground/LoadPlaygroundState",
  { success: PlaygroundPanelMessage },
) {
  static readonly live = this.toLayer(() =>
    Effect.sync(() =>
      M.CompletedLoadPlaygroundState({
        saved: loadPersisted(),
        highlightApiSupported: supportsCustomHighlightApi(),
      }),
    ),
  );
}

let pendingSave: PersistedState | null = null;
let flushHooksBound = false;

/** Writes any debounced playground state immediately before tab hide or unload. */
export function flushPendingPlaygroundSave(): void {
  if (pendingSave === null) {
    return;
  }
  const state = pendingSave;
  pendingSave = null;
  savePersisted(state);
}

/** Records a debounced playground save so `pagehide` / `visibilitychange` can flush it. */
export function queuePendingPlaygroundSave(state: PersistedState): void {
  bindFlushHooks();
  pendingSave = state;
}

function bindFlushHooks(): void {
  if (flushHooksBound || typeof window === "undefined") {
    return;
  }
  flushHooksBound = true;
  window.addEventListener("pagehide", flushPendingPlaygroundSave);
  if (typeof document !== "undefined") {
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "hidden") {
        flushPendingPlaygroundSave();
      }
    });
  }
}

export class SavePlaygroundState extends Command.Service<SavePlaygroundState>()(
  "playground/SavePlaygroundState",
  {
    args: { state: PersistedSchema, debounceMs: Schema.optionalKey(Schema.Number) },
    mode: "switch",
  },
) {
  static readonly live = this.toLayer(({ state, debounceMs }) => {
    if (debounceMs !== undefined && debounceMs > 0) {
      queuePendingPlaygroundSave(state);
      return Effect.sleep(Duration.millis(debounceMs)).pipe(
        Effect.andThen(
          Effect.sync(() => {
            if (pendingSave === state) {
              pendingSave = null;
            }
            savePersisted(state);
          }),
        ),
      );
    }
    pendingSave = null;
    return Effect.sync(() => {
      savePersisted(state);
    });
  });
}

export class ImportPlaygroundJson extends Command.Service<ImportPlaygroundJson>()(
  "playground/ImportPlaygroundJson",
  { args: { file: Schema.instanceOf(File) }, success: PlaygroundPanelMessage, mode: "queue" },
) {
  static readonly live = this.toLayer(({ file }) =>
    Effect.all([HtmlFiles.readAsText(file), Effect.tryPromise(() => loadNishikiWasm())]).pipe(
      Effect.match({
        onSuccess: ([text, wasm]) => importJsonText(wasm, file.name, text),
        onFailure: () => M.FailedImportPlaygroundJson({ notice: `Could not read ${file.name}` }),
      }),
    ),
  );
}

export type PlaygroundServices = LoadPlaygroundState | SavePlaygroundState | ImportPlaygroundJson;

export const PlaygroundCommandsLive: Layer.Layer<PlaygroundServices> = Layer.mergeAll(
  LoadPlaygroundState.live,
  SavePlaygroundState.live,
  ImportPlaygroundJson.live,
);
