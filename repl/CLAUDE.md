# anki-repl

Front-ends: `tui/` (opens when no command is given) and `cli/` (one-shot commands: `dispatch` maps argv to `Engine`
methods, errors exit non-zero). Both only call `engine::commands::Engine`.

- `engine/commands.rs`: the commands, each returning `Result<String, Failure>`. `Failure::NeedsTakeover` is the
  refusal a front-end can repeat with a flag. A new command is a method here, a match arm
  and a `HELP` row in `cli/mod.rs`, and a key in `tui/app/keys.rs`.
- `engine/agent.rs`: the agent commands; `engine/patch.rs` the `patch` ops; `engine/undo.rs` and `ledger.rs` reverse them.
- `engine/insert.rs`, `engine/park.rs`: the insert and park flows as plain structs (`park.rs` also holds the on-disk
  `ParkStore`); `resources.rs`, `card_file.rs`, `fields.rs`, `link.rs` are small helpers.
- `backend/`: `client.rs` and `http.rs`, behind a `Transport` trait; tests use `client::fake::Fake`, never the network.
- `system/`: clipboard, `~/.anki-repl/state.json`, env config.
- `tui/`: `app/` state and keys (`mod.rs` state and dispatch, `keys.rs`, `form.rs` paste form, `picker.rs`, `park.rs`, `repl.rs` bottom-panel commands,
  `tests.rs`), `ui/` drawing (`mod.rs` plus one file per area), `text.rs` status helpers.
- When a controller in `../src/main/kotlin/lev1/lev2/anki` changes, check the commands that call it.
