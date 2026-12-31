#!/usr/bin/env bash
# Usage: download-ultralight.sh <windows-x64|linux-x64|macos-x64|macos-arm64> <folder>
set -euo pipefail

version=2.0.0-beta.3
platform=$1
folder=$2

case "$platform" in
  windows-x64) sha256=2f35c93cfe898c960225eea9e8135594e7aca1617c4efdb94e9de1319b881994 ;;
  linux-x64) sha256=edc7b3ed7c353c869a38b0810efccada889cf3c9c9e4daa8e44747d2a6a82b0d ;;
  macos-x64) sha256=afa54a71e807be6a9588fe70cc7a2af59e544a599d2421c6c19eb6efe505ea0b ;;
  macos-arm64) sha256=48be6b4788e1f6df8dcdf748aa0c2f67ff0fd84608e32d1e97549124b115feb8 ;;
  *)
    echo "unknown platform $platform" >&2
    exit 1
    ;;
esac

# The archives use compression methods p7zip lacks: 7-Zip's own 7zz, or 7z on Windows, extracts them.
extractor=$(command -v 7zz || command -v 7z)
archive=$(mktemp -d)/ultralight.7z

curl --fail --silent --show-error --location --output "$archive" \
  "https://ultralig.ht/api/v1/sdk/download?platform=$platform&version=$version"

if command -v shasum > /dev/null; then
  echo "$sha256  $archive" | shasum -a 256 -c > /dev/null
else
  echo "$sha256  $archive" | sha256sum -c > /dev/null
fi

mkdir -p "$folder"
"$extractor" x -y -bso0 -o"$folder" "$archive"
rm -f "$archive"
