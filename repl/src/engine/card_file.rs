//! Just enough of the bridge file format (`id`, question, answer, resources split by `----------`) to count `$$`.

pub const SEP: &str = "----------";
pub const PLACEHOLDER: &str = "$$";

pub fn placeholders(content: &str) -> usize {
    content
        .split(SEP)
        .skip(1)
        .take(2)
        .map(|part| part.matches(PLACEHOLDER).count())
        .sum()
}

/// The bridge file with the question and/or answer replaced, or `None` when the file is not `card_id`'s.
pub fn with_texts(
    content: &str,
    card_id: &str,
    question: Option<&str>,
    answer: Option<&str>,
) -> Option<String> {
    let mut parts: Vec<String> = content.split(SEP).map(String::from).collect();
    if parts.len() < 3 || parts[0].trim() != card_id {
        return None;
    }
    if let Some(q) = question {
        parts[1] = format!("\n\n{q}\n\n");
    }
    if let Some(a) = answer {
        parts[2] = format!("\n\n{a}\n\n");
    }
    Some(parts.join(SEP))
}

/// A resource line is `kind;id;name`.
pub fn resource_names(content: &str, card_id: &str) -> Vec<String> {
    let parts: Vec<&str> = content.split(SEP).collect();
    if parts.len() < 4 || parts[0].trim() != card_id {
        return vec![];
    }
    parts[3]
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .filter_map(|line| line.splitn(3, ';').nth(2))
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_in_question_and_answer_only() {
        let file = "id\n\n----------\n\nQ $$ and $$\n\n----------\n\nA $$\n\n----------\n\nembedded;x;t$$\n";
        assert_eq!(placeholders(file), 3);
        assert_eq!(
            placeholders("id\n\n----------\n\nQ\n\n----------\n\nA\n\n----------\n"),
            0
        );
        assert_eq!(placeholders(""), 0);
    }

    #[test]
    fn resource_names_come_from_the_lines_of_this_card() {
        let file = "id1\n\n----------\n\nQ\n\n----------\n\nA\n\n----------\n\nembedded;x;a;b\n// asset;y;off\nasset;z;c\n";
        assert_eq!(resource_names(file, "id1"), ["a;b", "c"]);
        assert!(resource_names(file, "other").is_empty());
    }

    #[test]
    fn replaces_only_the_given_texts_and_keeps_the_resource_lines() {
        let file = "id1\n\n----------\n\nQ\n\n----------\n\nA\n\n----------\n\nembedded;x;t\n";
        assert_eq!(
            with_texts(file, "id1", Some("New Q"), None).unwrap(),
            "id1\n\n----------\n\nNew Q\n\n----------\n\nA\n\n----------\n\nembedded;x;t\n"
        );
        assert_eq!(
            with_texts(file, "id1", None, Some("New A")).unwrap(),
            "id1\n\n----------\n\nQ\n\n----------\n\nNew A\n\n----------\n\nembedded;x;t\n"
        );
        assert_eq!(with_texts(file, "other", Some("x"), None), None);
        assert_eq!(with_texts("not a card file", "id1", Some("x"), None), None);
    }
}
