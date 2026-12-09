import type { InspectedToken } from "@/playground/playground-model";
import { SAMPLE_RESULT } from "@/playground/testdata/sample-result";

const [firstLine] = SAMPLE_RESULT.lines;
const [firstToken] = firstLine?.tokens ?? [];

if (firstToken === undefined) {
  throw new Error("SAMPLE_RESULT has no first token");
}

/** The `pub` token of `SAMPLE_RESULT`, as the inspector receives it. */
export const PUB_TOKEN: InspectedToken = {
  lineIdx: 0,
  text: "pub",
  token: firstToken,
  themeBg: SAMPLE_RESULT.themeBg,
  themeName: SAMPLE_RESULT.themeName,
  themeScheme: SAMPLE_RESULT.themeScheme,
};
