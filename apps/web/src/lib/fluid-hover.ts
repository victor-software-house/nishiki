import { Component, Mount } from "@effect/ui";
import { Effect, Schema } from "effect";
import { animate } from "motion";
import { prefersReducedMotion, spring } from "@/lib/springs";

/**
 * Effect UI Mount that attaches one gliding Fluid Functionalism hover
 * highlight pill across all `[data-fluid-hover-item]` children of a container.
 */
export const FluidHoverMount = Mount.make(
  "FluidHoverMount",
  { args: { scope: Schema.String } },
  (container: HTMLElement) =>
    Effect.acquireRelease(
      Effect.sync(() => mountFluidHover(container)),
      (cleanup) => Effect.sync(cleanup),
    ).pipe(Effect.andThen(Effect.never), Effect.as(Component.noop)),
);

function isDomElement(value: EventTarget | null): value is Element {
  return typeof value === "object" && value !== null && "closest" in value;
}

function mountFluidHover(container: HTMLElement): () => void {
  const pill = document.createElement("div");
  pill.setAttribute("data-fluid-hover-pill", "");
  container.prepend(pill);

  let visible = false;
  let activeItem: HTMLElement | null = null;

  const moveTo = (item: HTMLElement) => {
    const cRect = container.getBoundingClientRect();
    const iRect = item.getBoundingClientRect();
    const x = iRect.left - cRect.left + container.scrollLeft;
    const y = iRect.top - cRect.top + container.scrollTop;
    const w = iRect.width;
    const h = iRect.height;

    const firstShow = !visible;
    visible = true;
    activeItem = item;

    if (firstShow || prefersReducedMotion()) {
      pill.style.transform = `translate3d(${x}px, ${y}px, 0)`;
      pill.style.width = `${w}px`;
      pill.style.height = `${h}px`;
      animate(pill, { opacity: 1 }, { duration: prefersReducedMotion() ? 0 : 0.08 });
      return;
    }

    animate(
      pill,
      {
        transform: `translate3d(${x}px, ${y}px, 0)`,
        width: `${w}px`,
        height: `${h}px`,
        opacity: 1,
      },
      { type: "spring", duration: spring.moderate.duration, bounce: 0 },
    );
  };

  const hide = () => {
    if (!visible) {
      return;
    }
    visible = false;
    activeItem = null;
    animate(
      pill,
      { opacity: 0 },
      { duration: prefersReducedMotion() ? 0 : spring.fast.exit.duration },
    );
  };

  const findItem = (target: EventTarget | null): HTMLElement | null => {
    if (!isDomElement(target)) {
      return null;
    }
    const found = target.closest<HTMLElement>("[data-fluid-hover-item]");
    return found && container.contains(found) ? found : null;
  };

  const onPointerOver = (ev: PointerEvent) => {
    const item = findItem(ev.target);
    if (item && item !== activeItem) {
      moveTo(item);
    }
  };

  const onPointerLeave = () => hide();

  container.addEventListener("pointerover", onPointerOver);
  container.addEventListener("pointerleave", onPointerLeave);

  return () => {
    container.removeEventListener("pointerover", onPointerOver);
    container.removeEventListener("pointerleave", onPointerLeave);
    pill.remove();
  };
}
