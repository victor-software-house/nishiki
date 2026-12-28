import { createKernel, MemoryFs } from "unkernel/web";
import type { BootProgress, HostCommandContext } from "unkernel/web";
import type { Nishiki } from "@/engine/wasm";
import deploySh from "@/linux/deploy.sh?raw";
import readme from "@/linux/readme.md?raw";
import shrc from "@/linux/shrc.sh?raw";
import demoRs from "@/samples/demo.rs?raw";
import demoTs from "@/samples/demo.ts?raw";
import nestedMd from "@/samples/nested.md?raw";
import querySql from "@/samples/query.sql?raw";
import workerPy from "@/samples/worker.py?raw";
import type { GhosttyViewport } from "@/terminal/ghostty-viewport";

/** What the kernel weighs once unpacked, for servers that do not say. */
const KERNEL_BYTES = 12_781_839;

export interface Shell {
  readonly write: (text: string) => void;
  readonly stop: () => void;
}
export interface BootSpec {
  readonly nishiki: Nishiki;
  readonly terminal: GhosttyViewport;
  readonly theme: () => string;
  /** How far along: 0 to 1 while the kernel downloads, then the step it is at. */
  readonly progress: (
    part:
      | { readonly step: "download"; readonly share: number }
      | { readonly step: "unpack" | "start" },
  ) => void;
  readonly ended: () => void;
  readonly signal: AbortSignal;
}

const FILES = {
  "README.md": readme,
  "demo.rs": demoRs,
  "demo.ts": demoTs,
  "nested.md": nestedMd,
  "query.sql": querySql,
  "worker.py": workerPy,
  "deploy.sh": deploySh,
};

/** The folder as it stands now, so the command sees what the visitor edited. */
function filesIn(folder: MemoryFs, path = ""): Record<string, string> {
  const files: Record<string, string> = {};
  for (const entry of folder.list(path || "/")) {
    const at = `${path}/${entry}`;
    try {
      files[at.slice(1)] = folder.readText(at);
    } catch {
      Object.assign(files, filesIn(folder, at));
    }
  }
  return files;
}

async function text(stream: ReadableStream<Uint8Array>): Promise<string> {
  const reader = stream.getReader();
  const decoder = new TextDecoder();
  let out = "";
  let chunk = await reader.read();
  while (!chunk.done) {
    out += decoder.decode(chunk.value, { stream: true });
    chunk = await reader.read();
  }
  return out + decoder.decode();
}

/** Boots Linux in this page and opens a shell on `terminal`. */
export async function boot(spec: BootSpec): Promise<Shell> {
  const { nishiki, terminal, theme, progress, signal } = spec;
  const work = new MemoryFs(FILES);
  const command = async (ctx: HostCommandContext) => {
    const args = {
      args: ctx.args,
      cols: ctx.cols || terminal.cols,
      cwd: ctx.cwd,
      files: filesIn(work),
      isStdinTty: ctx.isTTY.stdin,
      defaultTheme: theme(),
    };
    let result = nishiki.cli(args);
    if (result.needsStdin === true) {
      result = nishiki.cli({ ...args, stdin: await text(ctx.stdin) });
    }
    const out = (result.exitCode === 0 ? ctx.stdout : ctx.stderr).getWriter();
    if (result.output) {
      await out.write(result.output);
    }
    out.releaseLock();
    return result.exitCode;
  };
  const kernel = await createKernel({
    memoryMiB: 64,
    mounts: { "/work": work, "/etc/nishiki": { shrc } },
    commands: { nishiki: command },
    onProgress: (p: BootProgress) => {
      if (p.stage === "download") {
        progress({ step: "download", share: Math.min(1, p.loaded / (p.total || KERNEL_BYTES)) });
      } else if (p.stage === "compiled" || p.stage === "memory" || p.stage === "instantiate") {
        progress({ step: "unpack" });
      } else if (p.stage === "start") {
        progress({ step: "start" });
      }
    },
  });
  if (signal.aborted) {
    void kernel.stop();
    throw signal.reason;
  }
  const pty = await kernel.spawn("sh", ["-l"], {
    cols: terminal.cols,
    rows: terminal.rows,
    cwd: "/work",
    env: {
      ENV: "/etc/nishiki/shrc",
      TERM: "xterm-256color",
      COLORTERM: "truecolor",
      CLICOLOR: "1",
      LANG: "C.UTF-8",
    },
  });
  let open = true;
  void pty.output
    .pipeTo(
      new WritableStream<Uint8Array>({
        write: (chunk) => {
          if (open) {
            terminal.writeRaw(chunk);
          }
        },
      }),
    )
    .catch(() => undefined)
    .then(() => {
      if (open) {
        spec.ended();
      }
    });
  const resize = () => void pty.resize(terminal.cols, terminal.rows);
  terminal.host.addEventListener("resized", resize);
  return {
    write: (data) => {
      if (open) {
        void pty.write(data);
      }
    },
    stop: () => {
      open = false;
      terminal.host.removeEventListener("resized", resize);
      void pty.close();
      void kernel.stop();
    },
  };
}
