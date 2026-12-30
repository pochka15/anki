---
name: anki-cards
description: Author and stage Anki flashcards for the local anki app — either into the collection currently open in the app, or as a batch of new collections. Use when the user asks to "make some anki cards", "add cards about X", or "create a few new anki collections about X, Y, Z".
---

# Anki cards

Generates flashcard JSON for the local anki app (backend at `API_BASE`,
default `http://localhost:8090`) and stages it where the app already knows
to look, so the user just opens the app and sees the cards ready to import.
This skill never calls the collection/card-creation API directly — it only
ever writes local files (plus one small "announce" call for Mode B),
mirroring exactly what a human does through the UI.

## Card JSON schema

```json
{
  "cards": [
    { "questionText": "...", "answerText": "..." }
  ]
}
```

- Use `\n` for line breaks inside `questionText`/`answerText`.
- Avoid markdown syntax — cards are rendered as plain text.
- Reference a bulk resource (image/diagram) with `[[resource_name]]` (no
  file extension) in either field. A referenced resource must actually
  exist in the bulk-resources directory (see Diagrams below) or the import
  will show it as missing.

## Before generating any cards

Ask the user (unless their request already makes it obvious):

- **Mix of card types** — pure recall/theory vs. practice/testable ("can I
  actually apply this, not just recite it") — and roughly what balance
  between the two.
- **Language** — what language the cards should be written in, if not
  clearly implied by the conversation.

Default to at least 5 cards unless told otherwise. Each card should be
unique and cover a distinct point.

## Code snippets and diffs (when a card is about code)

Import turns every non-image file in the bulk-resources directory into a
code block: the file name (no extension) is the `[[reference]]`, and the
**file extension is the language**. Do not paste code into the card text;
write it as a file and reference it.

1. Find the directory: `curl {API_BASE}/api/resources/bulk-dir-path`.
2. Write the snippet there with an extension that names its language:
   `query.sql`, `pool.py`, `deploy.yml`, `build.sh`, `view.tsx`.
3. A **diff or patch** must use the `.diff` (or `.patch`) extension. It is
   then shown as a diff: `+` lines highlighted, `-` lines in red. Use
   unified format with only the few relevant lines of context.
4. Reference it from the card with `[[name]]`. Keep one snippet short
   enough to read on one screen; split long code across cards.

A file without an extension (or an unlisted language) is shown as plain
text. Highlighting exists for bash, css, diff, html, javascript, json, jsx,
markdown, python, sql, tsx, typescript, yaml.

## Diagrams (optional — only when a visual genuinely helps)

1. Check whether `mmdc` (mermaid-cli) is installed: `mmdc --version`. If
   it's missing, skip diagrams entirely and mention once that you could add
   them if the user installs `mmdc`.
2. If available, find where to save the generated image:
   ```
   curl {API_BASE}/api/resources/bulk-dir-path
   ```
   returns `{ "path": "..." }`. Write a small `.mmd` mermaid source and
   render it into that directory:
   ```
   mmdc -i diagram.mmd -o {bulk-dir-path}/diagram-name.svg
   ```
   Reference it from card content as `[[diagram-name]]` (no extension).
3. **Style**: keep diagrams simple — few nodes/boxes, minimal on-diagram
   text. Put explanatory detail in the card's question/answer text, not
   crammed into the diagram itself. A diagram should orient, not explain.

## Fixing, moving and finding cards (the `anki-repl` CLI)

Use this when cards already exist: you notice a card is wrong, the user asks
to move, re-sort or find cards. The user works in the `anki-repl` TUI, so
the **collection and card it has open are the default target**; the commands
below never change that and never start an edit session. Add `--json` to read
results as data; `anki-repl help --json` lists every command.

```
anki-repl cards --json            # full cards of the open collection (ids, texts, resourceLinks)
anki-repl show [card] --json      # one card with its resources (default: the card selected in the TUI)
anki-repl find <text> --json      # across all collections (-c <name> limits it)
anki-repl patch --dry-run < ops.json          # small edits to one or many cards (see below); shows the diff only
anki-repl patch < ops.json                    # ... and saves them
anki-repl set <card> --q "..." --a "..."      # rewrite a whole text; or --q-file/--a-file <path>, "-" is stdin
anki-repl attach <card> <file>                # add an image or code file (any path) to a card; --field question
anki-repl set-resource <name> --code-file f   # replace a code/diff resource of the selected card
anki-repl mv <card>... --to <collection>      # to the end of another collection
anki-repl sort <card>...                      # these first, in this order; the rest follow; -c <name> for another collection
anki-repl rm <card>... --yes                  # without --yes it only lists what it would delete
anki-repl import < cards.json                 # same JSON schema as above, into the open collection
anki-repl import --to <name> < cards.json     # ... or into another one, the TUI keeps its collection
anki-repl new-collection <name> --parent <p>  # create a collection (--json prints it, --open makes it the open one)
anki-repl log                                 # what set/patch/attach/rm/mv/sort/import changed, newest first
anki-repl undo [n]                            # reverse entry n (default: the latest)
```

- Address cards by **id prefix** (8 characters from `cards --json`), not by
  position: positions shift after a delete or a move. A number of up to three
  digits is a position in the open collection.
- If the user has the card open in the edit session, `set` goes through the
  bridge file so their editor reloads it; `patch`, `rm` and `mv` refuse that
  card until they run `done` in the TUI.
- Every `set`, `patch`, `attach`, `rm`, `mv`, `sort` and `import` is logged with the cards as
  they were, also across sessions. `undo` reverses one; it refuses a card
  that was changed again afterwards unless you pass `--force`. An undone `rm`
  recreates the card with a **new id**. Tell the user that `anki-repl undo`
  can revert what you did, and use it when asked to take something back.
- Still repeat the old text in your reply when you change or delete a card.
- Only `rm` what is clearly a mistake (a duplicate, a card you created wrongly).
  Say which ids you changed, deleted or moved.
- To load a whole set yourself instead of staging it: `new-collection "<name>"
  --parent <parent> --json`, then `import --to "<name>"`. `ls --json` shows
  each collection's `parentId`, so check that the parent resolves to the one
  you mean. `undo` on a new collection deletes it only while it is still empty.
- `import` fails before creating anything when a `[[name]]` file is missing
  from the bulk resources directory.

### Editing part of a card: `patch`

Prefer `patch` over `set` when you change a sentence, add a line or fix a few
cards: you send only the change, not the whole text, and a JSON file avoids
shell quoting. Write the ops to a file (or pipe them on stdin):

```json
{"ops": [
  {"card": "0a636312", "op": "replace", "field": "answer", "old": "exact text", "new": "its replacement"},
  {"card": "0a636312", "op": "insert",  "field": "answer", "before": "exact text", "text": "a new line"},
  {"card": "0a636312", "op": "insert",  "field": "answer", "after": "exact text",  "text": "a new line"},
  {"card": "9ec9f8fe", "op": "append",  "field": "question", "text": "a new last line"}
]}
```

- `field` is `question` or `answer`. Ops run in order, each on the result of
  the ones before, against the text **as the server has it** (read it with
  `show <card> --json` first and copy `old`/`before`/`after` from it exactly).
- `old`, `before` and `after` must occur **exactly once** in the field; give
  more of the surrounding text when a phrase repeats. `replace` is verbatim;
  `insert` and `append` add a line of their own (no `\n` needed).
- If any op does not fit, **nothing is saved** and the error names the op;
  fix that op and run the whole patch again.
- A `replace` that removes a `[[name]]` or `$$` is refused; add
  `"drop_refs": true` to that op only when removing it is the point.
- Run with `--dry-run` first when the change is not trivial; `--json` gives
  the before and after texts. One `patch` is one log entry: `undo` reverses
  all its cards together. If the server fails midway, the error says which
  cards were saved and `undo <n>` reverses exactly those.
- Use `set` when you rewrite most of a text.

### Adding a picture or code file to an existing card

Never recreate a card to add a file: its id and position would change.

- A file anywhere on disk (a screenshot, say): `anki-repl attach <card> <file>`.
  It uploads the file and appends `[[file name without extension]]` to the
  answer (`--field question` for the question). Rename the file first if its
  name is unclear or the card already has a resource of that name.
- To put it at a particular place in the text, save the file in the bulk
  resources directory and add `[[name]]` with `patch` (or `set`), which
  uploads and links it. A new `[[name]]` with no file there fails and saves
  nothing; an unlinked one that was already in the text is linked if its file
  exists and only warned about otherwise. `--dry-run` shows what would be
  uploaded.
- Brackets that are not a reference, such as bash `[[ -f x ]]` or C++
  `[[nodiscard]]`, need `--allow-missing` on `patch` or `set`. Check the
  warning it prints: it also lets a mistyped `[[name]]` through.
- A card being edited in the TUI is refused: ask the user to run `done`.
- Check with `show <card> --json`: the file is in `resources`.

## Mode A — stage cards for the collection currently open in the app

1. Discover the staging file:
   ```
   curl {API_BASE}/api/bridge-file
   ```
   returns `{ "path": "...", "content": "..." }`: the *bridge file*, whose path the
   user sets in the app under Settings.
2. Tell the user that path before writing to it.
3. Generate the cards per the preferences above and write the JSON
   (overwriting any existing content) to that path.
4. Tell the user: open that collection's page in the app — the staged
   cards are auto-detected within a couple of seconds and ready to review
   and import from there.

## Mode B — bulk-create several new collections

1. Pick a directory under `~/Desktop/anki/` by convention, e.g.
   `~/Desktop/anki/bulk-import/<topic-or-timestamp>/`.
2. **Tell the user this directory before creating anything in it** — give
   them the chance to redirect it elsewhere.
3. Create the directory. For each requested collection/topic, write one
   `<Collection Name>.json` file (schema above) — the filename becomes the
   suggested collection name in the UI, editable there.
4. Announce the batch to the backend so the app can offer to load it:
   ```
   curl -X POST {API_BASE}/api/cards/bulk-import-batch \
     -H 'Content-Type: application/json' \
     -d '{"timestamp": "<now, ISO-8601>", "dir": "<absolute directory path>"}'
   ```
5. Tell the user: open `/chat` in the app → "Bulk-create collections from
   JSON files" — a suggestion banner will offer to load everything from
   that directory ("Load all"). They review/adjust the suggested names and
   parent collection, then click "Create collections".

Only one batch is remembered by the backend at a time (in-memory, cleared
on backend restart) — re-announcing overwrites the previous one.
