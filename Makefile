# node/pnpm are only real on PATH inside an interactive nvm-aware shell (see ~/.zshrc);
# `make` runs a plain sh, so source nvm directly instead of relying on that.
WITH_NODE := . "$$HOME/.nvm/nvm.sh" && nvm use default >/dev/null &&

setup:
	@test -f .env || cp .env.example .env
	docker compose up -d
	@echo "Waiting for postgres to be ready..."
	@until docker exec $$(docker compose ps -q postgres) pg_isready; do \
		sleep 1; \
	done
	cd web && $(WITH_NODE) pnpm install

dev:
	mprocs

test:
	./gradlew test

build:
	./gradlew build

# Share the web app (port 3000) with your other tailnet devices over HTTPS.
# Vite listens on IPv6 only, hence [::1]. The frontend must run without
# VITE_API_BASE_URL / VITE_WS_URL, or the other device's browser calls its own localhost.
start-tailscale:
	tailscale serve --bg 'http://[::1]:3000'

stop-tailscale:
	tailscale serve --https=443 off
