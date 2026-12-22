.DEFAULT_GOAL := help
.PHONY: help all check linux windows clean

help: ## Show this help
	@printf '\n\033[1mUsage:\033[0m make \033[36m<target>\033[0m\n\n'
	@awk -F ':.*## ' '/^[a-z]+:.*## / { printf "  \033[36m%-10s\033[0m %s\n", $$1, $$2 }' $(MAKEFILE_LIST)
	@printf '\n'

all: linux windows ## Build Linux and Windows binaries
check: ## Run format, lint, test and coverage gates
linux: ## Build Linux x86_64 binaries into dist/linux
windows: ## Build Windows x86_64 binaries into dist/windows

linux: TRIPLE := x86_64-unknown-linux-gnu
windows: TRIPLE := x86_64-pc-windows-gnu
windows: EXE := .exe

linux windows:
	docker buildx build --build-arg TRIPLE=$(TRIPLE) --build-arg EXE=$(EXE) --output type=local,dest=dist/$@ .

check:
	docker buildx build --target check --progress plain --output type=cacheonly .

clean: ## Remove dist/linux and dist/windows
	rm -rf dist/linux dist/windows
