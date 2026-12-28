//! `patch`: small edits to the questions and answers of several cards from one JSON document, so an agent changes a
//! sentence without rewriting the whole text. Every op is checked against the cards as the server has them before
//! anything is saved; each card is then saved with one PATCH, and one ledger entry covers all of them.

use crate::backend::http::Transport;
use crate::engine::agent::{Pools, card_id, pretty, references};
use crate::engine::attach::{Linking, check_linked};
use crate::engine::commands::{Engine, Failure, short_id, truncate};
use serde_json::{Map, Value, json};

const PLACEHOLDER: &str = "$$";

pub const FORMAT: &str = r#"{"ops":[{"card":"3a1f","op":"replace","field":"answer","old":"...","new":"..."},
         {"card":"3a1f","op":"insert","field":"answer","before":"..." | "after":"...","text":"..."},
         {"card":"9ec9","op":"append","field":"question","text":"..."}]}"#;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Field {
    Question,
    Answer,
}

impl Field {
    fn parse(name: &str) -> Option<Field> {
        match name {
            "question" => Some(Field::Question),
            "answer" => Some(Field::Answer),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Field::Question => "questionText",
            Field::Answer => "answerText",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Field::Question => "question",
            Field::Answer => "answer",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Edit {
    /// `old` must occur exactly once. Removing a `[[name]]` or `$$` needs `drop_refs`.
    Replace {
        old: String,
        new: String,
        drop_refs: bool,
    },
    /// A line of its own just before or after `anchor`, which must occur exactly once.
    Insert {
        anchor: String,
        text: String,
        after: bool,
    },
    /// A line of its own at the end.
    Append { text: String },
}

#[derive(Debug, Clone, PartialEq)]
struct Op {
    /// 1-based, for messages.
    n: usize,
    card: String,
    field: Field,
    edit: Edit,
}

fn string(op: &Map<String, Value>, key: &str) -> Result<String, String> {
    match op.get(key) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(format!("\"{key}\" must be a string")),
        None => Err(format!("\"{key}\" is missing")),
    }
}

fn parse_op(value: &Value) -> Result<(String, Field, Edit), String> {
    let op = value.as_object().ok_or("an op must be an object")?;
    let kind = string(op, "op")?;
    let allowed: &[&str] = match kind.as_str() {
        "replace" => &["old", "new", "drop_refs"],
        "insert" => &["before", "after", "text"],
        "append" => &["text"],
        other => return Err(format!("unknown op '{other}' (replace, insert, append)")),
    };
    if let Some(key) = op
        .keys()
        .find(|k| !["card", "op", "field"].contains(&k.as_str()) && !allowed.contains(&k.as_str()))
    {
        return Err(format!(
            "{kind} does not take \"{key}\" (it takes {})",
            allowed.join(", ")
        ));
    }
    let card = string(op, "card")?;
    let field_name = string(op, "field")?;
    let field = Field::parse(&field_name)
        .ok_or_else(|| format!("unknown field '{field_name}' (question, answer)"))?;
    let edit = match kind.as_str() {
        "replace" => {
            let old = string(op, "old")?;
            if old.is_empty() {
                return Err("\"old\" is empty".into());
            }
            let drop_refs = match op.get("drop_refs") {
                None => false,
                Some(Value::Bool(b)) => *b,
                Some(_) => return Err("\"drop_refs\" must be true or false".into()),
            };
            Edit::Replace {
                old,
                new: string(op, "new")?,
                drop_refs,
            }
        }
        "insert" => {
            let (anchor, after) = match (op.contains_key("before"), op.contains_key("after")) {
                (true, false) => (string(op, "before")?, false),
                (false, true) => (string(op, "after")?, true),
                _ => return Err("insert needs one of \"before\" and \"after\"".into()),
            };
            if anchor.is_empty() {
                return Err("the anchor is empty".into());
            }
            Edit::Insert {
                anchor,
                text: string(op, "text")?,
                after,
            }
        }
        _ => Edit::Append {
            text: string(op, "text")?,
        },
    };
    Ok((card, field, edit))
}

/// The ops of `{"ops": [...]}` or of a bare array.
fn parse_ops(doc: &str) -> Result<Vec<Op>, String> {
    let value: Value = serde_json::from_str(doc).map_err(|e| format!("not JSON: {e}"))?;
    let list = match &value {
        Value::Array(list) => list,
        Value::Object(map) => map
            .get("ops")
            .and_then(Value::as_array)
            .ok_or("expected {\"ops\": [...]}")?,
        _ => return Err("expected {\"ops\": [...]}".into()),
    };
    if list.is_empty() {
        return Err("no ops".into());
    }
    list.iter()
        .enumerate()
        .map(|(i, value)| {
            let (card, field, edit) = parse_op(value).map_err(|e| format!("op {}: {e}", i + 1))?;
            Ok(Op {
                n: i + 1,
                card,
                field,
                edit,
            })
        })
        .collect()
}

fn quote(text: &str) -> String {
    format!("'{}'", truncate(&text.replace('\n', "\\n"), 50))
}

/// The one place of `needle` in `text`.
fn only_place(text: &str, needle: &str, field: Field) -> Result<usize, String> {
    match text.matches(needle).count() {
        0 => Err(format!("{} is not in the {}", quote(needle), field.name())),
        1 => Ok(text.find(needle).unwrap_or(0)),
        n => Err(format!(
            "{} is in the {} {n} times (give more of the text around it)",
            quote(needle),
            field.name()
        )),
    }
}

/// The `[[name]]` references and `$$` placeholders `old` has more of than `new`.
fn lost_refs(old: &str, new: &str) -> Vec<String> {
    let mut lost = vec![];
    for name in references(old) {
        let marker = format!("[[{name}]]");
        if old.matches(&marker).count() > new.matches(&marker).count() && !lost.contains(&marker) {
            lost.push(marker);
        }
    }
    if old.matches(PLACEHOLDER).count() > new.matches(PLACEHOLDER).count() {
        lost.push(PLACEHOLDER.to_string());
    }
    lost
}

fn apply(text: &str, field: Field, edit: &Edit) -> Result<String, String> {
    match edit {
        Edit::Replace { old, new, drop_refs } => {
            only_place(text, old, field)?;
            let lost = lost_refs(old, new);
            if !drop_refs && !lost.is_empty() {
                return Err(format!(
                    "this would remove {} (add \"drop_refs\": true if that is intended)",
                    lost.join(", ")
                ));
            }
            Ok(text.replacen(old.as_str(), new, 1))
        }
        Edit::Insert {
            anchor,
            text: line,
            after,
        } => {
            let at = only_place(text, anchor, field)?;
            Ok(if *after {
                let end = at + anchor.len();
                let sep = if line.starts_with('\n') { "" } else { "\n" };
                format!("{}{sep}{line}{}", &text[..end], &text[end..])
            } else {
                let sep = if line.ends_with('\n') { "" } else { "\n" };
                format!("{}{line}{sep}{}", &text[..at], &text[at..])
            })
        }
        Edit::Append { text: line } => Ok(if text.is_empty() || text.ends_with('\n') {
            format!("{text}{line}")
        } else {
            format!("{text}\n{line}")
        }),
    }
}

/// The lines that differ, as `- old` and `+ new`, found with a longest common subsequence of lines, so two edits far
/// apart show as two small groups; `...` separates groups that have unchanged lines between them.
fn diff(before: &str, after: &str) -> Vec<String> {
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();
    // common[i][j]: length of the longest common subsequence of a[i..] and b[j..].
    let mut common = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            common[i][j] = if a[i] == b[j] {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let mut lines = vec![];
    let mut kept_since_change = false;
    let change = |lines: &mut Vec<String>, line: String, kept: &mut bool| {
        if *kept && !lines.is_empty() {
            lines.push("  ...".to_string());
        }
        *kept = false;
        lines.push(line);
    };
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            kept_since_change = true;
            i += 1;
            j += 1;
        } else if j == b.len() || (i < a.len() && common[i + 1][j] >= common[i][j + 1]) {
            change(&mut lines, format!("  - {}", a[i]), &mut kept_since_change);
            i += 1;
        } else {
            change(&mut lines, format!("  + {}", b[j]), &mut kept_since_change);
            j += 1;
        }
    }
    if lines.is_empty() {
        lines.push("  (only line breaks changed)".into());
    }
    lines
}

/// One card and its new texts.
struct Plan {
    card: Value,
    question: Option<String>,
    answer: Option<String>,
    linking: Linking,
}

impl Plan {
    fn id(&self) -> &str {
        card_id(&self.card)
    }

    fn slot(&mut self, field: Field) -> &mut Option<String> {
        match field {
            Field::Question => &mut self.question,
            Field::Answer => &mut self.answer,
        }
    }

    fn original(&self, field: Field) -> &str {
        self.card[field.key()].as_str().unwrap_or("")
    }

    fn text(&self, field: Field) -> &str {
        let new = match field {
            Field::Question => &self.question,
            Field::Answer => &self.answer,
        };
        new.as_deref().unwrap_or_else(|| self.original(field))
    }

    /// The fields whose text differs from the server's.
    fn changed(&self) -> Vec<Field> {
        [Field::Question, Field::Answer]
            .into_iter()
            .filter(|f| self.text(*f) != self.original(*f))
            .collect()
    }

    /// The PATCH body, also what the ledger keeps as `after`.
    fn body(&self) -> Value {
        let mut body = json!({});
        for field in self.changed() {
            body[field.key()] = json!(self.text(field));
        }
        body
    }

    fn request(&self) -> Value {
        let mut body = self.body();
        if !self.linking.link.is_empty() {
            body["addResourcesFromBulkDir"] = json!(self.linking.link);
        }
        body
    }

    fn lines(&self) -> Vec<String> {
        let mut lines = vec![];
        for field in self.changed() {
            lines.push(format!("{} {}", short_id(self.id()), field.name()));
            lines.extend(diff(self.original(field), self.text(field)));
        }
        lines
    }

    fn json(&self) -> Value {
        let mut out = json!({"id": self.id()});
        if !self.linking.link.is_empty() {
            out["linked"] = json!(self.linking.link);
        }
        if !self.linking.unresolved.is_empty() {
            out["unresolved"] = json!(self.linking.unresolved);
        }
        for field in self.changed() {
            out[field.name()] = json!({"before": self.original(field), "after": self.text(field)});
        }
        out
    }
}

impl<T: Transport + 'static> Engine<T> {
    /// Applies the ops of `doc` to the cards as the server has them. Nothing is saved when an op does not fit, or
    /// with `dry_run`. A card being edited is refused: the next save of the editor would overwrite it.
    pub fn patch(
        &self,
        doc: &str,
        collection: Option<&str>,
        allow_missing: bool,
        dry_run: bool,
        json: bool,
    ) -> Result<String, Failure> {
        let ops = parse_ops(doc)?;
        let mut pools = Pools::default();
        let mut plans: Vec<Plan> = vec![];
        for op in &ops {
            let card = self
                .lookup(&op.card, collection, &mut pools)
                .map_err(|e| format!("op {}: {e}", op.n))?;
            let index = match plans.iter().position(|p| p.id() == card_id(&card)) {
                Some(index) => index,
                None => {
                    plans.push(Plan {
                        card,
                        question: None,
                        answer: None,
                        linking: Linking::default(),
                    });
                    plans.len() - 1
                }
            };
            let plan = &mut plans[index];
            let next = apply(plan.text(op.field), op.field, &op.edit).map_err(|e| {
                format!(
                    "op {} ({} {}): {e}; nothing saved",
                    op.n,
                    short_id(plan.id()),
                    op.field.name()
                )
            })?;
            *plan.slot(op.field) = Some(next);
        }
        // Every name is checked before the first card is saved.
        for plan in plans.iter_mut().filter(|p| !p.changed().is_empty()) {
            plan.linking = self.linking(
                &plan.card,
                plan.text(Field::Question),
                plan.text(Field::Answer),
                None,
                allow_missing,
            )?;
        }
        let changed: Vec<&Plan> = plans.iter().filter(|p| !p.changed().is_empty()).collect();
        if changed.is_empty() {
            return Ok(if json {
                pretty(&json!({"dry_run": dry_run, "log": null, "cards": []}))
            } else {
                "nothing changed".into()
            });
        }
        self.refuse_session_cards(&changed.iter().map(|p| p.card.clone()).collect::<Vec<_>>())?;

        let mut saved: Vec<&Plan> = vec![];
        let mut links = vec![];
        let mut unlinked = vec![];
        let mut failure = None;
        if !dry_run {
            for plan in &changed {
                match self
                    .client
                    .patch(&format!("/api/cards/{}", plan.id()), plan.request())
                {
                    Ok(card) => {
                        if !plan.linking.link.is_empty() {
                            unlinked.extend(check_linked(&plan.card, &card, &plan.linking).err());
                        }
                        links.push(card["resourceLinks"].clone());
                        saved.push(plan);
                    }
                    Err(e) => {
                        failure = Some((plan.id(), e));
                        break;
                    }
                }
            }
        }
        let log = (!saved.is_empty())
            .then(|| {
                let summary: Vec<String> = saved
                    .iter()
                    .map(|p| {
                        let fields: Vec<&str> = p.changed().iter().map(|f| f.name()).collect();
                        format!("{} {}", short_id(p.id()), fields.join("+"))
                    })
                    .collect();
                let cards: Vec<Value> = saved
                    .iter()
                    .zip(&links)
                    .map(|(p, links)| {
                        let mut after = p.body();
                        if !p.linking.link.is_empty() {
                            after["resourceLinks"] = links.clone();
                        }
                        json!({"card": p.card, "after": after})
                    })
                    .collect();
                self.record("patch", summary.join(", "), json!({ "cards": cards }))
            })
            .flatten();

        if let Some((failed, e)) = failure {
            let rest: Vec<&str> = changed[saved.len()..].iter().map(|p| short_id(p.id())).collect();
            let mut lines: Vec<String> = saved.iter().flat_map(|p| p.lines()).collect();
            lines.push(format!(
                "saved {} of {} cards, then {} failed: {e}",
                saved.len(),
                changed.len(),
                short_id(failed)
            ));
            lines.push(format!("not saved: {}", rest.join(", ")));
            if let Some(n) = log {
                lines.push(format!(
                    "log entry {n} holds the saved ones; `undo {n}` reverses them"
                ));
            }
            return Err(lines.join("\n").into());
        }

        if !unlinked.is_empty() {
            return Err(unlinked.join("\n").into());
        }
        if json {
            return Ok(pretty(&json!({
                "dry_run": dry_run,
                "log": log,
                "cards": changed.iter().map(|p| p.json()).collect::<Vec<_>>(),
            })));
        }
        let mut lines: Vec<String> = changed.iter().flat_map(|p| p.lines()).collect();
        lines.extend(changed.iter().flat_map(|p| p.linking.lines(p.id(), dry_run)));
        lines.push(if dry_run {
            "dry run, nothing saved".into()
        } else {
            let entry = log.map_or(String::new(), |n| format!(" (log {n}, `undo` reverses all)"));
            format!("saved {} card(s){entry}", changed.len())
        });
        Ok(lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ops(doc: &str) -> Result<Vec<Op>, String> {
        parse_ops(doc)
    }

    #[test]
    fn ops_are_checked_for_shape() {
        assert_eq!(ops("[]").unwrap_err(), "no ops");
        assert!(ops("{").unwrap_err().starts_with("not JSON"));
        assert_eq!(
            ops(r#"[{"card":"1","op":"swap","field":"answer"}]"#).unwrap_err(),
            "op 1: unknown op 'swap' (replace, insert, append)"
        );
        assert_eq!(
            ops(r#"{"ops":[{"card":"1","op":"append","field":"answer","text":"x"},{"card":"1","op":"replace","field":"answer","old":"a","text":"b"}]}"#)
                .unwrap_err(),
            "op 2: replace does not take \"text\" (it takes old, new, drop_refs)"
        );
        assert_eq!(
            ops(r#"[{"card":"1","op":"insert","field":"answer","text":"x"}]"#).unwrap_err(),
            "op 1: insert needs one of \"before\" and \"after\""
        );
        assert_eq!(
            ops(r#"[{"card":"1","op":"append","field":"body","text":"x"}]"#).unwrap_err(),
            "op 1: unknown field 'body' (question, answer)"
        );
        let parsed =
            ops(r#"[{"card":"3a1f","op":"insert","field":"question","after":"x","text":"y"}]"#).unwrap();
        assert_eq!(
            parsed[0].edit,
            Edit::Insert {
                anchor: "x".into(),
                text: "y".into(),
                after: true
            }
        );
    }

    #[test]
    fn replace_needs_exactly_one_match() {
        let replace = |old: &str, new: &str| Edit::Replace {
            old: old.into(),
            new: new.into(),
            drop_refs: false,
        };
        assert_eq!(
            apply("a b a", Field::Answer, &replace("b", "c")).unwrap(),
            "a c a"
        );
        assert_eq!(
            apply("a b a", Field::Answer, &replace("a", "c")).unwrap_err(),
            "'a' is in the answer 2 times (give more of the text around it)"
        );
        assert_eq!(
            apply("a\nb", Field::Question, &replace("z\nq", "c")).unwrap_err(),
            "'z\\nq' is not in the question"
        );
    }

    #[test]
    fn replace_keeps_references_and_placeholders_unless_told() {
        let edit = |drop_refs| Edit::Replace {
            old: "see [[lru]] and $$".into(),
            new: "see below".into(),
            drop_refs,
        };
        let text = "x see [[lru]] and $$";
        assert_eq!(
            apply(text, Field::Answer, &edit(false)).unwrap_err(),
            "this would remove [[lru]], $$ (add \"drop_refs\": true if that is intended)"
        );
        assert_eq!(apply(text, Field::Answer, &edit(true)).unwrap(), "x see below");
        let moved = Edit::Replace {
            old: "see [[lru]]".into(),
            new: "[[lru]] shows".into(),
            drop_refs: false,
        };
        assert_eq!(
            apply(text, Field::Answer, &moved).unwrap(),
            "x [[lru]] shows and $$"
        );
    }

    #[test]
    fn insert_and_append_add_lines_of_their_own() {
        let insert = |after| Edit::Insert {
            anchor: "More:".into(),
            text: "new".into(),
            after,
        };
        assert_eq!(
            apply("a\nMore: b", Field::Answer, &insert(false)).unwrap(),
            "a\nnew\nMore: b"
        );
        assert_eq!(
            apply("a\nMore:\nb", Field::Answer, &insert(true)).unwrap(),
            "a\nMore:\nnew\nb"
        );
        let append = Edit::Append { text: "q".into() };
        assert_eq!(apply("a", Field::Answer, &append).unwrap(), "a\nq");
        assert_eq!(apply("a\n", Field::Answer, &append).unwrap(), "a\nq");
        assert_eq!(apply("", Field::Answer, &append).unwrap(), "q");
    }

    #[test]
    fn diff_shows_only_the_lines_that_changed() {
        assert_eq!(diff("a\nb\nc", "a\nB\nc"), ["  - b", "  + B"]);
        assert_eq!(diff("a", "a\nb"), ["  + b"]);
        assert_eq!(diff("a", "a\n"), ["  (only line breaks changed)"]);
        let before = "1\n2 word\n3\n4\n5\n6\n7";
        let after = "1\n2 other\n3\n4\n5\nnew\n6\n7";
        assert_eq!(
            diff(before, after),
            ["  - 2 word", "  + 2 other", "  ...", "  + new"]
        );
    }
}
