#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

DOTNET="${DOTNET:-dotnet}"
ALL_RIDS=(osx-arm64 osx-x64 linux-x64 linux-arm64 win-x64 win-arm64)

detect_host_rid() {
    local os arch
    case "$(uname -s)" in
        Darwin*) os=osx ;;
        Linux*) os=linux ;;
        MINGW* | MSYS* | CYGWIN*) os=win ;;
        *) echo "unknown OS: $(uname -s)" >&2; exit 1 ;;
    esac
    local machine
    machine="$(uname -m)"
    # Git for Windows' tools are x64 programs, so on ARM64 Windows `uname -m` says x86_64; `uname -s` ends in -ARM64.
    if [[ "$os" == win && "$(uname -s)" == *-ARM64 ]]; then
        machine=arm64
    fi
    case "$machine" in
        arm64 | aarch64) arch=arm64 ;;
        x86_64 | amd64) arch=x64 ;;
        *) echo "unknown architecture: $machine" >&2; exit 1 ;;
    esac
    echo "$os-$arch"
}

if [[ "${1:-}" == --host-rid ]]; then
    detect_host_rid
    exit 0
fi

if [[ $# -eq 0 ]]; then
    rids=("$(detect_host_rid)")
elif [[ "$1" == all ]]; then
    rids=("${ALL_RIDS[@]}")
else
    rids=("$@")
fi

for rid in "${rids[@]}"; do
    echo "==> $rid"
    publish_dir="src/obj/publish/$rid"
    "$DOTNET" publish src/MonoRegex.csproj -c Release -r "$rid" -o "$publish_dir" --nologo -v quiet
    mkdir -p "dist/$rid"
    for library in "$publish_dir"/{libMonoRegex.dylib,libMonoRegex.so,MonoRegex.dll}; do
        if [[ -f "$library" ]]; then
            cp "$library" "dist/$rid/"
            echo "    dist/$rid/$(basename "$library")"
        fi
    done
done
