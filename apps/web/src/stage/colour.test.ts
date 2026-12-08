import { assert, describe, it } from "@effect/vitest";
import { Schema } from "effect";

import { contrast, hexRgb, lift, mix, rgbHex } from "@/stage/colour";

const Channel = Schema.Int.pipe(Schema.check(Schema.isBetween({ minimum: 0, maximum: 255 })));
const Colour = Schema.Tuple([Channel, Channel, Channel]);
const DarkChannel = Schema.Int.pipe(Schema.check(Schema.isBetween({ minimum: 0, maximum: 40 })));
const DarkGround = Schema.Tuple([DarkChannel, DarkChannel, DarkChannel]);
const LightChannel = Schema.Int.pipe(
  Schema.check(Schema.isBetween({ minimum: 200, maximum: 255 })),
);
const LightGround = Schema.Tuple([LightChannel, LightChannel, LightChannel]);

describe("colour", () => {
  it.prop("hexRgb reads back what rgbHex writes", [Colour], ([c]) => {
    assert.deepStrictEqual(hexRgb(rgbHex(c)), c);
  });

  it.prop("contrast is symmetric and lies between 1 and 21", [Colour, Colour], ([a, b]) => {
    const ratio = contrast(a, b);
    assert.strictEqual(ratio, contrast(b, a));
    assert.isAtLeast(ratio, 1);
    assert.isAtMost(ratio, 21);
  });

  it.prop("mix starts at its first colour and ends at its second", [Colour, Colour], ([a, b]) => {
    assert.deepStrictEqual(mix(a, b, 0), a);
    assert.deepStrictEqual(rgbHex(mix(a, b, 1)), rgbHex(b));
  });

  it.prop(
    "lift never lowers the contrast on a dark ground",
    [Colour, DarkGround],
    ([c, ground]) => {
      assert.isAtLeast(contrast(lift(c, ground), ground), contrast(c, ground));
    },
  );

  it.prop("lift reaches 3:1 on a dark ground", [Colour, DarkGround], ([c, ground]) => {
    assert.isAtLeast(contrast(lift(c, ground), ground), 3);
  });

  it.prop(
    "lift never lowers the contrast on a light ground",
    [Colour, LightGround],
    ([c, ground]) => {
      assert.isAtLeast(contrast(lift(c, ground), ground), contrast(c, ground));
    },
  );

  it.prop("lift reaches 3:1 on a light ground", [Colour, LightGround], ([c, ground]) => {
    assert.isAtLeast(contrast(lift(c, ground), ground), 3);
  });

  it("lift keeps a colour that already reads", () => {
    assert.deepStrictEqual(lift([255, 255, 255], [0, 0, 0]), [255, 255, 255]);
  });
});
