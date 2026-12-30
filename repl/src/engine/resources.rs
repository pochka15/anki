//! Creating a resource also makes the server replace the first `$$` in the bridge file with `[[title]]`.

use crate::backend::client::Client;
use crate::backend::http::{FilePart, Multipart, Transport};
use serde_json::{Value, json};

pub struct Meta {
    pub title: String,
    pub second: Option<String>,
    pub description: Option<String>,
}

pub fn create_embed<T: Transport>(client: &Client<T>, code: &str, meta: &Meta) -> Result<Value, String> {
    let mut body = json!({ "title": meta.title, "code": code });
    if let Some(language) = &meta.second {
        body["language"] = json!(language);
    }
    if let Some(description) = &meta.description {
        body["description"] = json!(description);
    }
    client.post("/api/resources/embeds", body)
}

pub fn create_image<T: Transport>(client: &Client<T>, png: Vec<u8>, meta: &Meta) -> Result<Value, String> {
    let mut fields = vec![("title".to_string(), meta.title.clone())];
    if let Some(alt) = &meta.second {
        fields.push(("alt".into(), alt.clone()));
    }
    if let Some(description) = &meta.description {
        fields.push(("description".into(), description.clone()));
    }
    let form = Multipart {
        fields,
        file: FilePart {
            name: "file".into(),
            filename: format!("{}.png", meta.title),
            content_type: "image/png".into(),
            data: png,
        },
    };
    client.post_multipart("/api/resources/images", form)
}
