# Sourced by the guest scripts with the request's path as their first argument.
set -Eeuo pipefail

REQUEST_PATH="$1"
NODE_FOLDER="$HOME/.local/share/greybel-vm/node"
DOTNET_FOLDER="$HOME/.dotnet"
CARGO_FOLDER="$HOME/.cargo/bin"

# The request's value at a dotted path, or nothing.
read_request() {
  python3 -c '
import json, sys
value = json.load(open(sys.argv[1], encoding="utf-8-sig"))
for key in sys.argv[2].split("."):
    value = value.get(key) if isinstance(value, dict) else None
sys.stdout.write("" if value is None else str(value))
' "$REQUEST_PATH" "$1"
}

# The request's variables as NAME=VALUE, separated by NUL characters.
read_request_environment() {
  python3 -c '
import json, sys
variables = json.load(open(sys.argv[1], encoding="utf-8-sig")).get("environment") or {}
sys.stdout.write("\0".join(f"{name}={value}" for name, value in variables.items()))
' "$REQUEST_PATH"
}

# The request's list at a key, separated by NUL characters.
read_request_list() {
  python3 -c '
import json, sys
sys.stdout.write("\0".join(json.load(open(sys.argv[1], encoding="utf-8-sig")).get(sys.argv[2]) or []))
' "$REQUEST_PATH" "$1"
}

# The request's crates of tools.toml as <name>@<version>, each ended by a NUL character for `read -d ''`.
read_request_cargo_tools() {
  python3 -c '
import json, sys
tools = (json.load(open(sys.argv[1], encoding="utf-8-sig")).get("toolchain") or {}).get("cargo") or {}
sys.stdout.write("".join(f"{name}@{version}\0" for name, version in tools.items()))
' "$REQUEST_PATH"
}

write_status() {
  printf '{"stage":"%s","code":%d}' "$1" "$2" > "$(read_request status)"
}

LOG_PATH="$(read_request log)"
mkdir -p "$(dirname "$LOG_PATH")"
exec >> "$LOG_PATH" 2>&1

enter_build_environment() {
  export PATH="$CARGO_FOLDER:$NODE_FOLDER/bin:$DOTNET_FOLDER:$PATH"
  export DOTNET_ROOT="$DOTNET_FOLDER"
  export DOTNET_CLI_TELEMETRY_OPTOUT=1
  export CARGO_INCREMENTAL=0
  # Debug info is most of a build folder's size; panics still name their location.
  export CARGO_PROFILE_DEV_DEBUG=0
  export CARGO_PROFILE_TEST_DEBUG=0
  export RUST_BACKTRACE=1
  # Ubuntu's /tmp is a memory file system of half the memory; temporary files go to the disk, as on Windows.
  export TMPDIR="$HOME/.cache/greybel-vm/tmp"
  mkdir -p "$TMPDIR"

  local variable
  while IFS= read -r -d '' variable; do
    if [ -n "$variable" ]; then export "${variable?}"; fi
  done < <(read_request_environment; printf '\0')
}
