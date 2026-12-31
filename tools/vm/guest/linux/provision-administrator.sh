source "$(dirname "$0")/common.sh"

trap 'write_status command $?' ERR

# Ubuntu's packages (24.04 and later) for building the repository and running VS Code, Chromium and .NET without a
# desktop. .NET needs ICU, whose package names its version.
export DEBIAN_FRONTEND=noninteractive
apt-get update --quiet
icu="$(apt-cache search --names-only '^libicu[0-9]+$' | awk '{ print $1 }' | sort --version-sort | tail -n 1)"
apt-get install --yes --quiet --no-install-recommends \
  build-essential clang pkg-config git curl ca-certificates xz-utils python3 xvfb \
  "$icu" libnss3 libatk1.0-0t64 libatk-bridge2.0-0t64 libcups2t64 libdrm2 libxkbcommon0 libxcomposite1 \
  libxdamage1 libxfixes3 libxrandr2 libgbm1 libasound2t64 libpango-1.0-0 libcairo2 libgtk-3-0t64 libsecret-1-0 \
  libxss1 libxshmfence1 libgl1 libegl1 fonts-liberation

write_status command 0
