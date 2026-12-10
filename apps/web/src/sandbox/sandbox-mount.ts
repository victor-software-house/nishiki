import { Mount } from "@effect/ui";
import { Effect, Queue, Schema, Stream } from "effect";
import type { SandboxHandle } from "@/sandbox/unkernel-host";

export interface SandboxStatusEvent {
  readonly status: string;
  readonly ready: boolean;
}

let activeSandbox: SandboxHandle | null = null;

export function sendSandboxCommand(cmd: string): void {
  activeSandbox?.writeCommand(cmd);
}

export const MountLinuxSandbox = Mount.makeStream(
  "MountLinuxSandbox",
  { args: { bootId: Schema.Number, theme: Schema.String } },
  (host: HTMLElement, initialArgs, changes) =>
    Stream.callback<SandboxStatusEvent>(
      Effect.fnUntraced(function* (queue) {
        let disposed = false;
        let currentTheme = initialArgs.theme;
        let localHandle: SandboxHandle | null = null;

        yield* Effect.acquireRelease(
          Effect.sync(() => {
            void import("@/sandbox/unkernel-host")
              .then(({ bootLinuxSandbox }) =>
                bootLinuxSandbox(host, {
                  theme: currentTheme,
                  onStatus: (status, ready) => {
                    if (!disposed) {
                      Queue.offerUnsafe(queue, { status, ready });
                    }
                  },
                }),
              )
              .then((handle) => {
                if (disposed) {
                  handle.dispose();
                  return;
                }
                localHandle = handle;
                activeSandbox = handle;
                handle.setTheme(currentTheme);
              })
              .catch((error: unknown) => {
                if (!disposed) {
                  const msg = error instanceof Error ? error.message : String(error);
                  Queue.offerUnsafe(queue, { status: msg, ready: false });
                }
              });
          }),
          () =>
            Effect.sync(() => {
              disposed = true;
              if (activeSandbox === localHandle) {
                activeSandbox = null;
              }
              localHandle?.dispose();
              host.replaceChildren();
            }),
        );

        yield* Stream.runForEach(changes, (next) =>
          Effect.sync(() => {
            currentTheme = next.theme;
            localHandle?.setTheme(next.theme);
          }),
        ).pipe(Effect.forkScoped);
      }),
    ),
);
