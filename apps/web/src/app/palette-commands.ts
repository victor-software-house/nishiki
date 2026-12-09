import type { WorkbenchModelType, WorkbenchMsgType } from "@/app/model";
import { WorkbenchMsg } from "@/app/model";
import { DEPTH_OPTIONS, scenarioLabel, TPS_PRESETS } from "@/app/options";
import type { CommandItem } from "@/components/command-palette";
import { stageLook } from "@/stage/look";
import type { FlickerEntry } from "@/stream/store";

const M = WorkbenchMsg;

export function buildCommands(
  m: WorkbenchModelType,
  flickers: ReadonlyArray<FlickerEntry>,
): Array<CommandItem<WorkbenchMsgType>> {
  const items: Array<CommandItem<WorkbenchMsgType>> = [
    {
      id: "act-pause",
      group: "Playback",
      label: m.paused ? "Play stream" : "Pause stream",
      shortcut: "Space",
      msg: M.TogglePause(),
    },
    {
      id: "act-restart",
      group: "Playback",
      label: "Restart current stream",
      shortcut: "R",
      msg: M.RestartStream(),
    },
    {
      id: "act-tune",
      group: "Playback",
      label: "Open stream tuning and pacing controls",
      msg: M.ToggleTune(),
    },
    {
      id: "act-fps",
      group: "Frame Pacing",
      label:
        m.frameCap === "raf"
          ? "Uncap frame rate (as fast as machine allows)"
          : "Limit frame rate to display refresh (rAF)",
      msg: M.SetFrameCap({ frameCap: m.frameCap === "raf" ? "uncapped" : "raf" }),
    },
    {
      id: "act-deadline",
      group: "Highlight Mode",
      label:
        m.deadlineMode === "wait"
          ? "Switch highlight mode to Best-effort (raw delta first)"
          : "Switch highlight mode to Hold until highlighted",
      msg: M.SetDeadlineMode({
        deadlineMode: m.deadlineMode === "wait" ? "raw-delta" : "wait",
      }),
    },
    {
      id: "act-export",
      group: "Playback",
      label: "Export asciinema .cast recording",
      hint: `${m.scenario}.cast`,
      msg: M.ExportCast(),
    },
    {
      id: "act-options",
      group: "Interface",
      label: m.optionsOpen ? "Hide the options" : "Show the options",
      shortcut: "O",
      msg: M.ToggleOptions(),
    },
    {
      id: "act-backdrop",
      group: "Interface",
      label: "Next photograph",
      shortcut: "B",
      msg: M.SetBackdrop({ backdrop: m.backdrop + 1 }),
    },
    {
      id: "act-sparks",
      group: "Interface",
      label: m.sparks === "fire" ? "Turn the sparks off" : "Turn the sparks on",
      msg: M.SetSparks({ sparks: m.sparks === "fire" ? "off" : "fire" }),
    },
    {
      id: "act-tab-stream",
      group: "Views",
      label: "Stream",
      msg: M.SetTab({ tab: "stream" }),
    },
    {
      id: "act-tab-playground",
      group: "Views",
      label: "Playground & Scope Inspector",
      msg: M.SetTab({ tab: "playground" }),
    },
    {
      id: "act-tab-sandbox",
      group: "Views",
      label: "Linux 7.x Sandbox",
      msg: M.SetTab({ tab: "sandbox" }),
    },
  ];

  for (const s of m.scenarios) {
    items.push({
      id: `sc-${s.id}`,
      group: s.group === "corpus" ? "Corpus Scenarios" : "Micro Probes",
      label: scenarioLabel(s),
      hint: s.id,
      msg: M.SetScenario({ scenario: s.id }),
    });
  }

  const darkFirst = [...m.themes].sort(
    (a, b) => Number(stageLook.isLightTheme(a)) - Number(stageLook.isLightTheme(b)),
  );
  for (const t of darkFirst) {
    items.push({
      id: `th-${t}`,
      group: stageLook.isLightTheme(t) ? "Light Themes" : "Dark Themes",
      label: t,
      msg: M.SetTheme({ theme: t }),
    });
  }

  for (const p of TPS_PRESETS) {
    items.push({
      id: `tps-${p.value}`,
      group: "Stream Speed (tok/s)",
      label: p.label,
      msg: M.SetTps({ tps: p.value }),
    });
  }

  for (const d of DEPTH_OPTIONS) {
    items.push({
      id: `dp-${d.value}`,
      group: "Color Depth",
      label: d.label,
      msg: M.SetDepth({ depth: d.value }),
    });
  }

  for (const fl of flickers.slice(0, 12)) {
    items.push({
      id: `fl-cmd-${fl.side}-${fl.chunk}-${fl.line}`,
      group: "Jump to Flicker Event",
      label: `L${fl.line} · "${fl.text}" (${fl.cells} cells, ${fl.side})`,
      hint: `chunk ${fl.chunk}`,
      msg: M.SeekMs({ targetMs: fl.targetMs }),
    });
  }

  return items;
}
