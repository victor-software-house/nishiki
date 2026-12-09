import type { DeadlineMode, FrameCap, Glass, Sparks, TabKind } from "@/app/model";

export interface UrlParamsState {
  readonly tab: TabKind | null;
  readonly scenario: string;
  readonly theme: string;
  readonly depth: "truecolor" | "256" | "16";
  readonly tps: number;
  readonly loop: boolean;
  readonly layout: "split" | "zero" | "fast";
  readonly frameCap: FrameCap;
  readonly deadlineMode: DeadlineMode;
  readonly budgetUs: number;
  readonly simLagUs: number;
  readonly backdrop: number;
  readonly sparks: Sparks;
  readonly glass: Glass;
}

const DEFAULTS: UrlParamsState = {
  tab: null,
  scenario: "agent-uv-docker",
  theme: "github-dark-default",
  depth: "truecolor",
  tps: 150,
  loop: true,
  layout: "zero",
  frameCap: "raf",
  deadlineMode: "wait",
  budgetUs: 0,
  simLagUs: 0,
  backdrop: 0,
  sparks: "fire",
  glass: "liquid",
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
  const layoutRaw = qs.get("layout");
  const layout = layoutRaw === "split" || layoutRaw === "fast" ? layoutRaw : "zero";
  const tpsRaw = qs.get("tps");
  const tpsNum = tpsRaw !== null && tpsRaw !== "" ? Number(tpsRaw) : DEFAULTS.tps;
  const tps =
    Number.isFinite(tpsNum) && tpsNum >= 10 && tpsNum <= 50_000 ? Math.round(tpsNum) : DEFAULTS.tps;
  const loop = qs.get("loop") !== "0";
  const frameCap: FrameCap = qs.get("fps") === "uncapped" ? "uncapped" : "raf";
  const deadlineMode: DeadlineMode = qs.get("deadline") === "raw-delta" ? "raw-delta" : "wait";
  const budgetRaw = qs.get("budget");
  const budgetNum = budgetRaw !== null && budgetRaw !== "" ? Number(budgetRaw) : DEFAULTS.budgetUs;
  const budgetUs = Number.isFinite(budgetNum) && budgetNum >= 0 ? budgetNum : DEFAULTS.budgetUs;
  const lagRaw = qs.get("lag");
  const lagNum = lagRaw !== null && lagRaw !== "" ? Number(lagRaw) : DEFAULTS.simLagUs;
  const simLagUs = Number.isFinite(lagNum) && lagNum >= 0 ? lagNum : DEFAULTS.simLagUs;
  const backdropNum = Number(qs.get("bg") ?? DEFAULTS.backdrop);
  const backdrop =
    Number.isInteger(backdropNum) && backdropNum >= 0 ? backdropNum : DEFAULTS.backdrop;
  const sparks: Sparks = qs.get("sparks") === "off" ? "off" : "fire";
  const glassRaw = qs.get("glass");
  const glass: Glass = glassRaw === "frosted" || glassRaw === "clear" ? glassRaw : DEFAULTS.glass;

  return {
    tab,
    scenario: qs.get("scenario") || DEFAULTS.scenario,
    theme: qs.get("theme") || DEFAULTS.theme,
    depth,
    tps,
    loop,
    layout,
    frameCap,
    deadlineMode,
    budgetUs,
    simLagUs,
    backdrop,
    sparks,
    glass,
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
  if (state.tps !== DEFAULTS.tps) {
    qs.set("tps", String(state.tps));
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
  if (state.backdrop !== DEFAULTS.backdrop) {
    qs.set("bg", String(state.backdrop));
  }
  if (state.sparks !== DEFAULTS.sparks) {
    qs.set("sparks", state.sparks);
  }
  if (state.glass !== DEFAULTS.glass) {
    qs.set("glass", state.glass);
  }

  const query = qs.toString();
  const next = `${window.location.pathname}${query ? `?${query}` : ""}`;
  window.history.replaceState(null, "", next);
}
