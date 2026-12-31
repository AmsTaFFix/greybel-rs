#!/usr/bin/env bash
# Usage: build-wasm.sh <crate> [<package>]
# Builds <crate>'s WebAssembly as its package's Vite builds do, into <target>/wasm/bindgen/<profile>/<crate>: the
# release build, and the test build when the package's tests use one. With <package>, also builds greybel/ts/<package>
# and the packages it depends on.
set -euo pipefail
cd "$(dirname "$0")/../.."

crate=$1
package=${2:-}
bindgen=${CARGO_TARGET_DIR:-$PWD/target}/wasm/bindgen

# greybel/ts links common/ts's packages, so common/ts is installed first.
pnpm --dir common/ts install
pnpm --dir greybel/ts install

# Vite reads the imported packages' builds.
pnpm --dir greybel/ts --filter "$crate^..." run --if-present build
pnpm --dir "greybel/ts/$crate" exec vite build
if jq -e '.scripts.test // "" | contains("vite build --mode test")' "greybel/ts/$crate/package.json" > /dev/null; then
  pnpm --dir "greybel/ts/$crate" exec vite build --mode test
fi

if [ -n "$package" ]; then
  WASM_PREBUILT="$bindgen" pnpm --dir greybel/ts --filter "$package..." run --if-present build
fi

# WASM_PREBUILT reads release builds from optimized.wasm.
rm -f "$bindgen"/release/*/index_bg.wasm
