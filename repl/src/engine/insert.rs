//! Insert mode: enter reads the clipboard, one line of fields creates the resource and fills the next `$$`.

use crate::backend::client::Client;
use crate::backend::http::Transport;
use crate::engine::card_file;
use crate::engine::fields::{self, Fields};
use crate::engine::resources::{self, Meta};
use crate::system::clipboard::{Clip, Clipboard};
use std::rc::Rc;

pub struct InsertSession<T: Transport> {
    client: Rc<Client<T>>,
    clipboard: Rc<dyn Clipboard>,
    card_short: String,
    done: usize,
    remaining: usize,
    pending: Option<Clip>,
    last_language: Option<String>,
}

impl<T: Transport> InsertSession<T> {
    pub fn new(client: Rc<Client<T>>, clipboard: Rc<dyn Clipboard>, card_short: &str) -> Self {
        let mut session = InsertSession {
            client,
            clipboard,
            card_short: card_short.to_string(),
            done: 0,
            remaining: 0,
            pending: None,
            last_language: None,
        };
        session.refresh();
        session
    }

    /// Best effort: on failure the old count stays.
    fn refresh(&mut self) {
        if let Ok(body) = self.client.get("/api/cards/edit-file", &[]) {
            self.remaining = card_file::placeholders(body["content"].as_str().unwrap_or(""));
        }
    }

    /// `ins 3a1f $$ 1/3`, followed by what the pending paste is and what to answer.
    pub fn label(&self) -> String {
        match &self.pending {
            None => format!("ins {} {}", self.card_short, self.counter()),
            Some(clip) => {
                let hint = if matches!(clip, Clip::Text(_)) {
                    "title ; lang ; desc"
                } else {
                    "title ; alt ; desc"
                };
                format!(
                    "ins {} {} [{}] {hint}",
                    self.card_short,
                    self.counter(),
                    clip.preview()
                )
            }
        }
    }

    pub fn awaiting_input(&self) -> bool {
        self.pending.is_some()
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    fn counter(&self) -> String {
        format!(
            "{} {}/{}",
            card_file::PLACEHOLDER,
            self.done,
            self.done + self.remaining
        )
    }

    pub fn read_clipboard(&mut self) -> Result<(), String> {
        self.refresh();
        match self.clipboard.read()? {
            Clip::Empty => Err("clipboard is empty".into()),
            clip => {
                self.pending = Some(clip);
                Ok(())
            }
        }
    }

    pub fn pending(&self) -> Option<&Clip> {
        self.pending.as_ref()
    }

    /// How many `$$` the card still has.
    pub fn remaining(&self) -> usize {
        self.remaining
    }

    pub fn submit(&mut self, line: &str) -> Result<String, String> {
        self.submit_fields(fields::parse(line))
    }

    pub fn submit_fields(&mut self, fields: Fields) -> Result<String, String> {
        let clip = self.pending.clone().ok_or("nothing pending")?;
        let Fields {
            title,
            second,
            description,
        } = fields;
        if title.is_empty() {
            return Err("title is required (empty line cancels)".into());
        }
        let is_text = matches!(clip, Clip::Text(_));
        let second = if is_text {
            second.or_else(|| self.last_language.clone())
        } else {
            second
        };
        let meta = Meta {
            title: title.clone(),
            second: second.clone(),
            description,
        };
        let had_placeholder = self.remaining > 0;
        match &clip {
            Clip::Text(code) => resources::create_embed(&self.client, code, &meta)?,
            Clip::Image { png, .. } => resources::create_image(&self.client, png.clone(), &meta)?,
            Clip::Empty => return Err("nothing pending".into()),
        };
        self.pending = None;
        if is_text {
            self.last_language = second;
        }
        self.refresh();
        if had_placeholder {
            self.done += 1;
            Ok(format!(
                "ok {}/{} [[{title}]]",
                self.done,
                self.done + self.remaining
            ))
        } else {
            Ok(format!(
                "ok [[{title}]] (no {} left, only added to the resource list)",
                card_file::PLACEHOLDER
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::client::fake::Fake;
    use crate::backend::http::{Body, Response};
    use crate::system::clipboard::Fake as FakeClipboard;
    use serde_json::json;

    const FILE_2: &str = "id\n\n----------\n\nQ $$ x $$\n\n----------\n\nA\n\n----------\n";
    const FILE_1: &str = "id\n\n----------\n\nQ [[a]] x $$\n\n----------\n\nA\n\n----------\n";

    fn file(content: &str) -> Result<Response, String> {
        Fake::ok(&json!({ "content": content }).to_string())
    }

    fn session(
        responses: Vec<Result<Response, String>>,
        clip: Clip,
    ) -> (InsertSession<Fake>, Rc<Client<Fake>>, Rc<FakeClipboard>) {
        let client = Rc::new(Client::new(Fake::new(responses)));
        let clipboard = Rc::new(FakeClipboard::new(clip));
        let s = InsertSession::new(client.clone(), clipboard.clone(), "3a1f");
        (s, client, clipboard)
    }

    #[test]
    fn text_paste_end_to_end() {
        // new: refresh; enter: refresh; submit: POST embed, refresh
        let (mut s, client, _) = session(
            vec![file(FILE_2), file(FILE_2), Fake::ok("{}"), file(FILE_1)],
            Clip::Text("fn main() {}\n".into()),
        );
        assert_eq!(s.label(), "ins 3a1f $$ 0/2");

        s.read_clipboard().unwrap();
        assert_eq!(s.label(), "ins 3a1f $$ 0/2 [text 1 line] title ; lang ; desc");

        assert_eq!(
            s.submit("entry point ; rust ; the main fn"),
            Ok("ok 1/2 [[entry point]]".to_string())
        );
        assert_eq!(s.label(), "ins 3a1f $$ 1/2");

        let requests = client.transport().requests.borrow();
        let post = &requests[2];
        assert_eq!(post.path, "/api/resources/embeds");
        assert_eq!(
            post.body,
            Some(Body::Json(json!({
                "title": "entry point", "code": "fn main() {}\n", "language": "rust", "description": "the main fn"
            })))
        );
    }

    #[test]
    fn language_carries_over_to_the_next_snippet() {
        let (mut s, client, _) = session(
            vec![
                file(FILE_2),
                file(FILE_2),
                Fake::ok("{}"),
                file(FILE_1),
                file(FILE_1),
                Fake::ok("{}"),
                file(""),
            ],
            Clip::Text("a".into()),
        );
        s.read_clipboard().unwrap();
        s.submit("one ; kotlin").unwrap();
        s.read_clipboard().unwrap();
        s.submit("two").unwrap();
        let requests = client.transport().requests.borrow();
        assert_eq!(
            requests[5].body,
            Some(Body::Json(
                json!({ "title": "two", "code": "a", "language": "kotlin" })
            ))
        );
    }

    #[test]
    fn image_paste_is_multipart_with_alt() {
        let clip = Clip::Image {
            png: vec![9, 9],
            width: 2,
            height: 3,
        };
        let (mut s, client, _) = session(vec![file(FILE_1), file(FILE_1), Fake::ok("{}"), file("")], clip);
        s.read_clipboard().unwrap();
        assert!(s.label().contains("[image 2x3] title ; alt ; desc"));
        assert_eq!(
            s.submit("diagram ; ownership"),
            Ok("ok 1/1 [[diagram]]".to_string())
        );
        let requests = client.transport().requests.borrow();
        let Some(Body::Multipart(form)) = &requests[2].body else {
            panic!("expected multipart")
        };
        assert_eq!(requests[2].path, "/api/resources/images");
        assert!(form.fields.contains(&("alt".into(), "ownership".into())));
        assert_eq!(form.file.data, vec![9, 9]);
    }

    #[test]
    fn missing_title_keeps_the_paste_until_it_is_cancelled() {
        let (mut s, _, _) = session(vec![file(FILE_1), file(FILE_1)], Clip::Text("x".into()));
        s.read_clipboard().unwrap();
        assert!(s.submit(" ; rust").unwrap_err().contains("title is required"));
        assert!(s.awaiting_input());
        s.cancel();
        assert!(!s.awaiting_input());
    }

    #[test]
    fn empty_clipboard_is_an_error() {
        let (mut s, _, _) = session(vec![file(FILE_1), file(FILE_1)], Clip::Empty);
        assert_eq!(s.read_clipboard(), Err("clipboard is empty".to_string()));
        assert!(!s.awaiting_input());
    }

    #[test]
    fn no_placeholder_left_still_adds_the_resource() {
        let (mut s, _, _) = session(
            vec![file("id\n\n----------\n\nQ\n\n----------\n\nA\n\n----------\n"); 1]
                .into_iter()
                .chain([file(""), Fake::ok("{}"), file("")])
                .collect(),
            Clip::Text("x".into()),
        );
        s.read_clipboard().unwrap();
        let text = s.submit("t").unwrap();
        assert!(text.starts_with("ok [[t]] (no $$ left"));
        assert_eq!(s.label(), "ins 3a1f $$ 0/0");
    }

    #[test]
    fn a_failed_upload_keeps_the_paste_for_a_retry() {
        let (mut s, _, _) = session(
            vec![
                file(FILE_1),
                file(FILE_1),
                Ok(Response {
                    status: 409,
                    body: r#"{"message":"different card"}"#.into(),
                }),
            ],
            Clip::Text("x".into()),
        );
        s.read_clipboard().unwrap();
        assert_eq!(s.submit("t"), Err("409 different card".to_string()));
        assert!(s.pending.is_some());
        assert_eq!(s.done, 0);
    }
}
