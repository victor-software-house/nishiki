import type { Highlighted, Nishiki, Token } from "@/engine/wasm";
import demoRs from "@/samples/demo.rs?raw";
import demoTs from "@/samples/demo.ts?raw";
import nestedMd from "@/samples/nested.md?raw";
import querySql from "@/samples/query.sql?raw";
import workerPy from "@/samples/worker.py?raw";
import { store } from "@/state";
import { $, count, h, icon, write } from "@/ui/dom";
import { menu } from "@/ui/menu";

const SAMPLES = [
  { id: "rust", label: "stream.rs", hint: "Rust", language: "rust", code: demoRs },
  {
    id: "typescript",
    label: "schema.ts",
    hint: "TypeScript",
    language: "typescript",
    code: demoTs,
  },
  { id: "python", label: "worker.py", hint: "Python", language: "python", code: workerPy },
  { id: "sql", label: "ranked.sql", hint: "SQL", language: "sql", code: querySql },
  {
    id: "markdown",
    label: "nested.md",
    hint: "Fences in fences",
    language: "markdown",
    code: nestedMd,
  },
] as const;

const hand = () => document.documentElement.dataset["mode"] === "hand";

const isHtmlElement = (node: Node | null): node is HTMLElement =>
  node !== null && node.nodeType === Node.ELEMENT_NODE && "dataset" in node;

const tokenAt = (x: number, y: number) =>
  document
    .elementsFromPoint(x, y)
    .find((el): el is HTMLElement => isHtmlElement(el) && "at" in el.dataset) ?? null;

/** An editor on one pane: the text field lies over the painted text, letter on letter. */
export function playgroundTab(
  engine: () => Promise<Nishiki>,
  struck: (x: number, y: number) => void,
): { readonly open: () => void } {
  const code = $("#code");
  const pre = $("pre", code);
  const field = $<HTMLTextAreaElement>("textarea", code);
  const spot = $(".spot", code);
  const card = $("#token");
  const wrap = $("#wrap");
  const languageButton = $("#pick-language");

  let sample: (typeof SAMPLES)[number] = SAMPLES[0];
  /** `auto` lets nishiki find it, from the file's name while the sample stands and from the text after that. */
  let language = "auto";
  let named = true;
  let found = "";
  let nishiki: Nishiki | null = null;
  let shown: Highlighted | null = null;
  let picked: HTMLElement | null = null;
  /** What the card describes when no token is under the pointer: the one at the caret. */
  let typing = false;

  const paint = () => {
    if (!nishiki) {
      return;
    }
    const text = field.value;
    const began = performance.now();
    shown = nishiki.highlight({
      code: text,
      language,
      theme: store.now.theme,
      ...(language === "auto" && named ? { filename: sample.label } : null),
    });
    const took = performance.now() - began;
    found = language !== "auto" || shown.detection ? shown.resolvedLanguage : "";
    label();
    const styles = new Map(shown.styles.map((s) => [s.id, s]));
    const lines = document.createDocumentFragment();
    shown.lines.forEach((line, n) => {
      const row = h("div", { class: "l" });
      const plain = line.text.replace(/\n$/, "");
      const look = (from: number) =>
        styles.get(line.runs.find((r) => from >= r.startUtf16 && from < r.endUtf16)?.styleId ?? -1);
      let at = 0;
      line.tokens.forEach((token, t) => {
        const to = Math.min(token.endUtf16, plain.length);
        if (token.startUtf16 > at) {
          row.append(plain.slice(at, token.startUtf16));
        }
        if (to <= token.startUtf16) {
          return;
        }
        const style = look(token.startUtf16);
        const span = h(
          "span",
          {
            style: `color:${token.fg}${style?.bold === true ? ";font-weight:650" : ""}${style?.italic === true ? ";font-style:italic" : ""}${style?.underline === true ? ";text-decoration:underline" : ""}`,
          },
          plain.slice(token.startUtf16, to),
        );
        span.dataset["at"] = `${n},${t}`;
        row.append(span);
        at = to;
      });
      if (at < plain.length) {
        row.append(plain.slice(at));
      }
      if (!plain) {
        row.append("\n");
      }
      lines.append(row);
    });
    pre.replaceChildren(lines);
    code.style.setProperty("--digits", String(String(shown.lines.length).length));
    write($("#facts"), `${count(shown.lines.length)} lines, ${count(shown.tokenCount)} tokens`);
    write($("#took"), `Highlighted in ${took < 0.1 ? "under 0.1" : took.toFixed(1)} ms`);
    picked = null;
    delete spot.dataset["on"];
  };

  /** The painted token at a place in the text. */
  const tokenOf = (offset: number): HTMLElement | null => {
    let left = offset;
    for (const row of pre.children) {
      const length = (row.textContent === "\n" ? "" : (row.textContent ?? "")).length;
      if (left <= length) {
        let at = 0;
        let last: HTMLElement | null = null;
        for (const node of row.childNodes) {
          const size = node.textContent?.length ?? 0;
          if (isHtmlElement(node) && at <= left) {
            last = node;
          }
          at += size;
          if (at > left) {
            break;
          }
        }
        return last;
      }
      left -= length + 1;
    }
    return null;
  };

  const place = (el: HTMLElement) => {
    const parent = spot.parentElement;
    if (!parent) {
      return;
    }
    const sheet = parent.getBoundingClientRect();
    const scale = sheet.width / parent.offsetWidth || 1;
    // The word itself, without the space a token may carry.
    const text = el.firstChild;
    const word = el.textContent ?? "";
    const range = document.createRange();
    if (!text) {
      return;
    }
    range.setStart(text, word.length - word.trimStart().length);
    range.setEnd(text, Math.max(range.startOffset, word.trimEnd().length));
    const [box] = word.trim() ? range.getClientRects() : el.getClientRects();
    if (!box) {
      return;
    }
    const fresh = !("on" in spot.dataset);
    if (fresh) {
      spot.style.transition = "opacity 80ms";
    }
    spot.style.transform = `translate(${(box.left - sheet.left) / scale}px, ${(box.top - sheet.top) / scale}px)`;
    spot.style.width = `${box.width / scale}px`;
    spot.style.height = `${box.height / scale}px`;
    if (fresh) {
      void spot.offsetWidth;
      spot.style.transition = "";
    }
    spot.dataset["on"] = "";
  };

  const describe = (el: HTMLElement | null) => {
    if (el === picked && el) {
      return;
    }
    picked = el;
    if (!el || !shown) {
      return;
    }
    place(el);
    const at = el.dataset["at"];
    if (at === undefined) {
      return;
    }
    const [n, t] = at.split(",").map(Number);
    if (n === undefined || t === undefined) {
      return;
    }
    const token: Token | undefined = shown.lines[n]?.tokens[t];
    if (!token) {
      return;
    }
    const text = el.textContent ?? "";
    card.replaceChildren(
      h("code", { class: "word", style: `color:${token.fg}` }, text.trim() || "space"),
      h(
        "dl",
        {},
        h(
          "div",
          { class: "rule" },
          h("dt", {}, "Theme rule"),
          h(
            "dd",
            {},
            h("i", { class: "chip", style: `background:${token.fg}`, "aria-hidden": "true" }),
            h("code", {}, token.fg.toLowerCase()),
            h("span", {}, token.fgSelector ?? "the theme's text colour"),
          ),
        ),
        h(
          "div",
          { class: "scopes" },
          h("dt", {}, "Scopes"),
          ...token.scopes.map((scope) => h("dd", {}, h("code", {}, scope))),
        ),
        h(
          "div",
          { class: "where" },
          h("dt", {}, "Place"),
          h("dd", {}, `line ${count(n + 1)}, column ${count(token.startUtf16 + 1)}`),
        ),
      ),
    );
    card.dataset["on"] = "";
  };
  const hint = () => {
    delete card.dataset["on"];
    card.replaceChildren(
      h("p", { class: "hint" }, "Point at any word to see why it has its colour."),
    );
  };

  // Pointing describes the word under the pointer; a tap or the caret describes the word it lands on.
  let sought = 0;
  code.addEventListener("pointermove", (event) => {
    if (event.pointerType === "touch" || event.buttons) {
      return;
    }
    cancelAnimationFrame(sought);
    sought = requestAnimationFrame(() => {
      const el = tokenAt(event.clientX, event.clientY);
      if (el) {
        describe(el);
      }
    });
  });
  code.addEventListener("pointerleave", () => {
    if (document.activeElement === field) {
      describe(tokenOf(field.selectionStart));
    }
  });
  code.addEventListener("click", (event) => {
    const el = tokenAt(event.clientX, event.clientY);
    if (el) {
      describe(el);
    }
  });
  document.addEventListener("selectionchange", () => {
    if (document.activeElement === field && field.selectionStart === field.selectionEnd && typing) {
      describe(tokenOf(field.selectionStart));
    }
  });
  /** The sample's file name counts only while most of the sample still stands. */
  const stillSample = (text: string) => {
    const was = sample.code;
    let head = 0;
    while (head < was.length && was[head] === text[head]) {
      head++;
    }
    let tail = 0;
    while (
      tail < was.length - head &&
      tail < text.length - head &&
      was.trimEnd().at(-1 - tail) === text.trimEnd().at(-1 - tail)
    ) {
      tail++;
    }
    return head + tail > was.length * 0.5;
  };
  field.addEventListener("input", () => {
    typing = true;
    named &&= stillSample(field.value);
    paint();
    save();
    describe(tokenOf(Math.max(0, field.selectionStart - 1)));
    const ink = spot.getBoundingClientRect();
    if (picked && ink.width) {
      struck(ink.right, ink.top + ink.height * 0.6);
    }
  });
  field.addEventListener("keydown", (event) => {
    typing = true;
    if (event.key === "Escape") {
      field.blur();
      return;
    }
    if (event.key === "Tab" && !event.shiftKey) {
      event.preventDefault();
      const indent = found === "typescript" ? "  " : "    ";
      field.setRangeText(indent, field.selectionStart, field.selectionEnd, "end");
      field.dispatchEvent(new Event("input", { bubbles: true }));
    }
  });
  field.addEventListener("pointerdown", () => {
    typing = false;
  });

  /** On a phone a tap reads a word. The keyboard opens only when asked for. */
  const edit = h(
    "button",
    {
      type: "button",
      class: "icon",
      id: "edit",
      "aria-pressed": "false",
      "aria-label": "Edit with the keyboard",
    },
    icon("pen"),
  );
  $(".foot [data-for=playground]").append(edit);
  const setKeyboard = (on: boolean) => {
    edit.setAttribute("aria-pressed", String(on));
    field.inputMode = on ? "text" : "none";
    if (on) {
      field.blur();
      field.focus();
    }
  };
  edit.addEventListener("click", () => setKeyboard(edit.getAttribute("aria-pressed") !== "true"));
  field.addEventListener("blur", () => {
    if (hand() && edit.getAttribute("aria-pressed") === "true" && document.activeElement !== edit) {
      setTimeout(() => {
        if (document.activeElement !== field) {
          edit.setAttribute("aria-pressed", "false");
          field.inputMode = "none";
        }
      }, 200);
    }
  });
  const readOnTouch = () => {
    field.inputMode = matchMedia("(pointer: coarse)").matches ? "none" : "text";
  };
  readOnTouch();

  const setWrap = (on: boolean) => {
    wrap.setAttribute("aria-pressed", String(on));
    code.toggleAttribute("data-wrap", on);
    if (picked) {
      place(picked);
    }
  };
  let chosen = false;
  wrap.addEventListener("click", () => {
    chosen = true;
    setWrap(wrap.getAttribute("aria-pressed") !== "true");
  });
  // A phone is too narrow to wrap code well, so there it keeps its shape and pans.
  const fitWrap = () => {
    if (!chosen) {
      setWrap(!hand());
    }
  };
  addEventListener("arranged", fitWrap);
  fitWrap();

  const DRAFT = "nishiki-draft";
  /** What was written stays for the next visit, until a sample replaces it. */
  const save = () =>
    localStorage.setItem(
      DRAFT,
      JSON.stringify({ sample: sample.id, language, named, text: field.value }),
    );
  const restore = (): boolean => {
    try {
      const draft: unknown = JSON.parse(localStorage.getItem(DRAFT) ?? "null");
      if (
        typeof draft !== "object" ||
        draft === null ||
        !("text" in draft) ||
        typeof draft.text !== "string"
      ) {
        return false;
      }
      const draftSample = "sample" in draft ? draft.sample : undefined;
      const draftLanguage = "language" in draft ? draft.language : undefined;
      const draftNamed = "named" in draft ? draft.named : undefined;
      sample = SAMPLES.find((s) => s.id === draftSample) ?? sample;
      show(draft.text, String(draftLanguage), Boolean(draftNamed));
      return true;
    } catch {
      return false;
    }
  };
  const load = (next: (typeof SAMPLES)[number]) => {
    sample = next;
    localStorage.removeItem(DRAFT);
    show(next.code.replace(/\n$/, ""), "auto", true);
  };
  const show = (text: string, as: string, whole: boolean) => {
    language = as;
    named = whole;
    field.value = text;
    code.scrollTo(0, 0);
    label();
    paint();
    hint();
    // The first look already shows an answer: the first name worth asking about.
    const first = [...pre.querySelectorAll<HTMLElement>("[data-at]")].find((el) =>
      /^\w{4,}$/.test(el.textContent ?? ""),
    );
    if (first) {
      describe(first);
    }
  };
  const label = () => {
    write($(".label", $("#pick-sample")), sample.label);
    write(
      $(".label", languageButton),
      language === "auto" ? (found ? `Auto · ${found}` : "Auto") : language,
    );
  };

  menu($("#pick-sample"), {
    label: "Sample",
    value: () => sample.id,
    pick: (id) => {
      const foundSample = SAMPLES.find((s) => s.id === id);
      if (foundSample) {
        load(foundSample);
      }
    },
    groups: () => [
      {
        choices: SAMPLES.map(({ id, label: name, hint: note }) => ({
          value: id,
          label: name,
          hint: note,
        })),
      },
    ],
    width: 300,
  });
  menu(languageButton, {
    label: "Language",
    search: "Find a language",
    value: () => language,
    pick: (id) => {
      language = id;
      label();
      paint();
      hint();
      save();
    },
    groups: () => [
      { choices: [{ value: "auto", label: "Auto", hint: "Finds it for you" }] },
      { choices: (store.catalog?.languages ?? []).map(({ id }) => ({ value: id, label: id })) },
    ],
    width: 260,
  });

  new ResizeObserver(() => {
    if (picked) {
      place(picked);
    }
  }).observe(pre);
  let theme = "";
  const open = () => {
    void engine().then((ready) => {
      if (!nishiki) {
        nishiki = ready;
        theme = store.now.theme;
        if (!restore()) {
          load(sample);
        }
        paint();
        return;
      }
      if (theme !== store.now.theme) {
        theme = store.now.theme;
        const at = picked?.dataset["at"];
        paint();
        describe(
          at !== undefined && at !== ""
            ? pre.querySelector<HTMLElement>(`[data-at="${at}"]`)
            : null,
        );
      }
    });
  };
  store.on((now, before) => {
    if (nishiki && now.theme !== before.theme) {
      open();
    }
  });
  return { open };
}
