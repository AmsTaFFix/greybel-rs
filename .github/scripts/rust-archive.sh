#!/usr/bin/env bash
# Runs the Rust `integration` tasks from one build.
#
# Usage:
#   rust-archive.sh build <folder> [<reman test arguments>...]  compiles each selected task into a nextest archive
#   rust-archive.sh cargo <folder> <slice>/<count> [<reman test arguments>...]
#                                                               builds each task and runs a slice of its tests that
#                                                               call Cargo
#   rust-archive.sh run <folder> <slice>/<count>                runs a slice of the other tests from the archives
#
# <folder> holds one <n>.tar.zst per task and `tasks`, one line `<n> <workspace> <has cargo tests> <arguments>` per
# task, where <arguments> are its nextest arguments.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD

# These packages' tests invoke Cargo and require the target folder used for their build.
cargo_packages='greybel-daemon-server|greybel-doctor|greybel-mcp|greybel-runtime-client|greybel-test-support|greybel-cli|greybel-doctor-stdio'
cargo_tests="binary_id(/^($cargo_packages)::/)"

mode=$1
folder=$(mkdir -p "$2" && cd "$2" && pwd)
shift 2

plan() {
  local plan n=0 header line workspace command arguments packages has_cargo_tests
  plan=$(reman test unit integration --language rust "$@" --task integration --dry-run)
  echo "$plan"
  : > "$folder/tasks"
  while IFS= read -r header && IFS= read -r line; do
    n=$((n + 1))
    workspace=$(sed -n 's/^== .*(\(.*\))$/\1/p' <<<"$header")
    command=${line#\$ }
    case "$command" in
      "cargo nextest run "*) ;;
      *) echo "::error::$header runs \`$command\` instead of cargo nextest run" >&2; exit 1 ;;
    esac
    arguments=$(sed 's/^cargo nextest run //; s/ --no-tests=[a-z]*//' <<<"$command")
    case " $arguments " in
      *" --workspace "*)
        packages=$(cargo metadata --no-deps --format-version 1 --manifest-path "$workspace/Cargo.toml" \
          | jq -r '.packages[].name') ;;
      *) packages=$(grep -oE '(-p|--package) [^ ]+' <<<"$arguments" | cut -d' ' -f2) ;;
    esac
    has_cargo_tests=$(grep -qxE "$cargo_packages" <<<"$packages" && echo true || echo false)
    echo "$n $workspace $has_cargo_tests $arguments" >> "$folder/tasks"
  done < <(grep -A1 '^== ' <<<"$plan" | grep -v '^--$')
  cat "$folder/tasks"
}

case "$mode" in
  build)
    plan "$@"
    while read -r n workspace has_cargo_tests arguments; do
      echo "== $workspace: cargo nextest archive $arguments"
      (cd "$workspace" && eval "cargo nextest archive $arguments --zstd-level 9 --zstd-long --archive-file '$folder/$n.tar.zst'" \
        < /dev/null)
    done < "$folder/tasks"
    ;;

  cargo)
    slice=$1
    shift
    plan "$@"
    status=0
    while read -r n workspace has_cargo_tests arguments; do
      [ "$has_cargo_tests" = true ] || continue
      echo "== $workspace: slice $slice of the tests that call Cargo"
      (cd "$workspace" && eval "cargo nextest run $arguments --no-tests=warn --partition 'slice:$slice' -E '$cargo_tests'" \
        < /dev/null) || status=1
    done < "$folder/tasks"
    exit "$status"
    ;;

  run)
    slice=$1
    mkdir -p target/tmp
    status=0
    while read -r n workspace has_cargo_tests arguments; do
      filter=()
      [ "$has_cargo_tests" = true ] && filter=(-E "not $cargo_tests")
      echo "== $workspace: slice $slice of $arguments"
      # Tests read compile-time paths such as CARGO_TARGET_TMPDIR, so extract archives at the original target path.
      (cd "$workspace" && cargo nextest run --archive-file "$folder/$n.tar.zst" --workspace-remap "$root/$workspace" \
        --extract-to "$root" --extract-overwrite --no-tests=warn --partition "slice:$slice" ${filter[@]+"${filter[@]}"} < /dev/null) || status=1
    done < "$folder/tasks"
    exit "$status"
    ;;

  *)
    echo "usage: rust-archive.sh build|cargo|run <folder> ..." >&2
    exit 2
    ;;
esac
