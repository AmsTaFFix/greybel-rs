source "$(dirname "$0")/common.sh"

# What test runs start: the repository's programs, .NET, Node, VS Code, browsers and Xvfb. Process names, not command
# lines, since this script's own path names the repository.
pattern='^(greybel|greyhack|dotnet|node|code|chrome|Xvfb|cargo-nextest)'
pgrep --euid "$(id -u)" --list-name "$pattern" | sed 's/^/vm: ending /' || true
pkill --euid "$(id -u)" --signal KILL "$pattern" || true

write_status command 0
