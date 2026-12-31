#!/bin/sh
# Installs the greybel CLI and its toolchain on macOS and Linux.
# Usage: curl -fsSL https://raw.githubusercontent.com/ayecue/greybel-rs/main/install.sh | sh
set -eu

print_usage() {
  cat <<EOF
Installs greybel into a folder and its programs into the toolchain store.
Running it again replaces greybel with the newest or the selected release.

Usage: install.sh [--dir DIR] [--version VERSION] [--target TARGET]

  --dir DIR          folder for greybel (GREYBEL_INSTALL_DIR, default ~/.local/bin)
  --version VERSION  release to install (GREYBEL_VERSION, default the newest)
  --target TARGET    release target, such as x86_64-unknown-linux-musl
                     (GREYBEL_TARGET, default detected)
  -h, --help         show this help

GREYBEL_TOOLCHAINS selects another toolchain store.
EOF
}

fail() {
  echo "install.sh: $*" >&2
  exit 1
}

# The gnu builds need glibc 2.28.
has_compatible_glibc() {
  glibc_version=$(getconf GNU_LIBC_VERSION 2>/dev/null | sed -n 's/^glibc \([0-9]*\)\.\([0-9]*\).*/\1 \2/p')
  glibc_major=${glibc_version% *}
  glibc_minor=${glibc_version#* }
  [ -n "$glibc_version" ] && { [ "$glibc_major" -gt 2 ] || { [ "$glibc_major" -eq 2 ] && [ "$glibc_minor" -ge 28 ]; }; }
}

detect_target() {
  case $(uname -m) in
    x86_64 | amd64) architecture=x86_64 ;;
    arm64 | aarch64) architecture=aarch64 ;;
    *) fail "no release for the $(uname -m) architecture" ;;
  esac

  case $(uname -s) in
    Darwin)
      # A shell under Rosetta reports x86_64 on Apple silicon.
      if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null)" = 1 ]; then
        architecture=aarch64
      fi
      echo "$architecture-apple-darwin"
      ;;
    Linux)
      if has_compatible_glibc; then echo "$architecture-unknown-linux-gnu"; else echo "$architecture-unknown-linux-musl"; fi
      ;;
    *) fail "no release for $(uname -s); see https://github.com/ayecue/greybel-rs/releases" ;;
  esac
}

download_file() {
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 -o "$2" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$2" "$1"
  else
    fail "curl or wget is required"
  fi
}

compute_sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d ' ' -f 1
  else
    fail "sha256sum or shasum is required"
  fi
}

# Read release JSON without jq; object nesting distinguishes equal keys in different objects.
# PATH is dot-separated, such as `assets.<target>`; an empty PATH selects the root object.
read_json_field() {
  tr -d ' \t\r\n' <"$1" | sed 's/{/{,/g; s/}/,}/g' | tr ',' '\n' | awk -v target_path="$2" -v key="\"$3\":" '
    /\{$/ {
      name = $0; sub(/^"/, "", name); sub(/"?:?\{$/, "", name); depth++
      path[depth] = depth < 2 ? "" : depth == 2 ? name : path[depth - 1] "." name
      next
    }
    /^\}$/ { depth--; next }
    path[depth] == target_path && index($0, key) == 1 { value = substr($0, length(key) + 1); gsub(/"/, "", value); print value; exit }'
}

# Defer execution until the download finishes so a truncated curl | sh stream cannot run a partial script.
main() {
  release_feed=${GREYBEL_RELEASE_FEED:-https://greybel-assets.fra1.digitaloceanspaces.com/releases/greybel}
  install_dir=${GREYBEL_INSTALL_DIR:-$HOME/.local/bin}
  version=${GREYBEL_VERSION:-}
  target=${GREYBEL_TARGET:-}

  while [ $# -gt 0 ]; do
    case $1 in
      --dir) [ $# -gt 1 ] || fail "--dir needs a folder"; install_dir=$2; shift ;;
      --version) [ $# -gt 1 ] || fail "--version needs a version"; version=$2; shift ;;
      --target) [ $# -gt 1 ] || fail "--target needs a target"; target=$2; shift ;;
      -h | --help) print_usage; exit 0 ;;
      *) fail "unknown option $1; see --help" ;;
    esac
    shift
  done

  if [ -z "$target" ]; then
    target=$(detect_target)
  fi

  temp_dir=$(mktemp -d 2>/dev/null || mktemp -d -t greybel)
  trap 'rm -rf "$temp_dir"' EXIT
  trap 'exit 1' HUP INT TERM

  if [ -n "$version" ]; then
    version=${version#v}
    download_file "$release_feed/$version/release.json" "$temp_dir/release.json" || fail "greybel $version isn't published"
  else
    download_file "$release_feed/latest.json" "$temp_dir/release.json" || fail "can't read $release_feed/latest.json"
  fi

  version=$(read_json_field "$temp_dir/release.json" "" version)
  archive_url=$(read_json_field "$temp_dir/release.json" "assets.$target" url)
  release_sha256=$(read_json_field "$temp_dir/release.json" "assets.$target" sha256)
  if [ -z "$archive_url" ] || [ -z "$release_sha256" ]; then
    fail "greybel ${version:-release} has no $target archive"
  fi

  echo "Downloading greybel $version for $target"
  download_file "$archive_url" "$temp_dir/greybel.tar.gz" || fail "can't download $archive_url"
  actual_sha256=$(compute_sha256 "$temp_dir/greybel.tar.gz")
  [ "$actual_sha256" = "$release_sha256" ] || fail "SHA-256 mismatch for $archive_url: expected $release_sha256, got $actual_sha256"

  tar -xzf "$temp_dir/greybel.tar.gz" -C "$temp_dir"
  release_dir="$temp_dir/greybel-$version-$target"
  [ -x "$release_dir/greybel" ] || fail "the archive has no greybel-$version-$target/greybel"

  # greybel copies the programs beside it into the toolchain store.
  # Redirect greybel stdin so it cannot consume the script from a curl | sh stream.
  doctor_report=$("$release_dir/greybel" doctor --json </dev/null) || fail "greybel doctor failed"
  case $doctor_report in
    *'"install-toolchain"'*)
      toolchain_output=$("$release_dir/greybel" doctor --fix install-toolchain --yes </dev/null) ||
        fail "greybel couldn't install its toolchain"
      printf '%s\n' "$toolchain_output" | sed -n 's/^Installed greybel [^ ]* in /Installed its toolchain in /p'
      ;;
    *) echo "greybel $version is already in the toolchain store" ;;
  esac

  mkdir -p "$install_dir"
  cp "$release_dir/greybel" "$install_dir/.greybel.$$"
  mv -f "$install_dir/.greybel.$$" "$install_dir/greybel"
  echo "Installed $("$install_dir/greybel" --version </dev/null) in $install_dir/greybel"

  case :$PATH: in
    *:"$install_dir":*) ;;
    *) echo "Add $install_dir to PATH, for example: export PATH=\"$install_dir:\$PATH\"" ;;
  esac
}

main "$@"
