#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "$0")" && pwd)"
game="${GREY_HACK_PATH:-$HOME/Library/Application Support/Steam/steamapps/common/Grey Hack}"
contents="$game/Grey Hack.app/Contents"
if [ ! -d "$contents" ]; then
    echo "run.sh: the macOS game is not at $game (set GREY_HACK_PATH)" >&2
    exit 1
fi

"${DOTNET:-dotnet}" build "$script_dir/src/MonoFixtures.csproj" --configuration Release --nologo --verbosity quiet
program="$script_dir/src/bin/Release/net472/MonoFixtures.exe"

work_dir="$(mktemp -d)"
trap 'rm -rf "$work_dir"' EXIT
"${CC:-cc}" -O2 -o "$work_dir/game-mono" "$script_dir/host/game-mono.c"

mkdir "$work_dir/managed"
for assembly in mscorlib System System.Core; do
    cp "$contents/Resources/Data/Managed/$assembly.dll" "$work_dir/managed/"
done
ln -s "$contents/Frameworks" "$work_dir/lib"

"$work_dir/game-mono" "$contents/Frameworks/libmonobdwgc-2.0.dylib" "$work_dir/managed" \
    "$contents/MonoBleedingEdge/etc" "$program"
