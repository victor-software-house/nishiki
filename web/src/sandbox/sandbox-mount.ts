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
  { args: { bootId: Schema.Number } },
  (host: HTMLElement) =>
    Stream.callback<SandboxStatusEvent>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          let disposed = false;
          let localHandle: SandboxHandle | null = null;

          void import("@/sandbox/unkernel-host")
            .then(({ bootLinuxSandbox }) =>
              bootLinuxSandbox(host, {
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
            })
            .catch((error: unknown) => {
              if (!disposed) {
                const msg = error instanceof Error ? error.message : String(error);
                Queue.offerUnsafe(queue, { status: msg, ready: false });
              }
            });

          return () => {
            disposed = true;
            if (activeSandbox === localHandle) {
              activeSandbox = null;
            }
            localHandle?.dispose();
            host.replaceChildren();
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
);
