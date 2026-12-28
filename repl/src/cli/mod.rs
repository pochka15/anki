mod args;

use crate::backend::http::Transport;
use crate::engine::agent::Texts;
use crate::engine::commands::{Engine, Failure};
use std::io::Read;

const HELP: &[(&str, &str, &str)] = &[
    (
        "ls",
        "[text]",
        "list collections, only those with text in the name (--json)",
    ),
    (
        "open",
        "<name|id>",
        "set the current collection (part of the name is enough)",
    ),
    (
        "cards",
        "",
        "numbered cards of the current collection (--json: every field, for agents; -c <name> picks another collection)",
    ),
    (
        "add",
        "[question]",
        "add a card at the end and start editing it (--takeover)",
    ),
    (
        "edit",
        "[n|id]",
        "start editing card n (1-based) or the current one (--takeover)",
    ),
    ("done", "", "stop editing"),
    ("path", "", "copy the edit file path"),
    ("list", "", "numbered parked resources"),
    ("drop", "<n>", "remove parked resource n"),
    (
        "apply",
        "[n]",
        "insert parked resource n (default 1) into the card being edited",
    ),
    ("yank", "", "copy the web link of the current card"),
    (
        "pull",
        "",
        "select the collection and card of a web link on the clipboard",
    ),
    (
        "show",
        "[card]",
        "question, answer and resources of a card; default: the one the TUI selected (--json)",
    ),
    (
        "set",
        "[card]",
        "change a card: --q/--a text or --q-file/--a-file path (- is stdin), --dry-run; new [[name]] files are linked from the bulk dir (--allow-missing saves names without a file); the card being edited goes via the edit file",
    ),
    ("rm", "<card>...", "delete cards, only with --yes"),
    (
        "mv",
        "<card>... --to <collection>",
        "move cards to the end of another collection",
    ),
    (
        "sort",
        "<card>...",
        "these cards first in this order, the others after them in the open collection (or -c <name>, which stays closed)",
    ),
    (
        "find",
        "<text>",
        "cards of all collections (or -c <name>) whose question or answer has the text (--json)",
    ),
    (
        "import",
        "",
        "create cards from {\"cards\":[{\"questionText\",\"answerText\"}]} on stdin into the open collection, or -c/--to <name>; [[name]] files must be in the bulk dir",
    ),
    (
        "new-collection",
        "<name> [--parent <collection>] [--open]",
        "create a collection (--json prints it); --open also makes it the open one; undo deletes it while empty",
    ),
    (
        "patch",
        "[file]",
        "replace, insert and append in several cards from JSON on stdin or a file, all or nothing; links new [[name]] files; --allow-missing, --dry-run, --json; `help patch` for the format",
    ),
    (
        "attach",
        "<card> <file>",
        "upload an image or code file from any path and append [[name]] to the answer (--field question); --dry-run",
    ),
    (
        "set-resource",
        "<name> --code-file <path>",
        "replace the code of a code resource of the selected card (- is stdin)",
    ),
    (
        "log",
        "",
        "what set, patch, attach, rm, mv, sort and import changed, newest first (--json)",
    ),
    (
        "undo",
        "[n]",
        "reverse log entry n, default the latest; --force overwrites cards changed since",
    ),
    (
        "help",
        "",
        "this list (--json); insert and park need the full-screen UI. Cards are ids (prefix) or a position up to 3 digits",
    ),
];

const PATCH_HELP: &str = r#"patch [file] [-c <collection>] [--dry-run] [--json]   reads stdin without a file

{"ops": [
  {"card": "3a1f", "op": "replace", "field": "answer", "old": "exact text", "new": "its replacement"},
  {"card": "3a1f", "op": "insert",  "field": "answer", "before": "exact text", "text": "a new line"},
  {"card": "3a1f", "op": "insert",  "field": "answer", "after": "exact text", "text": "a new line"},
  {"card": "9ec9", "op": "append",  "field": "question", "text": "a new last line"}
]}

card: id prefix, or a position in the open collection (or -c). field: question or answer.
The ops run in order, on the text as the server has it, each on the result of the ones before.
old, before and after must occur exactly once in the field; replace is verbatim, insert and append add a line.
A replace that removes a [[name]] or $$ is refused unless the op has "drop_refs": true.
A [[name]] without a resource is uploaded from the bulk dir and linked; one the ops add must have a file there,
unless you pass --allow-missing (for text such as bash `[[ -f x ]]`).
If any op does not fit, nothing is saved. A card being edited in the TUI is refused.
Each card is saved with one request and one log entry covers them all: `undo` reverses the whole patch."#;

fn help() -> String {
    let label = |(name, args, _): &(&str, &str, &str)| format!("{name} {args}").trim_end().to_string();
    let width = HELP.iter().map(|row| label(row).len()).max().unwrap_or(0);
    HELP.chunks(4)
        .map(|group| {
            group
                .iter()
                .map(|row| format!("  {:<width$}  {}", label(row), row.2))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn help_json() -> String {
    let rows: Vec<serde_json::Value> = HELP
        .iter()
        .map(|(name, args, about)| serde_json::json!({"command": name, "args": args, "about": about}))
        .collect();
    serde_json::to_string_pretty(&rows).unwrap_or_default()
}

/// The text of a flag value: a file, or stdin for `-`.
fn read_source(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| format!("reading stdin: {e}"))?;
        return Ok(text);
    }
    std::fs::read_to_string(path).map_err(|e| format!("reading {path}: {e}"))
}

/// An inline value or a file, not both; a trailing newline of a file is not part of the text.
fn text_of(inline: &Option<String>, file: &Option<String>, name: &str) -> Result<Option<String>, String> {
    match (inline, file) {
        (Some(_), Some(_)) => Err(format!("give --{name} or --{name}-file, not both")),
        (Some(text), None) => Ok(Some(text.clone())),
        (None, Some(path)) => Ok(Some(read_source(path)?.trim_end_matches('\n').to_string())),
        (None, None) => Ok(None),
    }
}

pub fn dispatch<T: Transport + 'static>(engine: &mut Engine<T>, args: &[String]) -> Result<String, Failure> {
    let Some((command, rest)) = args.split_first() else {
        return Ok(help());
    };
    let opts = args::parse(rest)?;
    let rest = &opts.words;
    let first = rest.first().map(String::as_str);
    let collection = opts.collection.as_deref();
    match command.as_str() {
        "help" | "?" if first == Some("patch") => Ok(PATCH_HELP.into()),
        "help" | "?" if opts.json => Ok(help_json()),
        "help" | "?" => Ok(help()),
        "ls" if opts.json => engine.ls_json(&rest.join(" ")),
        "ls" => engine.ls(&rest.join(" ")),
        "open" => engine.open(&rest.join(" ")),
        "cards" if opts.json => engine.cards_json(collection),
        "cards" if collection.is_some() => Err("cards -c needs --json".into()),
        "cards" => engine.list_cards(),
        "add" => engine.add(&rest.join(" "), opts.takeover),
        "edit" => engine.edit(first, opts.takeover),
        "done" => engine.done(),
        "path" => engine.path(),
        "list" => engine.list_parked(),
        "drop" => engine.drop_parked(first),
        "apply" => engine.apply(first),
        "yank" => engine.yank(),
        "pull" => engine.pull(),
        "show" => engine.show(first, collection, opts.json),
        "set" => {
            let texts = Texts {
                question: text_of(&opts.q, &opts.q_file, "q")?,
                answer: text_of(&opts.a, &opts.a_file, "a")?,
            };
            if opts.q_file.as_deref() == Some("-") && opts.a_file.as_deref() == Some("-") {
                return Err("only one of --q-file and --a-file can read stdin".into());
            }
            engine.set(
                first,
                collection,
                &texts,
                opts.allow_missing,
                opts.dry_run,
                opts.json,
            )
        }
        "attach" => engine.attach(
            first,
            rest.get(1).map(String::as_str),
            opts.field.as_deref(),
            collection,
            opts.dry_run,
            opts.json,
        ),
        "patch" => engine.patch(
            &read_source(first.unwrap_or("-"))?,
            collection,
            opts.allow_missing,
            opts.dry_run,
            opts.json,
        ),
        "log" => engine.log(opts.json),
        "undo" => engine.undo(first, opts.force),
        "rm" => engine.rm(rest, collection, opts.yes, opts.json),
        "mv" => engine.mv(rest, opts.to.as_deref(), collection, opts.json),
        "sort" => engine.sort(rest, collection, opts.json),
        "find" => engine.find(&rest.join(" "), collection, opts.json),
        "import" => engine.import(&read_source("-")?, collection.or(opts.to.as_deref()), opts.json),
        "new-collection" => {
            engine.new_collection(&rest.join(" "), opts.parent.as_deref(), opts.open, opts.json)
        }
        "set-resource" => {
            let name = first.ok_or("usage: set-resource <name> --code-file <path> [card]")?;
            let path = opts
                .code_file
                .as_deref()
                .ok_or("--code-file <path> is needed (- is stdin)")?;
            engine.set_resource(
                rest.get(1).map(String::as_str),
                collection,
                name,
                &read_source(path)?,
            )
        }
        "insert" | "park" => Err(format!("{command} needs the full-screen UI").into()),
        other => Err(format!("unknown command '{other}' (try help)").into()),
    }
}

/// Runs one command given as separate arguments.
pub fn one_shot<T: Transport + 'static>(engine: &mut Engine<T>, args: &[String]) -> Result<(), String> {
    let text = dispatch(engine, args).map_err(|e| e.to_string())?;
    if !text.is_empty() {
        println!("{text}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_groups_commands_in_fours_and_lists_each_once() {
        let text = help();
        assert_eq!(text.matches("\n\n").count(), (HELP.len() - 1) / 4);
        for (name, _, _) in HELP {
            assert_eq!(
                text.lines()
                    .filter(|l| l.split_whitespace().next() == Some(*name))
                    .count(),
                1,
                "{name}"
            );
        }
    }
}
