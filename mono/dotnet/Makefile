DOTNET ?= dotnet

REGEX = mono-regex
FIXTURES = mono-fixtures

.PHONY: all
all: regex

.PHONY: regex
regex:
	DOTNET="$(DOTNET)" ./$(REGEX)/build.sh $(RIDS)

.PHONY: fixtures
fixtures:
	DOTNET="$(DOTNET)" ./$(FIXTURES)/run.sh

.PHONY: clean
clean:
	$(DOTNET) clean $(REGEX)/src
	$(DOTNET) clean $(FIXTURES)/src

.PHONY: help
help:
	@echo "Targets:"
	@echo "  regex [RIDS=...]       - Native regex library into $(REGEX)/dist/<rid>/ (default)"
	@echo "  fixtures               - mono-number/mono-string/mono-dictionary fixtures from the game's runtime"
	@echo "  clean                  - Clean build output"
