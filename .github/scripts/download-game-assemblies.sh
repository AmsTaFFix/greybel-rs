#!/usr/bin/env bash
# Usage: download-game-assemblies.sh <folder>
set -euo pipefail

: "${GREY_HACK_ASSEMBLY_KEY:?}"

folder=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl --fail --silent --show-error --location --output "$work/assemblies.enc" \
  https://greybel-assets.fra1.digitaloceanspaces.com/ci/game-assemblies.tar.enc
openssl enc -d -aes-256-cbc -pbkdf2 -iter 600000 -pass env:GREY_HACK_ASSEMBLY_KEY \
  -in "$work/assemblies.enc" -out "$work/assemblies.tar"
mkdir -p "$folder"
tar -xf "$work/assemblies.tar" -C "$folder"
