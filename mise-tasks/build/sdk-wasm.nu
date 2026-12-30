#!/usr/bin/env nu
#MISE description="Build full and diff-only release WASM binaries for nishiki-sdk-wasm"
#MISE env={CARGO_TARGET_DIR = "target/sdk-wasm"}
#USAGE arg "[out_dir]" default="target/sdk-wasm/dist" help="Output directory for release WASM binaries"

def build-variant [
  name: string
  out_dir: path
  --rustflags: string
  --cargo-args: list<string> = []
]: nothing -> nothing {
  let target_dir = $env.CARGO_TARGET_DIR? | default "target/sdk-wasm"
  with-env { CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS: $rustflags } {
    ^cargo build --locked --profile wasm-release -p nishiki-sdk-wasm --target wasm32-unknown-unknown ...$cargo_args
  }
  let src = ($target_dir | path join "wasm32-unknown-unknown" "wasm-release" "nishiki_sdk_wasm.wasm")
  let dst = ($out_dir | path join $"($name).wasm")
  let wasm_opt_flags = [
    "-Oz"
    "--enable-simd"
    "--enable-bulk-memory"
    "--enable-bulk-memory-opt"
    "--enable-nontrapping-float-to-int"
    "--enable-sign-ext"
    "--enable-mutable-globals"
  ]
  ^wasm-opt ...$wasm_opt_flags $src -o $dst
  let size = (ls $dst | get 0.size)
  print $"($dst): ($size)"
}

def main [out_dir?: path]: nothing -> nothing {
  if (which wasm-opt | is-empty) {
    error make { msg: "wasm-opt (binaryen) is required to build optimized release WASM binaries" }
  }
  let dest = ($out_dir | default ($env.usage_out_dir? | default "target/sdk-wasm/dist"))
  mkdir $dest

  let existing = ($env.CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS? | default "")
  let wasm_rustflags = if ($existing | is-empty) {
    "-C target-feature=+simd128"
  } else {
    $"($existing) -C target-feature=+simd128"
  }

  build-variant "nishiki-sdk" $dest --rustflags $wasm_rustflags
  build-variant "nishiki-diff" $dest --rustflags $wasm_rustflags --cargo-args [--no-default-features --features diff]
}
