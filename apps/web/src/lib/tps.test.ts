import { assert, describe, it } from "@effect/vitest";
import { Schema } from "effect";

import { clampTps, parseTps, TPS_MAX, TPS_MIN } from "@/lib/tps";

const Playable = Schema.Int.pipe(
  Schema.check(Schema.isBetween({ minimum: TPS_MIN, maximum: TPS_MAX })),
);

describe("tps", () => {
  it.prop("a clamped speed is a whole number in the playable range", [Schema.Finite], ([tps]) => {
    const clamped = clampTps(tps);
    assert.isTrue(Number.isInteger(clamped));
    assert.isAtLeast(clamped, TPS_MIN);
    assert.isAtMost(clamped, TPS_MAX);
  });

  it.prop("a playable speed parses back to itself, with spaces around it", [Playable], ([tps]) => {
    assert.strictEqual(parseTps(String(tps)), tps);
    assert.strictEqual(parseTps(` ${tps} `), tps);
  });

  it.prop("any parsed speed is playable", [Schema.String], ([raw]) => {
    const parsed = parseTps(raw);
    if (parsed !== null) {
      assert.strictEqual(clampTps(parsed), parsed);
    }
  });

  it("refuses text, empty input and speeds outside the range", () => {
    for (const raw of ["", "fast", "9", "50001", "Infinity", "NaN"]) {
      assert.isNull(parseTps(raw), raw);
    }
    assert.strictEqual(parseTps("149.6"), 150);
  });
});
