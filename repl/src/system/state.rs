use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    pub collection_id: Option<String>,
    pub collection_name: Option<String>,
    pub card_id: Option<String>,
    /// The card last edited or pulled from the web: what `edit` and `yank` use when nothing is being edited.
    pub selected_id: Option<String>,
    /// Ids of the collections opened, most recent first.
    pub recent: Vec<String>,
}

pub const RECENT_LIMIT: usize = 20;

pub struct Store {
    home: PathBuf,
    file: PathBuf,
}

impl Store {
    pub fn new(home: &Path) -> Self {
        Store {
            home: home.to_path_buf(),
            file: home.join("state.json"),
        }
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    /// A missing or unreadable file is an empty state, not an error.
    pub fn load(&self) -> State {
        let Some(v) = std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        else {
            return State::default();
        };
        let field = |k: &str| v.get(k).and_then(Value::as_str).map(String::from);
        State {
            collection_id: field("collection_id"),
            collection_name: field("collection_name"),
            card_id: field("card_id"),
            selected_id: field("selected_id"),
            recent: v
                .get("recent")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default(),
        }
    }

    pub fn save(&self, state: &State) -> Result<(), String> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
        }
        let body = json!({
            "collection_id": state.collection_id,
            "collection_name": state.collection_name,
            "card_id": state.card_id,
            "selected_id": state.selected_id,
            "recent": state.recent,
        });
        let partial = self.file.with_extension("json.partial");
        std::fs::write(&partial, body.to_string())
            .map_err(|e| format!("writing {}: {e}", partial.display()))?;
        std::fs::rename(&partial, &self.file).map_err(|e| format!("saving {}: {e}", self.file.display()))
    }
}

impl State {
    pub fn touch_recent(&mut self, id: &str) {
        self.recent.retain(|r| r != id);
        self.recent.insert(0, id.to_string());
        self.recent.truncate(RECENT_LIMIT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("anki-repl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn round_trips() {
        let dir = temp_dir("state-roundtrip");
        let store = Store::new(&dir);
        let state = State {
            collection_id: Some("c1".into()),
            collection_name: Some("Rust".into()),
            card_id: None,
            selected_id: Some("c2".into()),
            recent: vec!["c1".into(), "c0".into()],
        };
        store.save(&state).unwrap();
        assert_eq!(store.load(), state);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_or_garbage_file_is_empty_state() {
        let dir = temp_dir("state-garbage");
        let store = Store::new(&dir);
        assert_eq!(store.load(), State::default());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("state.json"), "not json").unwrap();
        assert_eq!(store.load(), State::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
