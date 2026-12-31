#!/usr/bin/env bash
# Usage: download-artifacts.sh <folder> <pattern>
# Downloads the run's artifacts whose names match <pattern> into <folder>. Each attempt has a time limit, since a
# download sometimes stalls, and a failed attempt is retried.
# Requires GH_TOKEN.
set -euo pipefail

folder=$1
pattern=$2
download=$(mktemp -d)
limit=()
# macOS runners have no timeout.
if command -v timeout > /dev/null; then limit=(timeout 300); fi

for attempt in 1 2 3; do
  rm -rf "$download"
  mkdir -p "$download"
  if ${limit[@]+"${limit[@]}"} gh run download "$GITHUB_RUN_ID" --repo "$GITHUB_REPOSITORY" --pattern "$pattern" --dir "$download"; then
    mkdir -p "$folder"
    # gh puts each artifact in a folder named after it.
    for artifact in "$download"/*/; do
      cp -R "$artifact." "$folder/"
    done
    du -sh "$download"/*/
    exit 0
  fi
  echo "::warning::Attempt $attempt to download the artifacts $pattern failed"
  sleep 15
done

echo "::error::The artifacts $pattern could not be downloaded"
exit 1
