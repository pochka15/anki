use super::*;
use crate::backend::client::fake::Fake;
use crate::backend::http::Response;
use crate::system::clipboard::{Clip, Fake as FakeClipboard};
use crate::system::state::{State, Store};
use serde_json::json;
use std::rc::Rc;

const C1: &str = "2970ccce-410c-4462-a5e7-5962d2af795b";
const C2: &str = "11111111-2222-3333-4444-555555555555";
const CARD: &str = "3a1f0000-aaaa-bbbb-cccc-dddddddddddd";
const OTHER: &str = "22220000-aaaa-bbbb-cccc-dddddddddddd";

type Resp = Result<Response, String>;

fn collections() -> Resp {
    Fake::ok(&json!({"items":[{"id":C1,"name":"Rust"},{"id":C2,"name":"Kotlin Coroutines"}]}).to_string())
}

fn many_collections() -> Resp {
    let items: Vec<_> = (0..8)
        .map(
            |i| json!({"id": format!("00000000-0000-0000-0000-00000000000{i}"), "name": format!("Coll {i}")}),
        )
        .collect();
    Fake::ok(&json!({ "items": items }).to_string())
}

fn cards() -> Resp {
    Fake::ok(
        &json!({"items":[
            {"id":CARD,"questionText":"What is a borrow?","sortOrder":0},
            {"id":OTHER,"questionText":"What is a lifetime?","sortOrder":1}
        ]})
        .to_string(),
    )
}

fn web_session() -> Resp {
    Fake::ok(&json!({"session":{"cardId":CARD,"owner":"web","startedAt":"x"}}).to_string())
}

fn cli_session() -> Resp {
    Fake::ok(&json!({"session":{"cardId":CARD,"owner":"cli","startedAt":"x"}}).to_string())
}

fn file(content: &str) -> Resp {
    Fake::ok(&json!({ "content": content }).to_string())
}

const FILE_1: &str = "id\n\n----------\n\nQ $$ x\n\n----------\n\nA\n\n----------\n";
const FILE_0: &str = "id\n\n----------\n\nQ [[a]] x\n\n----------\n\nA\n\n----------\n";

fn open_state() -> State {
    State {
        collection_id: Some(C1.into()),
        collection_name: Some("Rust".into()),
        ..State::default()
    }
}

fn editing_state() -> State {
    State {
        card_id: Some(CARD.into()),
        ..open_state()
    }
}

struct Rig {
    app: App<Fake>,
    clipboard: Rc<FakeClipboard>,
    dir: std::path::PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn rig(name: &str, state: State, responses: Vec<Resp>) -> Rig {
    let dir = std::env::temp_dir().join(format!("anki-repl-tui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(&dir);
    store.save(&state).unwrap();
    let clipboard = Rc::new(FakeClipboard::new(Clip::Empty));
    let engine = Engine::new(Fake::new(responses), store, clipboard.clone());
    Rig {
        app: App::new(engine),
        clipboard,
        dir,
    }
}

fn press(app: &mut App<Fake>, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn keys(app: &mut App<Fake>, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

fn ctrl_v(app: &mut App<Fake>) {
    app.handle_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::CONTROL));
}

fn ctrl(app: &mut App<Fake>, c: char) {
    app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
}

fn screen(app: &App<Fake>, width: u16, height: u16) -> String {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| super::super::ui::draw(f, app)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn row_of(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no {needle:?} in:\n{text}"))
}

#[test]
fn the_first_line_is_just_the_collection_name() {
    let r = rig("header", open_state(), vec![cards()]);
    let text = screen(&r.app, 110, 16);
    assert!(text.lines().next().unwrap().contains("Rust"), "{text}");
    assert!(
        !text.contains("1 collection") && !text.contains("2 card"),
        "{text}"
    );
    assert!(
        text.contains("cards (2)") && text.contains("What is a borrow?"),
        "{text}"
    );
    assert!(!text.contains("3a1f0000"), "ids are not shown: {text}");
}

#[test]
fn one_opens_the_picker_with_the_five_most_recent_collections() {
    let mut state = State::default();
    state.recent = vec![
        "00000000-0000-0000-0000-000000000006".into(),
        "00000000-0000-0000-0000-000000000003".into(),
    ];
    let mut r = rig("picker-recent", state, vec![many_collections()]);
    keys(&mut r.app, "1");
    let Some(Overlay::Picker(p)) = &r.app.overlay else {
        panic!("picker expected")
    };
    let labels: Vec<_> = p.visible().iter().map(|i| i.label.as_str()).collect();
    assert_eq!(labels, ["Coll 6", "Coll 3", "Coll 0", "Coll 1", "Coll 2"]);
    keys(&mut r.app, "coll 7");
    let Some(Overlay::Picker(p)) = &r.app.overlay else {
        panic!("picker expected")
    };
    assert_eq!(p.visible().len(), 1, "typing searches all of them");
}

#[test]
fn picking_a_collection_opens_it_and_makes_it_the_most_recent() {
    // picker: GET collections; open: GET collections again, then refresh: GET cards
    let mut r = rig(
        "picker-open",
        State::default(),
        vec![collections(), collections(), cards()],
    );
    keys(&mut r.app, "1");
    keys(&mut r.app, "COR");
    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.overlay.is_none());
    assert_eq!(r.app.collection_label(), "Kotlin Coroutines");
    assert_eq!(r.app.status, (Kind::Info, "opened Kotlin Coroutines".into()));
    assert_eq!(r.app.cards.len(), 2);
    assert_eq!(r.app.engine.state().recent, [C2]);
}

#[test]
fn escape_closes_the_picker() {
    let mut r = rig("picker-esc", State::default(), vec![collections()]);
    keys(&mut r.app, "1");
    press(&mut r.app, KeyCode::Esc);
    assert!(r.app.overlay.is_none());
}

#[test]
fn a_failed_refresh_keeps_the_cards_on_screen() {
    let mut r = rig(
        "refresh-fail",
        open_state(),
        vec![cards(), Err("connection refused".into())],
    );
    assert_eq!(r.app.cards.len(), 2);
    r.app.refresh();
    assert_eq!(r.app.cards.len(), 2);
    assert_eq!(r.app.status, (Kind::Error, "connection refused".into()));
}

#[test]
fn r_reloads_and_keeps_the_cursor_on_its_card() {
    let mut r = rig("reload", open_state(), vec![cards(), cards()]);
    keys(&mut r.app, "j");
    keys(&mut r.app, "r");
    assert_eq!(r.app.cursor, 1);
    assert_eq!(r.app.status, (Kind::Info, "reloaded".into()));
}

#[test]
fn j_and_k_move_the_card_cursor() {
    let mut r = rig("cursor", open_state(), vec![cards()]);
    keys(&mut r.app, "jj");
    assert_eq!(r.app.cursor, 1, "stops at the last card");
    keys(&mut r.app, "k");
    assert_eq!(r.app.cursor, 0);
}

#[test]
fn g_and_capital_g_jump_to_the_ends_and_ctrl_d_u_move_by_half_a_page() {
    let mut r = rig("jump", open_state(), vec![cards()]);
    keys(&mut r.app, "G");
    assert_eq!(r.app.cursor, 1, "last card");
    keys(&mut r.app, "g");
    assert_eq!(r.app.cursor, 0, "first card");
    ctrl(&mut r.app, 'd');
    assert_eq!(r.app.cursor, 1, "clamped to the last card");
    ctrl(&mut r.app, 'u');
    assert_eq!(r.app.cursor, 0, "clamped to the first card");
}

#[test]
fn enter_edits_the_card_under_the_cursor() {
    let responses = vec![
        cards(),                         // App::new
        cards(),                         // edit: resolve id
        Fake::ok(r#"{"session":null}"#), // session check
        Fake::ok(""),                    // start edit
        Fake::ok(r#"{"path":"/p"}"#),    // edit file path
        cards(),                         // refresh
    ];
    let mut r = rig("enter-edits", open_state(), responses);
    keys(&mut r.app, "j");
    press(&mut r.app, KeyCode::Enter);
    assert_eq!(r.app.editing_id(), Some(OTHER));
    assert_eq!(r.app.cursor, 1);
    keys(&mut r.app, "k");
    assert_eq!(r.app.cursor, 1, "the cursor stays on the edited card");
}

#[test]
fn editing_fades_the_rest_and_says_so_under_the_card() {
    let r = rig("editing-screen", editing_state(), vec![cards()]);
    let text = screen(&r.app, 100, 14);
    let card = row_of(&text, "What is a borrow?");
    assert_eq!(row_of(&text, "editing:"), card + 1, "{text}");
    assert!(
        row_of(&text, "What is a lifetime?") > card + 1,
        "pushed down: {text}"
    );

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 14)).unwrap();
    terminal.draw(|f| super::super::ui::draw(f, &r.app)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let faded = row_of(&text, "What is a lifetime?") as u16;
    let gray = ratatui::style::Color::Indexed(240);
    assert_eq!(buffer[(4, faded)].fg, gray);
    assert_ne!(buffer[(4, card as u16)].fg, gray);
}

#[test]
fn slash_searches_the_cards_and_moves_the_cursor() {
    let mut r = rig("card-search", open_state(), vec![cards()]);
    keys(&mut r.app, "/");
    keys(&mut r.app, "lifetime");
    let Some(Overlay::Picker(p)) = &r.app.overlay else {
        panic!("picker expected")
    };
    assert_eq!(p.kind, PickKind::Card);
    assert_eq!(p.visible().len(), 1);
    press(&mut r.app, KeyCode::Enter);
    assert_eq!(r.app.cursor, 1);
    assert!(!r.app.editing());
}

#[test]
fn the_park_dialog_caret_sits_right_after_the_typed_text() {
    let mut r = rig("park-caret", State::default(), vec![]);
    r.clipboard.clip.replace(Clip::Text("x".into()));
    keys(&mut r.app, "s");
    ctrl_v(&mut r.app);
    keys(&mut r.app, "abc");
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(110, 20)).unwrap();
    terminal.draw(|f| super::super::ui::draw(f, &r.app)).unwrap();
    let text = screen(&r.app, 110, 20);
    let row = row_of(&text, "title");
    let line: Vec<char> = text.lines().nth(row).unwrap().chars().collect();
    let typed = line.windows(3).position(|w| w == ['a', 'b', 'c']).unwrap() as u16;
    terminal
        .backend_mut()
        .assert_cursor_position((typed + 3, row as u16));
}

#[test]
fn escape_stops_editing() {
    let mut r = rig(
        "stop-edit",
        editing_state(),
        vec![cards(), Fake::ok("{}"), cards()],
    );
    press(&mut r.app, KeyCode::Esc);
    assert!(!r.app.editing());
}

#[test]
fn question_mark_toggles_the_shortcuts_at_the_bottom() {
    let mut r = rig("shortcuts", open_state(), vec![cards()]);
    assert!(!screen(&r.app, 110, 16).contains("[s] park"), "hidden by default");
    keys(&mut r.app, "?");
    let text = screen(&r.app, 110, 16);
    let last_two: String = text.lines().rev().take(2).collect::<Vec<_>>().join("\n");
    for expected in [
        "[P] -> to browser",
        "[p] <- from browser",
        "[r] reload",
        "[s] park",
        "[a] add",
        "[enter] edit",
    ] {
        assert!(
            last_two.contains(expected),
            "bottom lines miss {expected:?}:\n{text}"
        );
    }
    for gone in ["yank", "pull", "[m]", "[i]", "more"] {
        assert!(!text.contains(gone), "{gone:?} should be gone:\n{text}");
    }
    keys(&mut r.app, "?");
    assert!(!screen(&r.app, 110, 16).contains("[s] park"));
}

#[test]
fn add_asks_for_the_question_then_starts_editing() {
    let responses = vec![
        cards(),                                   // App::new refresh
        Fake::ok(r#"{"session":null}"#),           // add: session check
        cards(),                                   // add: sort order
        Fake::ok(&json!({"id":CARD}).to_string()), // add: create
        Fake::ok(""),                              // add: start edit
        Fake::ok(r#"{"path":"/p"}"#),              // add: edit file path
        cards(),                                   // refresh
    ];
    let mut r = rig("add", open_state(), responses);
    keys(&mut r.app, "a");
    assert!(r.app.entry.is_some());
    keys(&mut r.app, "what is \"x\"?");
    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.entry.is_none());
    assert_eq!(r.app.status, (Kind::Info, "editing 3a1f0000".into()));
    assert!(r.app.editing());
    let requests = r.app.engine.client_requests();
    let create = requests
        .iter()
        .find(|q| q.path == "/api/cards" && q.method.as_str() == "POST")
        .unwrap();
    let Some(crate::backend::http::Body::Json(body)) = &create.body else {
        panic!("json")
    };
    assert_eq!(body["questionText"], "what is \"x\"?");
}

#[test]
fn escape_cancels_the_add_entry() {
    let mut r = rig("add-esc", open_state(), vec![cards()]);
    keys(&mut r.app, "ab");
    press(&mut r.app, KeyCode::Esc);
    assert!(r.app.entry.is_none());
}

#[test]
fn edit_conflict_asks_before_taking_over() {
    let responses = vec![
        cards(),       // App::new
        cards(),       // edit: resolve id
        web_session(), // edit: session check -> refused
        cards(),       // refresh after the refused edit
        cards(),       // confirm yes: resolve id
        web_session(), // session check (takeover allowed)
        Fake::ok(""),  // start edit
        Fake::ok(r#"{"path":"/p"}"#),
        cards(), // refresh
    ];
    let mut r = rig("takeover", open_state(), responses);
    press(&mut r.app, KeyCode::Enter);
    let Some(Overlay::Confirm { prompt, retry }) = &r.app.overlay else {
        panic!("confirm expected")
    };
    assert!(prompt.contains("web is editing"));
    assert_eq!(*retry, Retry::Edit { id: CARD.into() });
    assert_eq!(r.app.status.0, Kind::Error);

    keys(&mut r.app, "y");
    assert!(r.app.overlay.is_none());
    assert!(r.app.editing());
    assert_eq!(r.app.status, (Kind::Info, "editing 3a1f0000".into()));
}

#[test]
fn declining_the_takeover_changes_nothing() {
    let responses = vec![cards(), cards(), web_session(), cards()];
    let mut r = rig("takeover-no", open_state(), responses);
    press(&mut r.app, KeyCode::Enter);
    keys(&mut r.app, "n");
    assert!(r.app.overlay.is_none());
    assert!(!r.app.editing());
}

#[test]
fn ctrl_v_outside_editing_parks_through_a_form_in_place_of_the_cards() {
    let mut r = rig("stash-paste", open_state(), vec![cards()]);
    *r.clipboard.clip.borrow_mut() = Clip::Text("fn a() {}".into());
    ctrl_v(&mut r.app);
    let text = screen(&r.app, 100, 20);
    assert!(
        text.contains("parking text 1 line") && text.contains("language"),
        "{text}"
    );
    assert!(!text.contains("What is a borrow?"), "{text}");
    keys(&mut r.app, "first");
    press(&mut r.app, KeyCode::Enter);
    let text = screen(&r.app, 100, 20);
    assert!(text.contains("parked a first snippet"), "{text}");
    assert!(text.contains("What is a borrow?"), "{text}");
    assert_eq!(r.app.parked.len(), 1);
    assert!(!r.app.park_open());
}

#[test]
fn the_repl_previews_the_clipboard_after_three_letters_and_parks() {
    let mut r = rig("repl-park", open_state(), vec![cards()]);
    *r.clipboard.clip.borrow_mut() = Clip::Text("let answer = 42;\n".repeat(10));
    keys(&mut r.app, "2pa");
    assert!(r.app.repl.clip.is_none(), "two letters are not enough");
    keys(&mut r.app, "r");
    assert_eq!(r.app.repl.ghost(&[]), "k");
    let text = screen(&r.app, 100, 20);
    assert!(
        text.contains("let answer = 42; let answer = 42; let answer = 42;..."),
        "{text}"
    );
    press(&mut r.app, KeyCode::Tab);
    assert_eq!(r.app.repl.input, "park");
    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.form.is_some());
    keys(&mut r.app, "loop");
    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.repl.focused && r.app.repl.input.is_empty());
    assert!(screen(&r.app, 100, 20).contains("parked a loop snippet"));
}

#[test]
fn park_in_the_repl_refuses_while_a_card_is_edited() {
    let mut r = rig("repl-park-editing", editing_state(), vec![cards()]);
    *r.clipboard.clip.borrow_mut() = Clip::Text("secret".into());
    keys(&mut r.app, "2park");
    assert!(r.app.repl.clip.is_none(), "nothing to preview");
    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.form.is_none());
    assert_eq!(r.app.repl.message(), Some((Kind::Error, NO_PARK_WHILE_EDITING)));
    assert!(r.app.parked.is_empty());
}

#[test]
fn escape_and_ctrl_bracket_leave_the_repl_and_keys_go_to_the_cards() {
    let mut r = rig("repl-focus", open_state(), vec![cards()]);
    keys(&mut r.app, "2j");
    assert_eq!((r.app.cursor, r.app.repl.input.as_str()), (0, "j"));
    press(&mut r.app, KeyCode::Esc);
    keys(&mut r.app, "j");
    assert_eq!(r.app.cursor, 1);
    keys(&mut r.app, "2");
    ctrl(&mut r.app, '[');
    assert!(!r.app.repl.focused);
}

#[test]
fn the_repl_refuses_an_empty_clipboard_and_unknown_commands() {
    let mut r = rig("repl-errors", open_state(), vec![cards()]);
    keys(&mut r.app, "2park");
    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.form.is_none());
    assert_eq!(r.app.repl.message(), Some((Kind::Error, "clipboard is empty")));
    ctrl(&mut r.app, 'u');
    keys(&mut r.app, "zzz");
    press(&mut r.app, KeyCode::Enter);
    assert_eq!(r.app.repl.message(), Some((Kind::Error, "unknown command: zzz")));
}

#[test]
fn cp_path_copies_the_edit_file_path() {
    let responses = vec![cards(), Fake::ok(r#"{"path":"/x/edit.md"}"#)];
    let mut r = rig("repl-path", open_state(), responses);
    keys(&mut r.app, "2cp-");
    press(&mut r.app, KeyCode::Enter);
    assert_eq!(*r.clipboard.copied.borrow(), ["/x/edit.md"]);
    assert!(screen(&r.app, 100, 20).contains("copied /x/edit.md"));
}

#[test]
fn tab_completes_unpark_and_a_parked_title() {
    let mut r = rig("repl-complete", open_state(), vec![cards()]);
    *r.clipboard.clip.borrow_mut() = Clip::Text("x".into());
    ctrl_v(&mut r.app);
    keys(&mut r.app, "borrow loop");
    press(&mut r.app, KeyCode::Enter);
    keys(&mut r.app, "2unp");
    press(&mut r.app, KeyCode::Tab);
    assert_eq!(r.app.repl.input, "unpark ");
    keys(&mut r.app, "bor");
    press(&mut r.app, KeyCode::Tab);
    assert_eq!(r.app.repl.input, "unpark borrow loop");
    assert!(screen(&r.app, 100, 20).contains("edit a card first"));
}

#[test]
fn unpark_in_the_repl_inserts_into_the_edited_card() {
    let with_placeholder = file(FILE_1);
    let responses = vec![
        cards(),          // App::new
        cli_session(),    // apply, session check
        with_placeholder, // edit file
        Fake::ok("{}"),   // the embed
        cards(),          // refresh
    ];
    let mut r = rig("repl-apply", editing_state(), responses);
    r.clipboard.clip.replace(Clip::Text("code".into()));
    keys(&mut r.app, "s");
    ctrl_v(&mut r.app);
    keys(&mut r.app, "snippet");
    press(&mut r.app, KeyCode::Enter);
    keys(&mut r.app, "s2unpark sni");
    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.parked.is_empty(), "{:?}", r.app.repl.message());
    assert!(r.app.repl.message().unwrap().1.starts_with("applied [[snippet]]"));
}

#[test]
fn unpark_picks_by_title_or_number() {
    let titles = ["alpha", "beta", "bet"];
    assert_eq!(parked_index("", &titles), None, "all of them");
    assert_eq!(parked_index("2", &titles), Some(1));
    assert_eq!(parked_index("bet", &titles), Some(2));
    assert_eq!(parked_index("al", &titles), Some(0));
    assert_eq!(parked_index("be", &titles), None);
    assert_eq!(parked_index("4", &titles), None);
    assert_eq!(parked_index("", &[]), None);
}

#[test]
fn ctrl_v_on_an_edited_card_opens_a_form_that_pushes_the_cards_down() {
    // App::new; insert_session: session check + edit file; paste: edit file
    let responses = vec![cards(), cli_session(), file(FILE_1), file(FILE_1)];
    let mut r = rig("paste-form", editing_state(), responses);
    r.clipboard.clip.replace(Clip::Text("fn main() {}".into()));
    let before = row_of(&screen(&r.app, 100, 20), "What is a lifetime?");
    ctrl_v(&mut r.app);
    let form = r.app.form.as_ref().expect("form");
    assert_eq!(form.labels, ["title", "language", "description"]);
    let text = screen(&r.app, 100, 20);
    for expected in [
        "inserting text 1 line",
        "title       | ",
        "language    | ",
        "description | ",
        "enter inserts",
    ] {
        assert!(text.contains(expected), "misses {expected:?}:\n{text}");
    }
    assert!(
        row_of(&text, "What is a lifetime?") > before + 3,
        "pushed down:\n{text}"
    );
}

#[test]
fn filling_the_form_inserts_and_shows_a_message_for_one_second() {
    // App::new; insert_session: session + file; paste: file; submit: POST embed, file
    let responses = vec![
        cards(),
        cli_session(),
        file(FILE_1),
        file(FILE_1),
        Fake::ok("{}"),
        file(FILE_0),
    ];
    let mut r = rig("paste-submit", editing_state(), responses);
    r.clipboard.clip.replace(Clip::Text("fn main() {}".into()));
    ctrl_v(&mut r.app);

    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.form.is_some(), "a title is required");
    assert_eq!(r.app.status.0, Kind::Error);

    keys(&mut r.app, "entry point");
    press(&mut r.app, KeyCode::Tab);
    keys(&mut r.app, "rust");
    press(&mut r.app, KeyCode::Tab);
    keys(&mut r.app, "the main fn; really");
    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.form.is_none());
    let toast = r.app.toast().expect("message");
    assert_eq!(toast.text, "inserted · replaced $$ with [[entry point]]");
    assert!(screen(&r.app, 100, 14).contains("replaced $$ with [[entry point]]"));

    let requests = r.app.engine.client_requests();
    let post = requests.iter().find(|q| q.method.as_str() == "POST").unwrap();
    let Some(crate::backend::http::Body::Json(body)) = &post.body else {
        panic!("json")
    };
    assert_eq!(body["title"], "entry point");
    assert_eq!(body["language"], "rust");
    assert_eq!(
        body["description"], "the main fn; really",
        "semicolons stay in a field"
    );

    std::thread::sleep(std::time::Duration::from_millis(2100));
    assert!(r.app.toast().is_none());
    assert!(screen(&r.app, 100, 14).contains("editing:"));
}

#[test]
fn escape_cancels_the_form() {
    let responses = vec![cards(), cli_session(), file(FILE_1), file(FILE_1)];
    let mut r = rig("paste-cancel", editing_state(), responses);
    r.clipboard.clip.replace(Clip::Text("x".into()));
    ctrl_v(&mut r.app);
    press(&mut r.app, KeyCode::Esc);
    assert!(r.app.form.is_none());
    assert!(r.app.editing(), "still editing");
}

#[test]
fn an_empty_clipboard_opens_no_form() {
    let responses = vec![cards(), cli_session(), file(FILE_1), file(FILE_1)];
    let mut r = rig("paste-empty", editing_state(), responses);
    ctrl_v(&mut r.app);
    assert!(r.app.form.is_none());
    assert_eq!(r.app.status, (Kind::Error, "clipboard is empty".into()));
}

#[test]
fn s_opens_the_park_split_and_ctrl_v_parks_through_a_form() {
    let mut r = rig("park", State::default(), vec![]);
    keys(&mut r.app, "?s");
    assert!(r.app.park_open());
    let text = screen(&r.app, 110, 16);
    for expected in [
        "parked (0)",
        "Nothing parked yet",
        "Paste with ctrl+v.",
        "[ctrl+v] paste",
    ] {
        assert!(text.contains(expected), "misses {expected:?}:\n{text}");
    }

    r.clipboard.clip.replace(Clip::Text("fn a() {}\nb".into()));
    ctrl_v(&mut r.app);
    let text = screen(&r.app, 110, 16);
    assert!(
        text.contains("parking text 2 lines") && text.contains("language"),
        "{text}"
    );

    keys(&mut r.app, "first");
    tab_and(&mut r.app, "rust");
    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.form.is_none());
    assert_eq!(r.app.parked.len(), 1);
    assert_eq!(r.app.parked[0].title, "first");
    assert_eq!(r.app.parked[0].second.as_deref(), Some("rust"));
    let text = screen(&r.app, 110, 16);
    assert!(text.contains("parked (1)") && text.contains("first"), "{text}");
    assert!(text.contains("parked · first"), "{text}");

    keys(&mut r.app, "d");
    assert!(r.app.parked.is_empty());
    press(&mut r.app, KeyCode::Esc);
    assert!(!r.app.park_open());
}

fn tab_and(app: &mut App<Fake>, text: &str) {
    press(app, KeyCode::Tab);
    keys(app, text);
}

#[test]
fn a_card_action_closes_the_park_split_but_to_browser_does_not() {
    let mut r = rig(
        "park-close",
        open_state(),
        vec![cards(), cards(), Fake::ok("{}"), cards()],
    );
    keys(&mut r.app, "s");
    keys(&mut r.app, "P");
    assert!(r.app.park_open(), "to browser leaves it open");
    keys(&mut r.app, "a");
    assert!(!r.app.park_open());
    assert!(r.app.entry.is_some());
}

#[test]
fn enter_in_the_park_applies_the_selected_item_and_unparks_it() {
    let with_placeholder = file(FILE_1);
    let responses = vec![
        cards(),          // App::new
        cli_session(),    // enter: apply, session check
        with_placeholder, // edit file
        Fake::ok("{}"),   // the embed
        cards(),          // refresh
    ];
    let mut r = rig("apply-one", editing_state(), responses);
    r.clipboard.clip.replace(Clip::Text("code".into()));
    keys(&mut r.app, "s");
    ctrl_v(&mut r.app);
    keys(&mut r.app, "snippet");
    press(&mut r.app, KeyCode::Enter);
    assert_eq!(r.app.parked.len(), 1);

    press(&mut r.app, KeyCode::Enter);
    assert!(r.app.overlay.is_none());
    assert!(r.app.parked.is_empty(), "status: {:?}", r.app.status);
    assert!(
        r.app.status.1.starts_with("applied [[snippet]]"),
        "{:?}",
        r.app.status
    );
}

#[test]
fn only_uppercase_q_and_ctrl_c_quit() {
    let mut r = rig("quit", State::default(), vec![]);
    keys(&mut r.app, "q");
    assert!(!r.app.quit, "q is not bound");
    keys(&mut r.app, "Q");
    assert!(r.app.quit);
    let mut r = rig("quit2", State::default(), vec![]);
    r.app
        .handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(r.app.quit);
}

#[test]
fn tick_reports_a_takeover_by_the_web() {
    let mut r = rig("tick", editing_state(), vec![cards(), web_session()]);
    assert!(r.app.editing());
    r.app.tick();
    assert!(!r.app.editing());
    assert_eq!(
        r.app.status,
        (Kind::Warn, "web took over the edit session".into())
    );
}

#[test]
fn picker_popup_is_drawn_over_the_screen() {
    let mut r = rig("render-picker", State::default(), vec![collections()]);
    keys(&mut r.app, "1");
    keys(&mut r.app, "kot");
    let text = screen(&r.app, 100, 24);
    assert!(text.contains("search collection"), "{text}");
    assert!(text.contains("/ kot"), "{text}");
    assert!(text.contains("Kotlin Coroutines"), "{text}");
    assert!(!text.contains("Rust  "), "filtered out: {text}");
}
