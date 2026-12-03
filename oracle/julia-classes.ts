// Records Julia's Oniguruma-measured character classes into
// oracle/facts/julia-classes.json for Rust codegen to write
// crates/nishiki-langs/src/julia/classes.rs.
//
// Run with `bun run oracle/julia-classes.ts` and commit the result.
import { createOnigurumaEngine } from "@shikijs/engine-oniguruma@4.6.0";
import julia from "@shikijs/langs@4.6.0/julia";
import { bundledOniguruma, type JuliaClassFact, writeFacts } from "./facts.ts";

type Node = { match?: string; begin?: string; patterns?: Node[]; include?: string };
const grammar = (
  julia as unknown as { name: string; repository: Record<string, Node>; patterns: Node[] }[]
).find((lang) => lang.name === "julia")!;

const IDENT_START =
  "[_ⁱ-⁾₁-₎℘℮⅀-⅄∂∅∆∇∎-∑∞-∢∫-∳∿⊤⊥⊾-⋃◸-◿♯⟀⟁⟘⟙⦛-⦴⨀-⨆⨉-⨖⨛⨜゛゜𝛁𝛛𝛻𝜕𝜵𝝏𝝯𝞉𝞩𝟃𝟎-𝟡" +
  "[:alpha:]\\p{Lu}\\p{Ll}\\p{Lt}\\p{Lm}\\p{Lo}\\p{Nl}\\p{Sc}[^←-⇿\\P{So}]]";
const IDENT_REST =
  "[!_′-‷⁗ⁱ-⁾₁-₎℘℮⅀-⅄∂∅∆∇∎-∑∞-∢∫-∳∿⊤⊥⊾-⋃◸-◿♯⟀⟁⟘⟙⦛-⦴⨀-⨆⨉-⨖⨛⨜゛゜𝛁𝛛𝛻𝜕𝜵𝝏𝝯𝞉𝞩𝟃𝟎-𝟡" +
  "[:word:]\\p{Lu}\\p{Ll}\\p{Lt}\\p{Lm}\\p{Lo}\\p{Nl}\\p{Sc}" +
  "[^\\x01-¡\\P{Mn}][^\\x01-¡\\P{Mc}][^\\x01-¡\\D][^\\x01-¡\\P{Pc}]" +
  "[^\\x01-¡\\P{Sk}][^\\x01-¡\\P{Me}][^\\x01-¡\\P{No}][^←-⇿\\P{So}]]";
const INTERP_START = IDENT_START.replace("\\p{Sc}[^←-⇿\\P{So}]]", "[^←-⇿\\P{So}][^$\\P{Sc}]]");
const INTERP_REST = IDENT_REST.replace("\\p{Sc}[^\\x01-¡\\P{Mn}]", "[^\\x01-¡\\P{Mn}]").replace(
  "[^←-⇿\\P{So}]]",
  "[^←-⇿\\P{So}][^$\\P{Sc}]]",
);
const MACRO_OPERATOR = "[[\\p{S}\\p{P}]&&[^@\\s]]";

const points: number[] = [];
for (let cp = 1; cp < 0x34000; cp++) {
  if (cp !== 10 && (cp < 0xd800 || cp > 0xdfff)) points.push(cp);
}
for (let cp = 0xe0000; cp < 0xe0200; cp++) points.push(cp);

const engine = await createOnigurumaEngine(import("@shikijs/engine-oniguruma@4.6.0/wasm-inlined"));

function measure(cls: string): boolean[] {
  const offsets: number[] = [];
  let text = "";
  for (const cp of points) {
    offsets.push(text.length);
    text += String.fromCodePoint(cp);
  }
  offsets.push(text.length);
  const index = new Map(offsets.map((offset, i) => [offset, i]));
  const scanner = engine.createScanner([`${cls}+`]);
  const str = engine.createString(text);
  const flags = points.map(() => false);
  for (let from = 0; ;) {
    const match = scanner.findNextMatchSync(str, from);
    if (!match) break;
    const { start, end } = match.captureIndices[0]!;
    for (let i = index.get(start)!; offsets[i]! < end; i++) flags[i] = true;
    from = end;
  }
  return flags;
}

const operatorPatterns = grammar.repository["operator"]!.patterns!;
function classOf(index: number, head: string): string {
  const regex = operatorPatterns[index]!.match!;
  const start = regex.indexOf(head);
  if (start < 0) throw new Error(`operator[${index}] has no class ${head}`);
  return regex.slice(start, regex.indexOf("]", start) + 1);
}

const identStart = measure(IDENT_START);
const identRest = measure(IDENT_REST);
if (points.some((_, i) => identStart[i] && !identRest[i])) {
  throw new Error("an identifier's first character cannot go on");
}
for (const [cls, base] of [
  [INTERP_START, identStart],
  [INTERP_REST, identRest],
] as const) {
  const flags = measure(cls);
  const differ = points.filter((_, i) => flags[i] !== base[i]);
  if (differ.length !== 1 || differ[0] !== 0x24) {
    throw new Error(`interpolation class differs in ${differ}`);
  }
}

function toRanges(flags: boolean[]): [number, number][] {
  const out: [number, number][] = [];
  flags.forEach((on, i) => {
    const cp = points[i]!;
    if (!on || cp < 0x80) return;
    const last = out[out.length - 1];
    if (last && last[1] + 1 === cp) last[1] = cp;
    else out.push([cp, cp]);
  });
  return out;
}

function asciiHex(flags: boolean[]): string | null {
  let mask = 0n;
  let any = false;
  flags.forEach((on, i) => {
    const cp = points[i]!;
    if (on && cp < 0x80) {
      mask |= 1n << BigInt(cp);
      any = true;
    }
  });
  if (!any) return null;
  const digits = mask.toString(16).padStart(32, "0");
  return `0x${digits.match(/.{4}/g)!.join("_")}`;
}

const raw: [string, string, boolean[]][] = [
  ["IDENT_START", "The characters an identifier starts with.", identStart],
  ["IDENT_REST", "The characters an identifier goes on with.", identRest],
  [
    "MACRO_OPERATOR",
    "The characters of `[[\\p{S}\\p{P}]&&[^@\\s]]`, a macro named by symbols.",
    measure(MACRO_OPERATOR),
  ],
  ["ARROW", "The arrows of `keyword.operator.arrow`.", measure(classOf(0, "[←"))],
  ["RELATION", "The relations of `keyword.operator.relation`.", measure(classOf(4, "[∈"))],
  [
    "PLUS",
    "The operators of `keyword.operator.arithmetic` that a dot may lead, first class.",
    measure(classOf(11, "[-*+|")),
  ],
  [
    "TIMES",
    "The operators of `keyword.operator.arithmetic` that a dot may lead, second class.",
    measure(classOf(11, "[%\\&")),
  ],
];

const classes: JuliaClassFact[] = raw.map(([name, doc, flags]) => ({
  name,
  doc,
  ascii: asciiHex(flags),
  ranges: toRanges(flags),
}));

writeFacts("julia-classes", {
  measured: bundledOniguruma,
  script: "oracle/julia-classes.ts",
  classes,
});
console.log(
  `✔ wrote julia-classes.json (${classes.map((c) => `${c.name}:${c.ranges.length}`).join(", ")})`,
);
