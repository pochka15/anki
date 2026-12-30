# anki-repl

Terminal UI and one-shot commands for the anki backend.

```bash
make start                    # full-screen UI; backend: $ANKI_API or http://localhost:8090
make start ARGS="ls"          # one-shot command (`help` lists them), non-zero exit on failure
make install                  # anki-repl into ~/.cargo/bin
```

## Keys for the rare things

`?` shows or hides the key hints at the bottom. `2` focuses the REPL under the cards, `esc` or `ctrl+[` goes back. `tab` takes the dimmed completion, and three
letters of a command are enough. `ctrl+w`, `ctrl+2`
or `option+backspace` deletes a word, `ctrl+u` the line, in every input.

| Command             | What                                                                             |
|---------------------|----------------------------------------------------------------------------------|
| `park`              | stash the clipboard through a form (previewed first; same as `ctrl+v`, only while no card is edited) |
| `unpark [n\|title]` | insert one parked resource into the card being edited, or all of them when bare (needs one `$$` each)        |
| `cp-path`           | copy the bridge file path                                                        |

## For AI agents

`show`, `set`, `patch`, `attach`, `rm`, `mv`, `sort`, `find`, `import`, `new-collection`, `set-resource` and `cards --json` work on the collection and
card the TUI has open (`state.json`), without starting an edit session; `-c <name>` picks another collection and
`--json` answers as data. `log` and `undo` reverse them (`~/.anki-repl/agent-log.jsonl`, the last 200). `anki-repl help` lists them; see the anki-cards skill for how an agent should use them.

`patch` is for small edits: `{"ops":[...]}` on stdin with `replace` (old/new), `insert` (a line before/after a
text) and `append` ops on the question or answer of any number of cards. Every op is checked against the server's
texts first, and if one does not fit nothing is saved; `--dry-run` only shows the diff. A replace that removes a
`[[name]]` or `$$` needs `"drop_refs": true`, and the card being edited is refused. `anki-repl help patch` shows the format.

`patch` and `set` link a `[[name]]` that has no resource yet by uploading the file of that name from the bulk
resources directory. A name the edit adds must have such a file, or nothing is saved; one that was already in the text
only gets a warning. `--allow-missing` saves the others too, for text such as bash `[[ -f x ]]`. `attach <card> <file>` uploads a file from any path and appends its `[[name]]` to the answer
(`--field question`). `--dry-run` shows what would be uploaded. `undo` removes the link again; the uploaded file stays
in storage.

Environment: `ANKI_API`, `ANKI_WEB` (default `http://localhost:3000`), `ANKI_REPL_HOME` (default `~/.anki-repl`),
`ANKI_TOKEN`.

Save the bridge file in your editor before pasting a resource: the server rewrites it. VS Code and IntelliJ reload it
when it has no unsaved edits; vim needs `set autoread`.
