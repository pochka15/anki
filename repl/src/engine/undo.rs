//! `log` and `undo`: the ledger of what the agent commands changed, and the reversal of one entry.
//! A card that was changed again after the entry is left alone unless `force`.

use crate::backend::http::Transport;
use crate::engine::agent::{Texts, card_id, first_line, pretty};
use crate::engine::commands::{Engine, Failure, short_id};
use crate::engine::ledger::{Entry, ago, now_secs};
use serde_json::{Value, json};

fn stale(id: &str) -> Failure {
    format!(
        "{} was changed after this operation (--force to overwrite)",
        short_id(id)
    )
    .into()
}

impl<T: Transport + 'static> Engine<T> {
    pub fn log(&self, json: bool) -> Result<String, Failure> {
        let entries = self.ledger.list();
        if json {
            return Ok(pretty(&Value::Array(
                entries.iter().rev().map(Entry::to_json).collect(),
            )));
        }
        if entries.is_empty() {
            return Ok("nothing logged".into());
        }
        let now = now_secs();
        Ok(entries
            .iter()
            .rev()
            .take(20)
            .map(|e| {
                format!(
                    "{:>3}  {:>8}  {:<6} {}{}",
                    e.n,
                    ago(now.saturating_sub(e.at)),
                    e.op,
                    e.summary,
                    if e.undone { "  (undone)" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// Reverses entry `n`, by default the latest one that is not undone.
    pub fn undo(&self, n: Option<&str>, force: bool) -> Result<String, Failure> {
        let entries = self.ledger.list();
        let entry = match n {
            Some(n) => {
                let n: u64 = n
                    .parse()
                    .map_err(|_| format!("bad entry number '{n}' (see log)"))?;
                let entry = entries
                    .iter()
                    .find(|e| e.n == n)
                    .ok_or_else(|| format!("no entry {n} (see log)"))?;
                if entry.undone {
                    return Err(format!("entry {n} is already undone").into());
                }
                entry
            }
            None => entries
                .iter()
                .rev()
                .find(|e| !e.undone)
                .ok_or("nothing to undo")?,
        };
        let message = match entry.op.as_str() {
            "set" => self.undo_set(&entry.data, force)?,
            "patch" | "attach" => self.undo_patch(&entry.data, force)?,
            "rm" => self.undo_rm(&entry.data)?,
            "mv" => self.undo_mv(&entry.data, force)?,
            "sort" => self.undo_sort(&entry.data)?,
            "import" => self.undo_import(&entry.data, force)?,
            "new-collection" => self.undo_new_collection(&entry.data, force)?,
            other => return Err(format!("cannot undo '{other}'").into()),
        };
        if let Err(e) = self.ledger.mark_undone(entry.n) {
            eprintln!("warning: {e}");
        }
        Ok(format!("undid {} {}: {message}", entry.n, entry.op))
    }

    fn undo_set(&self, data: &Value, force: bool) -> Result<String, Failure> {
        let before = &data["card"];
        let id = card_id(before);
        let current = self
            .client
            .get(&format!("/api/cards/{id}"), &[])
            .map_err(|_| format!("{} does not exist any more", short_id(id)))?;
        let after = data["after"].as_object().cloned().unwrap_or_default();
        if !force && after.iter().any(|(key, value)| current[key.as_str()] != *value) {
            return Err(stale(id));
        }
        // Links can only be restored with a request, which the edit session would overwrite.
        if after.contains_key("resourceLinks") {
            self.refuse_session_cards(std::slice::from_ref(&current))?;
            let mut body = json!({});
            for key in after.keys() {
                body[key] = before[key].clone();
            }
            self.client.patch(&format!("/api/cards/{id}"), body)?;
            return Ok(format!("restored {} (patch)", short_id(id)));
        }
        let restore = |key: &str| {
            after
                .contains_key(key)
                .then(|| before[key].as_str().unwrap_or("").to_string())
        };
        let way = self.write_texts(
            id,
            &Texts {
                question: restore("questionText"),
                answer: restore("answerText"),
            },
        )?;
        Ok(format!("restored {} ({way})", short_id(id)))
    }

    /// Checks every card of the entry before writing any, so a card changed since stops the whole undo.
    fn undo_patch(&self, data: &Value, force: bool) -> Result<String, Failure> {
        let mut restores = vec![];
        for item in data["cards"].as_array().cloned().unwrap_or_default() {
            let before = &item["card"];
            let id = card_id(before).to_string();
            let current = self
                .client
                .get(&format!("/api/cards/{id}"), &[])
                .map_err(|_| format!("{} does not exist any more", short_id(&id)))?;
            let after = item["after"].as_object().cloned().unwrap_or_default();
            if !force && after.iter().any(|(key, value)| current[key.as_str()] != *value) {
                return Err(stale(&id));
            }
            let mut body = json!({});
            for key in after.keys() {
                body[key] = before[key].clone();
            }
            restores.push((id, body, current));
        }
        self.refuse_session_cards(&restores.iter().map(|r| r.2.clone()).collect::<Vec<_>>())?;
        let mut done = vec![];
        for (id, body, _) in &restores {
            if let Err(e) = self.client.patch(&format!("/api/cards/{id}"), body.clone()) {
                return Err(format!(
                    "restored {}, then {} failed: {e} (the entry stays; repeat with --force)",
                    if done.is_empty() {
                        "nothing".to_string()
                    } else {
                        done.join(", ")
                    },
                    short_id(id)
                )
                .into());
            }
            done.push(short_id(id));
        }
        Ok(format!("restored {}", done.join(", ")))
    }

    /// Recreates the cards with their texts and resource links; they get new ids.
    fn undo_rm(&self, data: &Value) -> Result<String, Failure> {
        let mut made = vec![];
        for card in data["cards"].as_array().cloned().unwrap_or_default() {
            let created = self.client.post(
                "/api/cards",
                json!({
                    "collectionId": card["collectionId"],
                    "questionText": card["questionText"],
                    "answerText": card["answerText"],
                    "resourceLinks": card["resourceLinks"],
                    "sortOrder": card["sortOrder"],
                }),
            )?;
            made.push(format!(
                "{} is now {}",
                short_id(card_id(&card)),
                short_id(card_id(&created))
            ));
        }
        Ok(format!("recreated {} card(s): {}", made.len(), made.join(", ")))
    }

    fn undo_mv(&self, data: &Value, force: bool) -> Result<String, Failure> {
        let all = self.all_cards()?;
        let moved: Vec<&Value> = data["cards"]
            .as_array()
            .map(|c| c.iter().collect())
            .unwrap_or_default();
        let mut present = vec![];
        for before in moved {
            let Some(current) = all.iter().find(|c| card_id(c) == card_id(before)) else {
                continue;
            };
            if !force && current["collectionId"] != data["to"] {
                return Err(stale(card_id(before)));
            }
            present.push((before, current.clone()));
        }
        self.refuse_session_cards(&present.iter().map(|(_, c)| c.clone()).collect::<Vec<_>>())?;
        for (before, _) in &present {
            self.client.patch(
                &format!("/api/cards/{}", card_id(before)),
                json!({"collectionId": before["collectionId"], "sortOrder": before["sortOrder"]}),
            )?;
        }
        Ok(format!("moved {} card(s) back", present.len()))
    }

    fn undo_sort(&self, data: &Value) -> Result<String, Failure> {
        let current = self.cards_in(data["collectionId"].as_str().unwrap_or(""))?;
        let mut restored = 0;
        for before in data["before"].as_array().cloned().unwrap_or_default() {
            let Some(now) = current.iter().find(|c| card_id(c) == card_id(&before)) else {
                continue;
            };
            if now["sortOrder"] != before["sortOrder"] {
                self.client.patch(
                    &format!("/api/cards/{}", card_id(&before)),
                    json!({"sortOrder": before["sortOrder"]}),
                )?;
                restored += 1;
            }
        }
        Ok(format!("restored the order of {restored} card(s)"))
    }

    /// Deletes the collection again, only while it is still empty: the backend deletes its cards and children too.
    fn undo_new_collection(&self, data: &Value, force: bool) -> Result<String, Failure> {
        let id = card_id(&data["collection"]);
        let name = data["collection"]["name"].as_str().unwrap_or("?");
        let exists = self.collections()?.iter().any(|c| card_id(c) == id);
        if !exists {
            return Ok(format!("{name} was already gone"));
        }
        let has_children = self
            .collections()?
            .iter()
            .any(|c| c["parentId"].as_str() == Some(id));
        let has_cards = !self.cards_in(id)?.is_empty();
        if !force && (has_children || has_cards) {
            return Err(
                format!("{name} is not empty any more (--force deletes it with everything in it)").into(),
            );
        }
        self.client.delete(&format!("/api/collections/{id}"))?;
        Ok(format!("deleted {name}"))
    }

    /// Deletes the cards the import created, unless one was edited since (`force` deletes those too).
    fn undo_import(&self, data: &Value, force: bool) -> Result<String, Failure> {
        let current = self.cards_in(data["collectionId"].as_str().unwrap_or(""))?;
        let mut doomed = vec![];
        let mut changed = vec![];
        for made in data["created"].as_array().cloned().unwrap_or_default() {
            let Some(now) = current.iter().find(|c| card_id(c) == card_id(&made)) else {
                continue;
            };
            if now["questionText"] != made["questionText"] || now["answerText"] != made["answerText"] {
                changed.push(short_id(card_id(&made)).to_string());
            }
            doomed.push(now.clone());
        }
        if !force && !changed.is_empty() {
            return Err(format!(
                "{} changed since the import (--force to delete them too)",
                changed.join(", ")
            )
            .into());
        }
        if !doomed.is_empty() {
            self.refuse_session_cards(&doomed)?;
        }
        for card in &doomed {
            self.client.delete(&format!("/api/cards/{}", card_id(card)))?;
        }
        Ok(format!(
            "deleted {} imported card(s){}",
            doomed.len(),
            doomed
                .first()
                .map(|c| format!(", e.g. {}", first_line(c["questionText"].as_str().unwrap_or(""))))
                .unwrap_or_default()
        ))
    }
}
