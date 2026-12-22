use anki_repl::backend::http::UreqTransport;
use anki_repl::cli;
use anki_repl::engine::commands::Engine;
use anki_repl::system::state::Store;
use anki_repl::system::{clipboard, config};
use anki_repl::tui;
use std::io::IsTerminal;

const USAGE: &str = "usage: anki-repl [--url <base-url>] [command...]
  --url   backend base URL (default: $ANKI_API or http://localhost:8090)
  command run it and exit, e.g. `anki-repl ls` (`anki-repl help` lists them); without one, the full-screen UI opens
  $ANKI_WEB web app origin (default http://localhost:3000), $ANKI_REPL_HOME state dir (default ~/.anki-repl)";

fn main() {
    if let Err(e) = real_main() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let mut args = std::env::args().skip(1).peekable();
    while let Some(arg) = args.peek() {
        match arg.as_str() {
            "-h" | "--help" => return Err(USAGE.into()),
            "--url" => {
                args.next();
                let value = args
                    .next()
                    .ok_or_else(|| format!("--url needs a value\n{USAGE}"))?;
                // SAFETY: single-threaded at startup, before anything reads the environment.
                unsafe { std::env::set_var("ANKI_API", value) };
            }
            _ => break,
        }
    }
    let line: Vec<String> = args.collect();
    let mut engine = Engine::new(
        UreqTransport::new(&config::api_url()),
        Store::new(&config::home_dir()),
        std::rc::Rc::new(clipboard::System),
    );
    if !line.is_empty() {
        cli::one_shot(&mut engine, &line)
    } else if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        tui::run(engine)
    } else {
        Err(format!(
            "the full-screen UI needs a terminal; give a command instead\n{USAGE}"
        ))
    }
}
