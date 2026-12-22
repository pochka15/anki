use std::path::PathBuf;

pub const DEFAULT_API: &str = "http://localhost:8090";
pub const DEFAULT_WEB: &str = "http://localhost:3000";

pub fn api_url() -> String {
    std::env::var("ANKI_API").unwrap_or_else(|_| DEFAULT_API.into())
}

pub fn web_url() -> String {
    std::env::var("ANKI_WEB").unwrap_or_else(|_| DEFAULT_WEB.into())
}

pub fn home_dir() -> PathBuf {
    match std::env::var_os("ANKI_REPL_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".anki-repl"),
    }
}
