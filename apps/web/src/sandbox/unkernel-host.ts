import { sandboxWorkFiles } from "@/playground/samples";
import SANDBOX_SHRC from "@/sandbox/fixtures/shrc.sh?raw";
import { stageLook } from "@/stage/look";
import { ensureGhosttyReady, GhosttyViewport, resolvePalette } from "@/terminal/ghostty-viewport";
import type { NishikiWasm } from "@/wasm/nishiki-wasm";
import { getPreloadedKernelModule, loadNishikiWasm } from "@/wasm/nishiki-wasm";

export interface SandboxHandle {
  readonly writeCommand: (cmd: string) => void;
  readonly setTheme: (theme: string) => void;
  readonly dispose: () => void;
}

export interface SandboxCallbacks {
  readonly theme: string;
  readonly onStatus: (status: string, ready: boolean) => void;
}

interface HostCommandCtx {
  readonly args: ReadonlyArray<string>;
  readonly cwd: string;
  readonly stdin: ReadableStream<Uint8Array>;
  readonly stdout: WritableStream<Uint8Array | string>;
  readonly stderr: WritableStream<Uint8Array | string>;
  readonly isTTY: { readonly stdin: boolean };
}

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

async function writeStreamText(
  stream: WritableStream<Uint8Array | string>,
  text: string,
): Promise<void> {
  const writer = stream.getWriter();
  try {
    await writer.write(text);
  } finally {
    writer.releaseLock();
  }
}

async function runNishikiCommand(
  wasm: NishikiWasm,
  files: Readonly<Record<string, string>>,
  cols: () => number,
  defaultTheme: () => string,
  ctx: HostCommandCtx,
): Promise<{ readonly exitCode: number }> {
  const baseParams = {
    args: ctx.args,
    cols: cols(),
    cwd: ctx.cwd,
    files,
    isStdinTty: ctx.isTTY.stdin,
    defaultTheme: defaultTheme(),
  };
  let res = wasm.cli(baseParams);
  if (res.needsStdin) {
    const stdin = await readStreamText(ctx.stdin);
    res = wasm.cli({ ...baseParams, stdin });
  }
  const target = res.exitCode === 0 ? ctx.stdout : ctx.stderr;
  if (res.output.length > 0) {
    await writeStreamText(target, res.output);
  }
  return { exitCode: res.exitCode };
}

/**
 * Lazily imports `unkernel/web` (pithings/unkernel) ONLY when invoked,
 * boots a real Linux 7.x kernel on WebAssembly with `/work` sample files,
 * a themed native BusyBox `ash` startup, and a `ctl-core`-backed `nishiki` CLI command.
 */
export async function bootLinuxSandbox(
  host: HTMLElement,
  callbacks: SandboxCallbacks,
): Promise<SandboxHandle> {
  callbacks.onStatus("Loading ghostty-web + Linux 7.x kernel…", false);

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
  let activeTheme = callbacks.theme;
  let sendInput: ((data: string) => void) | null = null;
  let onResizePty: ((cols: number, rows: number) => void) | null = null;

  const vp = new GhosttyViewport(host, {
    scrollback: 5000,
    palette: resolvePalette(activeTheme),
    interactive: true,
    colours: stageLook,
    onData: (seq) => {
      sendInput?.(seq);
    },
    onResize: (cols, rows) => {
      onResizePty?.(cols, rows);
    },
  });
  vp.setCursorColour(stageLook.accent);

  const applyTheme = (theme: string) => {
    activeTheme = theme;
    vp.setPalette(resolvePalette(theme));
    vp.setCursorColour(stageLook.accent);
  };

  const unlook = stageLook.subscribe(() => {
    if (!disposed) {
      vp.setCursorColour(stageLook.accent);
    }
  });

  vp.writeRaw("\u001b[90m[unkernel] Booting Linux 7.x on WebAssembly…\u001b[0m\r\n");

  const precompiledKernel = getPreloadedKernelModule();
  const kernel = precompiledKernel ? await precompiledKernel.catch(() => undefined) : undefined;

  const workFiles = sandboxWorkFiles();
  const baseKernelOpts = {
    memoryMiB: 64,
    mounts: {
      "/work": workFiles,
      "/etc/nishiki": { shrc: SANDBOX_SHRC },
    },
    commands: {
      nishiki: (ctx: HostCommandCtx) =>
        runNishikiCommand(
          wasm,
          workFiles,
          () => vp.cols,
          () => activeTheme,
          ctx,
        ),
    },
    onProgress: (p: { readonly stage: string }) => {
      if (!disposed) {
        callbacks.onStatus(`Linux 7.x: ${p.stage}…`, false);
      }
    },
  };
  let vm: Awaited<ReturnType<typeof unkernel.createKernel>>;
  try {
    vm = kernel
      ? await unkernel.createKernel({ ...baseKernelOpts, kernel })
      : await unkernel.createKernel(baseKernelOpts);
  } catch (error: unknown) {
    const msg = error instanceof Error ? error.message : String(error);
    vp.writeRaw(`\u001b[31m[unkernel] ${msg}\u001b[0m\r\n`);
    vp.writeRaw("\u001b[90mPress Reboot to retry.\u001b[0m\r\n");
    callbacks.onStatus("Boot failed", false);
    return {
      writeCommand: () => undefined,
      setTheme: (theme: string) => {
        if (!disposed) {
          applyTheme(theme);
        }
      },
      dispose: () => {
        disposed = true;
        unlook();
        vp.dispose();
      },
    };
  }

  if (disposed) {
    unlook();
    void vm.stop();
    vp.dispose();
    return {
      writeCommand: () => undefined,
      setTheme: () => undefined,
      dispose: () => undefined,
    };
  }

  let pty: Awaited<ReturnType<typeof vm.spawn>>;
  try {
    await vm.exec("cp", ["/etc/nishiki/shrc", "/root/.profile"]).catch(() => undefined);
    pty = await vm.spawn("sh", ["-l"], {
      cols: vp.cols,
      rows: vp.rows,
      cwd: "/work",
      env: {
        ENV: "/etc/nishiki/shrc",
        TERM: "xterm-256color",
        COLORTERM: "truecolor",
        CLICOLOR: "1",
        NISHIKI_THEME: activeTheme,
      },
    });
  } catch (error: unknown) {
    unlook();
    void vm.stop();
    vp.dispose();
    throw error;
  }

  sendInput = (data: string) => {
    void pty.write(data);
  };
  onResizePty = (cols: number, rows: number) => {
    void pty.resize(cols, rows);
  };

  vp.writeRaw("\u001b[2J\u001b[H");

  void pty.output.pipeTo(
    new WritableStream<Uint8Array>({
      write(chunk) {
        if (!disposed) {
          vp.writeRaw(chunk);
        }
      },
    }),
  );

  callbacks.onStatus("Ready", true);
  vp.focus();

  return {
    writeCommand(cmd: string) {
      if (!disposed) {
        void pty.write(`${cmd}\n`);
        vp.focus();
      }
    },
    setTheme(theme: string) {
      if (!disposed) {
        applyTheme(theme);
      }
    },
    dispose() {
      disposed = true;
      unlook();
      sendInput = null;
      onResizePty = null;
      void pty.close();
      void vm.stop();
      vp.dispose();
    },
  };
}
