//! Links handed over through the clipboard: `<web>/collections/<id>[?card=<n>]`, `n` being the card's 1-based
//! position. The study page's `/study` variant is accepted too.

#[derive(Debug, PartialEq)]
pub struct Link {
    pub collection_id: String,
    pub card: Option<usize>,
}

pub fn format(web: &str, collection_id: &str, card: Option<usize>) -> String {
    let base = format!("{}/collections/{collection_id}", web.trim_end_matches('/'));
    match card {
        Some(n) => format!("{base}?card={n}"),
        None => base,
    }
}

pub fn parse(text: &str, web: &str) -> Option<Link> {
    let rest = text.trim().strip_prefix(web.trim_end_matches('/'))?;
    let rest = rest.strip_prefix("/collections/")?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = path.trim_end_matches('/');
    let id = path.strip_suffix("/study").unwrap_or(path);
    let is_uuid = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if !is_uuid {
        return None;
    }
    let card = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == "card")
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .filter(|n| *n >= 1);
    Some(Link {
        collection_id: id.to_string(),
        card,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "2970ccce-410c-4462-a5e7-5962d2af795b";
    const WEB: &str = "http://localhost:3000";

    #[test]
    fn formats_with_and_without_card() {
        assert_eq!(format(WEB, ID, Some(2)), format!("{WEB}/collections/{ID}?card=2"));
        assert_eq!(
            format("http://localhost:3000/", ID, None),
            format!("{WEB}/collections/{ID}")
        );
    }

    #[test]
    fn parses_collection_study_and_card_links() {
        let link = |card| {
            Some(Link {
                collection_id: ID.into(),
                card,
            })
        };
        assert_eq!(parse(&format!("{WEB}/collections/{ID}"), WEB), link(None));
        assert_eq!(
            parse(&format!("  {WEB}/collections/{ID}?card=7\n"), WEB),
            link(Some(7))
        );
        assert_eq!(
            parse(&format!("{WEB}/collections/{ID}/study?card=3"), WEB),
            link(Some(3))
        );
        assert_eq!(
            parse(&format!("{WEB}/collections/{ID}?x=1&card=4"), WEB),
            link(Some(4))
        );
        assert_eq!(parse(&format!("{WEB}/collections/{ID}?card=0"), WEB), link(None));
        assert_eq!(
            parse(&format!("{WEB}/collections/{ID}?card=abc"), WEB),
            link(None)
        );
    }

    #[test]
    fn rejects_everything_else() {
        assert_eq!(parse("hello", WEB), None);
        assert_eq!(parse(&format!("http://evil.example/collections/{ID}"), WEB), None);
        assert_eq!(parse(&format!("{WEB}/chat?collectionId={ID}"), WEB), None);
        assert_eq!(parse(&format!("{WEB}/collections/not-an-id"), WEB), None);
    }
}
