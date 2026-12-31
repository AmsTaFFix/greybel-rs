#!/usr/bin/env bash
# Usage: upload-game-assemblies.sh [managed-folder]
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)

if [ -f "$root/.env.local" ]; then
  set -a
  # shellcheck source=/dev/null
  . "$root/.env.local"
  set +a
fi

: "${SPACES_KEY:?}" "${SPACES_SECRET:?}" "${GREY_HACK_ASSEMBLY_KEY:?}"

managed=${1:-}

if [ -z "$managed" ]; then
  if [ -n "${GREY_HACK_MANAGED_PATH:-}" ]; then
    managed=$GREY_HACK_MANAGED_PATH
  elif [ -d "${GREY_HACK_PATH:?set GREY_HACK_PATH or pass the Managed folder}/Grey Hack.app" ]; then
    managed="$GREY_HACK_PATH/Grey Hack.app/Contents/Resources/Data/Managed"
  else
    managed="$GREY_HACK_PATH/Grey Hack_Data/Managed"
  fi
fi

assemblies=(Assembly-CSharp.dll OSA.dll Unity.TextMeshPro.dll UnityEngine.UI.dll)
url=https://greybel-assets.fra1.digitaloceanspaces.com/ci/game-assemblies.tar.enc
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

tar -cf "$work/assemblies.tar" -C "$managed" "${assemblies[@]}"
openssl enc -aes-256-cbc -pbkdf2 -iter 600000 -salt -pass env:GREY_HACK_ASSEMBLY_KEY \
  -in "$work/assemblies.tar" -out "$work/upload.enc"
curl --fail --silent --show-error \
  --aws-sigv4 'aws:amz:us-east-1:s3' --user "$SPACES_KEY:$SPACES_SECRET" \
  --header 'x-amz-acl: public-read' --header 'Content-Type: application/octet-stream' \
  --upload-file "$work/upload.enc" "$url"

mkdir "$work/check"
bash "$root/.github/scripts/download-game-assemblies.sh" "$work/check"

for assembly in "${assemblies[@]}"; do
  if ! cmp --silent "$managed/$assembly" "$work/check/$assembly"; then
    echo "$url doesn't decrypt to $managed/$assembly" >&2
    exit 1
  fi
done

echo "uploaded $url: ${assemblies[*]} from $managed"
