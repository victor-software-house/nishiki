import { assert, describe, it } from "@effect/vitest";
import { Schema } from "effect";
import { WorkbenchModel } from "@/app/model";
import type { WorkbenchModelType } from "@/app/model";
import { countActiveTuningOverrides, scenarioLabel, scenarioOptions } from "@/app/options";
import { buildCommands } from "@/app/palette-commands";

const baseModel: WorkbenchModelType = {
  title: "nishiki",
  scenarios: [
    { id: "agent-uv-docker", group: "corpus", label: "uv in Docker" },
    { id: "recolor-stress", group: "probe", label: "Recolor stress probe" },
  ],
  themes: ["github-dark-default", "catppuccin-mocha"],
  tab: "stream",
  scenario: "agent-uv-docker",
  theme: "github-dark-default",
  depth: "truecolor",
  tps: 150,
  loop: true,
  layout: "split",
  frameCap: "raf",
  deadlineMode: "wait",
  budgetUs: 0,
  simLagUs: 0,
  backdrop: 0,
  sparks: "fire",
  optionsOpen: false,
  paused: false,
  cols: 84,
  rows: 26,
  sandboxBooted: false,
  sandboxBootId: 1,
  sandboxStatus: "Ready",
  sandboxReady: false,
  openSelect: null,
  tuneOpen: false,
  paletteOpen: false,
  paletteQuery: "",
  flickerDrawerSide: null,
};

describe("workbench options and palette commands", () => {
  it.prop("countActiveTuningOverrides is always between 0 and 5", [WorkbenchModel], ([model]) => {
    const count = countActiveTuningOverrides(model);
    assert.isAtLeast(count, 0);
    assert.isAtMost(count, 5);
  });

  it("countActiveTuningOverrides is 0 for stock defaults and 5 when every tuning knob moves", () => {
    assert.strictEqual(countActiveTuningOverrides(baseModel), 0);
    assert.strictEqual(
      countActiveTuningOverrides({
        ...baseModel,
        frameCap: "uncapped",
        budgetUs: 400,
        simLagUs: 500,
        depth: "16",
        layout: "zero",
      }),
      5,
    );
  });

  it("scenarioOptions shows the short label of a known scenario and keeps any other", () => {
    assert.deepStrictEqual(
      scenarioOptions(baseModel).map((o) => o.label),
      ["uv in Docker · Polyglot MD", "Rust · Recolor Stress"],
    );
    assert.strictEqual(
      scenarioLabel({ id: "custom", label: "Custom scenario" }),
      "Custom scenario",
    );
  });

  it("buildCommands includes scenarios, themes, presets, and capped flicker events", () => {
    const flickers = Array.from({ length: 15 }, (_, i) => ({
      side: "fast" as const,
      chunk: i,
      line: i + 1,
      cells: 3,
      text: `tok-${i}`,
      preview: `tok-${i}`,
      targetMs: i * 100,
    }));
    const commands = buildCommands(baseModel, flickers);
    assert.strictEqual(
      commands.find((c) => c.id === "sc-agent-uv-docker")?.label,
      "uv in Docker · Polyglot MD",
    );
    assert.isTrue(commands.some((c) => c.id === "th-catppuccin-mocha"));
    const flickerCmds = commands.filter((c) => c.id.startsWith("fl-cmd-"));
    assert.strictEqual(flickerCmds.length, 12);
    assert.isTrue(Schema.is(WorkbenchModel)(baseModel));
  });
});
