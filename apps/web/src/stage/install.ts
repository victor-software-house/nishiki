import { Component, Mount } from "@effect/ui";
import { Effect } from "effect";

const INSTALL = "cargo add nishiki";
const LABEL_MS = 1400;
const LABEL = "Copy the install command";

/**
 * Mounts the copy button of the install line, which copies `cargo add nishiki`.
 *
 * The button shows a check while `data-copied` is set, then its copy icon again.
 */
export const MountCopyInstall = Mount.make("MountCopyInstall", { args: {} }, (host: HTMLElement) =>
  Effect.acquireRelease(
    Effect.sync(() => {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const show = (copied: boolean, label: string) => {
        host.toggleAttribute("data-copied", copied);
        host.setAttribute("aria-label", label);
        host.title = copied ? "Copied" : label === LABEL ? "Copy" : label;
      };
      const onClick = () => {
        clearTimeout(timer);
        navigator.clipboard.writeText(INSTALL).then(
          () => show(true, "Copied"),
          () => show(false, "Select the command to copy it"),
        );
        timer = setTimeout(() => show(false, LABEL), LABEL_MS);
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
