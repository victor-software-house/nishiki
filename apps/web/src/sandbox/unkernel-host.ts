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
  ctx: HostCommandCtx,
): Promise<{ readonly exitCode: number }> {
  const stdin = ctx.isTTY.stdin ? undefined : await readStreamText(ctx.stdin);
  const res =
    stdin === undefined
      ? wasm.cli({
          args: ctx.args,
          cols: cols(),
          cwd: ctx.cwd,
          files,
          isStdinTty: ctx.isTTY.stdin,
        })
      : wasm.cli({
          args: ctx.args,
          cols: cols(),
          cwd: ctx.cwd,
          files,
          stdin,
          isStdinTty: ctx.isTTY.stdin,
        });
  const target = res.exitCode === 0 ? ctx.stdout : ctx.stderr;
  if (res.output.length > 0) {
    await writeStreamText(target, res.output);
  }
  return { exitCode: res.exitCode };
}

/**
 * Lazily imports `unkernel/web` (pithings/unkernel) ONLY when invoked,
 * boots a real Linux 7.x kernel on WebAssembly with `/work` sample files
 * and a `ctl-core`-backed `nishiki` CLI command, and binds a PTY shell to `ghostty-web`.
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
      nishiki: (ctx: HostCommandCtx) => runNishikiCommand(wasm, workFiles, () => vp.cols, ctx),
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
  void pty.write("nishiki /work/README.md\n");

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
