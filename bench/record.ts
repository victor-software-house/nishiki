#!/usr/bin/env bun
// A recorded benchmark session (openspec bench-methodology, design
// decisions 11 and 12): `mise run bench:record`.
//
// Records the current Linux host's hardware characteristics dynamically under
// bench/results/<host-class>/<date>-<sha8>.json on a clean tree at one commit.
// It builds the bench workspace, then runs:
//
// - the anchor, lex/python/medium for 2 s, at the start and at the end;
// - `--rounds` rounds (5 at least) of every Criterion bench and of the
//   latency program;
// - the cold-start runner once, whose samples are its own rounds.
//
// It writes the record, bench/results/<class>/<date>-<sha8>.json.
// The harness output goes beside it as .txt.
//
// A session whose anchor moves more than the drift bound writes no record and
// fails. Rerun it.
// `compute` starts null, and `bench/report.ts compute` fills it when billed.

import { $ } from "bun";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { arch, availableParallelism, release } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { dedent } from "../oracle/dedent.ts";

export const SCHEMA = 1;

/** One figure over the rounds: each round's value, then their summary. */
export type Summary = {
  rounds: number[];
  median: number;
  min: number;
  max: number;
  spread_pct: number;
};

/** One Criterion benchmark: the median estimate of each round. */
export type CriterionFigure = {
  id: string;
  unit: "MiB/s" | "Melem/s" | "ns";
  value: Summary;
};

/** One language and tier of the latency program, over the rounds. */
export type LatencyFigure = {
  language: string;
  tier: string;
  lines: number;
  below_resolution: Summary;
  steady_p50_ns: Summary;
  steady_p99_ns: Summary;
  steady_max_ns: Summary;
  first_contact_max_ns: Summary;
  resolution_ns: Summary;
};

/** One file's, the theme's or the grammar's cold-start measure, over the processes. */
export type ColdFigure = {
  kind: "file" | "theme" | "grammar";
  name: string;
  measure: "new" | "first_line" | "document" | "from_json" | "from_bytes" | "link";
  median_us: number;
  p90_us: number;
};

export type BenchRecord = {
  schema: typeof SCHEMA;
  commit: string;
  date: string;
  started: string;
  finished: string;
  corpus_version: number;
  host: {
    class: string;
    cpu: string;
    cpus: number;
    threads_per_core: number;
    memory_mib: number;
    os: string;
    kernel: string;
  };
  toolchain: { rustc: string; cargo: string };
  profile?: Profile;
  rounds: number;
  cold_processes: number;
  anchor: {
    id: string;
    start_mib_s: number;
    end_mib_s: number;
    drift_pct: number;
    bound_pct: number;
  };
  compute: { seconds: number; unit_minutes: number; usd: number } | null;
  criterion: CriterionFigure[];
  latency: LatencyFigure[];
  cold: ColdFigure[];
};

const ANCHOR = "lex/python/medium";

/**
 * Default anchor drift bound, in percent: the 90th-percentile first-to-last
 * drift across languages, rounded up; see
 * openspec/research/2026-11-04-bench-host-probe-criterion.md.
 */
export const DEFAULT_BOUND_PCT = 11;

/** Compact public hardware slug derived from CPU model, CPU count, and RAM. */
function defaultHostClass(cpu: string, cpus: number, memoryMib: number): string {
  const cpuSlug = cpu
    .toLowerCase()
    .replace(/\b(processor|cpu|core|with|radeon|graphics)\b/g, " ")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .split("-")
    .slice(0, 3)
    .join("-");
  const gib = Math.max(1, Math.round(memoryMib / 1024));
  return `linux-${arch()}-${cpuSlug || "cpu"}-${cpus}c-${gib}g`;
}

const MIB = 1 << 20;

export function summary(rounds: number[]): Summary {
  const sorted = [...rounds].sort((a, b) => a - b);
  const mid = sorted.length >> 1;
  const median = sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
  const min = sorted[0];
  const max = sorted[sorted.length - 1];
  return { rounds, median, min, max, spread_pct: ((max - min) / median) * 100 };
}

/** The executables a cargo build with `--message-format=json` produced. */
async function executables(args: string[]): Promise<Map<string, string>> {
  const found = new Map<string, string>();
  const flags = ["--locked", "--manifest-path", "bench/Cargo.toml", "--message-format=json"];
  for await (const line of $`cargo ${args} ${flags}`.lines()) {
    if (!line.startsWith("{")) continue;
    const message = JSON.parse(line);
    if (message.reason === "compiler-artifact" && message.executable) {
      found.set(message.target.name, message.executable);
    }
  }
  return found;
}

/** Each Criterion benchmark saved under `baseline` in `home`, in its unit. */
function criterionFigures(
  home: string,
  baseline: string,
): Map<string, { unit: CriterionFigure["unit"]; value: number }> {
  const figures = new Map<string, { unit: CriterionFigure["unit"]; value: number }>();
  const suffix = `/${baseline}/benchmark.json`;
  for (const path of readdirSync(home, { recursive: true }) as string[]) {
    if (!path.endsWith(suffix)) continue;
    const dir = join(home, path.slice(0, -"/benchmark.json".length));
    const benchmark = JSON.parse(readFileSync(join(dir, "benchmark.json"), "utf8"));
    const ns: number = JSON.parse(readFileSync(join(dir, "estimates.json"), "utf8")).median
      .point_estimate;
    const throughput = benchmark.throughput ?? {};
    if ("Bytes" in throughput) {
      figures.set(benchmark.full_id, {
        unit: "MiB/s",
        value: ((throughput.Bytes / ns) * 1e9) / MIB,
      });
    } else if ("Elements" in throughput) {
      figures.set(benchmark.full_id, { unit: "Melem/s", value: (throughput.Elements / ns) * 1e3 });
    } else {
      figures.set(benchmark.full_id, { unit: "ns", value: ns });
    }
  }
  return figures;
}

/** Rows of a tab-separated table, keyed by its header. */
function tsv(text: string): Record<string, string>[] {
  const [header, ...rows] = text.trim().split("\n");
  const names = header.split("\t");
  return rows.map((row) => Object.fromEntries(row.split("\t").map((cell, i) => [names[i], cell])));
}

/** This Linux host's recorded hardware description. */
export async function detectHost(hostClass?: string): Promise<BenchRecord["host"]> {
  if (process.platform !== "linux") {
    throw new Error("a benchmark record must be captured on Linux so /proc hardware data matches");
  }
  const cpuinfo = readFileSync("/proc/cpuinfo", "utf8");
  const meminfo = readFileSync("/proc/meminfo", "utf8");
  const osRelease = readFileSync("/etc/os-release", "utf8");
  const lscpu = await $`lscpu`.nothrow().quiet().text();
  const nprocOut = (await $`nproc`.nothrow().quiet().text()).trim();
  const cpu = cpuinfo.match(/^model name\s*:\s*(.+)$/m)?.[1]?.trim() ?? "unknown";
  const onlineCpus = Number(nprocOut);
  const cpus = Number.isInteger(onlineCpus) && onlineCpus > 0 ? onlineCpus : availableParallelism();
  const threads_per_core = Number(lscpu.match(/^Thread\(s\) per core:\s*(\d+)/m)?.[1] ?? 1);
  const memory_mib = Math.round(Number(meminfo.match(/^MemTotal:\s*(\d+) kB/m)?.[1] ?? 0) / 1024);
  const os = osRelease.match(/^PRETTY_NAME="?([^"\n]+)"?$/m)?.[1] ?? "unknown";
  const slug = hostClass?.trim() || defaultHostClass(cpu, cpus, memory_mib);
  if (!/^[a-z0-9][a-z0-9._-]*$/.test(slug)) {
    throw new Error(
      `--host-class ${JSON.stringify(slug)} must contain only lowercase letters, digits, ., _, -`,
    );
  }
  return {
    class: slug,
    cpu,
    cpus,
    threads_per_core,
    memory_mib,
    os,
    kernel: release(),
  };
}

export type Profile = "quick" | "standard" | "deep";

const PROFILE_ARGS: Record<Profile, string[]> = {
  quick: [
    "--noplot",
    "--warm-up-time",
    "0.15",
    "--measurement-time",
    "0.3",
    "--sample-size",
    "10",
    "--nresamples",
    "5000",
  ],
  standard: [
    "--noplot",
    "--warm-up-time",
    "0.25",
    "--measurement-time",
    "0.5",
    "--sample-size",
    "20",
    "--nresamples",
    "10000",
  ],
  deep: ["--noplot", "--warm-up-time", "1", "--measurement-time", "3", "--sample-size", "50"],
};

function medianOf(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  if (sorted.length === 0) return 0;
  const mid = sorted.length >> 1;
  return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

async function main(): Promise<void> {
  const { values } = parseArgs({
    options: {
      rounds: { type: "string", default: "5" },
      "cold-processes": { type: "string", default: "31" },
      "host-class": { type: "string" },
      "bound-pct": { type: "string", default: String(DEFAULT_BOUND_PCT) },
      profile: { type: "string", default: "standard" },
      "max-layer": { type: "string", default: "2" },
    },
  });
  const rounds = Number(values.rounds);
  const coldProcesses = Number(values["cold-processes"]);
  const boundPct = Number(values["bound-pct"]);
  const profile = values.profile as Profile;
  const maxLayer = Number(values["max-layer"]);
  if (!Number.isInteger(rounds) || rounds < 5)
    throw new Error("--rounds needs a whole number of at least 5");
  if (!Number.isInteger(coldProcesses) || coldProcesses < 4)
    throw new Error("--cold-processes needs a whole number of at least 4");
  if (!Number.isFinite(boundPct) || boundPct <= 0)
    throw new Error("--bound-pct needs a positive number");
  if (!(profile in PROFILE_ARGS)) throw new Error("--profile must be one of quick, standard, deep");
  if (!Number.isInteger(maxLayer) || maxLayer < 0 || maxLayer > 2)
    throw new Error("--max-layer must be 0 (canary), 1 (breadth pass), or 2 (full record)");
  const host = await detectHost(values["host-class"]);
  if (maxLayer === 2 && (await $`git status --porcelain`.text()).trim() !== "") {
    throw new Error(
      "the tree has changes: a record names one commit, so commit or stash them first",
    );
  }

  const started = new Date();
  const commit = (await $`git rev-parse HEAD`.text()).trim();
  const date = started.toISOString().slice(0, 10);
  const stem = `${date}-${commit.slice(0, 8)}`;
  const corpusVersion = Number(
    readFileSync("bench/corpus.toml", "utf8").match(/^version = (\d+)$/m)?.[1],
  );
  const home = join(process.env.CARGO_TARGET_DIR ?? "target", "record", stem);
  rmSync(home, { recursive: true, force: true });
  mkdirSync(home, { recursive: true });
  const env = { ...process.env, CRITERION_HOME: home };
  const criterionArgs = PROFILE_ARGS[profile];

  const benches = await executables(["bench", "--no-run"]);
  const bins = await executables(["build", "--release", "--bins"]);
  const throughput = benches.get("throughput");
  const styling = benches.get("styling");
  const latency = bins.get("latency");
  const cold = bins.get("cold");
  if (!throughput || !styling || !latency || !cold)
    throw new Error("the bench workspace built without one of its programs");

  let raw = dedent`
    commit ${commit}
    started ${started.toISOString()}
    `;
  const run = async (title: string, command: string[]): Promise<string> => {
    const t0 = performance.now();
    const output = await $`${command}`.env(env).text();
    const secs = ((performance.now() - t0) / 1000).toFixed(1);
    console.log(`[bench:record] ${title} (${secs}s)`);
    raw += ["", `## ${title}`, "", output].join("\n");
    return output;
  };
  const anchor = async (baseline: string): Promise<number> => {
    await run(`anchor, ${baseline}`, [
      throughput,
      "--bench",
      `^${ANCHOR}$`,
      "--noplot",
      "--warm-up-time",
      "1",
      "--measurement-time",
      "2",
      "--save-baseline",
      baseline,
    ]);
    const figure = criterionFigures(home, baseline).get(ANCHOR);
    if (!figure) throw new Error(`the anchor ${ANCHOR} printed no estimate`);
    return figure.value;
  };

  // Layer 0: fast end-to-end canary on one representative language (python).
  const anchorStart = await anchor("anchor-start");
  await run("layer 0 canary: styling (python)", [
    styling,
    "--bench",
    "^(style|colour)/python/medium$",
    ...PROFILE_ARGS.quick,
    "--save-baseline",
    "canary",
  ]);
  const canaryLatency = tsv(
    await run("layer 0 canary: latency (python)", [latency, "--tsv", "python"]),
  );
  const canaryCold = tsv(
    await run("layer 0 canary: cold (python)", [cold, "--processes", "4", "--tsv", "python"]),
  );
  console.log(
    `✔ layer 0 canary: anchor ${anchorStart.toFixed(1)} MiB/s, ` +
      `${canaryLatency.length} latency rows, ${canaryCold.length} cold rows`,
  );
  if (maxLayer === 0) return;

  const criterion = new Map<string, { unit: CriterionFigure["unit"]; rounds: number[] }>();
  const latencyRows = new Map<string, Record<string, string>[]>();
  const runRound = async (round: number): Promise<void> => {
    const baseline = `round-${round}`;
    await run(`throughput, round ${round}/${rounds}`, [
      throughput,
      "--bench",
      ...criterionArgs,
      "--save-baseline",
      baseline,
    ]);
    await run(`styling, round ${round}/${rounds}`, [
      styling,
      "--bench",
      ...criterionArgs,
      "--save-baseline",
      baseline,
    ]);
    for (const [id, figure] of criterionFigures(home, baseline)) {
      const entry = criterion.get(id) ?? { unit: figure.unit, rounds: [] };
      entry.rounds.push(figure.value);
      criterion.set(id, entry);
    }
    for (const row of tsv(await run(`latency, round ${round}/${rounds}`, [latency, "--tsv"]))) {
      const key = `${row.language}\t${row.tier}`;
      latencyRows.set(key, [...(latencyRows.get(key) ?? []), row]);
    }
    const medMib = medianOf(
      [...criterion]
        .filter(([id]) => id.startsWith("lex/") && id.endsWith("/medium"))
        .map(([, entry]) => summary(entry.rounds).median),
    );
    const medP99Us =
      medianOf(
        [...latencyRows.values()]
          .filter((rows) => rows[0].tier === "medium")
          .map((rows) => summary(rows.map((row) => Number(row.steady_p99_ns))).median),
      ) / 1000;
    await Bun.write(
      join(home, `checkpoint-round-${round}.json`),
      `${JSON.stringify({ round, criterion_count: criterion.size, medium_mib_s: medMib, medium_p99_us: medP99Us }, null, 2)}\n`,
    );
    console.log(
      `[bench:record] round ${round}/${rounds} checkpoint: ${criterion.size} benches, ` +
        `median ${medMib.toFixed(1)} MiB/s, p99 ${medP99Us.toFixed(2)} us`,
    );
  };

  // Layer 1: full breadth-first pass across every language, latency, and cold.
  await runRound(1);
  const coldRows = tsv(await run("cold", [cold, "--processes", String(coldProcesses), "--tsv"]));
  console.log(
    `✔ layer 1 breadth pass complete (${criterion.size} benchmarks, ${coldRows.length} cold rows)`,
  );
  if (maxLayer === 1) return;

  // Layer 2: remaining rounds to tighten median and spread.
  for (let round = 2; round <= rounds; round++) {
    await runRound(round);
  }
  const anchorEnd = await anchor("anchor-end");
  const driftPct = Math.abs(anchorEnd / anchorStart - 1) * 100;

  if (driftPct > boundPct) {
    await Bun.write(join(home, `${stem}.txt`), raw);
    throw new Error(
      `the anchor moved ${driftPct.toFixed(2)}% (${anchorStart.toFixed(1)} to ` +
        `${anchorEnd.toFixed(1)} MiB/s), over the bound of ` +
        `${boundPct}%: no record written; rerun. The output is in ${home}`,
    );
  }
  const numbers = (rows: Record<string, string>[], column: string) =>
    summary(rows.map((row) => Number(row[column])));
  const record: BenchRecord = {
    schema: SCHEMA,
    commit,
    date,
    started: started.toISOString(),
    finished: new Date().toISOString(),
    corpus_version: corpusVersion,
    host,
    toolchain: {
      rustc: (await $`rustc -V`.text()).trim(),
      cargo: (await $`cargo -V`.text()).trim(),
    },
    profile,
    rounds,
    cold_processes: coldProcesses,
    anchor: {
      id: ANCHOR,
      start_mib_s: anchorStart,
      end_mib_s: anchorEnd,
      drift_pct: driftPct,
      bound_pct: boundPct,
    },
    compute: null,
    criterion: [...criterion].map(([id, { unit, rounds }]) => ({
      id,
      unit,
      value: summary(rounds),
    })),
    latency: [...latencyRows.values()].map((rows) => ({
      language: rows[0].language,
      tier: rows[0].tier,
      lines: Number(rows[0].lines),
      below_resolution: numbers(rows, "below_resolution"),
      steady_p50_ns: numbers(rows, "steady_p50_ns"),
      steady_p99_ns: numbers(rows, "steady_p99_ns"),
      steady_max_ns: numbers(rows, "steady_max_ns"),
      first_contact_max_ns: numbers(rows, "first_contact_max_ns"),
      resolution_ns: numbers(rows, "resolution_ns"),
    })),
    cold: coldRows.map((row) => ({
      kind: row.kind as ColdFigure["kind"],
      name: row.name,
      measure: row.measure as ColdFigure["measure"],
      median_us: Number(row.median_us),
      p90_us: Number(row.p90_us),
    })),
  };
  const dir = join("bench/results", host.class);
  mkdirSync(dir, { recursive: true });
  const json = join(dir, `${stem}.json`);
  if (existsSync(json)) throw new Error(`${json} exists: one record per commit and day`);
  await Bun.write(json, `${JSON.stringify(record, null, 2)}\n`);
  await Bun.write(join(dir, `${stem}.txt`), raw);
  console.log(`✔ ${json}, anchor drift ${driftPct.toFixed(2)}%`);
}

if (import.meta.main) {
  try {
    await main();
  } catch (error) {
    console.error(`✘ ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
