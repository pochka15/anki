# node/pnpm are only real on PATH inside an interactive nvm-aware shell (see ~/.zshrc);
# `make` runs a plain sh, so source nvm directly instead of relying on that.
WITH_NODE := . "$$HOME/.nvm/nvm.sh" && nvm use default >/dev/null &&

check: lint format-check typecheck

lint:
	$(WITH_NODE) pnpm lint

format:
	$(WITH_NODE) pnpm format

format-check:
	$(WITH_NODE) pnpm format:check

typecheck:
	$(WITH_NODE) pnpm typecheck

build:
	$(WITH_NODE) pnpm build

dev:
	$(WITH_NODE) pnpm dev
