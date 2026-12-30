//! Commands for AI agents: no edit session of their own, the TUI's open collection and card are the default target,
//! and every one can answer in JSON. Cards are addressed by id prefix; a number of up to three digits is a position
//! in the open collection.

use crate::backend::http::Transport;
use crate::engine::attach::{check_linked, markers};
use crate::engine::card_file;
use crate::engine::commands::{Engine, Failure, name_of, short_id, truncate};
use serde_json::{Value, json};

pub(crate) fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

pub(crate) fn first_line(text: &str) -> String {
    truncate(text.lines().next().unwrap_or(""), 70)
}

fn is_position(token: &str) -> bool {
    !token.is_empty() && token.len() <= 3 && token.chars().all(|c| c.is_ascii_digit())
}

pub(crate) fn card_id(card: &Value) -> &str {
    card["id"].as_str().unwrap_or("")
}

/// The card `token` names in `pool`, `None` when there is none.
pub(crate) fn pick(pool: &[Value], token: &str) -> Result<Option<Value>, Failure> {
    if is_position(token) {
        let n: usize = token.parse().unwrap_or(0);
        return Ok(n.checked_sub(1).and_then(|i| pool.get(i)).cloned());
    }
    let wanted = token.to_lowercase();
    let found: Vec<&Value> = pool.iter().filter(|c| card_id(c).starts_with(&wanted)).collect();
    match found.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some((*one).clone())),
        many => Err(format!(
            "'{token}' matches several cards: {}",
            many.iter()
                .map(|c| short_id(card_id(c)))
                .collect::<Vec<_>>()
                .join(", ")
        )
        .into()),
    }
}

/// A name is not empty and has no `]`, so `[[]]` and `[[0, 1], [2, 3]]` are plain text.
///
/// Keep in sync with `REFERENCE_REGEX` in BulkCardService.kt and web/src/lib/references.ts.
pub(crate) fn references(text: &str) -> Vec<String> {
    let mut found = vec![];
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find(']') else { break };
        if end > 0 && after[end..].starts_with("]]") {
            found.push(after[..end].to_string());
            rest = &after[end + 2..];
        } else {
            rest = &rest[start + 1..];
        }
    }
    found
}

#[derive(Default)]
pub(crate) struct Pools {
    context: Option<Vec<Value>>,
    all: Option<Vec<Value>>,
}

/// The new texts of `set`.
#[derive(Debug, Default, Clone)]
pub struct Texts {
    pub question: Option<String>,
    pub answer: Option<String>,
}

impl<T: Transport + 'static> Engine<T> {
    pub(crate) fn cards_in(&self, collection_id: &str) -> Result<Vec<Value>, String> {
        let body = self
            .client
            .get("/api/cards", &[("collectionId", collection_id)])?;
        Ok(body["items"]
            .as_array()
            .ok_or("unexpected response: no items")?
            .clone())
    }

    pub(crate) fn all_cards(&self) -> Result<Vec<Value>, String> {
        let body = self.client.get("/api/cards", &[])?;
        Ok(body["items"]
            .as_array()
            .ok_or("unexpected response: no items")?
            .clone())
    }

    /// `query`, or the collection the TUI has open.
    fn context_collection(&self, query: Option<&str>) -> Result<Value, Failure> {
        if let Some(q) = query {
            return self.find_collection(q);
        }
        let id = self
            .state
            .collection_id
            .clone()
            .ok_or("no collection open in the TUI (open one, or pass -c <name>)")?;
        self.collections()?
            .into_iter()
            .find(|c| c["id"].as_str() == Some(id.as_str()))
            .ok_or_else(|| "the open collection does not exist any more".into())
    }

    /// The card `token` names: in the collection of the TUI (or `-c`) first, then in all of them. Without a token,
    /// the card the TUI is editing or has selected.
    fn find_card(&self, token: Option<&str>, collection: Option<&str>) -> Result<Value, Failure> {
        let Some(token) = token else {
            let id = self
                .state
                .card_id
                .clone()
                .or_else(|| self.state.selected_id.clone())
                .ok_or("no card selected in the TUI (pass a card id, see `cards --json`)")?;
            return Ok(self.client.get(&format!("/api/cards/{id}"), &[])?);
        };
        self.lookup(token, collection, &mut Pools::default())
    }

    /// Looks `token` up, loading each list of cards at most once per `pools`.
    pub(crate) fn lookup(
        &self,
        token: &str,
        collection: Option<&str>,
        pools: &mut Pools,
    ) -> Result<Value, Failure> {
        if pools.context.is_none() {
            let id = match collection {
                Some(q) => self.find_collection(q)?["id"].as_str().map(String::from),
                None => self.state.collection_id.clone(),
            };
            pools.context = Some(match id {
                Some(id) => self.cards_in(&id)?,
                None => vec![],
            });
        }
        if let Some(card) = pick(pools.context.as_deref().unwrap_or_default(), token)? {
            return Ok(card);
        }
        if is_position(token) {
            return Err(format!("no card {token} in the open collection (use a card id)").into());
        }
        if collection.is_none() {
            if pools.all.is_none() {
                pools.all = Some(self.all_cards()?);
            }
            if let Some(card) = pick(pools.all.as_deref().unwrap_or_default(), token)? {
                return Ok(card);
            }
        }
        Err(format!("no card matches '{token}'").into())
    }

    fn find_cards(&self, tokens: &[String], collection: Option<&str>) -> Result<Vec<Value>, Failure> {
        if tokens.is_empty() {
            return Err("which cards? (give card ids, see `cards --json`)".into());
        }
        let mut pools = Pools::default();
        let mut cards: Vec<Value> = vec![];
        for token in tokens {
            let card = self.lookup(token, collection, &mut pools)?;
            if !cards.iter().any(|c| card_id(c) == card_id(&card)) {
                cards.push(card);
            }
        }
        Ok(cards)
    }

    pub(crate) fn session_card(&self) -> Result<Option<String>, String> {
        let body = self.client.get("/api/cards/edit-session", &[])?;
        Ok(body["session"]["cardId"].as_str().map(String::from))
    }

    /// Deleting or moving the card in the bridge file would be undone by the next save of the editor.
    pub(crate) fn refuse_session_cards(&self, cards: &[Value]) -> Result<(), Failure> {
        if let Some(editing) = self.session_card()?
            && cards.iter().any(|c| card_id(c) == editing)
        {
            return Err(format!(
                "{} is being edited (run `done` in the TUI first)",
                short_id(&editing)
            )
            .into());
        }
        Ok(())
    }

    pub fn ls_json(&self, filter: &str) -> Result<String, Failure> {
        let needle = filter.to_lowercase();
        let items: Vec<Value> = self
            .collections()?
            .into_iter()
            .filter(|c| name_of(c).to_lowercase().contains(&needle))
            .collect();
        Ok(pretty(&Value::Array(items)))
    }

    /// The full cards of the collection, as the backend reports them.
    pub fn cards_json(&self, collection: Option<&str>) -> Result<String, Failure> {
        let collection = self.context_collection(collection)?;
        let cards = self.cards_in(collection["id"].as_str().unwrap_or(""))?;
        Ok(pretty(&json!({
            "collection": {"id": collection["id"], "name": collection["name"]},
            "cards": cards,
        })))
    }

    pub fn show(&self, token: Option<&str>, collection: Option<&str>, json: bool) -> Result<String, Failure> {
        let card = self.find_card(token, collection)?;
        let id = card_id(&card).to_string();
        let resources = self.client.get(&format!("/api/cards/{id}/resources"), &[])?;
        let items = resources["items"].as_array().cloned().unwrap_or_default();
        let editing = self.session_card()?.as_deref() == Some(id.as_str());
        if json {
            let mut full = card.clone();
            full["resources"] = Value::Array(items);
            full["editing"] = json!(editing);
            return Ok(pretty(&full));
        }
        let mut lines = vec![format!("{id}{}", if editing { "  (being edited)" } else { "" })];
        lines.push(format!("Q: {}", card["questionText"].as_str().unwrap_or("")));
        lines.push(format!("A: {}", card["answerText"].as_str().unwrap_or("")));
        for item in &items {
            lines.push(match item["kind"].as_str() {
                Some("embed") => format!(
                    "resource: [[{}]] code ({})",
                    item["title"].as_str().unwrap_or(""),
                    item["language"].as_str().unwrap_or("text")
                ),
                kind => format!(
                    "resource: {} {}",
                    kind.unwrap_or("file"),
                    item["filename"].as_str().unwrap_or("")
                ),
            });
        }
        Ok(lines.join("\n"))
    }

    /// Writes the texts: into the bridge file for the card of the edit session, else with a patch. Returns the way.
    pub(crate) fn write_texts(&self, id: &str, texts: &Texts) -> Result<&'static str, Failure> {
        if self.session_card()?.as_deref() == Some(id) {
            let path = self.bridge_file_path()?;
            let content = std::fs::read_to_string(&path).map_err(|e| format!("reading {path}: {e}"))?;
            if [&texts.question, &texts.answer]
                .iter()
                .any(|t| t.as_deref().is_some_and(|t| t.contains(card_file::SEP)))
            {
                return Err(format!(
                    "the text contains {}, which the bridge file uses as a separator",
                    card_file::SEP
                )
                .into());
            }
            let updated =
                card_file::with_texts(&content, id, texts.question.as_deref(), texts.answer.as_deref())
                    .ok_or("the bridge file holds another card (run `done` in the TUI first)")?;
            std::fs::write(&path, updated).map_err(|e| format!("writing {path}: {e}"))?;
            return Ok("bridge-file");
        }
        let mut body = json!({});
        if let Some(q) = &texts.question {
            body["questionText"] = json!(q);
        }
        if let Some(a) = &texts.answer {
            body["answerText"] = json!(a);
        }
        self.client.patch(&format!("/api/cards/{id}"), body)?;
        Ok("patch")
    }

    /// Keeps what an operation changed, so `undo` can reverse it, and returns its number. A ledger that cannot be
    /// written is only a warning.
    pub(crate) fn record(&self, op: &str, summary: String, data: Value) -> Option<u64> {
        self.ledger
            .append(op, &summary, data)
            .map_err(|e| eprintln!("warning: not logged, undo will not know this: {e}"))
            .ok()
    }

    /// Changes the question and/or answer. The card of the edit session goes through the bridge file, because the
    /// server saves that file over the card on the next write of the editor; any other card is patched.
    pub fn set(
        &self,
        token: Option<&str>,
        collection: Option<&str>,
        texts: &Texts,
        allow_missing: bool,
        dry_run: bool,
        json: bool,
    ) -> Result<String, Failure> {
        if texts.question.is_none() && texts.answer.is_none() {
            return Err("nothing to set (--q, --a, --q-file, --a-file)".into());
        }
        let card = self.find_card(token, collection)?;
        let id = card_id(&card).to_string();
        let text_or_old = |new: &Option<String>, key: &str| {
            new.clone()
                .unwrap_or_else(|| card[key].as_str().unwrap_or("").to_string())
        };
        let question = text_or_old(&texts.question, "questionText");
        let answer = text_or_old(&texts.answer, "answerText");
        let has_references = !references(&question).is_empty() || !references(&answer).is_empty();
        let in_file = if has_references && self.session_card()?.as_deref() == Some(id.as_str()) {
            let path = self.bridge_file_path()?;
            let content = std::fs::read_to_string(&path).map_err(|e| format!("reading {path}: {e}"))?;
            Some(card_file::resource_names(&content, &id))
        } else {
            None
        };
        let linking = self.linking(&card, &question, &answer, in_file.as_deref(), allow_missing)?;
        if in_file.is_some() && !linking.link.is_empty() {
            return Err(format!(
                "{} is being edited, so {} cannot be linked (run `done` in the TUI first); nothing saved",
                short_id(&id),
                markers(&linking.link)
            )
            .into());
        }
        let mut saved = None;
        let via = if dry_run {
            "dry run, nothing saved"
        } else if linking.link.is_empty() {
            self.write_texts(&id, texts)?
        } else {
            let mut body = json!({"addResourcesFromBulkDir": linking.link});
            if let Some(q) = &texts.question {
                body["questionText"] = json!(q);
            }
            if let Some(a) = &texts.answer {
                body["answerText"] = json!(a);
            }
            saved = Some(self.client.patch(&format!("/api/cards/{id}"), body)?);
            "patch"
        };
        let change = |field: &str, new: &Option<String>| {
            new.as_ref().map(|new| {
                (
                    field.to_string(),
                    card[format!("{field}Text")].as_str().unwrap_or("").to_string(),
                    new.clone(),
                )
            })
        };
        let changes: Vec<(String, String, String)> = [
            change("question", &texts.question),
            change("answer", &texts.answer),
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut after = json!({});
        for (field, _, new) in &changes {
            after[format!("{field}Text")] = json!(new);
        }
        let fields: Vec<&str> = changes.iter().map(|(f, _, _)| f.as_str()).collect();
        if let Some(saved) = &saved {
            after["resourceLinks"] = saved["resourceLinks"].clone();
        }
        if !dry_run {
            self.record(
                "set",
                format!("{} {}", short_id(&id), fields.join("+")),
                json!({"card": card, "after": after}),
            );
        }
        if let Some(saved) = &saved {
            check_linked(&card, saved, &linking)?;
        }
        if json {
            let mut out =
                json!({"id": id, "via": via, "linked": linking.link, "unresolved": linking.unresolved});
            if !linking.deferred.is_empty() {
                out["not_linked_while_editing"] = json!(linking.deferred);
            }
            for (field, before, after) in &changes {
                out[field] = json!({"before": before, "after": after});
            }
            return Ok(pretty(&out));
        }
        let mut lines = vec![format!(
            "{} {via}{}",
            short_id(&id),
            if via == "bridge-file" {
                " (saved when the server picks up the file)"
            } else {
                ""
            }
        )];
        for (field, before, after) in changes {
            if before == after {
                lines.push(format!("{field}: unchanged"));
            } else {
                lines.push(format!(
                    "{field}:\n  - {}\n  + {}",
                    first_line(&before),
                    first_line(&after)
                ));
            }
        }
        lines.extend(linking.lines(&id, dry_run));
        Ok(lines.join("\n"))
    }

    pub fn rm(
        &mut self,
        tokens: &[String],
        collection: Option<&str>,
        yes: bool,
        json: bool,
    ) -> Result<String, Failure> {
        let cards = self.find_cards(tokens, collection)?;
        let listing = cards
            .iter()
            .map(|c| {
                format!(
                    "{} {}",
                    short_id(card_id(c)),
                    first_line(c["questionText"].as_str().unwrap_or(""))
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !yes {
            return Err(format!(
                "would delete {} card(s):\n{listing}\npass --yes to delete",
                cards.len()
            )
            .into());
        }
        self.refuse_session_cards(&cards)?;
        for card in &cards {
            self.client.delete(&format!("/api/cards/{}", card_id(card)))?;
        }
        let gone = |id: &Option<String>| {
            id.as_deref()
                .is_some_and(|id| cards.iter().any(|c| card_id(c) == id))
        };
        self.record(
            "rm",
            format!("{} card(s): {}", cards.len(), listing.replace('\n', ", ")),
            json!({"cards": cards}),
        );
        if gone(&self.state.selected_id) {
            self.state.selected_id = None;
            self.save_state();
        }
        if json {
            return Ok(pretty(&json!({"deleted": cards})));
        }
        Ok(format!("deleted {} card(s):\n{listing}", cards.len()))
    }

    /// Moves the cards to the end of another collection.
    pub fn mv(
        &mut self,
        tokens: &[String],
        to: Option<&str>,
        collection: Option<&str>,
        json: bool,
    ) -> Result<String, Failure> {
        let to = to.ok_or("usage: mv <card>... --to <collection>")?;
        let target = self.find_collection(to)?;
        let target_id = target["id"].as_str().unwrap_or("").to_string();
        let cards = self.find_cards(tokens, collection)?;
        if let Some(c) = cards
            .iter()
            .find(|c| c["collectionId"].as_str() == Some(target_id.as_str()))
        {
            return Err(format!("{} is already in {}", short_id(card_id(c)), name_of(&target)).into());
        }
        self.refuse_session_cards(&cards)?;
        let next = self
            .cards_in(&target_id)?
            .iter()
            .filter_map(|c| c["sortOrder"].as_i64())
            .max()
            .map_or(0, |m| m + 1);
        let mut moved = vec![];
        for (i, card) in cards.iter().enumerate() {
            let updated = self.client.patch(
                &format!("/api/cards/{}", card_id(card)),
                json!({"collectionId": target_id, "sortOrder": next + i as i64}),
            )?;
            moved.push(updated);
        }
        self.record(
            "mv",
            format!(
                "{} card(s) to {}: {}",
                moved.len(),
                name_of(&target),
                moved
                    .iter()
                    .map(|c| short_id(card_id(c)))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            json!({"cards": cards, "to": target_id}),
        );
        if json {
            return Ok(pretty(
                &json!({"collection": {"id": target_id, "name": name_of(&target)}, "moved": moved}),
            ));
        }
        Ok(format!(
            "moved {} card(s) to {}: {}",
            moved.len(),
            name_of(&target),
            moved
                .iter()
                .map(|c| short_id(card_id(c)))
                .collect::<Vec<_>>()
                .join(" ")
        ))
    }

    /// Puts the given cards first in the given order; the others follow in their current order.
    pub fn sort(&self, tokens: &[String], collection: Option<&str>, json: bool) -> Result<String, Failure> {
        let target = self.context_collection(collection)?;
        let current = self.cards_in(target["id"].as_str().unwrap_or(""))?;
        if tokens.is_empty() {
            return Err("usage: sort <card>... (these first, in this order; the others follow)".into());
        }
        let mut order: Vec<Value> = vec![];
        for token in tokens {
            let card =
                pick(&current, token)?.ok_or_else(|| format!("no card '{token}' in {}", name_of(&target)))?;
            if !order.iter().any(|c| card_id(c) == card_id(&card)) {
                order.push(card);
            }
        }
        for card in &current {
            if !order.iter().any(|c| card_id(c) == card_id(card)) {
                order.push(card.clone());
            }
        }
        let mut changed = 0;
        for (i, card) in order.iter().enumerate() {
            if card["sortOrder"].as_i64() != Some(i as i64) {
                self.client
                    .patch(&format!("/api/cards/{}", card_id(card)), json!({"sortOrder": i}))?;
                changed += 1;
            }
        }
        if changed > 0 {
            let before: Vec<Value> = current
                .iter()
                .map(|c| json!({"id": c["id"], "sortOrder": c["sortOrder"]}))
                .collect();
            self.record(
                "sort",
                format!("{} ({changed} card(s) moved)", name_of(&target)),
                json!({"collectionId": target["id"], "before": before}),
            );
        }
        if json {
            let ids: Vec<&str> = order.iter().map(card_id).collect();
            return Ok(pretty(
                &json!({"collection": {"id": target["id"], "name": target["name"]}, "order": ids}),
            ));
        }
        Ok(order
            .iter()
            .enumerate()
            .map(|(i, c)| {
                format!(
                    "{} {} {}",
                    i + 1,
                    short_id(card_id(c)),
                    first_line(c["questionText"].as_str().unwrap_or(""))
                )
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// Creates a collection, under `parent` if given, after its siblings. Fails when that parent already has one of
    /// this name, so a repeated command does not make a twin. `open` also makes it the collection the TUI shows.
    pub fn new_collection(
        &mut self,
        name: &str,
        parent: Option<&str>,
        open: bool,
        json: bool,
    ) -> Result<String, Failure> {
        let name = name.trim();
        if name.is_empty() {
            return Err("usage: new-collection <name> [--parent <collection>] [--open]".into());
        }
        let parent = parent.map(|q| self.find_collection(q)).transpose()?;
        let parent_id = parent.as_ref().and_then(|p| p["id"].as_str());
        let siblings: Vec<Value> = self
            .collections()?
            .into_iter()
            .filter(|c| c["parentId"].as_str() == parent_id)
            .collect();
        if siblings.iter().any(|c| name_of(c).eq_ignore_ascii_case(name)) {
            return Err(format!(
                "{} already has a collection '{name}' (use it, or pick another name)",
                parent.as_ref().map_or("the top level", |p| name_of(p))
            )
            .into());
        }
        let next = siblings
            .iter()
            .filter_map(|c| c["sortOrder"].as_i64())
            .max()
            .map_or(0, |m| m + 1);
        let created = self.client.post(
            "/api/collections",
            json!({"name": name, "parentId": parent_id, "sortOrder": next}),
        )?;
        let place = parent
            .as_ref()
            .map_or(String::new(), |p| format!(" under {}", name_of(p)));
        self.record(
            "new-collection",
            format!("{name}{place}"),
            json!({"collection": created}),
        );
        if open {
            self.select_collection(&created);
        }
        if json {
            return Ok(pretty(&created));
        }
        Ok(format!(
            "created {name}{place} {}{}",
            short_id(card_id(&created)),
            if open { " (open)" } else { "" }
        ))
    }

    /// Cards whose question or answer contains the text, in all collections or in `collection`.
    pub fn find(&self, text: &str, collection: Option<&str>, json: bool) -> Result<String, Failure> {
        if text.trim().is_empty() {
            return Err("usage: find <text>".into());
        }
        let needle = text.to_lowercase();
        let collections = self.collections()?;
        let cards = match collection {
            Some(q) => self.cards_in(self.find_collection(q)?["id"].as_str().unwrap_or(""))?,
            None => self.all_cards()?,
        };
        let name_for = |card: &Value| {
            collections
                .iter()
                .find(|c| c["id"] == card["collectionId"])
                .map_or("?", |c| name_of(c))
                .to_string()
        };
        let mut hits = vec![];
        for card in &cards {
            let question = card["questionText"].as_str().unwrap_or("");
            let answer = card["answerText"].as_str().unwrap_or("");
            let (field, source) = match (
                question.to_lowercase().contains(&needle),
                answer.to_lowercase().contains(&needle),
            ) {
                (true, true) => ("both", question),
                (true, false) => ("question", question),
                (false, true) => ("answer", answer),
                _ => continue,
            };
            let line = source
                .lines()
                .find(|l| l.to_lowercase().contains(&needle))
                .unwrap_or("");
            hits.push((name_for(card), card.clone(), field, truncate(line.trim(), 80)));
        }
        if json {
            return Ok(pretty(&Value::Array(
                hits.iter()
                    .map(|(name, card, field, line)| {
                        json!({"collection": name, "id": card["id"], "collectionId": card["collectionId"], "field": field, "line": line})
                    })
                    .collect(),
            )));
        }
        if hits.is_empty() {
            return Ok(format!("nothing matches '{text}'"));
        }
        Ok(hits
            .iter()
            .map(|(name, card, field, line)| format!("{name}  {}  {field}: {line}", short_id(card_id(card))))
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// Creates the cards of `{"cards":[{"questionText":..,"answerText":..}]}` at the end of the collection, linking
    /// the `[[name]]` files of the bulk resources directory. Fails before creating anything when one is missing.
    pub fn import(&self, content: &str, collection: Option<&str>, json: bool) -> Result<String, Failure> {
        let parsed: Value = serde_json::from_str(content).map_err(|e| format!("not valid JSON: {e}"))?;
        let cards = parsed["cards"]
            .as_array()
            .filter(|cards| !cards.is_empty())
            .ok_or("expected {\"cards\":[{\"questionText\":..,\"answerText\":..}]}")?;
        let mut wanted: Vec<String> = vec![];
        for (i, card) in cards.iter().enumerate() {
            let (Some(q), Some(a)) = (card["questionText"].as_str(), card["answerText"].as_str()) else {
                return Err(format!("card {} needs questionText and answerText strings", i + 1).into());
            };
            for name in references(q).into_iter().chain(references(a)) {
                if !wanted.contains(&name) {
                    wanted.push(name);
                }
            }
        }
        let target = self.context_collection(collection)?;
        let bulk = self.client.get("/api/resources/bulk", &[])?;
        let available: Vec<&str> = bulk["names"]
            .as_array()
            .map(|names| names.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let missing: Vec<&String> = wanted
            .iter()
            .filter(|n| !available.contains(&n.as_str()))
            .collect();
        if !missing.is_empty() {
            let missing: Vec<String> = missing.into_iter().cloned().collect();
            return Err(self.missing_files(&missing)?.into());
        }
        let created = self.client.post(
            "/api/cards/bulk",
            json!({"collectionId": target["id"], "content": content}),
        )?;
        let items = created["items"].as_array().cloned().unwrap_or_default();
        self.record(
            "import",
            format!("{} card(s) into {}", items.len(), name_of(&target)),
            json!({"collectionId": target["id"], "created": items}),
        );
        if json {
            return Ok(pretty(&created));
        }
        Ok(format!(
            "imported {} card(s) into {}\n{}",
            items.len(),
            name_of(&target),
            items
                .iter()
                .map(|c| format!(
                    "{} {}",
                    short_id(card_id(c)),
                    first_line(c["questionText"].as_str().unwrap_or(""))
                ))
                .collect::<Vec<_>>()
                .join("\n")
        ))
    }

    /// Replaces the code of a code resource of the card; every card that references it shows the new code.
    pub fn set_resource(
        &self,
        token: Option<&str>,
        collection: Option<&str>,
        name: &str,
        code: &str,
    ) -> Result<String, Failure> {
        let card = self.find_card(token, collection)?;
        let id = card_id(&card);
        let resources = self.client.get(&format!("/api/cards/{id}/resources"), &[])?;
        let items = resources["items"].as_array().cloned().unwrap_or_default();
        let embed = items
            .iter()
            .find(|r| r["kind"].as_str() == Some("embed") && r["title"].as_str() == Some(name))
            .ok_or_else(|| {
                let names: Vec<&str> = items
                    .iter()
                    .filter(|r| r["kind"].as_str() == Some("embed"))
                    .filter_map(|r| r["title"].as_str())
                    .collect();
                format!(
                    "{} has no code resource '{name}' (it has: {})",
                    short_id(id),
                    if names.is_empty() {
                        "none".to_string()
                    } else {
                        names.join(", ")
                    }
                )
            })?;
        let embed_id = embed["id"].as_str().unwrap_or("");
        self.client
            .patch(&format!("/api/embeds/{embed_id}/code"), json!({"code": code}))?;
        Ok(format!("updated [[{name}]] ({} lines)", code.lines().count()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::client::fake::Fake;
    use crate::backend::http::Response;
    use crate::system::clipboard::{Clip, Fake as FakeClipboard};
    use crate::system::state::{State, Store};
    use std::rc::Rc;

    const C1: &str = "2970ccce-410c-4462-a5e7-5962d2af795b";
    const C2: &str = "11111111-2222-3333-4444-555555555555";
    const A: &str = "3a1f0000-aaaa-bbbb-cccc-dddddddddddd";
    const B: &str = "22220000-aaaa-bbbb-cccc-dddddddddddd";

    fn ok(v: Value) -> Result<Response, String> {
        Fake::ok(&v.to_string())
    }

    fn collections() -> Result<Response, String> {
        ok(json!({"items":[{"id":C1,"name":"Rust"},{"id":C2,"name":"Kotlin"}]}))
    }

    fn card(id: &str, collection: &str, q: &str, a: &str, order: i64) -> Value {
        json!({"id":id,"collectionId":collection,"questionText":q,"answerText":a,"sortOrder":order,"resourceLinks":[]})
    }

    fn cards(items: Vec<Value>) -> Result<Response, String> {
        ok(json!({ "items": items }))
    }

    fn two_cards() -> Result<Response, String> {
        cards(vec![
            card(A, C1, "What is a borrow?", "A reference", 0),
            card(B, C1, "What is a move?", "Ownership", 1),
        ])
    }

    fn no_session() -> Result<Response, String> {
        Fake::ok(r#"{"session":null}"#)
    }

    fn session_of(card: &str) -> Result<Response, String> {
        ok(json!({"session":{"cardId":card,"startedAt":"x"}}))
    }

    struct Rig {
        engine: Engine<Fake>,
        dir: std::path::PathBuf,
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn rig(name: &str, state: State, responses: Vec<Result<Response, String>>) -> Rig {
        let dir = std::env::temp_dir().join(format!("anki-repl-agent-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::new(&dir);
        store.save(&state).unwrap();
        let engine = Engine::new(
            Fake::new(responses),
            store,
            Rc::new(FakeClipboard::new(Clip::Empty)),
        );
        Rig { engine, dir }
    }

    fn open_state() -> State {
        State {
            collection_id: Some(C1.into()),
            collection_name: Some("Rust".into()),
            ..State::default()
        }
    }

    fn requests(r: &Rig) -> Vec<String> {
        r.engine
            .client_requests()
            .iter()
            .map(|q| format!("{} {}", q.method.as_str(), q.path))
            .collect()
    }

    fn body(r: &Rig, index: usize) -> Value {
        match &r.engine.client_requests()[index].body {
            Some(crate::backend::http::Body::Json(v)) => v.clone(),
            other => panic!("json body expected, got {other:?}"),
        }
    }

    fn ids(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn positions_are_up_to_three_digits_and_ids_are_prefixes() {
        let pool = vec![card(A, C1, "a", "", 0), card(B, C1, "b", "", 1)];
        assert_eq!(pick(&pool, "2").unwrap().unwrap()["id"], B);
        assert_eq!(pick(&pool, "9").unwrap(), None);
        assert_eq!(pick(&pool, "3A1F").unwrap().unwrap()["id"], A);
        assert_eq!(pick(&pool, "zzzz").unwrap(), None);
        let same = vec![card("abc1", C1, "", "", 0), card("abc2", C1, "", "", 1)];
        assert!(pick(&same, "abc").unwrap_err().to_string().contains("several"));
        assert!(!is_position("1234"));
    }

    #[test]
    fn references_are_found_between_double_brackets() {
        assert_eq!(references("see [[a]] and [[b c]] [[open"), ["a", "b c"]);
        assert!(references("x = [[]] and [[0, 1], [2, 3]]").is_empty());
        assert_eq!(references("[[1], [[a]]"), ["a"]);
    }

    #[test]
    fn cards_json_lists_the_open_collection_in_full() {
        let r = rig("cards", open_state(), vec![collections(), two_cards()]);
        let out: Value = serde_json::from_str(&r.engine.cards_json(None).unwrap()).unwrap();
        assert_eq!(out["collection"]["name"], "Rust");
        assert_eq!(out["cards"][1]["answerText"], "Ownership");
        assert_eq!(requests(&r), ["GET /api/collections", "GET /api/cards"]);
        assert!(
            rig("cards-none", State::default(), vec![])
                .engine
                .cards_json(None)
                .is_err()
        );
    }

    #[test]
    fn show_defaults_to_the_card_the_tui_selected_and_includes_resources() {
        let mut state = open_state();
        state.selected_id = Some(A.into());
        let resources = ok(json!({"items":[{"kind":"embed","title":"fix","language":"diff","code":"+x"}]}));
        let r = rig(
            "show",
            state,
            vec![ok(card(A, C1, "Q", "A", 0)), resources, session_of(A)],
        );
        let out: Value = serde_json::from_str(&r.engine.show(None, None, true).unwrap()).unwrap();
        assert_eq!(out["questionText"], "Q");
        assert_eq!(out["resources"][0]["language"], "diff");
        assert_eq!(out["editing"], true);
    }

    #[test]
    fn show_prints_text_for_a_card_found_by_prefix_in_any_collection() {
        let r = rig(
            "show-text",
            open_state(),
            vec![
                cards(vec![]),
                cards(vec![card(B, C2, "Other Q", "Other A", 0)]),
                ok(json!({"items":[]})),
                no_session(),
            ],
        );
        let text = r.engine.show(Some("2222"), None, false).unwrap();
        assert_eq!(text, format!("{B}\nQ: Other Q\nA: Other A"));
    }

    #[test]
    fn set_patches_a_card_that_is_not_being_edited_and_shows_before_and_after() {
        let r = rig(
            "set-patch",
            open_state(),
            vec![
                two_cards(),
                session_of(B),
                ok(card(A, C1, "What is a borrow?", "new", 0)),
            ],
        );
        let texts = Texts {
            answer: Some("A shared reference".into()),
            ..Texts::default()
        };
        let out = r
            .engine
            .set(Some("3a1f"), None, &texts, false, false, false)
            .unwrap();
        assert_eq!(
            out,
            "3a1f0000 patch\nanswer:\n  - A reference\n  + A shared reference"
        );
        assert_eq!(
            requests(&r),
            [
                "GET /api/cards",
                "GET /api/cards/edit-session",
                &format!("PATCH /api/cards/{A}")
            ]
        );
        assert_eq!(body(&r, 2), json!({"answerText": "A shared reference"}));
    }

    #[test]
    fn set_rewrites_the_bridge_file_for_the_card_being_edited() {
        let file = std::env::temp_dir().join(format!("anki-repl-agent-bridgefile-{}.md", std::process::id()));
        std::fs::write(
            &file,
            format!("{A}\n\n----------\n\nOld Q\n\n----------\n\nOld A\n\n----------\n\n"),
        )
        .unwrap();
        let r = rig(
            "set-file",
            open_state(),
            vec![
                two_cards(),
                session_of(A),
                ok(json!({ "path": file.to_str().unwrap() })),
            ],
        );
        let texts = Texts {
            question: Some("New Q".into()),
            ..Texts::default()
        };
        let out = r
            .engine
            .set(Some("3a1f"), None, &texts, false, false, true)
            .unwrap();
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["via"], "bridge-file");
        assert_eq!(out["question"]["after"], "New Q");
        let written = std::fs::read_to_string(&file).unwrap();
        let _ = std::fs::remove_file(&file);
        assert_eq!(
            written,
            format!("{A}\n\n----------\n\nNew Q\n\n----------\n\nOld A\n\n----------\n\n")
        );
        assert!(!requests(&r).iter().any(|q| q.starts_with("PATCH")));
    }

    #[test]
    fn set_needs_a_text() {
        let r = rig("set-none", open_state(), vec![]);
        assert!(
            r.engine
                .set(Some("1"), None, &Texts::default(), false, false, false)
                .is_err()
        );
    }

    #[test]
    fn rm_lists_what_it_would_delete_without_yes_and_deletes_with_it() {
        let mut r = rig("rm", open_state(), vec![two_cards(), two_cards()]);
        let err = r
            .engine
            .rm(&ids(&["1"]), None, false, false)
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "would delete 1 card(s):\n3a1f0000 What is a borrow?\npass --yes to delete"
        );
        assert_eq!(requests(&r), ["GET /api/cards"]);

        let mut r = rig(
            "rm-yes",
            open_state(),
            vec![two_cards(), no_session(), Fake::ok(""), Fake::ok("")],
        );
        let out = r.engine.rm(&ids(&["3a1f", "2222"]), None, true, false).unwrap();
        assert!(out.starts_with("deleted 2 card(s):"), "{out}");
        assert_eq!(
            requests(&r)[2..],
            [format!("DELETE /api/cards/{A}"), format!("DELETE /api/cards/{B}")]
        );
    }

    #[test]
    fn rm_and_mv_refuse_the_card_being_edited() {
        let mut r = rig("rm-session", open_state(), vec![two_cards(), session_of(A)]);
        let err = r
            .engine
            .rm(&ids(&["3a1f"]), None, true, false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("is being edited"), "{err}");

        let mut r = rig(
            "mv-session",
            open_state(),
            vec![collections(), two_cards(), session_of(A)],
        );
        let err = r
            .engine
            .mv(&ids(&["3a1f"]), Some("kotlin"), None, false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("is being edited"), "{err}");
    }

    #[test]
    fn mv_puts_the_cards_at_the_end_of_the_other_collection() {
        let target_cards = cards(vec![card("99990000-0000-0000-0000-000000000000", C2, "x", "", 4)]);
        let mut r = rig(
            "mv",
            open_state(),
            vec![
                collections(),
                two_cards(),
                no_session(),
                target_cards,
                ok(card(A, C2, "", "", 5)),
                ok(card(B, C2, "", "", 6)),
            ],
        );
        let out = r
            .engine
            .mv(&ids(&["3a1f", "2222"]), Some("Kotlin"), None, false)
            .unwrap();
        assert_eq!(out, "moved 2 card(s) to Kotlin: 3a1f0000 22220000");
        assert_eq!(body(&r, 4), json!({"collectionId": C2, "sortOrder": 5}));
        assert_eq!(body(&r, 5), json!({"collectionId": C2, "sortOrder": 6}));
    }

    #[test]
    fn mv_needs_a_target_and_rejects_cards_already_there() {
        let mut r = rig("mv-none", open_state(), vec![]);
        assert!(r.engine.mv(&ids(&["1"]), None, None, false).is_err());
        let mut r = rig("mv-same", open_state(), vec![collections(), two_cards()]);
        let err = r
            .engine
            .mv(&ids(&["1"]), Some("rust"), None, false)
            .unwrap_err()
            .to_string();
        assert_eq!(err, "3a1f0000 is already in Rust");
    }

    #[test]
    fn sort_puts_the_given_cards_first_and_patches_only_the_changed_orders() {
        let third = "33330000-aaaa-bbbb-cccc-dddddddddddd";
        let pool = cards(vec![
            card(A, C1, "first", "", 0),
            card(B, C1, "second", "", 1),
            card(third, C1, "third", "", 2),
        ]);
        let r = rig(
            "sort",
            open_state(),
            vec![
                collections(),
                pool,
                Fake::ok("{}"),
                Fake::ok("{}"),
                Fake::ok("{}"),
            ],
        );
        let out = r.engine.sort(&ids(&["3333"]), None, false).unwrap();
        assert_eq!(out, "1 33330000 third\n2 3a1f0000 first\n3 22220000 second");
        assert_eq!(body(&r, 2), json!({"sortOrder": 0}));
        assert_eq!(
            requests(&r)[2..],
            [
                format!("PATCH /api/cards/{third}"),
                format!("PATCH /api/cards/{A}"),
                format!("PATCH /api/cards/{B}")
            ]
        );
    }

    #[test]
    fn find_searches_question_and_answer_across_collections() {
        let all = cards(vec![
            card(A, C1, "What is vacuum?", "x", 0),
            card(B, C2, "Other", "line one\nruns VACUUM daily", 0),
            card("33330000-aaaa-bbbb-cccc-dddddddddddd", C2, "Nope", "nothing", 1),
        ]);
        let r = rig("find", State::default(), vec![collections(), all]);
        let out = r.engine.find("vacuum", None, false).unwrap();
        assert_eq!(
            out,
            "Rust  3a1f0000  question: What is vacuum?\nKotlin  22220000  answer: runs VACUUM daily"
        );
        let r = rig("find-none", State::default(), vec![collections(), cards(vec![])]);
        assert_eq!(
            r.engine.find("zzz", None, false).unwrap(),
            "nothing matches 'zzz'"
        );
    }

    #[test]
    fn import_checks_the_json_and_the_resource_files_before_creating_anything() {
        let r = rig("import-bad", open_state(), vec![]);
        assert!(
            r.engine
                .import("nope", None, false)
                .unwrap_err()
                .to_string()
                .contains("not valid JSON")
        );
        assert!(r.engine.import("{\"cards\":[]}", None, false).is_err());
        assert!(
            r.engine
                .import("{\"cards\":[{\"questionText\":\"q\"}]}", None, false)
                .is_err()
        );

        let content = r#"{"cards":[{"questionText":"What does [[add-index]] do?","answerText":"a"}]}"#;
        let r = rig(
            "import-missing",
            open_state(),
            vec![
                collections(),
                ok(json!({"names":["other"]})),
                ok(json!({"path":"/bulk"})),
            ],
        );
        let err = r.engine.import(content, None, false).unwrap_err().to_string();
        assert_eq!(
            err,
            "missing resource file(s): add-index (put them in /bulk, named <name>.<extension>)"
        );
        assert!(!requests(&r).iter().any(|q| q.starts_with("POST")));
    }

    #[test]
    fn import_posts_the_json_to_the_open_collection() {
        let content = r#"{"cards":[{"questionText":"Q [[add-index]]","answerText":"a"}]}"#;
        let r = rig(
            "import",
            open_state(),
            vec![
                collections(),
                ok(json!({"names":["add-index"]})),
                cards(vec![card(A, C1, "Q [[add-index]]", "a", 0)]),
            ],
        );
        let out = r.engine.import(content, None, false).unwrap();
        assert_eq!(out, "imported 1 card(s) into Rust\n3a1f0000 Q [[add-index]]");
        assert_eq!(body(&r, 2), json!({"collectionId": C1, "content": content}));
    }

    #[test]
    fn set_resource_patches_the_code_of_the_named_embed() {
        let embed = "aaaa1111-0000-0000-0000-000000000000";
        let resources =
            ok(json!({"items":[{"kind":"embed","id":embed,"title":"add-index","language":"diff"}]}));
        let r = rig(
            "resource",
            open_state(),
            vec![two_cards(), resources, Fake::ok("{}")],
        );
        let out = r
            .engine
            .set_resource(Some("3a1f"), None, "add-index", "+a\n+b\n")
            .unwrap();
        assert_eq!(out, "updated [[add-index]] (2 lines)");
        assert_eq!(requests(&r)[2], format!("PATCH /api/embeds/{embed}/code"));
        assert_eq!(body(&r, 2), json!({"code": "+a\n+b\n"}));

        let resources = ok(json!({"items":[{"kind":"embed","id":embed,"title":"other"}]}));
        let r = rig("resource-missing", open_state(), vec![two_cards(), resources]);
        let err = r
            .engine
            .set_resource(Some("3a1f"), None, "add-index", "x")
            .unwrap_err()
            .to_string();
        assert_eq!(err, "3a1f0000 has no code resource 'add-index' (it has: other)");
    }

    fn sorted_pool() -> Vec<Value> {
        vec![
            card(A, C1, "first", "", 0),
            card(B, C1, "second", "", 1),
            card("33330000-aaaa-bbbb-cccc-dddddddddddd", C1, "third", "", 2),
        ]
    }

    #[test]
    fn nothing_to_undo_and_an_empty_log_say_so() {
        let r = rig("undo-none", open_state(), vec![]);
        assert_eq!(r.engine.log(false).unwrap(), "nothing logged");
        assert_eq!(
            r.engine.undo(None, false).unwrap_err().to_string(),
            "nothing to undo"
        );
        assert!(r.engine.undo(Some("7"), false).is_err());
    }

    #[test]
    fn set_is_logged_and_undone_by_patching_the_old_text_back() {
        let r = rig(
            "undo-set",
            open_state(),
            vec![
                two_cards(),
                no_session(),
                Fake::ok("{}"),
                ok(card(A, C1, "What is a borrow?", "A shared reference", 0)),
                no_session(),
                Fake::ok("{}"),
            ],
        );
        let texts = Texts {
            answer: Some("A shared reference".into()),
            ..Texts::default()
        };
        r.engine
            .set(Some("3a1f"), None, &texts, false, false, false)
            .unwrap();
        let log = r.engine.log(false).unwrap();
        assert!(
            log.contains("1") && log.contains("set    3a1f0000 answer"),
            "{log}"
        );

        let out = r.engine.undo(None, false).unwrap();
        assert_eq!(out, "undid 1 set: restored 3a1f0000 (patch)");
        assert_eq!(body(&r, 5), json!({"answerText": "A reference"}));
        assert!(r.engine.log(false).unwrap().contains("(undone)"));
        assert_eq!(
            r.engine.undo(None, false).unwrap_err().to_string(),
            "nothing to undo"
        );
        assert_eq!(
            r.engine.undo(Some("1"), false).unwrap_err().to_string(),
            "entry 1 is already undone"
        );
    }

    #[test]
    fn undo_set_refuses_a_card_changed_since_unless_forced() {
        let changed = || ok(card(A, C1, "What is a borrow?", "someone edited this", 0));
        let texts = Texts {
            answer: Some("A shared reference".into()),
            ..Texts::default()
        };
        let r = rig(
            "undo-set-stale",
            open_state(),
            vec![two_cards(), no_session(), Fake::ok("{}"), changed()],
        );
        r.engine
            .set(Some("3a1f"), None, &texts, false, false, false)
            .unwrap();
        let err = r.engine.undo(None, false).unwrap_err().to_string();
        assert_eq!(
            err,
            "3a1f0000 was changed after this operation (--force to overwrite)"
        );
        assert!(!r.engine.log(false).unwrap().contains("(undone)"));

        let r = rig(
            "undo-set-force",
            open_state(),
            vec![
                two_cards(),
                no_session(),
                Fake::ok("{}"),
                changed(),
                no_session(),
                Fake::ok("{}"),
            ],
        );
        r.engine
            .set(Some("3a1f"), None, &texts, false, false, false)
            .unwrap();
        assert!(r.engine.undo(None, true).is_ok());
    }

    const PATCH_TWO: &str = r#"{"ops":[
        {"card":"3a1f","op":"replace","field":"answer","old":"A reference","new":"A shared reference"},
        {"card":"3a1f","op":"append","field":"answer","text":"See also: slices"},
        {"card":"2222","op":"insert","field":"question","before":"What","text":"Rust:"}
    ]}"#;

    #[test]
    fn patch_saves_each_card_once_and_one_undo_reverses_all() {
        let r = rig(
            "patch",
            open_state(),
            vec![
                two_cards(),
                no_session(),
                Fake::ok("{}"),
                Fake::ok("{}"),
                ok(card(
                    A,
                    C1,
                    "What is a borrow?",
                    "A shared reference\nSee also: slices",
                    0,
                )),
                ok(card(B, C1, "Rust:\nWhat is a move?", "Ownership", 1)),
                no_session(),
                Fake::ok("{}"),
                Fake::ok("{}"),
            ],
        );
        let out = r.engine.patch(PATCH_TWO, None, false, false, false).unwrap();
        assert_eq!(
            out,
            "3a1f0000 answer\n  - A reference\n  + A shared reference\n  + See also: slices\n\
             22220000 question\n  + Rust:\n\
             saved 2 card(s) (log 1, `undo` reverses all)"
        );
        assert_eq!(
            body(&r, 2),
            json!({"answerText": "A shared reference\nSee also: slices"})
        );
        assert_eq!(body(&r, 3), json!({"questionText": "Rust:\nWhat is a move?"}));
        assert!(
            r.engine
                .log(false)
                .unwrap()
                .contains("patch  3a1f0000 answer, 22220000 question")
        );

        let out = r.engine.undo(None, false).unwrap();
        assert_eq!(out, "undid 1 patch: restored 3a1f0000, 22220000");
        assert_eq!(body(&r, 7), json!({"answerText": "A reference"}));
        assert_eq!(body(&r, 8), json!({"questionText": "What is a move?"}));
    }

    #[test]
    fn patch_saves_nothing_when_one_op_does_not_fit() {
        let doc = r#"[{"card":"3a1f","op":"append","field":"answer","text":"x"},
                      {"card":"2222","op":"replace","field":"answer","old":"nope","new":"y"}]"#;
        let r = rig("patch-miss", open_state(), vec![two_cards()]);
        let err = r
            .engine
            .patch(doc, None, false, false, false)
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "op 2 (22220000 answer): 'nope' is not in the answer; nothing saved"
        );
        assert_eq!(requests(&r), ["GET /api/cards"]);
        assert_eq!(r.engine.log(false).unwrap(), "nothing logged");
    }

    #[test]
    fn patch_dry_run_shows_the_change_without_saving() {
        let r = rig("patch-dry", open_state(), vec![two_cards(), no_session()]);
        let out = r.engine.patch(PATCH_TWO, None, false, true, true).unwrap();
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["dry_run"], true);
        assert_eq!(out["log"], Value::Null);
        assert_eq!(out["cards"][0]["answer"]["before"], "A reference");
        assert_eq!(out["cards"][1]["question"]["after"], "Rust:\nWhat is a move?");
        assert!(!requests(&r).iter().any(|q| q.starts_with("PATCH")));
        assert_eq!(r.engine.log(false).unwrap(), "nothing logged");
    }

    #[test]
    fn patch_refuses_the_card_being_edited() {
        let r = rig("patch-session", open_state(), vec![two_cards(), session_of(B)]);
        let err = r
            .engine
            .patch(PATCH_TWO, None, false, false, false)
            .unwrap_err()
            .to_string();
        assert_eq!(err, "22220000 is being edited (run `done` in the TUI first)");
        assert!(!requests(&r).iter().any(|q| q.starts_with("PATCH")));
    }

    #[test]
    fn patch_that_fails_midway_logs_what_was_saved() {
        let r = rig(
            "patch-half",
            open_state(),
            vec![
                two_cards(),
                no_session(),
                Fake::ok("{}"),
                Err("connection refused".into()),
            ],
        );
        let err = r
            .engine
            .patch(PATCH_TWO, None, false, false, false)
            .unwrap_err()
            .to_string();
        assert!(
            err.ends_with(
                "saved 1 of 2 cards, then 22220000 failed: connection refused\n\
                 not saved: 22220000\n\
                 log entry 1 holds the saved ones; `undo 1` reverses them"
            ),
            "{err}"
        );
        let log = r.engine.log(false).unwrap();
        assert!(
            log.contains("patch  3a1f0000 answer") && !log.contains("2222"),
            "{log}"
        );
    }

    #[test]
    fn undo_patch_checks_every_card_before_writing_any() {
        let r = rig(
            "patch-stale",
            open_state(),
            vec![
                two_cards(),
                no_session(),
                Fake::ok("{}"),
                Fake::ok("{}"),
                ok(card(
                    A,
                    C1,
                    "What is a borrow?",
                    "A shared reference\nSee also: slices",
                    0,
                )),
                ok(card(B, C1, "someone edited this", "Ownership", 1)),
            ],
        );
        r.engine.patch(PATCH_TWO, None, false, false, false).unwrap();
        let err = r.engine.undo(None, false).unwrap_err().to_string();
        assert_eq!(
            err,
            "22220000 was changed after this operation (--force to overwrite)"
        );
        assert_eq!(requests(&r).iter().filter(|q| q.starts_with("PATCH")).count(), 2);
    }

    #[test]
    fn rm_is_undone_by_recreating_the_card_with_its_resource_links() {
        let mut with_link = card(A, C1, "What is a borrow?", "A reference", 0);
        with_link["resourceLinks"] = json!([{"id": "e1", "source": "EMBEDDED"}]);
        let new_id = "44440000-aaaa-bbbb-cccc-dddddddddddd";
        let mut r = rig(
            "undo-rm",
            open_state(),
            vec![
                cards(vec![with_link]),
                no_session(),
                Fake::ok(""),
                ok(card(new_id, C1, "What is a borrow?", "A reference", 0)),
            ],
        );
        r.engine.rm(&ids(&["3a1f"]), None, true, false).unwrap();
        let out = r.engine.undo(None, false).unwrap();
        assert_eq!(out, "undid 1 rm: recreated 1 card(s): 3a1f0000 is now 44440000");
        assert_eq!(requests(&r)[3], "POST /api/cards");
        assert_eq!(
            body(&r, 3),
            json!({
                "collectionId": C1,
                "questionText": "What is a borrow?",
                "answerText": "A reference",
                "resourceLinks": [{"id": "e1", "source": "EMBEDDED"}],
                "sortOrder": 0,
            })
        );
    }

    #[test]
    fn mv_is_undone_by_moving_the_cards_back_unless_they_moved_again() {
        let moved_there = || cards(vec![card(A, C2, "What is a borrow?", "A reference", 5)]);
        let setup = |name: &str, tail: Vec<Result<Response, String>>| {
            let mut responses = vec![
                collections(),
                two_cards(),
                no_session(),
                cards(vec![]),
                ok(card(A, C2, "", "", 0)),
            ];
            responses.extend(tail);
            let mut r = rig(name, open_state(), responses);
            r.engine.mv(&ids(&["3a1f"]), Some("Kotlin"), None, false).unwrap();
            r
        };
        let r = setup("undo-mv", vec![moved_there(), no_session(), Fake::ok("{}")]);
        assert_eq!(
            r.engine.undo(None, false).unwrap(),
            "undid 1 mv: moved 1 card(s) back"
        );
        assert_eq!(body(&r, 7), json!({"collectionId": C1, "sortOrder": 0}));

        let elsewhere = cards(vec![card(A, "99999999-0000-0000-0000-000000000000", "", "", 0)]);
        let r = setup("undo-mv-stale", vec![elsewhere]);
        assert!(
            r.engine
                .undo(None, false)
                .unwrap_err()
                .to_string()
                .contains("was changed")
        );
    }

    #[test]
    fn sort_is_undone_by_restoring_only_the_orders_that_differ() {
        let third = "33330000-aaaa-bbbb-cccc-dddddddddddd";
        let swapped = vec![
            card(third, C1, "third", "", 0),
            card(A, C1, "first", "", 1),
            card(B, C1, "second", "", 2),
        ];
        let r = rig(
            "undo-sort",
            open_state(),
            vec![
                collections(),
                cards(sorted_pool()),
                Fake::ok("{}"),
                Fake::ok("{}"),
                Fake::ok("{}"),
                cards(swapped),
                Fake::ok("{}"),
                Fake::ok("{}"),
                Fake::ok("{}"),
            ],
        );
        r.engine.sort(&ids(&["3333"]), None, false).unwrap();
        assert!(r.engine.log(false).unwrap().contains("sort"));
        assert_eq!(
            r.engine.undo(None, false).unwrap(),
            "undid 1 sort: restored the order of 3 card(s)"
        );
        let patches: Vec<String> = requests(&r)
            .into_iter()
            .filter(|q| q.starts_with("PATCH"))
            .collect();
        assert_eq!(patches.len(), 6);
    }

    #[test]
    fn import_is_undone_by_deleting_the_created_cards_unless_edited() {
        let content = r#"{"cards":[{"questionText":"Q","answerText":"a"}]}"#;
        let created = || ok(json!({"items":[card(A, C1, "Q", "a", 0)]}));
        let setup = |name: &str, tail: Vec<Result<Response, String>>| {
            let mut responses = vec![collections(), ok(json!({"names":[]})), created()];
            responses.extend(tail);
            let r = rig(name, open_state(), responses);
            r.engine.import(content, None, false).unwrap();
            r
        };
        let r = setup(
            "undo-import",
            vec![cards(vec![card(A, C1, "Q", "a", 0)]), no_session(), Fake::ok("")],
        );
        assert_eq!(
            r.engine.undo(None, false).unwrap(),
            "undid 1 import: deleted 1 imported card(s), e.g. Q"
        );
        assert_eq!(requests(&r).last().unwrap(), &format!("DELETE /api/cards/{A}"));

        let edited = || cards(vec![card(A, C1, "Q", "edited later", 0)]);
        let r = setup("undo-import-edited", vec![edited()]);
        assert_eq!(
            r.engine.undo(None, false).unwrap_err().to_string(),
            "3a1f0000 changed since the import (--force to delete them too)"
        );
        let r = setup("undo-import-force", vec![edited(), no_session(), Fake::ok("")]);
        assert!(r.engine.undo(None, true).is_ok());
    }

    const TMP: &str = "55555555-0000-0000-0000-000000000000";
    const NEW: &str = "66666666-0000-0000-0000-000000000000";

    fn tree() -> Result<Response, String> {
        ok(json!({"items":[
            {"id":TMP,"name":"Tmp","parentId":null,"sortOrder":0},
            {"id":C1,"name":"Rust","parentId":TMP,"sortOrder":3},
            {"id":C2,"name":"Rust","parentId":null,"sortOrder":1},
        ]}))
    }

    fn created() -> Result<Response, String> {
        ok(json!({"id":NEW,"name":"Rust Baby Syntax","parentId":TMP,"sortOrder":4}))
    }

    #[test]
    fn new_collection_goes_under_the_parent_after_its_siblings_and_can_become_the_open_one() {
        let mut r = rig("newc", State::default(), vec![tree(), tree(), created()]);
        let out = r
            .engine
            .new_collection("Rust Baby Syntax", Some("tmp"), true, false)
            .unwrap();
        assert_eq!(out, "created Rust Baby Syntax under Tmp 66666666 (open)");
        assert_eq!(requests(&r)[2], "POST /api/collections");
        assert_eq!(
            body(&r, 2),
            json!({"name": "Rust Baby Syntax", "parentId": TMP, "sortOrder": 4})
        );
        assert_eq!(r.engine.state().collection_id.as_deref(), Some(NEW));
        assert!(
            r.engine
                .log(false)
                .unwrap()
                .contains("new-collection Rust Baby Syntax under Tmp")
        );
    }

    #[test]
    fn new_collection_without_open_leaves_the_tui_alone_and_prints_json() {
        let mut r = rig("newc-json", open_state(), vec![tree(), created()]);
        let out = r
            .engine
            .new_collection("Rust Baby Syntax", None, false, true)
            .unwrap();
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["id"], NEW);
        assert_eq!(r.engine.state().collection_id.as_deref(), Some(C1));
        assert_eq!(body(&r, 1)["parentId"], Value::Null);
        assert_eq!(body(&r, 1)["sortOrder"], 2);
    }

    #[test]
    fn new_collection_refuses_a_twin_and_an_empty_name() {
        let mut r = rig("newc-twin", State::default(), vec![tree(), tree()]);
        let err = r
            .engine
            .new_collection("rust", Some("Tmp"), false, false)
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "Tmp already has a collection 'rust' (use it, or pick another name)"
        );
        assert!(r.engine.new_collection("  ", None, false, false).is_err());
        assert!(!requests(&r).iter().any(|q| q.starts_with("POST")));
    }

    #[test]
    fn new_collection_is_undone_while_empty_and_kept_when_it_got_cards() {
        let with_new =
            || ok(json!({"items":[{"id":NEW,"name":"Rust Baby Syntax","parentId":TMP,"sortOrder":4}]}));
        let mut r = rig(
            "undo-newc",
            State::default(),
            vec![
                tree(),
                created(),
                with_new(),
                with_new(),
                cards(vec![]),
                Fake::ok(""),
            ],
        );
        r.engine
            .new_collection("Rust Baby Syntax", None, false, false)
            .unwrap();
        assert_eq!(
            r.engine.undo(None, false).unwrap(),
            "undid 1 new-collection: deleted Rust Baby Syntax"
        );
        assert_eq!(
            requests(&r).last().unwrap(),
            &format!("DELETE /api/collections/{NEW}")
        );

        let mut r = rig(
            "undo-newc-full",
            State::default(),
            vec![
                tree(),
                created(),
                with_new(),
                with_new(),
                cards(vec![card(A, NEW, "q", "a", 0)]),
            ],
        );
        r.engine
            .new_collection("Rust Baby Syntax", None, false, false)
            .unwrap();
        let err = r.engine.undo(None, false).unwrap_err().to_string();
        assert!(err.contains("is not empty any more"), "{err}");
    }

    #[test]
    fn import_goes_to_the_named_collection_without_touching_the_open_one() {
        let content = r#"{"cards":[{"questionText":"Q","answerText":"a"}]}"#;
        let r = rig(
            "import-to",
            open_state(),
            vec![
                collections(),
                ok(json!({"names":[]})),
                cards(vec![card(A, C2, "Q", "a", 0)]),
            ],
        );
        r.engine.import(content, Some("kotlin"), false).unwrap();
        assert_eq!(body(&r, 2)["collectionId"], C2);
        assert_eq!(r.engine.state().collection_id.as_deref(), Some(C1));
    }

    fn answer(text: &str) -> Texts {
        Texts {
            answer: Some(text.into()),
            ..Texts::default()
        }
    }

    fn bulk(names: &[&str]) -> Result<Response, String> {
        ok(json!({ "names": names }))
    }

    fn no_resources() -> Result<Response, String> {
        ok(json!({ "items": [] }))
    }

    fn linked_card(text: &str) -> Value {
        let mut saved = card(A, C1, "What is a borrow?", text, 0);
        saved["resourceLinks"] = json!([{"id": "e1", "source": "asset"}]);
        saved
    }

    #[test]
    fn set_links_a_bulk_file_and_undo_removes_the_link() {
        let r = rig(
            "set-link",
            open_state(),
            vec![
                two_cards(),
                no_session(),
                no_resources(),
                bulk(&["shot"]),
                ok(linked_card("see [[shot]]")),
                ok(linked_card("see [[shot]]")),
                no_session(),
                Fake::ok("{}"),
            ],
        );
        let out = r
            .engine
            .set(Some("3a1f"), None, &answer("see [[shot]]"), false, false, false)
            .unwrap();
        assert!(out.ends_with("3a1f0000 linked [[shot]]"), "{out}");
        assert_eq!(
            body(&r, 4),
            json!({"answerText": "see [[shot]]", "addResourcesFromBulkDir": ["shot"]})
        );
        r.engine.undo(None, false).unwrap();
        assert_eq!(
            body(&r, 7),
            json!({"answerText": "A reference", "resourceLinks": []})
        );
    }

    #[test]
    fn set_refuses_a_new_name_without_a_file_and_an_old_server_is_reported() {
        let dir = ok(json!({"path": "/bulk"}));
        let r = rig(
            "set-missing",
            open_state(),
            vec![two_cards(), no_session(), no_resources(), bulk(&[]), dir],
        );
        let err = r
            .engine
            .set(Some("3a1f"), None, &answer("[[nope]]"), false, false, false)
            .unwrap_err()
            .to_string();
        assert!(
            err.starts_with("missing resource file(s): nope") && err.ends_with("nothing saved"),
            "{err}"
        );

        let r = rig(
            "set-old-server",
            open_state(),
            vec![
                two_cards(),
                no_session(),
                no_resources(),
                bulk(&["shot"]),
                ok(card(A, C1, "What is a borrow?", "[[shot]]", 0)),
            ],
        );
        let err = r
            .engine
            .set(Some("3a1f"), None, &answer("[[shot]]"), false, false, false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("restart the backend"), "{err}");
    }

    #[test]
    fn patch_links_new_names_warns_about_old_ones_and_dry_run_saves_nothing() {
        let pool = || cards(vec![card(A, C1, "Q", "old [[gone]]", 0)]);
        let doc = r#"[{"card":"3a1f","op":"append","field":"answer","text":"[[shot]]"}]"#;
        let r = rig(
            "patch-link-dry",
            open_state(),
            vec![pool(), no_resources(), bulk(&["shot"]), no_session()],
        );
        let out = r.engine.patch(doc, None, false, true, false).unwrap();
        assert!(out.contains("would upload and link [[shot]]"), "{out}");
        assert!(out.contains("no resource or file for [[gone]]"), "{out}");
        assert_eq!(requests(&r).len(), 4);

        let r = rig(
            "patch-link",
            open_state(),
            vec![
                pool(),
                no_resources(),
                bulk(&["shot"]),
                no_session(),
                ok(linked_card("old [[gone]]\n[[shot]]")),
            ],
        );
        r.engine.patch(doc, None, false, false, false).unwrap();
        assert_eq!(body(&r, 4)["addResourcesFromBulkDir"], json!(["shot"]));
    }

    #[test]
    fn attach_uploads_the_file_and_appends_its_name_to_the_card_as_it_is_after_the_upload() {
        let mut changed = card(A, C1, "What is a borrow?", "Edited meanwhile", 0);
        changed["resourceLinks"] = json!([{"id": "e1", "source": "embedded"}]);
        let r = rig(
            "attach",
            open_state(),
            vec![
                two_cards(),
                no_session(),
                no_resources(),
                ok(json!({"id": "a1"})),
                ok(changed),
                Fake::ok("{}"),
            ],
        );
        let file = r.dir.join("shot.png");
        std::fs::write(&file, [0x89, 0x50]).unwrap();
        let out = r
            .engine
            .attach(Some("3a1f"), file.to_str(), None, None, false, false)
            .unwrap();
        assert_eq!(out, "3a1f0000 linked [[shot]]");
        assert_eq!(requests(&r)[3], "POST /api/assets");
        assert_eq!(
            body(&r, 5),
            json!({"answerText": "Edited meanwhile\n[[shot]]", "resourceLinks": [
                {"id": "e1", "source": "embedded"}, {"id": "a1", "source": "asset"}
            ]})
        );
    }

    #[test]
    fn attach_refuses_an_image_name_that_breaks_the_upload_header() {
        let r = rig("attach-quote", open_state(), vec![]);
        let file = r.dir.join("a \"big\" one.png");
        std::fs::write(&file, [0x89]).unwrap();
        let err = r
            .engine
            .attach(Some("3a1f"), file.to_str(), None, None, false, false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("rename the file"), "{err}");
        assert!(requests(&r).is_empty());
    }

    #[test]
    fn allow_missing_saves_brackets_that_are_not_a_file() {
        let text = "Use [[ -f x ]] to test a file";
        let r = rig(
            "set-allow",
            open_state(),
            vec![
                two_cards(),
                no_session(),
                no_resources(),
                bulk(&[]),
                no_session(),
                Fake::ok("{}"),
            ],
        );
        let out = r
            .engine
            .set(Some("3a1f"), None, &answer(text), true, false, false)
            .unwrap();
        assert!(out.contains("no resource or file for [[ -f x ]]"), "{out}");
        assert_eq!(body(&r, 5), json!({ "answerText": text }));

        let doc = r#"[{"card":"3a1f","op":"append","field":"answer","text":"[[nodiscard]]"}]"#;
        let r = rig(
            "patch-allow",
            open_state(),
            vec![
                two_cards(),
                no_resources(),
                bulk(&[]),
                no_session(),
                Fake::ok("{}"),
            ],
        );
        r.engine.patch(doc, None, true, false, false).unwrap();
        assert_eq!(body(&r, 4), json!({"answerText": "A reference\n[[nodiscard]]"}));
    }

    #[test]
    fn set_on_the_edited_card_knows_the_file_and_only_refuses_names_it_adds() {
        let run = |name: &str, texts: Texts, dry_run: bool| {
            let mut r = rig(name, open_state(), vec![]);
            let file = r.dir.join("edit.md");
            let sep = "\n\n----------\n\n";
            std::fs::write(
                &file,
                format!("{A}{sep}Q{sep}old [[shot]]{sep}embedded;e1;query\n"),
            )
            .unwrap();
            let path = || ok(json!({ "path": file.to_str().unwrap() }));
            r.engine = Engine::new(
                Fake::new(vec![
                    cards(vec![card(A, C1, "Q", "old [[shot]]", 0)]),
                    session_of(A),
                    path(),
                    no_resources(),
                    bulk(&["shot", "new"]),
                    session_of(A),
                    path(),
                ]),
                Store::new(&r.dir),
                Rc::new(FakeClipboard::new(Clip::Empty)),
            );
            let out = r.engine.set(Some("3a1f"), None, &texts, false, dry_run, false);
            (
                out.map_err(|e| e.to_string()),
                std::fs::read_to_string(&file).unwrap(),
            )
        };
        let question = |text: &str| Texts {
            question: Some(text.into()),
            ..Texts::default()
        };
        // `query` is only in the bridge file so far, `shot` was in the text before.
        let (out, file) = run("edit-old", question("see [[query]]"), false);
        assert!(out.unwrap().contains("[[shot]] not linked while"));
        assert!(file.contains("see [[query]]"));
        for dry_run in [false, true] {
            let (out, file) = run("edit-new", question("[[new]]"), dry_run);
            assert!(out.unwrap_err().contains("[[new]] cannot be linked"));
            assert!(!file.contains("[[new]]"));
        }
    }

    #[test]
    fn attach_refuses_the_edited_card_and_a_name_the_card_has() {
        let held = ok(json!({"items":[{"kind":"asset","filename":"shot.jpg"}]}));
        for (name, responses, expected) in [
            ("attach-edit", vec![two_cards(), session_of(A)], "being edited"),
            (
                "attach-twice",
                vec![two_cards(), no_session(), held],
                "already has a resource [[shot]]",
            ),
        ] {
            let r = rig(name, open_state(), responses);
            let file = r.dir.join("shot.png");
            std::fs::write(&file, [0x89]).unwrap();
            let err = r
                .engine
                .attach(Some("3a1f"), file.to_str(), None, None, false, false)
                .unwrap_err()
                .to_string();
            assert!(err.contains(expected), "{err}");
        }
    }
}
