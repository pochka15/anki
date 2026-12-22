//! The one-line answer to a paste: `title ; second ; description`. `second` is the language of a snippet or the alt
//! text of an image.

#[derive(Debug, PartialEq)]
pub struct Fields {
    pub title: String,
    pub second: Option<String>,
    pub description: Option<String>,
}

pub fn parse(line: &str) -> Fields {
    let mut parts = line.splitn(3, ';').map(str::trim);
    let title = parts.next().unwrap_or("").to_string();
    let mut optional = || parts.next().filter(|s| !s.is_empty()).map(String::from);
    Fields {
        title,
        second: optional(),
        description: optional(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_positional_fields() {
        assert_eq!(
            parse("borrow checker ; rust ; why it fails"),
            Fields {
                title: "borrow checker".into(),
                second: Some("rust".into()),
                description: Some("why it fails".into())
            }
        );
    }

    #[test]
    fn trailing_fields_are_optional_and_empties_are_none() {
        assert_eq!(parse("only title").second, None);
        let f = parse("t ;; d");
        assert_eq!((f.second, f.description), (None, Some("d".into())));
        assert_eq!(parse("  ").title, "");
        assert_eq!(parse("t ; l ; a ; b").description.as_deref(), Some("a ; b"));
    }
}
