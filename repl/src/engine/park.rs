//! Park mode: resources stay local until `apply`, so abandoned parks leave no orphans on the server.
//! Items live in `<home>/park/NNNN.json` (+ `NNNN.png` for images).

use crate::engine::fields;
use crate::system::clipboard::{Clip, Clipboard};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub enum Payload {
    Text(String),
    Image(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParkItem {
    pub payload: Payload,
    pub title: String,
    /// Language for a snippet, alt text for an image.
    pub second: Option<String>,
    pub description: Option<String>,
}

impl ParkItem {
    pub fn kind(&self) -> &'static str {
        match self.payload {
            Payload::Text(_) => "text",
            Payload::Image(_) => "image",
        }
    }

    pub fn size(&self) -> String {
        match &self.payload {
            Payload::Text(t) => {
                let lines = t.lines().count().max(1);
                format!("{lines} line{}", if lines == 1 { "" } else { "s" })
            }
            Payload::Image(png) => format!("{} KB", png.len().div_ceil(1024)),
        }
    }
}

pub struct ParkStore {
    dir: PathBuf,
}

impl ParkStore {
    pub fn new(home: &Path) -> Self {
        ParkStore {
            dir: home.join("park"),
        }
    }

    fn json_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|e| e == "json"))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        files
    }

    pub fn add(&self, item: &ParkItem) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("creating {}: {e}", self.dir.display()))?;
        let next = self
            .json_files()
            .iter()
            .filter_map(|p| p.file_stem()?.to_str()?.parse::<u32>().ok())
            .max()
            .map_or(1, |m| m + 1);
        let stem = format!("{next:04}");
        let mut meta = json!({
            "kind": item.kind(),
            "title": item.title,
            "second": item.second,
            "description": item.description,
        });
        match &item.payload {
            Payload::Text(code) => meta["code"] = json!(code),
            Payload::Image(png) => {
                let file = self.dir.join(format!("{stem}.png"));
                std::fs::write(&file, png).map_err(|e| format!("writing {}: {e}", file.display()))?;
            }
        }
        let file = self.dir.join(format!("{stem}.json"));
        std::fs::write(&file, meta.to_string()).map_err(|e| format!("writing {}: {e}", file.display()))
    }

    pub fn list(&self) -> Result<Vec<(PathBuf, ParkItem)>, String> {
        self.json_files()
            .into_iter()
            .map(|p| self.read(&p).map(|item| (p, item)))
            .collect()
    }

    fn read(&self, json_file: &Path) -> Result<ParkItem, String> {
        let text = std::fs::read_to_string(json_file)
            .map_err(|e| format!("reading {}: {e}", json_file.display()))?;
        let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", json_file.display()))?;
        let optional = |k: &str| v[k].as_str().map(String::from);
        let payload = match v["kind"].as_str() {
            Some("text") => Payload::Text(optional("code").unwrap_or_default()),
            Some("image") => {
                let png = json_file.with_extension("png");
                Payload::Image(std::fs::read(&png).map_err(|e| format!("reading {}: {e}", png.display()))?)
            }
            other => return Err(format!("{}: unknown kind {other:?}", json_file.display())),
        };
        Ok(ParkItem {
            payload,
            title: optional("title").unwrap_or_default(),
            second: optional("second"),
            description: optional("description"),
        })
    }

    pub fn remove(&self, json_file: &Path) -> Result<(), String> {
        let _ = std::fs::remove_file(json_file.with_extension("png"));
        std::fs::remove_file(json_file).map_err(|e| format!("removing {}: {e}", json_file.display()))
    }
}

pub fn list_text(items: &[(PathBuf, ParkItem)]) -> String {
    if items.is_empty() {
        return "nothing parked".into();
    }
    let width = items.len().to_string().len();
    let title_width = items
        .iter()
        .map(|(_, i)| i.title.chars().count())
        .max()
        .unwrap_or(0);
    items
        .iter()
        .enumerate()
        .map(|(n, (_, item))| {
            let pad = " ".repeat(title_width - item.title.chars().count());
            format!(
                "{:>width$} {:<5} {}{pad}  {}",
                n + 1,
                item.kind(),
                item.title,
                item.size()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn drop_nth(store: &ParkStore, arg: Option<&str>) -> Result<String, String> {
    let n: usize = arg
        .and_then(|a| a.parse().ok())
        .ok_or("usage: drop <n> (see list)")?;
    let items = store.list()?;
    let (path, item) = n
        .checked_sub(1)
        .and_then(|i| items.get(i))
        .ok_or_else(|| format!("no parked item {n} ({} parked)", items.len()))?;
    store.remove(path)?;
    Ok(format!("dropped {n} {}", item.title))
}

pub struct ParkSession {
    store: Rc<ParkStore>,
    clipboard: Rc<dyn Clipboard>,
    pending: Option<Clip>,
    last_language: Option<String>,
}

impl ParkSession {
    pub fn new(store: Rc<ParkStore>, clipboard: Rc<dyn Clipboard>) -> Self {
        ParkSession {
            store,
            clipboard,
            pending: None,
            last_language: None,
        }
    }

    /// `park 2`, followed by what the pending paste is and what to answer.
    pub fn label(&self) -> String {
        match &self.pending {
            None => format!("park {}", self.count()),
            Some(clip) => {
                let hint = if matches!(clip, Clip::Text(_)) {
                    "title ; lang ; desc"
                } else {
                    "title ; alt ; desc"
                };
                format!("park {} [{}] {hint}", self.count(), clip.preview())
            }
        }
    }

    pub fn awaiting_input(&self) -> bool {
        self.pending.is_some()
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn read_clipboard(&mut self) -> Result<(), String> {
        match self.clipboard.read()? {
            Clip::Empty => Err("clipboard is empty".into()),
            clip => {
                self.pending = Some(clip);
                Ok(())
            }
        }
    }

    pub fn drop_nth(&self, n: usize) -> Result<String, String> {
        drop_nth(&self.store, Some(&n.to_string()))
    }

    fn count(&self) -> usize {
        self.store.list().map(|l| l.len()).unwrap_or(0)
    }

    pub fn pending(&self) -> Option<&Clip> {
        self.pending.as_ref()
    }

    pub fn submit(&mut self, line: &str) -> Result<String, String> {
        self.submit_fields(fields::parse(line))
    }

    pub fn submit_fields(&mut self, fields: fields::Fields) -> Result<String, String> {
        let clip = self.pending.clone().ok_or("nothing pending")?;
        let fields::Fields {
            title,
            second,
            description,
        } = fields;
        if title.is_empty() {
            return Err("title is required (empty line cancels)".into());
        }
        let (payload, second) = match clip {
            Clip::Text(code) => (Payload::Text(code), second.or_else(|| self.last_language.clone())),
            Clip::Image { png, .. } => (Payload::Image(png), second),
            Clip::Empty => return Err("nothing pending".into()),
        };
        let item = ParkItem {
            payload,
            title,
            second: second.clone(),
            description,
        };
        self.store.add(&item)?;
        self.pending = None;
        if item.kind() == "text" {
            self.last_language = second;
        }
        Ok(format!(
            "parked {} [{}] {}",
            self.count(),
            item.kind(),
            item.title
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::clipboard::Fake as FakeClipboard;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("anki-repl-park-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn text(title: &str, code: &str) -> ParkItem {
        ParkItem {
            payload: Payload::Text(code.into()),
            title: title.into(),
            second: Some("rust".into()),
            description: None,
        }
    }

    #[test]
    fn store_round_trips_text_and_images_in_park_order() {
        let home = dir("roundtrip");
        let store = ParkStore::new(&home);
        assert_eq!(store.list().unwrap(), vec![]);
        let image = ParkItem {
            payload: Payload::Image(vec![1, 2, 3]),
            title: "diagram".into(),
            second: None,
            description: Some("d".into()),
        };
        store.add(&text("one", "a\nb")).unwrap();
        store.add(&image).unwrap();
        store.add(&text("three", "c")).unwrap();
        let items: Vec<ParkItem> = store.list().unwrap().into_iter().map(|(_, i)| i).collect();
        assert_eq!(items, vec![text("one", "a\nb"), image, text("three", "c")]);
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn removing_keeps_order_and_new_items_go_last() {
        let home = dir("remove");
        let store = ParkStore::new(&home);
        for t in ["a", "b", "c"] {
            store.add(&text(t, t)).unwrap();
        }
        let first = store.list().unwrap()[0].0.clone();
        store.remove(&first).unwrap();
        store.add(&text("d", "d")).unwrap();
        let titles: Vec<String> = store.list().unwrap().into_iter().map(|(_, i)| i.title).collect();
        assert_eq!(titles, ["b", "c", "d"]);
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn list_text_and_drop() {
        let home = dir("drop");
        let store = ParkStore::new(&home);
        assert_eq!(list_text(&[]), "nothing parked");
        store.add(&text("alpha", "x\ny")).unwrap();
        store
            .add(&ParkItem {
                payload: Payload::Image(vec![0; 2048]),
                title: "pic".into(),
                second: None,
                description: None,
            })
            .unwrap();
        assert_eq!(
            list_text(&store.list().unwrap()),
            "1 text  alpha  2 lines\n2 image pic    2 KB"
        );
        assert_eq!(drop_nth(&store, Some("1")).unwrap(), "dropped 1 alpha");
        assert_eq!(
            drop_nth(&store, Some("5")).unwrap_err(),
            "no parked item 5 (1 parked)"
        );
        assert!(drop_nth(&store, None).unwrap_err().contains("usage"));
        assert_eq!(store.list().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(home);
    }

    fn session(name: &str, clip: Clip) -> (ParkSession, Rc<ParkStore>, PathBuf) {
        let home = dir(name);
        let store = Rc::new(ParkStore::new(&home));
        let s = ParkSession::new(store.clone(), Rc::new(FakeClipboard::new(clip)));
        (s, store, home)
    }

    #[test]
    fn park_session_stashes_with_one_line_and_counts() {
        let (mut s, store, home) = session("session", Clip::Text("fn a() {}".into()));
        assert_eq!(s.label(), "park 0");
        s.read_clipboard().unwrap();
        assert_eq!(s.label(), "park 0 [text 1 line] title ; lang ; desc");
        assert_eq!(s.submit("first ; rust"), Ok("parked 1 [text] first".to_string()));
        s.read_clipboard().unwrap();
        assert_eq!(s.submit("second"), Ok("parked 2 [text] second".to_string()));
        let items = store.list().unwrap();
        assert_eq!(
            items[1].1.second.as_deref(),
            Some("rust"),
            "language carries over"
        );
        assert_eq!(s.label(), "park 2");
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn park_session_cancel_empty_clipboard_missing_title_and_drop() {
        let (mut s, store, home) = session("session2", Clip::Empty);
        assert_eq!(s.read_clipboard(), Err("clipboard is empty".to_string()));
        let (mut s2, _, _) = session("session3", Clip::Text("x".into()));
        s2.read_clipboard().unwrap();
        assert!(s2.submit(" ; rust").unwrap_err().contains("title is required"));
        assert!(s2.awaiting_input());
        s2.cancel();
        assert!(!s2.awaiting_input());

        store.add(&text("only", "x")).unwrap();
        assert_eq!(s.drop_nth(1), Ok("dropped 1 only".to_string()));
        let _ = std::fs::remove_dir_all(home);
    }
}
