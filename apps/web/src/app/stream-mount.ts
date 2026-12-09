import { Mount, Subscription } from "@effect/ui";
import { Context, Effect, Layer, Queue, Schema, Stream } from "effect";
import type { WorkbenchModelType, WorkbenchMsgType } from "@/app/model";
import { WorkbenchMsg } from "@/app/model";
import { SANDBOX_ACCEPTED_KEY, STREAM_ROW_PX, STREAM_SPARE_ROWS } from "@/app/options";
import { boot } from "@/stage/boot";
import { stageLook } from "@/stage/look";
import { backdrop } from "@/stage/scenes";
import { SparkShower } from "@/stage/sparks";
import { watchSceneCut } from "@/stage/stream-scene";
import { labRuntime } from "@/stream/store";
import type { CellStyle } from "@/terminal/ghostty-viewport";
import { ensureGhosttyReady, GhosttyViewport, resolvePalette } from "@/terminal/ghostty-viewport";

const M = WorkbenchMsg;

/** The stream font follows the window width, as on the hero page: 12 px to 14.5 px. */
function streamCell(): CellStyle {
  const fontSize = Math.min(14.5, Math.max(12, window.innerWidth * 0.0126));
  return { fontSize, lineHeight: STREAM_ROW_PX / fontSize };
}

/** Whether the reader booted the sandbox before, so the tab boots it at once. */
export function sandboxAccepted(): boolean {
  try {
    return globalThis.localStorage.getItem(SANDBOX_ACCEPTED_KEY) === "1";
  } catch {
    return false;
  }
}

type StreamHostEvent = { readonly _tag: "Resized"; readonly cols: number; readonly rows: number };

export const MountGhosttyStream = Mount.makeStream(
  "MountGhosttyStream",
  { args: { lane: Schema.Literals(["fast", "zero"]), theme: Schema.String } },
  (host: HTMLElement, args) =>
    Stream.callback<StreamHostEvent>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          let disposed = false;
          let vp: GhosttyViewport | null = null;
          let shower: SparkShower | null = null;
          let unlook: (() => void) | null = null;
          let unwatchCut: (() => void) | null = null;
          void ensureGhosttyReady().then(() => {
            if (disposed) {
              return;
            }
            const pal = resolvePalette(args.theme);
            const term = new GhosttyViewport(host, {
              scrollback: 5000,
              palette: pal,
              cell: streamCell,
              spareRows: STREAM_SPARE_ROWS,
              glide: true,
              colours: stageLook,
              onResize: (cols, rows) => {
                if (labRuntime.ready) {
                  labRuntime.scheduleRepaint();
                }
                if (args.lane === "zero" || labRuntime.zeroTerm === null) {
                  Queue.offerUnsafe(queue, { _tag: "Resized", cols, rows });
                }
              },
            });
            vp = term;
            const page = host.closest<HTMLElement>(".page");
            unwatchCut = page ? watchSceneCut(page, (cut) => term.setTopInset(cut)) : null;
            void document.fonts.ready.then(() => {
              if (!disposed) {
                term.refit();
              }
            });
            term.setCursorColour(stageLook.accent);
            shower = new SparkShower(
              host,
              () => host.closest(".win"),
              {
                caret: () => term.caret(),
                writing: () => labRuntime.writing(),
                seeks: () => labRuntime.seekCount(),
              },
              () => boot.sparks,
            );
            shower.setAccent(stageLook.accent);
            unlook = stageLook.subscribe(() => {
              term.setCursorColour(stageLook.accent);
              shower?.setAccent(stageLook.accent);
            });
            if (args.lane === "fast") {
              labRuntime.fastTerm = vp;
            } else {
              labRuntime.zeroTerm = vp;
            }
            if (labRuntime.ready) {
              labRuntime.repaintCurrent();
            }
            if (args.lane === "zero") {
              Queue.offerUnsafe(queue, { _tag: "Resized", cols: vp.cols, rows: vp.rows });
            }
          });
          return () => {
            disposed = true;
            if (args.lane === "fast" && labRuntime.fastTerm === vp) {
              labRuntime.fastTerm = null;
            }
            if (args.lane === "zero" && labRuntime.zeroTerm === vp) {
              labRuntime.zeroTerm = null;
            }
            unlook?.();
            unwatchCut?.();
            shower?.dispose();
            vp?.dispose();
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
);

function streamSessionKey(m: WorkbenchModelType): string {
  return [m.scenario, m.tps, m.theme, m.depth, m.cols, m.rows].join("|");
}

function openLiveStream(m: WorkbenchModelType): Stream.Stream<WorkbenchMsgType> {
  return Stream.callback<WorkbenchMsgType>((queue) =>
    Effect.acquireRelease(
      Effect.sync(() => {
        let cancelled = false;
        const gen = labRuntime.beginGeneration();
        labRuntime.applyPalette(resolvePalette(m.theme));
        labRuntime.attachEndedCallback(() => {
          if (!cancelled && labRuntime.generation === gen) {
            Queue.offerUnsafe(queue, M.PlaybackEnded());
          }
        });

        void labRuntime
          .openSession(
            gen,
            {
              scenario: m.scenario,
              theme: m.theme,
              depth: m.depth,
              tps: m.tps,
              cols: m.cols,
              rows: m.rows,
            },
            {
              loop: m.loop,
              frameCap: m.frameCap,
              deadlineMode: m.deadlineMode,
              budgetUs: m.budgetUs,
              simLagUs: m.simLagUs,
            },
            m.tab === "stream",
          )
          .catch((error_: unknown) => {
            if (!cancelled && labRuntime.generation === gen) {
              const message = error_ instanceof Error ? error_.message : String(error_);
              labRuntime.setError(message);
            }
          });

        return () => {
          cancelled = true;
          if (labRuntime.generation === gen) {
            labRuntime.stopLoop();
          }
        };
      }),
      (cleanup) => Effect.sync(cleanup),
    ),
  );
}

export class StreamSessionHost extends Context.Service<
  StreamSessionHost,
  { readonly open: (model: WorkbenchModelType) => Stream.Stream<WorkbenchMsgType> }
>()("workbench/StreamSessionHost") {
  static readonly live = Layer.succeed(this, { open: openLiveStream });
  static readonly silent = Layer.succeed(this, { open: () => Stream.never });
}

export function liveStreamSubscription(m: WorkbenchModelType) {
  const key = streamSessionKey(m);

  return Subscription.make("live-stream", key, () =>
    Stream.unwrap(
      Effect.gen(function* () {
        const host = yield* StreamSessionHost;
        return host.open(m);
      }),
    ),
  );
}

function hasClosest(
  target: EventTarget,
): target is EventTarget & { readonly closest: (selector: string) => Element | null } {
  return "closest" in target && typeof target.closest === "function";
}

function isEditableOrTerminalTarget(target: EventTarget | null): boolean {
  if (typeof target !== "object" || target === null) {
    return false;
  }
  if (
    "tagName" in target &&
    (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT")
  ) {
    return true;
  }
  if (hasClosest(target)) {
    return Boolean(target.closest("#sandbox-host-shell, #playground-host-shell"));
  }
  return false;
}

function handleGlobalKey(dispatch: (msg: WorkbenchMsgType) => void, ev: KeyboardEvent): void {
  if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "k") {
    ev.preventDefault();
    dispatch(M.OpenPalette());
    return;
  }
  if (isEditableOrTerminalTarget(ev.target)) {
    return;
  }
  if (ev.key === " ") {
    ev.preventDefault();
    dispatch(M.TogglePause());
  } else if (ev.key === "ArrowLeft") {
    ev.preventDefault();
    dispatch(M.StepMs({ deltaMs: -150 }));
  } else if (ev.key === "ArrowRight") {
    ev.preventDefault();
    dispatch(M.StepMs({ deltaMs: 150 }));
  } else if (ev.metaKey || ev.ctrlKey || ev.altKey) {
    return;
  } else if (ev.key.toLowerCase() === "r") {
    ev.preventDefault();
    dispatch(M.RestartStream());
  } else if (ev.key.toLowerCase() === "b") {
    dispatch(M.SetBackdrop({ backdrop: backdrop.index + (ev.shiftKey ? -1 : 1) }));
  } else if (ev.key.toLowerCase() === "o") {
    dispatch(M.ToggleOptions());
  }
}

function makeGlobalKeyListener(dispatch: (msg: WorkbenchMsgType) => void) {
  return (ev: KeyboardEvent): void => {
    handleGlobalKey(dispatch, ev);
  };
}

export function globalKeysSubscription() {
  return Subscription.make(
    "global-keys",
    Stream.callback<WorkbenchMsgType>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          const onKey = makeGlobalKeyListener((msg) => {
            Queue.offerUnsafe(queue, msg);
          });
          window.addEventListener("keydown", onKey);
          return () => {
            window.removeEventListener("keydown", onKey);
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
  );
}
