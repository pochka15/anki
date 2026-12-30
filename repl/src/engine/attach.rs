//! Resources of `[[name]]` references. `patch` and `set` ask the server to link the bulk resources files a card
//! names but has no resource for; `attach` uploads a file from any path and links it.

use crate::backend::http::{FilePart, Multipart, Transport};
use crate::engine::agent::{card_id, pretty, references};
use crate::engine::commands::{Engine, Failure, short_id};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Default)]
pub(crate) struct Linking {
    pub link: Vec<String>,
    /// Names nothing resolves that the card already had in its text, or that were allowed; only worth a warning.
    pub unresolved: Vec<String>,
    /// Names with a file that the card already had in its text, not linked because the card is being edited.
    pub deferred: Vec<String>,
}

impl Linking {
    pub(crate) fn lines(&self, id: &str, dry_run: bool) -> Vec<String> {
        let mut lines = vec![];
        if !self.link.is_empty() {
            let verb = if dry_run {
                "would upload and link"
            } else {
                "linked"
            };
            lines.push(format!("{} {verb} {}", short_id(id), markers(&self.link)));
        }
        if !self.unresolved.is_empty() {
            lines.push(format!(
                "warning: {} has no resource or file for {}",
                short_id(id),
                markers(&self.unresolved)
            ));
        }
        if !self.deferred.is_empty() {
            lines.push(format!(
                "warning: {} not linked while {} is being edited",
                markers(&self.deferred),
                short_id(id)
            ));
        }
        lines
    }
}

pub(crate) fn markers(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("[[{n}]]"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The error when the server saved the texts but did not add the links: it predates `addResourcesFromBulkDir`.
pub(crate) fn check_linked(before: &Value, saved: &Value, linking: &Linking) -> Result<(), String> {
    let count = |card: &Value| card["resourceLinks"].as_array().map_or(0, Vec::len);
    if count(saved) < count(before) + linking.link.len() {
        return Err(format!(
            "{}: the text is saved but the server did not link {} (restart the backend, it is older than anki-repl)",
            short_id(card_id(before)),
            markers(&linking.link)
        ));
    }
    Ok(())
}

fn image_type(extension: &str) -> Option<&'static str> {
    match extension {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

impl<T: Transport + 'static> Engine<T> {
    fn resource_names(&self, id: &str) -> Result<Vec<String>, String> {
        let body = self.client.get(&format!("/api/cards/{id}/resources"), &[])?;
        Ok(body["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| match item["filename"].as_str() {
                Some(file) => Some(file.rsplit_once('.').map_or(file, |(stem, _)| stem)),
                None => item["title"].as_str(),
            })
            .map(String::from)
            .collect())
    }

    /// `question` and `answer` are the texts the card is about to have. `in_file` is only given for the card being
    /// edited: the resources in the bridge file, which the server may not have saved yet.
    pub(crate) fn linking(
        &self,
        card: &Value,
        question: &str,
        answer: &str,
        in_file: Option<&[String]>,
        allow_missing: bool,
    ) -> Result<Linking, Failure> {
        let mut names: Vec<String> = vec![];
        for name in references(question).into_iter().chain(references(answer)) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let mut linking = Linking::default();
        if names.is_empty() {
            return Ok(linking);
        }
        let held = self.resource_names(card_id(card))?;
        names.retain(|n| !held.contains(n) && !in_file.is_some_and(|f| f.contains(n)));
        if names.is_empty() {
            return Ok(linking);
        }
        let bulk = self.client.get("/api/resources/bulk", &[])?;
        let files: HashSet<&str> = bulk["names"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let mut had = references(card["questionText"].as_str().unwrap_or(""));
        had.extend(references(card["answerText"].as_str().unwrap_or("")));
        let mut missing = vec![];
        for name in names {
            let found = files.contains(name.as_str());
            if found && in_file.is_some() && had.contains(&name) {
                linking.deferred.push(name);
            } else if found {
                linking.link.push(name);
            } else if allow_missing || had.contains(&name) {
                linking.unresolved.push(name);
            } else {
                missing.push(name);
            }
        }
        if !missing.is_empty() {
            return Err(format!(
                "{}, or pass --allow-missing if this is plain text; nothing saved",
                self.missing_files(&missing)?
            )
            .into());
        }
        Ok(linking)
    }

    pub(crate) fn missing_files(&self, names: &[String]) -> Result<String, String> {
        let dir = self.client.get("/api/resources/bulk-dir-path", &[])?;
        Ok(format!(
            "missing resource file(s): {} (put them in {}, named <name>.<extension>)",
            names.join(", "),
            dir["path"].as_str().unwrap_or("the bulk resources directory")
        ))
    }

    /// The card of the edit session is refused: the next save of the editor would drop the link.
    pub fn attach(
        &self,
        token: Option<&str>,
        file: Option<&str>,
        field: Option<&str>,
        collection: Option<&str>,
        dry_run: bool,
        json: bool,
    ) -> Result<String, Failure> {
        let (Some(token), Some(file)) = (token, file) else {
            return Err("usage: attach <card> <file> [--field question|answer]".into());
        };
        let key = match field.unwrap_or("answer") {
            "question" => "questionText",
            "answer" => "answerText",
            other => return Err(format!("unknown field '{other}' (question, answer)").into()),
        };
        let path = Path::new(file);
        let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
        if name.is_empty() || name.contains(['[', ']']) {
            return Err(format!("'{file}' cannot be referenced as [[name]] (rename the file)").into());
        }
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let data = std::fs::read(path).map_err(|e| format!("reading {file}: {e}"))?;
        let image = image_type(&extension);
        // The name of an image goes into a multipart header.
        if image.is_some() && filename.contains(|c: char| c == '"' || c == '\\' || c.is_control()) {
            return Err(format!("'{file}' has a character an upload cannot carry (rename the file)").into());
        }
        if image.is_none() && std::str::from_utf8(&data).is_err() {
            return Err(format!("{file} is neither an image nor a text file").into());
        }

        let card = self.lookup(token, collection, &mut Default::default())?;
        let id = card_id(&card).to_string();
        self.refuse_session_cards(std::slice::from_ref(&card))?;
        if self.resource_names(&id)?.iter().any(|n| n == name) {
            return Err(format!(
                "{} already has a resource [[{name}]] (rename the file to add another)",
                short_id(&id)
            )
            .into());
        }
        let marker = format!("[[{name}]]");
        if dry_run {
            return Ok(if json {
                pretty(&json!({"dry_run": true, "id": id, "name": name}))
            } else {
                format!(
                    "{} would upload and link {marker}\ndry run, nothing saved",
                    short_id(&id)
                )
            });
        }

        let (source, uploaded) = match image {
            Some(content_type) => {
                let form = Multipart {
                    fields: vec![],
                    file: FilePart {
                        name: "file".into(),
                        filename: filename.into(),
                        content_type: content_type.into(),
                        data,
                    },
                };
                ("asset", self.client.post_multipart("/api/assets", form)?)
            }
            None => {
                let mut body = json!({"title": name, "code": String::from_utf8_lossy(&data)});
                if !extension.is_empty() {
                    body["language"] = json!(extension);
                }
                ("embedded", self.client.post("/api/embeds", body)?)
            }
        };
        // The upload takes a while: build on the card as it is now, not as it was before.
        let card = self.client.get(&format!("/api/cards/{id}"), &[])?;
        let old = card[key].as_str().unwrap_or("");
        let text = if old.contains(&marker) {
            old.to_string()
        } else if old.is_empty() || old.ends_with('\n') {
            format!("{old}{marker}")
        } else {
            format!("{old}\n{marker}")
        };
        let mut links = card["resourceLinks"].as_array().cloned().unwrap_or_default();
        links.push(json!({"id": uploaded["id"], "source": source}));
        let mut after = json!({"resourceLinks": links});
        after[key] = json!(text);
        self.client.patch(&format!("/api/cards/{id}"), after.clone())?;
        let log = self.record(
            "attach",
            format!("{marker} to {}", short_id(&id)),
            json!({"cards": [{"card": card, "after": after}]}),
        );
        if json {
            return Ok(pretty(&json!({"id": id, "name": name, "log": log})));
        }
        Ok(format!("{} linked {marker}", short_id(&id)))
    }
}
