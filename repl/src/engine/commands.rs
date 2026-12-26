//! The commands: each returns a message or a typed failure, and keeps the current collection and card in `State`.

use crate::backend::client::Client;
use crate::backend::http::Transport;
use crate::engine::card_file;
use crate::engine::insert::InsertSession;
use crate::engine::ledger::Ledger;
use crate::engine::link;
use crate::engine::park::{self, ParkItem, ParkSession, ParkStore, Payload};
use crate::engine::resources::{self, Meta};
use crate::system::clipboard::{Clip, Clipboard};
use crate::system::config;
use crate::system::state::{State, Store};
use serde_json::{Value, json};
use std::fmt;
use std::path::Path;
use std::rc::Rc;

/// Why a command did not happen. One case is a question the UI can ask again with a flag.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// Another owner holds the edit session; repeat with `takeover`.
    NeedsTakeover {
        owner: String,
        card: String,
    },
    Message(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::NeedsTakeover { owner, card } => {
                write!(
                    f,
                    "{owner} is editing {} (--takeover to take it over)",
                    short_id(card)
                )
            }
            Failure::Message(text) => f.write_str(text),
        }
    }
}

impl From<String> for Failure {
    fn from(text: String) -> Self {
        Failure::Message(text)
    }
}

impl From<&str> for Failure {
    fn from(text: &str) -> Self {
        Failure::Message(text.to_string())
    }
}

pub struct Engine<T: Transport> {
    pub(crate) client: Rc<Client<T>>,
    clipboard: Rc<dyn Clipboard>,
    park: Rc<ParkStore>,
    store: Store,
    pub(crate) state: State,
    pub(crate) ledger: Ledger,
}

impl<T: Transport + 'static> Engine<T> {
    pub fn new(transport: T, store: Store, clipboard: Rc<dyn Clipboard>) -> Self {
        let state = store.load();
        let park = Rc::new(ParkStore::new(store.home()));
        let ledger = Ledger::new(store.home());
        Engine {
            client: Rc::new(Client::new(transport)),
            clipboard,
            park,
            store,
            state,
            ledger,
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn parked(&self) -> Result<Vec<ParkItem>, String> {
        Ok(self.park.list()?.into_iter().map(|(_, item)| item).collect())
    }

    /// Selects a card (what `edit` and `yank` use) without starting an edit session.
    pub fn select_card(&mut self, card_id: &str) {
        self.state.selected_id = Some(card_id.to_string());
        self.save_state();
    }

    pub(crate) fn save_state(&self) {
        if let Err(e) = self.store.save(&self.state) {
            eprintln!("{e}");
        }
    }

    pub fn collections(&self) -> Result<Vec<Value>, String> {
        let body = self.client.get("/api/collections", &[])?;
        Ok(body["items"]
            .as_array()
            .ok_or("unexpected response: no items")?
            .clone())
    }

    pub fn ls(&self, filter: &str) -> Result<String, Failure> {
        let needle = filter.to_lowercase();
        let items: Vec<Value> = self
            .collections()?
            .into_iter()
            .filter(|c| name_of(c).to_lowercase().contains(&needle))
            .collect();
        if items.is_empty() {
            return Ok(if filter.is_empty() {
                "no collections".into()
            } else {
                format!("no collection matches '{filter}'")
            });
        }
        let width = items
            .iter()
            .map(|c| name_of(c).chars().count())
            .max()
            .unwrap_or(0);
        Ok(items
            .iter()
            .map(|c| {
                let name = name_of(c);
                let pad = " ".repeat(width - name.chars().count());
                format!("{name}{pad}  {}", short_id(c["id"].as_str().unwrap_or("")))
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// An id prefix, an exact name, or a unique part of a name (case-insensitive).
    pub(crate) fn find_collection(&self, query: &str) -> Result<Value, Failure> {
        if query.is_empty() {
            return Err("usage: open <name|id>".into());
        }
        let items = self.collections()?;
        let q = query.to_lowercase();
        let by = |pred: &dyn Fn(&Value) -> bool| items.iter().filter(|c| pred(c)).collect::<Vec<_>>();
        let mut matches = by(&|c| c["id"].as_str().is_some_and(|id| id.starts_with(&q)));
        if matches.len() != 1 {
            matches = by(&|c| name_of(c).to_lowercase() == q);
        }
        if matches.len() != 1 {
            matches = by(&|c| name_of(c).to_lowercase().contains(&q));
        }
        let [collection] = matches.as_slice() else {
            return Err(match matches.len() {
                0 => format!("no collection matches '{query}'"),
                _ => format!(
                    "'{query}' matches {}",
                    matches.iter().map(|c| name_of(c)).collect::<Vec<_>>().join(", ")
                ),
            }
            .into());
        };
        Ok((*collection).clone())
    }

    /// `open <name|id>`.
    pub fn open(&mut self, query: &str) -> Result<String, Failure> {
        let collection = self.find_collection(query)?;
        self.select_collection(&collection);
        Ok(format!("opened {}", name_of(&collection)))
    }

    /// Makes the collection the open one, with no card selected.
    pub(crate) fn select_collection(&mut self, collection: &Value) {
        let recent = std::mem::take(&mut self.state.recent);
        self.state = State {
            collection_id: collection["id"].as_str().map(String::from),
            collection_name: Some(name_of(collection).to_string()),
            card_id: None,
            selected_id: None,
            recent,
        };
        if let Some(id) = collection["id"].as_str() {
            self.state.touch_recent(id);
        }
        self.save_state();
    }

    pub(crate) fn collection_id(&self) -> Result<String, String> {
        self.state
            .collection_id
            .clone()
            .ok_or_else(|| "no collection open (open <name>)".into())
    }

    pub fn cards(&self) -> Result<Vec<Value>, String> {
        let id = self.collection_id()?;
        let body = self.client.get("/api/cards", &[("collectionId", &id)])?;
        Ok(body["items"]
            .as_array()
            .ok_or("unexpected response: no items")?
            .clone())
    }

    pub fn list_cards(&self) -> Result<String, Failure> {
        let cards = self.cards()?;
        if cards.is_empty() {
            return Ok("no cards (add)".into());
        }
        let width = cards.len().to_string().len();
        Ok(cards
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let question = c["questionText"]
                    .as_str()
                    .unwrap_or("")
                    .lines()
                    .next()
                    .unwrap_or("");
                let question = if question.is_empty() {
                    "(no question)"
                } else {
                    question
                };
                let id = c["id"].as_str();
                let marker = if self.state.card_id.as_deref() == id {
                    " *"
                } else if self.state.selected_id.as_deref() == id {
                    " >"
                } else {
                    ""
                };
                format!(
                    "{:>width$} {} {}{marker}",
                    i + 1,
                    short_id(id.unwrap_or("")),
                    truncate(question, 70),
                )
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// Errors when the web holds the edit session, unless `takeover`.
    fn check_session(&self, takeover: bool) -> Result<(), Failure> {
        let body = self.client.get("/api/cards/edit-session", &[])?;
        let session = &body["session"];
        if let (Some(owner), Some(card)) = (session["owner"].as_str(), session["cardId"].as_str())
            && owner != "cli"
            && !takeover
        {
            return Err(Failure::NeedsTakeover {
                owner: owner.to_string(),
                card: card.to_string(),
            });
        }
        Ok(())
    }

    fn begin_edit(&mut self, card_id: &str, takeover: bool) -> Result<String, Failure> {
        let takeover = if takeover { "true" } else { "false" };
        self.client.post_query(
            &format!("/api/cards/{card_id}/edit"),
            &[("owner", "cli"), ("takeover", takeover)],
        )?;
        self.state.card_id = Some(card_id.to_string());
        self.state.selected_id = Some(card_id.to_string());
        self.save_state();
        let path = self.edit_file_path()?;
        Ok(format!("{}  {path}", short_id(card_id)))
    }

    pub(crate) fn edit_file_path(&self) -> Result<String, Failure> {
        let body = self.client.get("/api/cards/edit-file-path", &[])?;
        body["path"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| "unexpected response: no path".into())
    }

    pub fn add(&mut self, question: &str, takeover: bool) -> Result<String, Failure> {
        let collection_id = self.collection_id()?;
        self.check_session(takeover)?;
        let next_order = self
            .cards()?
            .iter()
            .filter_map(|c| c["sortOrder"].as_i64())
            .max()
            .map_or(0, |m| m + 1);
        let card = self.client.post(
            "/api/cards",
            json!({
                "collectionId": collection_id,
                "questionText": question,
                "answerText": "",
                "sortOrder": next_order,
            }),
        )?;
        let id = card["id"]
            .as_str()
            .ok_or("unexpected response: no card id")?
            .to_string();
        self.begin_edit(&id, takeover)
    }

    pub fn edit(&mut self, target: Option<&str>, takeover: bool) -> Result<String, Failure> {
        let id = match target {
            Some(t) if t.chars().all(|c| c.is_ascii_digit()) => {
                let n: usize = t
                    .parse()
                    .map_err(|_| Failure::Message(format!("bad number '{t}'")))?;
                let cards = self.cards()?;
                let card = n.checked_sub(1).and_then(|i| cards.get(i)).ok_or_else(|| {
                    Failure::Message(format!("no card {n} (the collection has {})", cards.len()))
                })?;
                card["id"].as_str().unwrap_or("").to_string()
            }
            Some(t) => {
                let matches: Vec<String> = self
                    .cards()?
                    .iter()
                    .filter_map(|c| c["id"].as_str())
                    .filter(|id| id.starts_with(t))
                    .map(String::from)
                    .collect();
                match matches.as_slice() {
                    [one] => one.clone(),
                    [] => return Err(format!("no card with id '{t}' in this collection").into()),
                    _ => return Err(format!("'{t}' matches several cards").into()),
                }
            }
            None => self
                .state
                .card_id
                .clone()
                .or_else(|| self.state.selected_id.clone())
                .ok_or("edit which card? (edit <n>, see cards)")?,
        };
        self.check_session(takeover)?;
        self.begin_edit(&id, takeover)
    }

    pub fn done(&mut self) -> Result<String, Failure> {
        self.client.delete("/api/cards/edit-session")?;
        let had = self.state.card_id.take();
        self.save_state();
        Ok(had.map_or_else(String::new, |_| "done".into()))
    }

    pub fn path(&self) -> Result<String, Failure> {
        let path = self.edit_file_path()?;
        self.clipboard.copy(&path)?;
        Ok(path)
    }

    fn own_session_card(&self) -> Result<String, Failure> {
        let card = self
            .state
            .card_id
            .clone()
            .ok_or("no card being edited (add or edit first)")?;
        let body = self.client.get("/api/cards/edit-session", &[])?;
        let session = &body["session"];
        if session["cardId"].as_str() != Some(card.as_str()) || session["owner"].as_str() != Some("cli") {
            return Err("the edit session is not yours any more (edit again)".into());
        }
        Ok(card)
    }

    pub fn insert_session(&self) -> Result<InsertSession<T>, Failure> {
        let card = self.own_session_card()?;
        Ok(InsertSession::new(
            self.client.clone(),
            self.clipboard.clone(),
            prompt_id(&card),
        ))
    }

    pub fn read_clipboard(&self) -> Result<Clip, String> {
        self.clipboard.read()
    }

    pub fn park_session(&self) -> ParkSession {
        ParkSession::new(self.park.clone(), self.clipboard.clone())
    }

    pub fn list_parked(&self) -> Result<String, Failure> {
        Ok(park::list_text(&self.park.list()?))
    }

    pub fn drop_parked(&self, n: Option<&str>) -> Result<String, Failure> {
        Ok(park::drop_nth(&self.park, n)?)
    }

    /// Creates parked item `n` (the first by default) in the card being edited, where the server fills the next `$$`.
    /// Refused when the card has none left. The item leaves the park; after a failure it stays.
    pub fn apply(&mut self, n: Option<&str>) -> Result<String, Failure> {
        let card = self.own_session_card()?;
        let items = self.park.list()?;
        if items.is_empty() {
            return Err("nothing parked (park first)".into());
        }
        let n: usize = match n {
            Some(arg) => arg.parse().map_err(|_| "usage: apply [n] (see list)")?,
            None => 1,
        };
        let (path, item) = n
            .checked_sub(1)
            .and_then(|i| items.get(i))
            .ok_or_else(|| format!("no parked item {n} ({} parked)", items.len()))?;
        if self.placeholders_left()? == 0 {
            return Err(format!(
                "no {} left in the card: add one, save the file, then unpark",
                card_file::PLACEHOLDER
            )
            .into());
        }
        self.create_parked(path, item)?;
        Ok(format!(
            "applied [[{}]] to the first {} in {}",
            item.title,
            card_file::PLACEHOLDER,
            prompt_id(&card)
        ))
    }

    /// Creates every parked item in park order, one for each `$$`. Refused unless the two counts are equal; after a
    /// failure the items not yet created stay parked.
    pub fn apply_all(&mut self) -> Result<String, Failure> {
        let card = self.own_session_card()?;
        let items = self.park.list()?;
        if items.is_empty() {
            return Err("nothing parked (park first)".into());
        }
        let (total, left) = (items.len(), self.placeholders_left()?);
        if left != total {
            return Err(format!(
                "{total} parked but {left} {} in the saved card: make them match, or unpark one by one",
                card_file::PLACEHOLDER
            )
            .into());
        }
        for (done, (path, item)) in items.iter().enumerate() {
            self.create_parked(path, item)
                .map_err(|e| format!("{e} ({} left parked)", total - done))?;
        }
        Ok(format!("applied all {total} parked to {}", prompt_id(&card)))
    }

    fn placeholders_left(&self) -> Result<usize, Failure> {
        let file = self.client.get("/api/cards/edit-file", &[])?;
        Ok(card_file::placeholders(file["content"].as_str().unwrap_or("")))
    }

    fn create_parked(&self, path: &Path, item: &ParkItem) -> Result<(), Failure> {
        let meta = Meta {
            title: item.title.clone(),
            second: item.second.clone(),
            description: item.description.clone(),
        };
        match &item.payload {
            Payload::Text(code) => resources::create_embed(&self.client, code, &meta)?,
            Payload::Image(png) => resources::create_image(&self.client, png.clone(), &meta)?,
        };
        self.park.remove(path)?;
        Ok(())
    }

    fn position_of(&self, card_id: &str) -> Result<Option<usize>, String> {
        Ok(self
            .cards()?
            .iter()
            .position(|c| c["id"].as_str() == Some(card_id))
            .map(|i| i + 1))
    }

    pub fn yank(&self) -> Result<String, Failure> {
        let collection = self.collection_id()?;
        let card = self
            .state
            .card_id
            .as_deref()
            .or(self.state.selected_id.as_deref());
        let position = match card {
            Some(id) => self.position_of(id)?,
            None => None,
        };
        let url = link::format(&config::web_url(), &collection, position);
        self.clipboard.copy(&url)?;
        Ok(match (position, card) {
            (Some(n), Some(id)) => format!("yanked #{n} {}", short_id(id)),
            _ => format!(
                "yanked {}",
                self.state.collection_name.as_deref().unwrap_or("collection")
            ),
        })
    }

    /// Selects the collection and card of a web link on the clipboard. Never starts an edit session.
    pub fn pull(&mut self) -> Result<String, Failure> {
        const NOT_A_LINK: &str = "clipboard is not an anki link";
        let Clip::Text(text) = self.clipboard.read()? else {
            return Err(NOT_A_LINK.into());
        };
        let target = link::parse(&text, &config::web_url()).ok_or(NOT_A_LINK)?;
        let collection = self
            .collections()?
            .into_iter()
            .find(|c| c["id"].as_str() == Some(target.collection_id.as_str()))
            .ok_or("that collection does not exist (any more)")?;
        let name = name_of(&collection).to_string();
        if self.state.collection_id.as_deref() != Some(target.collection_id.as_str()) {
            self.state.card_id = None;
        }
        self.state.collection_id = Some(target.collection_id.clone());
        self.state.collection_name = Some(name.clone());
        self.state.touch_recent(&target.collection_id);
        self.state.selected_id = None;
        let mut message = format!("pulled {name}");
        if let Some(n) = target.card {
            let cards = self.cards()?;
            match cards.get(n - 1) {
                Some(card) => {
                    let id = card["id"].as_str().unwrap_or("").to_string();
                    message = format!("pulled {name} #{n} {}", short_id(&id));
                    self.state.selected_id = Some(id);
                }
                None => message = format!("pulled {name} (no card {n}, it has {})", cards.len()),
            }
        }
        self.save_state();
        Ok(message)
    }

    /// Drops the card when the edit session ended or the web took it over; returns why.
    pub fn sync_session(&mut self) -> Option<String> {
        let card = self.state.card_id.clone()?;
        let body = self.client.get("/api/cards/edit-session", &[]).ok()?;
        let session = &body["session"];
        let ours =
            session["cardId"].as_str() == Some(card.as_str()) && session["owner"].as_str() == Some("cli");
        if ours {
            return None;
        }
        let why = match session["owner"].as_str() {
            Some(owner) => format!("{owner} took over the edit session"),
            None => "edit session ended".into(),
        };
        self.state.card_id = None;
        self.save_state();
        Some(why)
    }
}

#[cfg(test)]
impl Engine<crate::backend::client::fake::Fake> {
    pub fn client_requests(&self) -> Vec<crate::backend::http::Request> {
        self.client.transport().requests.borrow().clone()
    }
}

pub(crate) fn name_of(collection: &Value) -> &str {
    collection["name"].as_str().unwrap_or("?")
}

pub fn short_id(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

pub fn prompt_id(id: &str) -> &str {
    id.get(..4).unwrap_or(id)
}

pub(crate) fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(max - 1).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::client::fake::Fake;
    use crate::backend::http::{Method, Response};
    use crate::system::clipboard::{Clip, Fake as FakeClipboard};
    use serde_json::json;

    const C1: &str = "2970ccce-410c-4462-a5e7-5962d2af795b";
    const C2: &str = "11111111-2222-3333-4444-555555555555";
    const CARD: &str = "3a1f0000-aaaa-bbbb-cccc-dddddddddddd";

    fn collections() -> Result<Response, String> {
        Fake::ok(&json!({"items":[{"id":C1,"name":"Rust"},{"id":C2,"name":"Kotlin Coroutines"}]}).to_string())
    }

    fn no_session() -> Result<Response, String> {
        Fake::ok(r#"{"session":null}"#)
    }

    fn session_of(owner: &str, card: &str) -> Result<Response, String> {
        Fake::ok(&json!({"session":{"cardId":card,"owner":owner,"startedAt":"x"}}).to_string())
    }

    struct Rig {
        engine: Engine<Fake>,
        clipboard: Rc<FakeClipboard>,
        dir: std::path::PathBuf,
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn rig(name: &str, state: State, responses: Vec<Result<Response, String>>) -> Rig {
        let dir = std::env::temp_dir().join(format!("anki-repl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        store.save(&state).unwrap();
        let clipboard = Rc::new(FakeClipboard::new(Clip::Empty));
        let engine = Engine::new(Fake::new(responses), store, clipboard.clone());
        Rig {
            engine,
            clipboard,
            dir,
        }
    }

    fn open_state() -> State {
        State {
            collection_id: Some(C1.into()),
            collection_name: Some("Rust".into()),
            ..State::default()
        }
    }

    fn run(rig: &mut Rig, line: &str) -> String {
        let args: Vec<String> = line.split_whitespace().map(String::from).collect();
        match crate::cli::dispatch(&mut rig.engine, &args) {
            Ok(text) if text.is_empty() => String::new(),
            Ok(text) => format!("{text}\n"),
            Err(e) => format!("{e}\n"),
        }
    }

    fn paths(rig: &Rig) -> Vec<String> {
        rig.engine
            .client
            .transport()
            .requests
            .borrow()
            .iter()
            .map(|r| format!("{} {}", r.method.as_str(), r.path))
            .collect()
    }

    #[test]
    fn ls_prints_names_and_short_ids() {
        let mut r = rig("ls", State::default(), vec![collections()]);
        assert_eq!(
            run(&mut r, "ls"),
            "Rust               2970ccce\nKotlin Coroutines  11111111\n"
        );
    }

    #[test]
    fn ls_filters_by_part_of_the_name_ignoring_case() {
        let mut r = rig(
            "ls-filter",
            State::default(),
            vec![collections(), collections(), collections()],
        );
        assert_eq!(run(&mut r, "ls corou"), "Kotlin Coroutines  11111111\n");
        assert_eq!(run(&mut r, "ls RUST"), "Rust  2970ccce\n");
        assert_eq!(run(&mut r, "ls zzz"), "no collection matches 'zzz'\n");
    }

    #[test]
    fn open_matches_by_id_exact_name_or_part_of_name_and_persists() {
        for (query, expected) in [
            ("2970", "Rust"),
            ("rust", "Rust"),
            ("corou", "Kotlin Coroutines"),
            ("kotlin cor", "Kotlin Coroutines"),
        ] {
            let mut r = rig("open", State::default(), vec![collections()]);
            assert_eq!(
                run(&mut r, &format!("open {query}")),
                format!("opened {expected}\n")
            );
            assert_eq!(r.engine.state().collection_name.as_deref(), Some(expected));
            assert_eq!(r.engine.store.load().collection_name.as_deref(), Some(expected));
        }
        let mut r = rig("open-none", State::default(), vec![collections(), collections()]);
        assert_eq!(run(&mut r, "open zzz"), "no collection matches 'zzz'\n");
        let text = run(&mut r, "open t");
        assert!(text.contains("matches Rust, Kotlin Coroutines"), "{text}");
    }

    #[test]
    fn cards_are_numbered_and_the_edited_one_is_marked() {
        let cards = json!({"items":[
            {"id":CARD,"questionText":"What is a borrow?\nsecond line","sortOrder":0},
            {"id":"22220000-aaaa-bbbb-cccc-dddddddddddd","questionText":"","sortOrder":1}
        ]});
        let mut state = open_state();
        state.card_id = Some(CARD.into());
        let mut r = rig("cards", state, vec![Fake::ok(&cards.to_string())]);
        assert_eq!(
            run(&mut r, "cards"),
            "1 3a1f0000 What is a borrow? *\n2 22220000 (no question)\n"
        );
    }

    #[test]
    fn add_creates_at_the_end_starts_the_cli_session_without_touching_the_clipboard() {
        let responses = vec![
            no_session(),
            Fake::ok(r#"{"items":[{"sortOrder":3},{"sortOrder":7}]}"#),
            Fake::ok(&json!({"id":CARD}).to_string()),
            Fake::ok(""),
            Fake::ok(r#"{"path":"/home/me/.anki-edit.md"}"#),
        ];
        let mut r = rig("add", open_state(), responses);
        let text = run(&mut r, "add what is a lifetime?");
        assert_eq!(text, "3a1f0000  /home/me/.anki-edit.md\n");
        assert!(r.clipboard.copied.borrow().is_empty());
        assert_eq!(r.engine.state().card_id.as_deref(), Some(CARD));
        assert_eq!(r.engine.store.load().card_id.as_deref(), Some(CARD));
        assert_eq!(
            paths(&r),
            [
                "GET /api/cards/edit-session",
                "GET /api/cards",
                "POST /api/cards",
                &format!("POST /api/cards/{CARD}/edit"),
                "GET /api/cards/edit-file-path",
            ]
        );
        let requests = r.engine.client.transport().requests.borrow();
        assert_eq!(
            requests[3].query,
            [
                ("owner".into(), "cli".into()),
                ("takeover".into(), "false".into())
            ]
        );
        let Some(crate::backend::http::Body::Json(body)) = &requests[2].body else {
            panic!("json body")
        };
        assert_eq!(body["questionText"], "what is a lifetime?");
        assert_eq!(body["sortOrder"], 8);
        assert_eq!(requests[2].method, Method::Post);
    }

    #[test]
    fn add_without_a_collection_and_when_the_web_holds_the_session() {
        let mut r = rig("add-none", State::default(), vec![]);
        assert_eq!(run(&mut r, "add"), "no collection open (open <name>)\n");

        let mut r = rig("add-web", open_state(), vec![session_of("web", CARD)]);
        let text = run(&mut r, "add");
        assert_eq!(text, "web is editing 3a1f0000 (--takeover to take it over)\n");
        assert_eq!(paths(&r), ["GET /api/cards/edit-session"], "no card was created");
    }

    #[test]
    fn edit_by_position_and_takeover_flag() {
        let cards = json!({"items":[{"id":C2,"sortOrder":0},{"id":CARD,"sortOrder":1}]});
        let responses = vec![
            Fake::ok(&cards.to_string()),
            session_of("web", C2),
            Fake::ok(""),
            Fake::ok(r#"{"path":"/p"}"#),
        ];
        let mut r = rig("edit", open_state(), responses);
        let text = run(&mut r, "edit 2 --takeover");
        assert_eq!(text, "3a1f0000  /p\n");
        let requests = r.engine.client.transport().requests.borrow();
        assert_eq!(requests[2].query[1], ("takeover".into(), "true".into()));
        assert_eq!(requests[2].path, format!("/api/cards/{CARD}/edit"));
    }

    #[test]
    fn edit_out_of_range_and_without_target() {
        let mut r = rig("edit-range", open_state(), vec![Fake::ok(r#"{"items":[]}"#)]);
        assert_eq!(run(&mut r, "edit 3"), "no card 3 (the collection has 0)\n");
        assert!(run(&mut r, "edit").contains("edit which card?"));
    }

    #[test]
    fn done_ends_the_session_and_clears_the_card() {
        let mut state = open_state();
        state.card_id = Some(CARD.into());
        let mut r = rig("done", state, vec![Fake::ok("")]);
        assert_eq!(run(&mut r, "done"), "done\n");
        assert_eq!(r.engine.state().card_id, None);
        assert_eq!(paths(&r), ["DELETE /api/cards/edit-session"]);
    }

    #[test]
    fn path_copies_and_prints() {
        let mut r = rig(
            "path",
            State::default(),
            vec![Fake::ok(r#"{"path":"/x/edit.md"}"#)],
        );
        assert_eq!(run(&mut r, "path"), "/x/edit.md\n");
        assert_eq!(r.clipboard.copied.borrow().as_slice(), ["/x/edit.md"]);
    }

    #[test]
    fn insert_needs_an_own_session_and_then_starts() {
        let mut r = rig("insert-none", open_state(), vec![]);
        assert!(run(&mut r, "insert").contains("needs the full-screen UI"));
        assert!(
            r.engine
                .insert_session()
                .err()
                .unwrap()
                .to_string()
                .contains("no card being edited")
        );

        let mut state = open_state();
        state.card_id = Some(CARD.into());
        let r = rig("insert-lost", state.clone(), vec![session_of("web", CARD)]);
        assert!(
            r.engine
                .insert_session()
                .err()
                .unwrap()
                .to_string()
                .contains("not yours any more")
        );

        let file = Fake::ok(
            &json!({"content":"id\n\n----------\n\nQ $$\n\n----------\n\nA\n\n----------\n"}).to_string(),
        );
        let r = rig("insert-ok", state, vec![session_of("cli", CARD), file]);
        assert_eq!(r.engine.insert_session().ok().unwrap().label(), "ins 3a1f $$ 0/1");
    }

    #[test]
    fn sync_session_notices_a_takeover_or_an_ended_session() {
        let mut state = open_state();
        state.card_id = Some(CARD.into());

        let mut r = rig("sync-ours", state.clone(), vec![session_of("cli", CARD)]);
        assert_eq!(r.engine.sync_session(), None);
        assert_eq!(r.engine.state().card_id.as_deref(), Some(CARD));

        let mut r = rig("sync-web", state.clone(), vec![session_of("web", C2)]);
        assert_eq!(
            r.engine.sync_session().as_deref(),
            Some("web took over the edit session")
        );
        assert_eq!(r.engine.state().card_id, None);
        assert_eq!(r.engine.store.load().card_id, None);

        let mut r = rig("sync-ended", state, vec![no_session()]);
        assert_eq!(r.engine.sync_session().as_deref(), Some("edit session ended"));
    }

    #[test]
    fn sync_session_does_not_call_the_server_when_not_editing() {
        let mut r = rig("sync-idle", open_state(), vec![]);
        assert_eq!(r.engine.sync_session(), None);
        assert!(paths(&r).is_empty());
    }

    #[test]
    fn errors_are_one_line() {
        let mut r = rig("err", State::default(), vec![Err("connection refused".into())]);
        assert_eq!(run(&mut r, "ls"), "connection refused\n");
        assert_eq!(run(&mut r, "nope"), "unknown command 'nope' (try help)\n");
    }

    fn parked(r: &Rig, items: &[(&str, bool)]) {
        for (title, image) in items {
            let payload = if *image {
                Payload::Image(vec![1, 2])
            } else {
                Payload::Text("code".into())
            };
            r.engine
                .park
                .add(&crate::engine::park::ParkItem {
                    payload,
                    title: title.to_string(),
                    second: None,
                    description: None,
                })
                .unwrap();
        }
    }

    fn editing_state() -> State {
        State {
            card_id: Some(CARD.into()),
            selected_id: Some(CARD.into()),
            ..open_state()
        }
    }

    fn file_with(placeholders: usize) -> Result<Response, String> {
        let q = vec!["$$"; placeholders].join(" ");
        Fake::ok(
            &json!({"content": format!("id\n\n----------\n\n{q}\n\n----------\n\nA\n\n----------\n")})
                .to_string(),
        )
    }

    #[test]
    fn apply_creates_the_chosen_item_fills_the_first_placeholder_and_unparks_it() {
        let responses = vec![session_of("cli", CARD), file_with(2), Fake::ok("{}")];
        let mut r = rig("apply", editing_state(), responses);
        parked(&r, &[("one", false), ("pic", true)]);
        assert_eq!(
            run(&mut r, "apply 2"),
            "applied [[pic]] to the first $$ in 3a1f\n"
        );
        assert_eq!(paths(&r)[2..], ["POST /api/resources/images"]);
        assert_eq!(run(&mut r, "list"), "1 text  one  1 line\n");
    }

    #[test]
    fn apply_without_a_placeholder_is_refused_and_keeps_the_item_parked() {
        let responses = vec![session_of("cli", CARD), file_with(0)];
        let mut r = rig("apply-none-left", editing_state(), responses);
        parked(&r, &[("one", false)]);
        assert_eq!(
            run(&mut r, "apply"),
            "no $$ left in the card: add one, save the file, then unpark\n"
        );
        assert!(
            paths(&r).iter().all(|p| !p.starts_with("POST")),
            "nothing created"
        );
        assert_eq!(r.engine.park.list().unwrap().len(), 1);
    }

    #[test]
    fn apply_all_fills_one_placeholder_per_parked_item() {
        let responses = vec![
            session_of("cli", CARD),
            file_with(2),
            Fake::ok("{}"),
            Fake::ok("{}"),
        ];
        let mut r = rig("apply-all", editing_state(), responses);
        parked(&r, &[("one", false), ("pic", true)]);
        assert_eq!(r.engine.apply_all().unwrap(), "applied all 2 parked to 3a1f");
        assert_eq!(
            paths(&r)[2..],
            ["POST /api/resources/embeds", "POST /api/resources/images"]
        );
        assert!(r.engine.park.list().unwrap().is_empty());
    }

    #[test]
    fn apply_all_is_refused_when_the_counts_differ() {
        for (n, placeholders) in [1, 3].into_iter().enumerate() {
            let responses = vec![session_of("cli", CARD), file_with(placeholders)];
            let mut r = rig(&format!("apply-all-{n}"), editing_state(), responses);
            parked(&r, &[("one", false), ("two", false)]);
            let error = r.engine.apply_all().unwrap_err().to_string();
            assert!(
                error.starts_with(&format!("2 parked but {placeholders} $$")),
                "{error}"
            );
            assert_eq!(r.engine.park.list().unwrap().len(), 2);
        }
    }

    #[test]
    fn apply_failure_keeps_the_item_parked() {
        let conflict = Ok(Response {
            status: 409,
            body: r#"{"error":"Conflict"}"#.into(),
        });
        let responses = vec![session_of("cli", CARD), file_with(1), conflict];
        let mut r = rig("apply-fail", editing_state(), responses);
        parked(&r, &[("one", false)]);
        assert_eq!(run(&mut r, "apply"), "409 Conflict\n");
        assert_eq!(r.engine.park.list().unwrap().len(), 1);
    }

    #[test]
    fn apply_rejects_an_unknown_item() {
        let mut r = rig("apply-bad", editing_state(), vec![session_of("cli", CARD)]);
        parked(&r, &[("one", false)]);
        assert_eq!(run(&mut r, "apply 3"), "no parked item 3 (1 parked)\n");
    }

    #[test]
    fn apply_needs_something_parked_and_an_own_session() {
        let mut r = rig("apply-empty", editing_state(), vec![session_of("cli", CARD)]);
        assert_eq!(run(&mut r, "apply"), "nothing parked (park first)\n");
        let mut r = rig("apply-none", open_state(), vec![]);
        assert!(run(&mut r, "apply").contains("no card being edited"));
    }

    #[test]
    fn park_session_starts_empty_and_list_and_drop_work_from_the_commands() {
        let mut r = rig("park", open_state(), vec![]);
        assert_eq!(r.engine.park_session().label(), "park 0");
        parked(&r, &[("one", false)]);
        assert!(run(&mut r, "list").contains("one"));
        assert_eq!(run(&mut r, "drop 1"), "dropped 1 one\n");
    }

    #[test]
    fn yank_copies_the_link_with_the_position_of_the_card() {
        let cards = json!({"items":[{"id":C2},{"id":CARD}]});
        let mut r = rig("yank", editing_state(), vec![Fake::ok(&cards.to_string())]);
        assert_eq!(run(&mut r, "yank"), "yanked #2 3a1f0000\n");
        assert_eq!(
            r.clipboard.copied.borrow().as_slice(),
            [format!("{}/collections/{C1}?card=2", config::DEFAULT_WEB)]
        );
    }

    #[test]
    fn yank_without_a_card_copies_the_collection_link() {
        let mut r = rig("yank-none", open_state(), vec![]);
        assert_eq!(run(&mut r, "yank"), "yanked Rust\n");
        assert_eq!(
            r.clipboard.copied.borrow().as_slice(),
            [format!("{}/collections/{C1}", config::DEFAULT_WEB)]
        );
        let mut r = rig("yank-nocoll", State::default(), vec![]);
        assert!(run(&mut r, "yank").contains("no collection open"));
    }

    #[test]
    fn pull_selects_the_collection_and_card_but_never_edits() {
        let cards = json!({"items":[{"id":C2},{"id":CARD}]});
        let responses = vec![collections(), Fake::ok(&cards.to_string())];
        let mut r = rig("pull", State::default(), responses);
        r.clipboard.clip.replace(Clip::Text(format!(
            "{}/collections/{C1}?card=2",
            config::DEFAULT_WEB
        )));
        assert_eq!(run(&mut r, "pull"), "pulled Rust #2 3a1f0000\n");
        assert_eq!(r.engine.store.load().selected_id.as_deref(), Some(CARD));
        assert_eq!(r.engine.state.card_id, None);
        assert!(
            paths(&r).iter().all(|p| !p.contains("/edit")),
            "no edit session started"
        );
    }

    #[test]
    fn pull_rejects_other_clipboard_content_and_reports_a_missing_card() {
        let mut r = rig("pull-bad", State::default(), vec![]);
        assert_eq!(run(&mut r, "pull"), "clipboard is not an anki link\n");
        r.clipboard.clip.replace(Clip::Text("hello".into()));
        assert_eq!(run(&mut r, "pull"), "clipboard is not an anki link\n");

        let responses = vec![collections(), Fake::ok(r#"{"items":[]}"#)];
        let mut r = rig("pull-range", State::default(), responses);
        r.clipboard.clip.replace(Clip::Text(format!(
            "{}/collections/{C1}?card=5",
            config::DEFAULT_WEB
        )));
        assert_eq!(run(&mut r, "pull"), "pulled Rust (no card 5, it has 0)\n");
    }

    #[test]
    fn a_selected_card_is_what_edit_uses_and_survives_done() {
        let mut state = open_state();
        state.selected_id = Some(CARD.into());
        let responses = vec![
            no_session(),
            Fake::ok(""),
            Fake::ok(r#"{"path":"/p"}"#),
            Fake::ok(""),
        ];
        let mut r = rig("selected", state, responses);
        assert_eq!(run(&mut r, "edit"), "3a1f0000  /p\n");
        assert_eq!(r.engine.state().card_id.as_deref(), Some(CARD));
        run(&mut r, "done");
        assert_eq!(r.engine.state().card_id, None);
        assert_eq!(
            r.engine.state().selected_id.as_deref(),
            Some(CARD),
            "selected stays for yank"
        );
    }
}
