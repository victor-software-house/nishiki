#!/usr/bin/env nu
#MISE description="Build full and diff-only release WASM binaries for nishiki-sdk-wasm"
#MISE env={CARGO_TARGET_DIR = "target/sdk-wasm"}
#USAGE arg "[out_dir]" default="target/sdk-wasm/dist" help="Output directory for release WASM binaries"

def build-variant [
  name: string
  out_dir: path
  wasm_rustflags: string
  cargo_args: list<string>
]: nothing -> nothing {
  let target_dir = $env.CARGO_TARGET_DIR? | default "target/sdk-wasm"
  with-env { CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS: $wasm_rustflags } {
    ^cargo build --locked --release -p nishiki-sdk-wasm --target wasm32-unknown-unknown ...$cargo_args
  }
  let src = ($target_dir | path join "wasm32-unknown-unknown" "release" "nishiki_sdk_wasm.wasm")
  let dst = ($out_dir | path join $"($name).wasm")
  ^wasm-opt -Oz --enable-simd $src -o $dst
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

  build-variant "nishiki-sdk" $dest $wasm_rustflags []
  build-variant "nishiki-diff" $dest $wasm_rustflags [--no-default-features --features diff]
}
