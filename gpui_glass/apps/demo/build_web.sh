#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
trunk build --release
WASM_OPT="${WASM_OPT:-$HOME/Library/Caches/dev.trunkrs.trunk/wasm-opt-version_131/bin/wasm-opt}"
if [[ -x "$WASM_OPT" ]]; then
  WASM=$(find dist-web -maxdepth 1 -name '*_bg*.wasm' | head -n 1)
  "$WASM_OPT" -Oz \
    --strip-debug --strip-dwarf --strip-producers \
    --enable-bulk-memory --enable-bulk-memory-opt \
    --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types \
    --enable-multivalue --enable-simd --enable-threads \
    --enable-exception-handling --enable-tail-call \
    --enable-extended-const --enable-relaxed-simd \
    "$WASM" -o "$WASM.tmp"
  mv "$WASM.tmp" "$WASM"
fi
ls -lh dist-web/*.wasm

# Comparison page: the real GLISSE capture next to the live reference screen.
cp compare/compare.html compare/glisse-reference.png dist-web/
