import { Component, Mount } from "@effect/ui";
import { Effect } from "effect";

const INSTALL = "cargo add nishiki";
const LABEL_MS = 1400;

/** Mounts the Copy button of the install line, which copies `cargo add nishiki`. */
export const MountCopyInstall = Mount.make("MountCopyInstall", { args: {} }, (host: HTMLElement) =>
  Effect.acquireRelease(
    Effect.sync(() => {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const onClick = () => {
        clearTimeout(timer);
        navigator.clipboard.writeText(INSTALL).then(
          () => {
            host.textContent = "Copied";
          },
          () => {
            host.textContent = "Select it";
          },
        );
        timer = setTimeout(() => {
          host.textContent = "Copy";
        }, LABEL_MS);
      };
      host.addEventListener("click", onClick);
      return () => {
        clearTimeout(timer);
        host.removeEventListener("click", onClick);
      };
    }),
    (cleanup) => Effect.sync(cleanup),
  ).pipe(Effect.andThen(Effect.never), Effect.as(Component.noop)),
);
