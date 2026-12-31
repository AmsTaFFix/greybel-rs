source "$(dirname "$0")/common.sh"

# Node's and .NET's major versions follow .github/workflows; pnpm, wasm-bindgen and tools.toml's crates come from the
# request, which reads them from the repository.
NODE_MAJOR=24
DOTNET_CHANNEL=10.0

trap 'write_status command $?' ERR

pnpm_version="$(read_request toolchain.pnpm)"
wasm_bindgen_version="$(read_request toolchain.wasmBindgen)"
case "$(uname -m)" in
  aarch64 | arm64) node_arch=linux-arm64 nextest_platform=linux-arm ;;
  *) node_arch=linux-x64 nextest_platform=linux ;;
esac

install_node() {
  if [ ! -x "$NODE_FOLDER/bin/node" ] || [[ "$("$NODE_FOLDER/bin/node" --version)" != "v$NODE_MAJOR."* ]]; then
    local base="https://nodejs.org/dist/latest-v$NODE_MAJOR.x"
    local name
    name="$(curl --fail --silent --show-error "$base/SHASUMS256.txt" | awk -v arch="$node_arch" '$2 ~ "-" arch ".tar.xz$" { print $2 }')"
    rm -rf "$NODE_FOLDER"
    mkdir -p "$NODE_FOLDER"
    curl --fail --silent --show-error --location "$base/$name" | tar --extract --xz --strip-components 1 --directory "$NODE_FOLDER"
  fi

  # Corepack's pnpm command picks the version of each project's `packageManager`; the global one matches it.
  if [ "$("$NODE_FOLDER/bin/pnpm" --version 2> /dev/null || true)" != "$pnpm_version" ]; then
    export COREPACK_ENABLE_DOWNLOAD_PROMPT=0
    "$NODE_FOLDER/bin/corepack" enable pnpm --install-directory "$NODE_FOLDER/bin"
    "$NODE_FOLDER/bin/corepack" install --global "pnpm@$pnpm_version"
  fi
}

# The marker tells this script's installs from others; an SDK installed some other way may lack files.
install_dotnet() {
  local marker="$DOTNET_FOLDER/.greybel-vm"
  if [ -x "$DOTNET_FOLDER/dotnet" ] && [ "$(cat "$marker" 2> /dev/null || true)" = "$DOTNET_CHANNEL" ]; then
    return
  fi

  rm -rf "$DOTNET_FOLDER"
  curl --fail --silent --show-error --location https://dot.net/v1/dotnet-install.sh |
    bash -s -- --channel "$DOTNET_CHANNEL" --install-dir "$DOTNET_FOLDER" --no-path
  echo "$DOTNET_CHANNEL" > "$marker"
}

install_rust() {
  if [ ! -x "$CARGO_FOLDER/rustup" ]; then
    curl --fail --silent --show-error --proto '=https' --tlsv1.2 https://sh.rustup.rs |
      sh -s -- -y --no-modify-path --default-toolchain stable --profile minimal
  fi

  rustup toolchain install stable --profile minimal --component clippy
  rustup toolchain install nightly --profile minimal --component rustfmt
  rustup target add wasm32-unknown-unknown --toolchain stable

  if [ ! -x "$CARGO_FOLDER/cargo-nextest" ]; then
    curl --fail --silent --show-error --location "https://get.nexte.st/latest/$nextest_platform" |
      tar --extract --gzip --directory "$CARGO_FOLDER"
  fi

  if [[ "$(wasm-bindgen --version 2> /dev/null || true)" != *"$wasm_bindgen_version"* ]]; then
    cargo install wasm-bindgen-cli --version "$wasm_bindgen_version" --locked --force
  fi

  # `cargo install` skips a crate already installed at its version.
  local crate
  while IFS= read -r -d '' crate; do
    cargo install --locked "$crate"
  done < <(read_request_cargo_tools)
}

enter_build_environment
install_node
install_dotnet
install_rust

# An assignment, unlike an argument of echo, fails the script when a tool is missing.
for tool in git clang node pnpm dotnet rustc wasm-bindgen reman typeport; do
  version="$("$tool" --version)"
  echo "vm: $tool ${version%%$'\n'*}"
done
echo "vm: cargo-nextest $(cargo-nextest nextest --version | head -n 1)"

write_status command 0
