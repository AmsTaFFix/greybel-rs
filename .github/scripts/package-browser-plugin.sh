#!/usr/bin/env bash
# Usage: package-browser-plugin.sh <version> <platform> <native-folder> <output-folder>
#   native-folder: the bridge, the renderer and Ultralight's libraries, resources/ and ultralight-licenses/ (see
#   release.yml).
# The plugin's Release builds for BepInEx 5 and 6 must exist below greybel/dotnet/greyhack-browser/src/bin.
set -euo pipefail

version=$1
platform=$2
native=$3
output=$4
build=greybel/dotnet/greyhack-browser/src/bin
root=$(mktemp -d)

mkdir -p "$output"

for major in 5 6; do
  case $major in
    5) assembly=GreyHackBrowser5 ;;
    6) assembly=GreyHackBrowser ;;
  esac

  name="greyhack-browser-$version-$platform-bepinex$major"
  plugin="$root/$name/BepInEx/plugins/GreyHackBrowser"
  dlls="$build/Release-BepInEx$major/BepInEx$major/netstandard2.1"

  mkdir -p "$plugin"
  cp "$dlls/$assembly.dll" "$dlls/HtmlAgilityPack.dll" "$plugin/"
  cp -R "$native/." "$plugin/"
  # Workflow artifacts lose the executable bit.
  if [ -f "$plugin/greyhack-browser-renderer" ]; then
    chmod +x "$plugin/greyhack-browser-renderer"
  fi
  cp LICENSE "$plugin/"
  (cd "$root/$name" && zip -qr -X "$name.zip" BepInEx)
  mv "$root/$name/$name.zip" "$output/"
  echo "$output/$name.zip"
done

rm -rf "$root"
