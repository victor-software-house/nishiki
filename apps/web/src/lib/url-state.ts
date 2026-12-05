import type { TabKind } from "@/app/model";

export interface UrlParamsState {
  readonly tab: TabKind | null;
  readonly scenario: string;
  readonly theme: string;
  readonly depth: "truecolor" | "256" | "16";
  readonly cadence: "llm" | "steady" | "firehose";
  readonly durationS: number;
  readonly loop: boolean;
  readonly layout: "split" | "zero" | "fast";
  readonly uiMode: "dark" | "light";
}

const DEFAULTS: UrlParamsState = {
  tab: null,
  scenario: "agent-uv-docker",
  theme: "github-dark-default",
  depth: "truecolor",
  cadence: "llm",
  durationS: 12,
  loop: true,
  layout: "split",
  uiMode: "dark",
};

function parseTab(raw: string | null): TabKind | null {
  if (raw === "playground" || raw === "stream" || raw === "sandbox") {
    return raw;
  }
  return null;
}

export function readUrlState(): UrlParamsState {
  const qs = new URLSearchParams(window.location.search);
  const tab = parseTab(qs.get("tab"));
  const depthRaw = qs.get("depth");
  const depth = depthRaw === "256" || depthRaw === "16" ? depthRaw : "truecolor";
  const cadenceRaw = qs.get("cadence");
  const cadence = cadenceRaw === "steady" || cadenceRaw === "firehose" ? cadenceRaw : "llm";
  const layoutRaw = qs.get("layout");
  const layout = layoutRaw === "zero" || layoutRaw === "fast" ? layoutRaw : "split";
  const durRaw = qs.get("duration");
  const durNum = durRaw !== null && durRaw !== "" ? Number(durRaw) : DEFAULTS.durationS;
  const durationS =
    Number.isFinite(durNum) && durNum >= 2 && durNum <= 300 ? durNum : DEFAULTS.durationS;
  const loop = qs.get("loop") !== "0";
  const uiMode = qs.get("ui") === "light" ? "light" : "dark";

  return {
    tab,
    scenario: qs.get("scenario") || DEFAULTS.scenario,
    theme: qs.get("theme") || DEFAULTS.theme,
    depth,
    cadence,
    durationS,
    loop,
    layout,
    uiMode,
  };
}

export function writeUrlState(state: UrlParamsState): void {
  const qs = new URLSearchParams();
  if (state.tab !== null && state.tab !== "stream") {
    qs.set("tab", state.tab);
  }
  if (state.scenario !== DEFAULTS.scenario) {
    qs.set("scenario", state.scenario);
  }
  if (state.theme !== DEFAULTS.theme) {
    qs.set("theme", state.theme);
  }
  if (state.depth !== DEFAULTS.depth) {
    qs.set("depth", state.depth);
  }
  if (state.cadence !== DEFAULTS.cadence) {
    qs.set("cadence", state.cadence);
  }
  if (state.durationS !== DEFAULTS.durationS) {
    qs.set("duration", String(state.durationS));
  }
  if (state.loop !== DEFAULTS.loop) {
    qs.set("loop", state.loop ? "1" : "0");
  }
  if (state.layout !== DEFAULTS.layout) {
    qs.set("layout", state.layout);
  }
  if (state.uiMode !== DEFAULTS.uiMode) {
    qs.set("ui", state.uiMode);
  }

  const query = qs.toString();
  const next = `${window.location.pathname}${query ? `?${query}` : ""}`;
  window.history.replaceState(null, "", next);
}
