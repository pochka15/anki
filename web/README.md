# Anki web

## Minimal setup (what to configure)

### 1. Backend config (repo root `.env`)

```env
# Spring Boot API port (default is 8090)
SERVER_PORT=8090

# File used for local card edit sync
LOCAL_FILE_PATH=/absolute/path/to/.anki-edit.md

# Directory used by backend for bulk resources
BULK_RESOURCES_DIR=/absolute/path/to/bulk-resources
```

### 2. Frontend config (`web/.env`)

```env
# HTTP API base URL
VITE_API_BASE_URL=http://localhost:8090

# WebSocket sync endpoint
VITE_WS_URL=ws://localhost:8090/ws/sync
```

### 3. Frontend port

- Default dev port is `3000` (see `web/package.json` -> `vite dev --port 3000`).
- If needed, run with a different port:

```zsh
pnpm dev -- --port 5173
```

That is enough for a new clone: set these values once, then run backend + frontend.
