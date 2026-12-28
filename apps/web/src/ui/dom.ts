export const $ = <E extends Element = HTMLElement>(
  selector: string,
  root: ParentNode = document,
): E => {
  const found = root.querySelector<E>(selector);
  if (!found) {
    throw new Error(`Missing ${selector}`);
  }
  return found;
};

type Child = Node | string | null | false;
type Props = Readonly<Record<string, string | number | boolean | null | undefined>>;

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Props = {},
  ...children: Array<Child>
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value !== null && value !== undefined && value !== false) {
      el.setAttribute(key, value === true ? "" : String(value));
    }
  }
  for (const child of children) {
    if (child !== null && child !== false) {
      el.append(child);
    }
  }
  return el;
}

export function icon(name: string): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("class", "ic");
  svg.setAttribute("aria-hidden", "true");
  const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
  use.setAttribute("href", `#i-${name}`);
  svg.append(use);
  return svg;
}

export const calm = matchMedia("(prefers-reduced-motion: reduce)");
export const count = (n: number) => n.toLocaleString("en-US");

/** Sets text only when it changed, so a frame loop never touches the DOM for nothing. */
export function write(el: Element, text: string): void {
  if (el.textContent !== text) {
    el.textContent = text;
  }
}
