#!/usr/bin/env bash
# Usage: split-tasks.sh "<key>..." <reman test arguments>...
# Prints the `--task` arguments for every task of `reman test <arguments>` except those named by a key, which other
# jobs run. Fails unless both selections together are exactly the tasks of `reman test <arguments>`.
set -euo pipefail

read -r -a keys <<<"$1"
shift

# Fails when reman does, instead of selecting no tasks.
list() {
  local plan
  plan=$(reman test "$@" --dry-run)
  grep '^== ' <<<"$plan" || true
}

all_tasks=$(list "$@") || exit 1
key_arguments=()
for key in "${keys[@]}"; do
  key_arguments+=(--task "$key")
done
key_tasks=$(list "$@" "${key_arguments[@]}") || exit 1
other_names=$(sed -n 's/^== .*: \([^ ]*\) (.*)$/\1/p' <<<"$all_tasks" | grep -vxF -f <(printf '%s\n' "${keys[@]}") | sort -u || true)
arguments=""
other_tasks=""

for name in $other_names; do
  arguments="$arguments --task $name"
done

if [ -n "$arguments" ]; then
  # shellcheck disable=SC2086
  other_tasks=$(list "$@" $arguments) || exit 1
fi

{
  echo "Tasks named ${keys[*]}:"
  echo "${key_tasks:-  none}"
  echo "Other tasks:"
  echo "${other_tasks:-  none}"
} >&2

if [ "$(sort <<<"$all_tasks")" != "$(printf '%s\n%s\n' "$key_tasks" "$other_tasks" | sed '/^$/d' | sort)" ]; then
  echo "::error::The tasks named ${keys[*]} and the others are not all tasks of reman test $*" >&2
  diff <(sort <<<"$all_tasks") <(printf '%s\n%s\n' "$key_tasks" "$other_tasks" | sed '/^$/d' | sort) >&2 || true
  exit 1
fi

echo "$arguments"
