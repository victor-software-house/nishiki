#!/usr/bin/env bun
// Live HTTP + WebSocket server for the ghostty-web 0.4.0 streaming simulator.
// Streams real `stream-sim` DEC 2026 ANSI frames and optional live PTY output.

import { join } from "node:path";
import { parseArgs } from "node:util";

type WsKind = "stream" | "pty";

type WsData = {
  kind: WsKind;
  params: URLSearchParams;
  proc?: Bun.Subprocess;
};

const DIR = import.meta.dir;
const ROOT = join(DIR, "..", "..");
const ALLOWED_SCENARIOS = new Set(["polyglot-md", "recolor-stress", "rust-deep", "burst-json"]);
const ALLOWED_STABILITIES = new Set(["fast", "balanced", "zero-flicker"]);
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
    ptyLabel: ptyCmd.join(" "),
    scenarios: [...ALLOWED_SCENARIOS],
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
        if (ws.data.kind === "stream") {
          const p = ws.data.params;
          const scenario = ALLOWED_SCENARIOS.has(p.get("scenario") ?? "")
            ? (p.get("scenario") as string)
            : "polyglot-md";
          const stability = ALLOWED_STABILITIES.has(p.get("stability") ?? "")
            ? (p.get("stability") as string)
            : "zero-flicker";
          const theme = ALLOWED_THEMES.has(p.get("theme") ?? "")
            ? (p.get("theme") as string)
            : "github-dark";
          const depth = ALLOWED_DEPTHS.has(p.get("depth") ?? "")
            ? (p.get("depth") as string)
            : "truecolor";
          const chunkBytes = clampInt(p.get("chunkBytes"), 12, 1, 1024);
          const rateTps = clampInt(p.get("rateTps"), 250, 0, 500_000);
          const cols = clampInt(p.get("cols"), 100, 40, 220);
          const rows = clampInt(p.get("rows"), 32, 12, 80);

          const proc = Bun.spawn(
            [
              binPath,
              "--mode",
              "stream",
              "--scenario",
              scenario,
              "--stability",
              stability,
              "--theme",
              theme,
              "--depth",
              depth,
              "--chunk-bytes",
              String(chunkBytes),
              "--rate-tps",
              String(rateTps),
              "--cols",
              String(cols),
              "--rows",
              String(rows),
            ],
            { cwd: ROOT, stdout: "pipe", stderr: "inherit" },
          );
          ws.data.proc = proc;
          void pumpNdjson(proc, ws).finally(() => ws.close());
          return;
        }

        const cols = clampInt(ws.data.params.get("cols"), 100, 40, 220);
        const rows = clampInt(ws.data.params.get("rows"), 32, 12, 80);
        const proc = Bun.spawn(ptyCmd, {
          cwd: ROOT,
          env: { ...process.env, TERM: "xterm-256color", COLORTERM: "truecolor" },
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
        if (ws.data.kind !== "pty") return;
        const term = ws.data.proc?.terminal;
        if (!term) return;
        if (typeof message === "string") {
          if (message.startsWith("\x00resize:")) {
            const parts = message.slice(8).split(",");
            const cols = clampInt(parts[0] ?? null, 100, 40, 220);
            const rows = clampInt(parts[1] ?? null, 32, 12, 80);
            term.resize(cols, rows);
            return;
          }
          term.write(message);
        } else {
          term.write(message);
        }
      },
      close(ws) {
        ws.data.proc?.kill();
      },
    },
  });

  console.log(`Ghostty simulator listening on http://${server.hostname}:${server.port}`);
  if (ptyCmd.length > 0) {
    console.log(`Live PTY pane enabled: ${ptyCmd.join(" ")}`);
  }
}

await main();
