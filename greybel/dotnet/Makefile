DOTNET ?= dotnet

ASSETS_RUST := $(abspath ../../assets/rs)
# Downloaded class database and font files.
UTIL_CACHE := $(abspath ../../target/greyhack-util)

MESSAGE_HOOK = greyhack-message-hook/src
BROWSER = greyhack-browser/src
MESSAGE_HOOK_PROXY = greyhack-message-hook-proxy
UTIL = $(DOTNET) run --project greyhack-util/src --

CONTRACTS = ../contracts
# `typeport commit` records an update that only adds messages as a new minor, any other change as a new major.
PROTOCOL_FOLDER = $(abspath ../../protocols/greyhack)
PROTOCOL = $(PROTOCOL_FOLDER)/model.protocol
TYPEPORT ?= typeport

.PHONY: all
all: message-hook

.PHONY: message-hook
message-hook: message-hook-bepinex5 message-hook-bepinex6

.PHONY: message-hook-bepinex5
message-hook-bepinex5:
	$(DOTNET) build $(MESSAGE_HOOK) --configuration Release-BepInEx5

.PHONY: message-hook-bepinex6
message-hook-bepinex6:
	$(DOTNET) build $(MESSAGE_HOOK) --configuration Release-BepInEx6

.PHONY: browser
browser:
	$(DOTNET) build $(BROWSER) --configuration Release-BepInEx5
	$(DOTNET) build $(BROWSER) --configuration Release-BepInEx6

.PHONY: browser-debug
browser-debug:
	$(DOTNET) build $(BROWSER) --configuration Debug-BepInEx5
	$(DOTNET) build $(BROWSER) --configuration Debug-BepInEx6

.PHONY: message-hook-debug
message-hook-debug:
	$(DOTNET) build $(MESSAGE_HOOK) --configuration Debug-BepInEx5
	$(DOTNET) build $(MESSAGE_HOOK) --configuration Debug-BepInEx6

# Protocol.g.cs is written by `typeport generate cs` from the repository root.
.PHONY: contracts
contracts: extract generate

GAME_DATA = $${GREY_HACK_DATA:-$$(if [ -d "$${GREY_HACK_PATH}/Grey Hack.app" ]; then echo "$${GREY_HACK_PATH}/Grey Hack.app/Contents/Resources/Data"; else echo "$${GREY_HACK_PATH}/Grey Hack_Data"; fi)}

.PHONY: extract
extract:
	@managed="$${GREY_HACK_MANAGED_PATH:-$(GAME_DATA)/Managed}"; \
	$(UTIL) extract "$$managed/Assembly-CSharp.dll" --output $(CONTRACTS)

.PHONY: assets
assets:
	@$(UTIL) assets "$(GAME_DATA)" \
		--world $(ASSETS_RUST)/greyhack-world-assets \
		--text-mesh $(ASSETS_RUST)/greyhack-text-mesh-assets \
		--cache $(UTIL_CACHE)

.PHONY: generate
generate:
	@mkdir -p $(PROTOCOL_FOLDER)
	$(UTIL) generate --contracts $(CONTRACTS) --output $(PROTOCOL)
	$(TYPEPORT) commit $(PROTOCOL_FOLDER)

# The proxy is tested by greyhack-message-hook-client's tests with the feature `dotnet`.
.PHONY: test
test:
	$(DOTNET) test --solution greyhack-util/GreyHackUtil.slnx
	$(DOTNET) test --project greyhack-test-support/tests

# The game itself is tested by greyhack-message-hook-client's tests with the feature `game`.
.PHONY: test-message-hook
test-message-hook:
	$(DOTNET) test --solution greyhack-message-hook/GreyHackMessageHook.slnx

.PHONY: clean
clean:
	$(DOTNET) clean $(MESSAGE_HOOK) --configuration Release-BepInEx5
	$(DOTNET) clean $(MESSAGE_HOOK) --configuration Release-BepInEx6
	$(DOTNET) clean $(BROWSER) --configuration Release-BepInEx5
	$(DOTNET) clean $(BROWSER) --configuration Release-BepInEx6
	$(DOTNET) clean greyhack-util/GreyHackUtil.slnx
	$(DOTNET) clean $(MESSAGE_HOOK_PROXY)/src
	$(DOTNET) clean greyhack-test-support/GreyHackTestSupport.slnx

.PHONY: help
help:
	@echo "Targets:"
	@echo "  message-hook           - Release builds of the plugin for BepInEx 5 and 6 (default)"
	@echo "  message-hook-bepinex5  - GreyHackMessageHook5.dll"
	@echo "  message-hook-bepinex6  - GreyHackMessageHook.dll"
	@echo "  message-hook-debug     - Debug builds for BepInEx 5 and 6"
	@echo "  browser                - Release builds of the browser plugin for BepInEx 5 and 6"
	@echo "  browser-debug          - Debug builds of the browser plugin"
	@echo "  contracts              - extract + generate (after a game update)"
	@echo "  extract                - Read $(CONTRACTS)/game.bundle from the game's Assembly-CSharp.dll"
	@echo "  assets                 - Read the game's world data and terminal text assets into the assets crates' bundles"
	@echo "  generate               - Write the duplex protocol of the messages from $(CONTRACTS)"
	@echo "  test                   - greyhack-util (incl. generated files up to date) and greyhack-test-support tests"
	@echo "  test-message-hook      - Plugin tests against the installed game's assemblies (needs GREY_HACK_PATH)"
	@echo "  clean                  - Clean build output"
