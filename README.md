# anki

A self-hosted, keyboard-first flashcard app for people who live in their editor.

**[Take the 2-minute tour (slides)](https://pochka15.github.io/anki/)**

- Vim-style shortcuts for browsing, studying, reordering and editing cards.
- Cards hold code with syntax and diff highlighting, images and Mermaid diagrams.
- Edit any card in your own editor: `anki-repl` opens it in the *bridge file*, which syncs back on save.
- Collections nest, and a whole collection can be scheduled for repetition (`:repeat auto`).
- Import from JSON, in bulk, or with a ready-made AI prompt.
- `repl/` is a terminal UI and CLI (also usable by AI agents) for the same data.

## Quick start

You need Docker, JDK 21 and Node with pnpm. `make dev` also needs [mprocs](https://github.com/pvolok/mprocs), and the
Makefile expects Node to come from nvm.

```bash
make setup   # starts Postgres and MinIO, installs web dependencies
make dev     # backend (port 8090) and web app (port 3000) side by side
```

Without make:

```bash
docker compose up -d
./gradlew bootRun
cd web && pnpm install && pnpm dev
```

Open <http://localhost:3000>. Two paths can be changed in Settings:

- **Bridge file** (default `~/anki/bridge.txt`): shared with your editor and agents. It holds the card you are editing,
  or cards JSON waiting to be imported.
- **Bulk resources folder** (default `~/anki/resources`): images and code files that cards reference as `[[name]]`.

## Layout

| Path    | What                                                                                      |
|---------|-------------------------------------------------------------------------------------------|
| `src/`  | Spring Boot (Kotlin) backend: PostgreSQL via Exposed, S3/MinIO for assets, WebSocket sync |
| `web/`  | React 19, Vite, TanStack Router, shadcn/ui                                                |
| `repl/` | `anki-repl`, the Rust terminal UI and CLI, see [repl/README.md](repl/README.md)           |
| `docs/` | The slide deck, published with GitHub Pages                                               |

## Tests

```bash
make test
```
