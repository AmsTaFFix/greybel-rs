#!/usr/bin/env bash
# Usage: wasm-key.sh <crate> [<package>]
set -euo pipefail
cd "$(dirname "$0")/../.."

crate=$1
package=${2:-}

# Path dependencies across the Rust workspaces, read without resolving registry packages, besides those for targets
# other than WebAssembly.
packages=$(
  for workspace in greybel/rs text-mesh/rs mono/rs assets/rs common/rs; do
    cargo metadata --no-deps --format-version 1 --manifest-path "$workspace/Cargo.toml" | jq -c '.packages[]'
  done | jq -s --arg root "$PWD/" '
    map({
      key: .name,
      value: {
        folder: (.manifest_path | ltrimstr($root) | rtrimstr("/Cargo.toml")),
        dependencies: [.dependencies[]
          | select(.path != null and .kind != "dev" and .target != "cfg(not(target_family = \"wasm\"))")
          | .name]
      }
    }) | from_entries'
)
crates=$(jq -r --arg crate "$crate" '
  . as $packages
  | if $packages[$crate] == null then error("no crate \($crate)") else . end
  | [$crate] | until(. as $set | ([$set[], ($set[] | $packages[.].dependencies[])] | unique) == $set;
      [.[], (.[] | $packages[.].dependencies[])] | unique)
  | .[] | $packages[.].folder' <<<"$packages")

# Crates outside greybel/rs include files such as text-mesh/fonts from their top-level folders.
folders=$(sed 's|^\([^/]*\)/.*|\1|; s|^greybel$||' <<<"$crates"; grep '^greybel/rs/' <<<"$crates")

typescript=""
current=$package
while [ -n "$current" ]; do
  next=""
  for name in $current; do
    typescript="$typescript $name"
    for dependency in $(jq -r '(.dependencies // {}) + (.devDependencies // {}) | to_entries[]
        | select(.value | startswith("workspace:")) | .key' "greybel/ts/$name/package.json"); do
      case " $typescript $next " in
        *" $dependency "*) ;;
        *) next="$next $dependency" ;;
      esac
    done
  done
  current=$next
done

paths=$(
  printf '%s\n' $folders
  [ -z "$typescript" ] || printf 'greybel/ts/%s\n' $typescript
  printf '%s\n' .cargo schemas protocols common/ts greybel/rs/Cargo.toml greybel/rs/Cargo.lock \
    "greybel/ts/$crate/vite.config.ts" "greybel/ts/$crate/package.json" \
    greybel/ts/config.ts greybel/ts/package.json greybel/ts/pnpm-lock.yaml greybel/ts/pnpm-workspace.yaml \
    .github/scripts/wasm-key.sh .github/scripts/build-wasm.sh .github/workflows/wasm.yml
)

# Exclude Rust tests, benchmarks and examples, which the build does not read.
{
  rustc --version
  # shellcheck disable=SC2046
  git ls-tree -r HEAD -- $(sort -u <<<"$paths") | grep -vE '^[^	]*	([^/]+/)*rs/[^/]+/(tests|benches|examples)/'
} | sha256sum | cut -d' ' -f1
