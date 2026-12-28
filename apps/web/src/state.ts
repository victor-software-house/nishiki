import type { Catalog, ThemeEntry } from "@/engine/protocol";

export type Tab = "stream" | "playground" | "sandbox";
export type SceneName = "coast" | "ridge" | "dunes" | "summit";

export const isTab = (value: string | undefined): value is Tab =>
  value === "stream" || value === "playground" || value === "sandbox";

export const isSceneName = (value: string | undefined): value is SceneName =>
  value === "coast" || value === "ridge" || value === "dunes" || value === "summit";

export interface State {
  readonly tab: Tab;
  readonly scenario: string;
  readonly theme: string;
  readonly scene: SceneName;
  readonly tps: number;
  readonly sparks: boolean;
}

const KEY = "nishiki";
const asked = new URLSearchParams(location.search);
const kept = ((): Partial<Record<string, string>> => {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
      return {};
    }
    const result: Record<string, string> = {};
    for (const [key, value] of Object.entries(parsed)) {
      if (typeof value === "string") {
        result[key] = value;
      }
    }
    return result;
  } catch {
    return {};
  }
})();
/** The address wins over what this browser kept. */
const ask = (name: string) => asked.get(name) ?? kept[name] ?? null;
const DEFAULTS = {
  file: "all",
  theme: "github-dark-default",
  scene: "coast",
  tps: "150",
  sparks: "on",
} as const;

/** One owner for everything the visitor can choose. */
class Store {
  now: State = {
    tab: (["playground", "sandbox"] as const).find((t) => location.hash === `#${t}`) ?? "stream",
    scenario: ask("file") ?? "all",
    theme: ask("theme") ?? "github-dark-default",
    scene: (["ridge", "dunes", "summit"] as const).find((s) => s === ask("scene")) ?? "coast",
    tps: Math.min(100_000, Math.max(1, Number(ask("tps")) || 150)),
    sparks: ask("sparks") !== "off",
  };
  catalog: Catalog | null = null;
  private readonly listeners = new Set<(now: State, before: State) => void>();

  set(change: Partial<State>): void {
    const before = this.now;
    this.now = { ...before, ...change };
    for (const fn of this.listeners) {
      fn(this.now, before);
    }
    this.keep();
  }
  /** Keeps what differs from the defaults, here and in the address, so a copied link shows the same page. */
  private keep(): void {
    const { tab, scenario, theme, scene, tps, sparks } = this.now;
    const all: ReadonlyArray<readonly [keyof typeof DEFAULTS, string]> = [
      ["file", scenario],
      ["theme", theme],
      ["scene", scene],
      ["tps", String(tps)],
      ["sparks", sparks ? "on" : "off"],
    ];
    const own = Object.fromEntries(all.filter(([name, value]) => value !== DEFAULTS[name]));
    localStorage.setItem(KEY, JSON.stringify(own));
    const query = new URLSearchParams(own).toString();
    history.replaceState(
      null,
      "",
      `${location.pathname}${query ? `?${query}` : ""}${tab === "stream" ? "" : `#${tab}`}`,
    );
  }
  on(fn: (now: State, before: State) => void): void {
    this.listeners.add(fn);
  }
  get theme(): ThemeEntry | undefined {
    return this.catalog?.themes.find((t) => t.name === this.now.theme);
  }
}
export const store = new Store();
