import { sandboxWorkFiles } from "@/playground/samples";
import { ensureGhosttyReady, GhosttyViewport } from "@/terminal/ghostty-viewport";
import type { NishikiWasm } from "@/wasm/nishiki-wasm";
import { getPreloadedKernelModule, loadNishikiWasm } from "@/wasm/nishiki-wasm";

export interface SandboxHandle {
  readonly writeCommand: (cmd: string) => void;
  readonly dispose: () => void;
}

export interface SandboxCallbacks {
  readonly onStatus: (status: string, ready: boolean) => void;
}

interface ParsedCliArgs {
  readonly help: boolean;
  readonly listThemes: boolean;
  readonly listLangs: boolean;
  readonly theme: string;
  readonly language: string;
  readonly depth: "truecolor" | "256" | "16";
  readonly file: string | null;
}

function parseNishikiArgs(args: ReadonlyArray<string>): ParsedCliArgs {
  let help = false;
  let listThemes = false;
  let listLangs = false;
  let theme = "github-dark";
  let language = "auto";
  let depth: "truecolor" | "256" | "16" = "truecolor";
  let file: string | null = null;

  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (!arg) {
      continue;
    }
    if (arg === "-h" || arg === "--help") {
      help = true;
    } else if (arg === "--themes") {
      listThemes = true;
    } else if (arg === "--langs") {
      listLangs = true;
    } else if (arg === "--detect") {
      language = "auto";
    } else if ((arg === "-t" || arg === "--theme") && args[i + 1]) {
      theme = args[i + 1] ?? theme;
      i += 1;
    } else if ((arg === "-l" || arg === "--lang") && args[i + 1]) {
      language = args[i + 1] ?? language;
      i += 1;
    } else if ((arg === "-d" || arg === "--depth") && args[i + 1]) {
      const d = args[i + 1];
      if (d === "16" || d === "256" || d === "truecolor") {
        depth = d;
      }
      i += 1;
    } else if (!arg.startsWith("-") && file === null) {
      file = arg;
    }
  }
  return { help, listThemes, listLangs, theme, language, depth, file };
}

const CLI_HELP = [
  "nishiki (browser WASM + Linux 7.x sandbox)",
  "",
  "Usage: nishiki [OPTIONS] [FILE]",
  "       cat FILE | nishiki [OPTIONS]",
  "",
  "Options:",
  "  -l, --lang <id|auto>          Language id or auto-detect (default: auto)",
  "  -t, --theme <name>            Bundled VS Code theme (default: github-dark)",
  "  -d, --depth <truecolor|256|16> ANSI colour depth (default: truecolor)",
  "      --detect                  Auto-detect language via nishiki-detect",
  "      --themes                  List all 64 bundled themes",
  "      --langs                   List compiled and TextMate languages",
  "  -h, --help                    Print this help",
  "",
].join("\n");

async function readStreamText(stream: ReadableStream<Uint8Array>): Promise<string> {
  const reader = stream.getReader();
  const dec = new TextDecoder();
  let out = "";
  for (;;) {
    const chunk = await reader.read();
    if (chunk.done) {
      break;
    }
    out += dec.decode(chunk.value, { stream: true });
  }
  out += dec.decode();
  return out;
}

function resolveWorkPath(
  cwd: string,
  file: string,
  files: Readonly<Record<string, string>>,
): string | null {
  const normalized = file.startsWith("/") ? file : `${cwd.replace(/\/$/, "")}/${file}`;
  const match = /^\/work\/(.+)$/.exec(normalized);
  if (!match?.[1]) {
    return null;
  }
  return files[match[1]] ?? null;
}

function runNishikiCommand(
  wasm: NishikiWasm,
  files: Readonly<Record<string, string>>,
  args: ReadonlyArray<string>,
  cwd: string,
  stdin: ReadableStream<Uint8Array>,
  isStdinTty: boolean,
): Promise<string | { readonly exitCode: number }> {
  const parsed = parseNishikiArgs(args);
  if (parsed.help) {
    return Promise.resolve(CLI_HELP);
  }
  if (parsed.listThemes) {
    const meta = wasm.meta();
    const lines = meta.themes.map((t) => `${t.name} (${t.scheme})`);
    lines.push("");
    return Promise.resolve(lines.join("\n"));
  }
  if (parsed.listLangs) {
    const meta = wasm.meta();
    const lines = meta.languages.map((l) => `${l.id} [${l.tier}]`);
    lines.push("");
    return Promise.resolve(lines.join("\n"));
  }

  return (async () => {
    let source: string;
    let filename: string | undefined;
    if (parsed.file !== null) {
      filename = parsed.file;
      const content = resolveWorkPath(cwd, parsed.file, files);
      if (content === null) {
        return `nishiki: ${parsed.file}: readable sample files live under /work/ (try: ls /work)\n`;
      }
      source = content;
    } else if (!isStdinTty) {
      source = await readStreamText(stdin);
    } else {
      return CLI_HELP;
    }

    const res =
      filename !== undefined
        ? wasm.ansi({
            code: source,
            language: parsed.language,
            theme: parsed.theme,
            depth: parsed.depth,
            filename,
          })
        : wasm.ansi({
            code: source,
            language: parsed.language,
            theme: parsed.theme,
            depth: parsed.depth,
          });
    return `${res.ansi}\n`;
  })();
}

/**
 * Lazily imports `unkernel/web` (pithings/unkernel) ONLY when invoked,
 * boots a real Linux 7.x kernel on WebAssembly with `/work` sample files
 * and a `nishiki` host command, and binds a PTY shell to `ghostty-web`.
 */
export async function bootLinuxSandbox(
  host: HTMLElement,
  callbacks: SandboxCallbacks,
): Promise<SandboxHandle> {
  callbacks.onStatus("Loading ghostty-web + pithings/unkernel Linux 7.x kernel…", false);

  const [wasm, unkernel] = await Promise.all([
    loadNishikiWasm(),
    import("unkernel/web"),
    ensureGhosttyReady(),
  ]);

  const support = await unkernel.checkSupport();
  if (!support.ok) {
    const msg = `Browser lacks WebAssembly JSPI required by unkernel: ${support.problems.join("; ")}`;
    callbacks.onStatus(msg, false);
    throw new Error(msg);
  }

  let disposed = false;
  let sendInput: ((data: string) => void) | null = null;
  let onResizePty: ((cols: number, rows: number) => void) | null = null;

  const vp = new GhosttyViewport(host, {
    scrollback: 5000,
    palette: { bg: "#0d1117", fg: "#e6edf3" },
    interactive: true,
    onData: (seq) => {
      sendInput?.(seq);
    },
    onResize: (cols, rows) => {
      onResizePty?.(cols, rows);
    },
  });

  vp.writeRaw(
    "\u001b[2m[unkernel] Booting Linux 7.x on WebAssembly (9p /work mount)…\u001b[0m\r\n",
  );

  const precompiledKernel = getPreloadedKernelModule();
  const kernel = precompiledKernel ? await precompiledKernel.catch(() => undefined) : undefined;

  const workFiles = sandboxWorkFiles();
  const baseKernelOpts = {
    memoryMiB: 64,
    mounts: {
      "/work": workFiles,
    },
    commands: {
      nishiki: (ctx: {
        readonly args: ReadonlyArray<string>;
        readonly cwd: string;
        readonly stdin: ReadableStream<Uint8Array>;
        readonly isTTY: { readonly stdin: boolean };
      }) => runNishikiCommand(wasm, workFiles, ctx.args, ctx.cwd, ctx.stdin, ctx.isTTY.stdin),
    },
    onProgress: (p: { readonly stage: string }) => {
      if (!disposed) {
        callbacks.onStatus(`Linux 7.x: ${p.stage}…`, false);
      }
    },
  };
  const vm = kernel
    ? await unkernel.createKernel({ ...baseKernelOpts, kernel })
    : await unkernel.createKernel(baseKernelOpts);

  if (disposed) {
    void vm.stop();
    vp.dispose();
    return {
      writeCommand: () => undefined,
      dispose: () => undefined,
    };
  }

  const pty = await vm.spawn("sh", ["-l"], {
    cols: vp.cols,
    rows: vp.rows,
    cwd: "/work",
  });

  sendInput = (data: string) => {
    void pty.write(data);
  };
  onResizePty = (cols: number, rows: number) => {
    void pty.resize(cols, rows);
  };

  void pty.output.pipeTo(
    new WritableStream<Uint8Array>({
      write(chunk) {
        if (!disposed) {
          vp.writeRaw(chunk);
        }
      },
    }),
  );

  callbacks.onStatus("Linux 7.x ready · /work mounted · nishiki CLI available", true);
  vp.focus();
  void pty.write("cat /work/README.txt\n");

  return {
    writeCommand(cmd: string) {
      if (!disposed) {
        void pty.write(`${cmd}\n`);
        vp.focus();
      }
    },
    dispose() {
      disposed = true;
      sendInput = null;
      onResizePty = null;
      void pty.close();
      void vm.stop();
      vp.dispose();
    },
  };
}
