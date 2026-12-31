source "$(dirname "$0")/common.sh"

repository="$(read_request repository)"
stage=sync

finish() {
  write_status "$stage" "$1"
  exit "$1"
}

trap 'finish $?' ERR

enter_build_environment

if [ ! -d "$repository/.git" ]; then
  mkdir -p "$repository"
  git -C "$repository" init --quiet
fi

rm -f "$repository/.git/index.lock"

bundle="$(read_request sync.bundle)"
reference="$(read_request sync.reference)"
commit="$(read_request sync.commit)"
if [ -n "$bundle" ]; then
  git -C "$repository" fetch --quiet --force "$bundle" "$reference:$reference"
fi

git -C "$repository" checkout --quiet --detach --force "$commit"
git -C "$repository" clean -fdq
echo "vm: synced $commit"

mapfile -d '' arguments < <(read_request_list command)
if [ "${#arguments[@]}" -eq 0 ]; then
  finish 0
fi

stage='command'
trap - ERR
cd "$repository/$(read_request directory)" || finish 1
echo "vm: ${arguments[*]}"

# VS Code and the browser tests need a display; processes `prlctl exec` starts have none.
if [ -z "${DISPLAY:-}" ] && command -v xvfb-run > /dev/null; then
  arguments=(xvfb-run --auto-servernum "${arguments[@]}")
fi

code=0
"${arguments[@]}" || code=$?
echo "vm: exit code $code"
finish "$code"
