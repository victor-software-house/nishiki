import { afterEach, assert, describe, it } from "@effect/vitest";
import { Schema } from "effect";

import { TPS_MAX, TPS_MIN } from "@/lib/tps";
import { readUrlState, writeUrlState } from "@/lib/url-state";
import type { UrlParamsState } from "@/lib/url-state";

const Whole = (maximum: number) =>
  Schema.Int.pipe(Schema.check(Schema.isBetween({ minimum: 0, maximum })));

const State = Schema.Struct({
  tab: Schema.NullOr(Schema.Literals(["playground", "sandbox"])),
  scenario: Schema.Literals(["agent-uv-docker", "recolor-stress", "rust-deep", "polyglot-md"]),
  theme: Schema.Literals([
    "github-dark-default",
    "catppuccin-mocha",
    "a theme with spaces & marks",
  ]),
  depth: Schema.Literals(["truecolor", "256", "16"]),
  tps: Schema.Int.pipe(Schema.check(Schema.isBetween({ minimum: TPS_MIN, maximum: TPS_MAX }))),
  loop: Schema.Boolean,
  layout: Schema.Literals(["split", "zero", "fast"]),
  frameCap: Schema.Literals(["raf", "uncapped"]),
  deadlineMode: Schema.Literals(["wait", "raw-delta"]),
  budgetUs: Whole(100_000),
  simLagUs: Whole(100_000),
  backdrop: Whole(16),
  sparks: Schema.Literals(["fire", "off"]),
});

/** Loads a page address with `search` as its query. */
function visit(search: string): void {
  window.history.replaceState(null, "", `/${search}`);
}

describe("url-state", () => {
  afterEach(() => {
    visit("");
  });

  it.prop("reads back every state it writes", [State], ([state]) => {
    const written: UrlParamsState = state;
    writeUrlState(written);
    assert.deepStrictEqual(readUrlState(), written);
  });

  it("writes nothing for the defaults", () => {
    visit("?tps=400");
    writeUrlState({ ...readUrlState(), tps: 150 });
    assert.strictEqual(window.location.search, "");
  });

  it("falls back to the defaults for values it cannot read", () => {
    visit("?tab=nope&depth=8&tps=5&bg=-1&budget=x&lag=-3&layout=wide&scenario=");
    const state = readUrlState();
    assert.isNull(state.tab);
    assert.strictEqual(state.depth, "truecolor");
    assert.strictEqual(state.tps, 150);
    assert.strictEqual(state.backdrop, 0);
    assert.strictEqual(state.budgetUs, 0);
    assert.strictEqual(state.simLagUs, 0);
    assert.strictEqual(state.layout, "zero");
    assert.strictEqual(state.scenario, "agent-uv-docker");
  });
});
