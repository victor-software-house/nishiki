#!/usr/bin/env bun
// Live HTTP + WebSocket server for the ghostty-web 0.4.0 streaming simulator.
// Streams lockstep `stream-sim` DEC 2026 ANSI frames and optional live PTY output.

import { join } from "node:path";
import { parseArgs } from "node:util";

type WsKind = "stream" | "compare" | "pty";

type WsData = {
  kind: WsKind;
  params: URLSearchParams;
  proc?: Bun.Subprocess;
};

type ScenarioMeta = {
  id: string;
  group: "corpus" | "probe";
  label: string;
};

const DIR = import.meta.dir;
const ROOT = join(DIR, "..", "..");

const SCENARIOS: readonly ScenarioMeta[] = [
  {
    id: "agent-uv-docker",
    group: "corpus",
    label: "agent-uv-docker (20.6 KiB · MD/Docker/Bash/TOML)",
  },
  { id: "agent-deno-ffi", group: "corpus", label: "agent-deno-ffi (16.7 KiB · MD/Rust/TS/C)" },
  { id: "agent-hono-workers", group: "corpus", label: "agent-hono-workers (8.9 KiB · MD/TS/JSON)" },
  { id: "rust-regex-dfa", group: "corpus", label: "rust-regex-dfa (25.7 KiB · Rust DFA)" },
  { id: "ts-nest-injector", group: "corpus", label: "ts-nest-injector (55.2 KiB · TypeScript)" },
  { id: "diff-cmake-patch", group: "corpus", label: "diff-cmake-patch (22.2 KiB · Unified Diff)" },
  { id: "polyglot-md", group: "probe", label: "polyglot-md (3.6 KiB · Fast vs ZeroFlicker probe)" },
  { id: "recolor-stress", group: "probe", label: "recolor-stress (Rust comments & raw strings)" },
  { id: "rust-deep", group: "probe", label: "rust-deep (Rust 4x firehose)" },
  { id: "burst-json", group: "probe", label: "burst-json (12 KiB single-line JSON)" },
];

const ALLOWED_SCENARIOS = new Set(SCENARIOS.map((s) => s.id));
const ALLOWED_STABILITIES = new Set(["fast", "balanced", "zero-flicker"]);
const ALLOWED_CADENCES = new Set(["llm", "steady", "firehose"]);
const ALLOWED_DEPTHS = new Set(["truecolor", "256", "16"]);
const ALLOWED_THEMES = new Set([
  "github-dark",
  "monokai",
  "tokyo-night",
  "catppuccin-mocha",
  "rose-pine",
  "dracula",
  "nord",
  "vitesse-dark",
]);

function splitArgs(argv: string[]): { flags: string[]; ptyCmd: string[] } {
  const idx = argv.indexOf("--pty");
  if (idx < 0) return { flags: argv, ptyCmd: [] };
  return { flags: argv.slice(0, idx), ptyCmd: argv.slice(idx + 1) };
}

function clampInt(raw: string | null, fallback: number, min: number, max: number): number {
  if (raw === null || raw.trim() === "") return fallback;
  const parsed = Number(raw);
  if (!Number.isFinite(parsed)) return fallback;
  return Math.min(max, Math.max(min, Math.trunc(parsed)));
}

function clampFloat(raw: string | null, fallback: number, min: number, max: number): number {
  if (raw === null || raw.trim() === "") return fallback;
  const parsed = Number(raw);
  if (!Number.isFinite(parsed)) return fallback;
  return Math.min(max, Math.max(min, parsed));
}

function resolveBin(explicit: string | undefined): string {
  if (explicit) return explicit;
  return join(ROOT, "target", "bench", "release", "stream-sim");
}

async function ensureBinary(binPath: string): Promise<void> {
  if (await Bun.file(binPath).exists()) return;
  const build = Bun.spawn(
    [
      "cargo",
      "build",
      "--release",
      "--locked",
      "--manifest-path",
      join(ROOT, "bench", "Cargo.toml"),
      "--bin",
      "stream-sim",
    ],
    {
      cwd: ROOT,
      env: { ...process.env, CARGO_TARGET_DIR: join(ROOT, "target", "bench") },
      stdout: "inherit",
      stderr: "inherit",
    },
  );
  const code = await build.exited;
  if (code !== 0) {
    throw new Error(`failed to build stream-sim (exit ${code})`);
  }
}

async function pumpNdjson(proc: Bun.Subprocess, ws: Bun.ServerWebSocket<WsData>): Promise<void> {
  const stdout = proc.stdout;
  if (!stdout || typeof stdout === "number") return;
  const reader = stdout.getReader();
  const decoder = new TextDecoder();
  let carry = "";
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      carry += decoder.decode(value, { stream: true });
      let cut = carry.indexOf("\n");
      while (cut >= 0) {
        const line = carry.slice(0, cut).trim();
        carry = carry.slice(cut + 1);
        if (line.length > 0) ws.send(line);
        cut = carry.indexOf("\n");
      }
    }
    const tail = carry.trim();
    if (tail.length > 0) ws.send(tail);
  } catch {
    // Client closed socket mid-stream.
  }
}

function formatHostForUrl(host: string): string {
  return host.includes(":") && !host.startsWith("[") ? `[${host}]` : host;
}

function buildAllowedOrigins(host: string, port: number, extra: string | undefined): Set<string> {
  const allowed = new Set([
    `http://127.0.0.1:${port}`,
    `http://localhost:${port}`,
    `http://[::1]:${port}`,
  ]);
  if (host !== "0.0.0.0" && host !== "::") {
    allowed.add(`http://${formatHostForUrl(host)}:${port}`);
  }
  if (extra) {
    for (const item of extra.split(",")) {
      const trimmed = item.trim();
      if (trimmed.length === 0) continue;
      const parsed = new URL(trimmed);
      if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
        throw new Error(`--allow-origin must use http or https: ${trimmed}`);
      }
      allowed.add(parsed.origin);
    }
  }
  return allowed;
}

function spawnStreamSim(
  binPath: string,
  mode: "stream" | "compare",
  p: URLSearchParams,
): Bun.Subprocess {
  const scenario = ALLOWED_SCENARIOS.has(p.get("scenario") ?? "")
    ? (p.get("scenario") as string)
    : "agent-uv-docker";
  const stability = ALLOWED_STABILITIES.has(p.get("stability") ?? "")
    ? (p.get("stability") as string)
    : "zero-flicker";
  const cadence = ALLOWED_CADENCES.has(p.get("cadence") ?? "")
    ? (p.get("cadence") as string)
    : "llm";
  const theme = ALLOWED_THEMES.has(p.get("theme") ?? "")
    ? (p.get("theme") as string)
    : "github-dark";
  const depth = ALLOWED_DEPTHS.has(p.get("depth") ?? "") ? (p.get("depth") as string) : "truecolor";
  const chunkBytes = clampInt(p.get("chunkBytes"), 12, 1, 1024);
  const durationS = clampFloat(p.get("durationS"), 20, 0, 600);
  const rateTps = clampInt(p.get("rateTps"), durationS === 0 ? 0 : 250, 0, 500_000);
  const loopPauseMs = clampInt(p.get("loopPauseMs"), 1800, 0, 15_000);
  const loop = p.get("loop") === "1" || p.get("loop") === "true";
  const cols = clampInt(p.get("cols"), 88, 40, 240);
  const rows = clampInt(p.get("rows"), 30, 10, 100);

  const argv = [
    binPath,
    "--mode",
    mode,
    "--scenario",
    scenario,
    "--cadence",
    cadence,
    "--theme",
    theme,
    "--depth",
    depth,
    "--chunk-bytes",
    String(chunkBytes),
    "--rate-tps",
    String(rateTps),
    "--duration-s",
    String(durationS),
    "--loop-pause-ms",
    String(loopPauseMs),
    "--cols",
    String(cols),
    "--rows",
    String(rows),
  ];
  if (mode === "stream") {
    argv.push("--stability", stability);
  }
  if (loop) {
    argv.push("--loop");
  }
  return Bun.spawn(argv, { cwd: ROOT, stdout: "pipe", stderr: "inherit" });
}

async function main(): Promise<void> {
  const { flags, ptyCmd } = splitArgs(process.argv.slice(2));
  const { values } = parseArgs({
    args: flags,
    options: {
      port: { type: "string", default: "47834" },
      host: { type: "string", default: "127.0.0.1" },
      "allow-origin": { type: "string" },
      bin: { type: "string" },
      title: { type: "string", default: "nishiki Ghostty Stream Simulator" },
      "pty-label": { type: "string" },
    },
  });
  const port = clampInt(values.port ?? null, 47834, 1, 65535);
  const host = values.host ?? "127.0.0.1";
  const binPath = resolveBin(values.bin);
  await ensureBinary(binPath);

  const html = await Bun.file(join(DIR, "index.html")).text();
  const config = JSON.stringify({
    title: values.title,
    hasPty: ptyCmd.length > 0,
    ptyLabel: values["pty-label"] ?? ptyCmd.join(" "),
    scenarios: SCENARIOS,
    themes: [...ALLOWED_THEMES],
  });

  const allowedOrigins = buildAllowedOrigins(host, port, values["allow-origin"]);

  const server = Bun.serve<WsData>({
    hostname: host,
    port,
    fetch(req, srv) {
      const url = new URL(req.url);
      if (url.pathname.startsWith("/ws/")) {
        const origin = req.headers.get("origin");
        if (!origin || !allowedOrigins.has(origin)) {
          return new Response("forbidden", { status: 403 });
        }
      }
      if (url.pathname === "/ws/compare") {
        const ok = srv.upgrade(req, { data: { kind: "compare", params: url.searchParams } });
        return ok ? undefined : new Response("upgrade failed", { status: 400 });
      }
      if (url.pathname === "/ws/stream") {
        const ok = srv.upgrade(req, { data: { kind: "stream", params: url.searchParams } });
        return ok ? undefined : new Response("upgrade failed", { status: 400 });
      }
      if (url.pathname === "/ws/pty" && ptyCmd.length > 0) {
        const ok = srv.upgrade(req, { data: { kind: "pty", params: url.searchParams } });
        return ok ? undefined : new Response("upgrade failed", { status: 400 });
      }
      if (url.pathname === "/api/config") {
        return new Response(config, { headers: { "content-type": "application/json" } });
      }
      return new Response(html, { headers: { "content-type": "text/html; charset=utf-8" } });
    },
    websocket: {
      open(ws) {
        if (ws.data.kind === "compare" || ws.data.kind === "stream") {
          const proc = spawnStreamSim(binPath, ws.data.kind, ws.data.params);
          ws.data.proc = proc;
          void pumpNdjson(proc, ws).finally(() => ws.close());
          return;
        }

        const cols = clampInt(ws.data.params.get("cols"), 110, 40, 240);
        const rows = clampInt(ws.data.params.get("rows"), 34, 10, 100);
        const proc = Bun.spawn(ptyCmd, {
          cwd: ROOT,
          env: {
            ...process.env,
            TERM: "xterm-256color",
            COLORTERM: "truecolor",
            LANG: "en_US.UTF-8",
          },
          terminal: {
            cols,
            rows,
            data(_term, chunk) {
              ws.send(chunk);
            },
          },
        });
        ws.data.proc = proc;
      },
      message(ws, message) {
        if (ws.data.kind === "compare" || ws.data.kind === "stream") {
          if (typeof message === "string" && ws.data.proc) {
            if (message === "pause") ws.data.proc.kill("SIGSTOP");
            else if (message === "resume") ws.data.proc.kill("SIGCONT");
          }
          return;
        }
        if (ws.data.kind !== "pty") return;
        const term = ws.data.proc?.terminal;
        if (!term) return;
        if (typeof message === "string") {
          if (message.startsWith("\x00resize:")) {
            const parts = message.slice(8).split(",");
            const cols = clampInt(parts[0] ?? null, 110, 40, 240);
            const rows = clampInt(parts[1] ?? null, 34, 10, 100);
            term.resize(cols, rows);
            return;
          }
          term.write(message);
        } else {
          term.write(message);
        }
      },
      close(ws) {
        ws.data.proc?.kill("SIGCONT");
        ws.data.proc?.kill();
      },
    },
  });

  console.log(`Ghostty simulator listening on http://${server.hostname}:${server.port}`);
  if (ptyCmd.length > 0) {
    console.log(`Live PTY pane enabled: ${values["pty-label"] ?? ptyCmd.join(" ")}`);
  }
}

await main();
