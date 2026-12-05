import type { DeadlineMode, FrameCap, TabKind } from "@/app/model";

export interface UrlParamsState {
  readonly tab: TabKind | null;
  readonly scenario: string;
  readonly theme: string;
  readonly depth: "truecolor" | "256" | "16";
  readonly cadence: "steady" | "llm" | "firehose";
  readonly durationS: number;
  readonly loop: boolean;
  readonly layout: "split" | "zero" | "fast";
  readonly frameCap: FrameCap;
  readonly deadlineMode: DeadlineMode;
  readonly budgetUs: number;
  readonly simLagUs: number;
  readonly uiMode: "dark" | "light";
}

const DEFAULTS: UrlParamsState = {
  tab: null,
  scenario: "agent-uv-docker",
  theme: "github-dark-default",
  depth: "truecolor",
  cadence: "steady",
  durationS: 12,
  loop: true,
  layout: "split",
  frameCap: "raf",
  deadlineMode: "raw-delta",
  budgetUs: 0,
  simLagUs: 0,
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
  const cadence = cadenceRaw === "llm" || cadenceRaw === "firehose" ? cadenceRaw : "steady";
  const layoutRaw = qs.get("layout");
  const layout = layoutRaw === "zero" || layoutRaw === "fast" ? layoutRaw : "split";
  const durRaw = qs.get("duration");
  const durNum = durRaw !== null && durRaw !== "" ? Number(durRaw) : DEFAULTS.durationS;
  const durationS =
    Number.isFinite(durNum) && durNum >= 2 && durNum <= 300 ? durNum : DEFAULTS.durationS;
  const loop = qs.get("loop") !== "0";
  const frameCap: FrameCap = qs.get("fps") === "uncapped" ? "uncapped" : "raf";
  const deadlineMode: DeadlineMode = qs.get("deadline") === "wait" ? "wait" : "raw-delta";
  const budgetRaw = qs.get("budget");
  const budgetNum = budgetRaw !== null && budgetRaw !== "" ? Number(budgetRaw) : DEFAULTS.budgetUs;
  const budgetUs = Number.isFinite(budgetNum) && budgetNum >= 0 ? budgetNum : DEFAULTS.budgetUs;
  const lagRaw = qs.get("lag");
  const lagNum = lagRaw !== null && lagRaw !== "" ? Number(lagRaw) : DEFAULTS.simLagUs;
  const simLagUs = Number.isFinite(lagNum) && lagNum >= 0 ? lagNum : DEFAULTS.simLagUs;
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
    frameCap,
    deadlineMode,
    budgetUs,
    simLagUs,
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
  if (state.frameCap !== DEFAULTS.frameCap) {
    qs.set("fps", state.frameCap);
  }
  if (state.deadlineMode !== DEFAULTS.deadlineMode) {
    qs.set("deadline", state.deadlineMode);
  }
  if (state.budgetUs !== DEFAULTS.budgetUs) {
    qs.set("budget", String(state.budgetUs));
  }
  if (state.simLagUs !== DEFAULTS.simLagUs) {
    qs.set("lag", String(state.simLagUs));
  }
  if (state.uiMode !== DEFAULTS.uiMode) {
    qs.set("ui", state.uiMode);
  }

  const query = qs.toString();
  const next = `${window.location.pathname}${query ? `?${query}` : ""}`;
  window.history.replaceState(null, "", next);
}
