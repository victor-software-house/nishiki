import { sound } from "@/sound/audio";
import { $, calm, h, icon } from "@/ui/dom";

export interface Choice {
  readonly value: string;
  readonly label: string;
  readonly hint?: string;
  readonly dots?: ReadonlyArray<string>;
}
export interface Group {
  readonly label?: string;
  readonly choices: ReadonlyArray<Choice>;
}
export interface MenuSpec {
  readonly label: string;
  readonly groups: (query: string) => ReadonlyArray<Group>;
  /** What is chosen, or one choice for each group. */
  readonly value: () => string | ReadonlyArray<string>;
  readonly pick: (value: string) => void;
  /** Placeholder of the search field; long lists have one. */
  readonly search?: string;
  /** Extra content over or under the list. */
  readonly head?: (close: () => void) => HTMLElement;
  readonly foot?: (close: () => void) => HTMLElement;
  readonly width?: number;
  /** Stays open after a choice, to compare. */
  readonly stay?: boolean;
  /** In the middle of the page, rather than beside its button. */
  readonly middle?: boolean;
}

let closeOpen: (() => void) | null = null;
export const closeMenus = () => closeOpen?.();

function isNode(target: EventTarget | null): target is Node {
  return target !== null && "nodeType" in target;
}
function isElement(target: EventTarget | null): target is Element {
  return target !== null && "closest" in target;
}
function closestRow(target: EventTarget | null): HTMLElement | undefined {
  return isElement(target) ? (target.closest<HTMLElement>(".row") ?? undefined) : undefined;
}

/**
 * A glass list on a button: a popover beside it, or a sheet over the dock on a phone.
 * One highlight glides to the row under the pointer or the arrow keys. A click anywhere in the row picks.
 */
export function menu(trigger: HTMLElement, spec: MenuSpec): { readonly toggle: () => void } {
  trigger.setAttribute("aria-haspopup", "listbox");
  trigger.setAttribute("aria-expanded", "false");
  let pop: HTMLElement | null = null;
  /** The press that opened the menu is still down: letting go over a row picks it. */
  let pressing = false;

  const close = (refocus = true) => {
    if (!pop) {
      return;
    }
    const leaving = pop;
    pop = null;
    closeOpen = null;
    trigger.setAttribute("aria-expanded", "false");
    removeEventListener("pointerdown", outside, true);
    removeEventListener("resize", dismiss);
    if (refocus) {
      trigger.focus({ preventScroll: true });
    }
    leaving.inert = true;
    leaving.dataset["leaving"] = "";
    void leaving
      .animate(
        [
          {},
          {
            opacity: 0,
            backdropFilter: "blur(0px)",
            transform: calm.matches ? "none" : "translateY(4px)",
          },
        ],
        { duration: 120, easing: "ease-in", fill: "forwards" },
      )
      .finished.finally(() => leaving.remove());
  };
  const dismiss = () => close(false);
  const outside = (event: Event) => {
    const target = isNode(event.target) ? event.target : null;
    if (!pop || pop.contains(target) || trigger.contains(target)) {
      return;
    }
    close(false);
  };

  const open = () => {
    closeOpen?.();
    const hand = document.documentElement.dataset["mode"] === "hand";
    const glow = h("i", { class: "glow", "aria-hidden": "true" });
    const list = h(
      "div",
      { class: "list", role: "listbox", "aria-label": spec.label, tabindex: "-1" },
      glow,
    );
    const input =
      spec.search !== undefined && spec.search !== ""
        ? h("input", {
            type: "text",
            placeholder: spec.search,
            "aria-label": spec.search,
            spellcheck: "false",
            autocomplete: "off",
            autocapitalize: "off",
            enterkeyhint: "go",
          })
        : null;
    pop = h(
      "div",
      { class: "glass menu", "data-layer": "", role: "dialog", "aria-label": spec.label },
      spec.head ? spec.head(() => close()) : null,
      input ? h("div", { class: "search" }, input) : null,
      list,
      spec.foot ? spec.foot(() => close()) : null,
    );
    if (spec.middle === true) {
      pop.dataset["middle"] = "";
    }
    if (spec.width !== undefined && spec.width !== 0) {
      pop.style.setProperty("--menu", `${spec.width}px`);
    }

    let rows: Array<HTMLElement> = [];
    let active = -1;
    const light = (index: number, scroll = false) => {
      const row = rows[index];
      rows[active]?.removeAttribute("data-active");
      if (row && active >= 0 && index !== active && pop?.isConnected === true) {
        sound.row(index);
      }
      active = row ? index : -1;
      if (!row) {
        delete glow.dataset["on"];
        return;
      }
      row.dataset["active"] = "";
      const fresh = !("on" in glow.dataset);
      if (fresh) {
        glow.style.transition = "none";
      }
      glow.style.transform = `translateY(${row.offsetTop}px)`;
      glow.style.height = `${row.offsetHeight}px`;
      if (fresh) {
        void glow.offsetWidth;
        glow.style.transition = "";
      }
      glow.dataset["on"] = "";
      (input ?? list).setAttribute("aria-activedescendant", row.id);
      if (scroll) {
        row.scrollIntoView({ block: "nearest" });
      }
    };
    const render = (query = "") => {
      const words = query.toLowerCase().split(/\s+/).filter(Boolean);
      const value = spec.value();
      const chosen = typeof value === "string" ? [value] : value;
      list.replaceChildren(glow);
      rows = [];
      for (const group of spec.groups(query)) {
        const matches = group.choices.filter((c) =>
          words.every((w) => `${c.label} ${c.value} ${c.hint ?? ""}`.toLowerCase().includes(w)),
        );
        if (!matches.length) {
          continue;
        }
        if (group.label !== undefined && group.label !== "") {
          list.append(h("div", { class: "group-label", role: "presentation" }, group.label));
        }
        for (const choice of matches) {
          const row = h(
            "div",
            {
              class: "row",
              role: "option",
              id: `row-${rows.length}`,
              "aria-selected": String(chosen.includes(choice.value)),
              "data-value": choice.value,
            },
            choice.dots
              ? h(
                  "span",
                  { class: "dots", "aria-hidden": "true" },
                  ...choice.dots.map((c) => h("i", { style: `background:${c}` })),
                )
              : null,
            h("span", { class: "name" }, choice.label),
            choice.hint !== undefined && choice.hint !== ""
              ? h("span", { class: "hint" }, choice.hint)
              : null,
            icon("check"),
          );
          rows.push(row);
          list.append(row);
        }
      }
      if (!rows.length) {
        list.append(h("p", { class: "none" }, "No match."));
      }
      const current = rows.findIndex((r) => r.getAttribute("aria-selected") === "true");
      light(query || current < 0 ? 0 : current);
      const row = rows[active];
      list.scrollTop =
        !query && row
          ? Math.max(0, row.offsetTop - list.clientHeight / 2 + row.offsetHeight / 2)
          : 0;
    };
    const choose = (row: HTMLElement | undefined) => {
      const picked = row?.dataset["value"];
      if (picked === undefined) {
        return;
      }
      spec.pick(picked);
      const now = spec.stay === true ? spec.value() : picked;
      for (const r of rows) {
        const rowValue = r.dataset["value"];
        r.setAttribute(
          "aria-selected",
          String(
            typeof now === "string"
              ? rowValue === now
              : rowValue !== undefined && now.includes(rowValue),
          ),
        );
      }
      if (spec.stay !== true) {
        close();
      }
    };

    list.addEventListener("pointermove", (event) => {
      if (event.pointerType === "touch") {
        return;
      }
      const row = closestRow(event.target);
      if (row && rows[active] !== row) {
        light(rows.indexOf(row));
      }
    });
    const more = () =>
      list.toggleAttribute("data-more", list.scrollTop + list.clientHeight < list.scrollHeight - 2);
    list.addEventListener("scroll", more, { passive: true });
    list.addEventListener("pointerup", (event) => {
      if (pressing) {
        choose(closestRow(event.target));
      }
    });
    list.addEventListener("click", (event) => choose(closestRow(event.target)));
    input?.addEventListener("input", () => {
      render(input.value);
      more();
    });
    pop.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        close();
        return;
      }
      if (event.key === "Tab") {
        close(false);
        return;
      }
      if (isElement(event.target) && event.target.closest("[data-own-keys]")) {
        return;
      }
      const step = { ArrowDown: 1, ArrowUp: -1, Home: -rows.length, End: rows.length }[event.key];
      if (step !== undefined) {
        event.preventDefault();
        light(Math.min(rows.length - 1, Math.max(0, active + step)), true);
      } else if (event.key === "Enter" || (event.key === " " && !input)) {
        event.preventDefault();
        choose(rows[active]);
      }
    });

    $("#layers").append(pop);
    const at = trigger.getBoundingClientRect();
    if (!hand && spec.middle !== true) {
      const width = pop.offsetWidth;
      const right = at.left + at.width / 2 > innerWidth * 0.55;
      pop.style.left = `${Math.max(16, right ? at.right - width + 2 : at.left - 4)}px`;
      const below = innerHeight - at.bottom > at.top;
      if (below) {
        pop.style.top = `${at.bottom + 8}px`;
      } else {
        pop.style.bottom = `${innerHeight - at.top + 8}px`;
      }
      pop.style.setProperty(
        "--room",
        `${Math.min(520, (below ? innerHeight - at.bottom : at.top) - 24)}px`,
      );
    }
    render();
    more();
    pop.animate(
      [
        {
          opacity: 0,
          backdropFilter: "blur(0px)",
          transform: calm.matches ? "none" : `translateY(${hand ? 18 : 6}px)`,
        },
        {},
      ],
      { duration: hand ? 240 : 160, easing: "cubic-bezier(0.2, 0.9, 0.3, 1)" },
    );
    trigger.setAttribute("aria-expanded", "true");
    // On a phone, focus the list instead of the search input so the keyboard stays closed.
    (hand || !input ? list : input).focus({ preventScroll: true });
    addEventListener("pointerdown", outside, true);
    if (!hand) {
      addEventListener("resize", dismiss);
    }
    closeOpen = dismiss;
  };

  const toggle = () => (pop ? close() : open());
  let handled = false;
  trigger.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || event.pointerType !== "mouse") {
      return;
    }
    // Focus would come back to the button after this event and take it from the search field.
    event.preventDefault();
    handled = pressing = true;
    addEventListener(
      "pointerup",
      () =>
        setTimeout(() => {
          pressing = false;
        }),
      { once: true },
    );
    toggle();
  });
  trigger.addEventListener("click", () => {
    if (handled) {
      handled = false;
    } else {
      toggle();
    }
  });
  trigger.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      event.stopPropagation();
      if (!pop) {
        open();
      }
    }
  });
  return { toggle };
}
