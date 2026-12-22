use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Patch,
    Delete,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilePart {
    pub name: String,
    pub filename: String,
    pub content_type: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Multipart {
    pub fields: Vec<(String, String)>,
    pub file: FilePart,
}

impl Multipart {
    pub fn encode(&self, boundary: &str) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, value) in &self.fields {
            out.extend(
                format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                    .into_bytes(),
            );
        }
        let f = &self.file;
        out.extend(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
                f.name, f.filename, f.content_type
            )
            .into_bytes(),
        );
        out.extend(&f.data);
        out.extend(format!("\r\n--{boundary}--\r\n").into_bytes());
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Json(Value),
    Multipart(Multipart),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub body: Option<Body>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

/// `Err` only means there was no response at all (connection refused, timeout); any status is an `Ok`.
pub trait Transport {
    fn send(&self, request: &Request, token: Option<&str>) -> Result<Response, String>;
}

pub struct UreqTransport {
    base_url: String,
    agent: ureq::Agent,
}

impl UreqTransport {
    pub fn new(base_url: &str) -> Self {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build();
        UreqTransport {
            base_url: base_url.trim_end_matches('/').to_string(),
            agent,
        }
    }
}

impl Transport for UreqTransport {
    fn send(&self, request: &Request, token: Option<&str>) -> Result<Response, String> {
        let url = format!("{}{}", self.base_url, request.path);
        let mut call = self.agent.request(request.method.as_str(), &url);
        for (key, value) in &request.query {
            call = call.query(key, value);
        }
        if let Some(token) = token {
            call = call.set("Authorization", &format!("Bearer {token}"));
        }
        let result = match &request.body {
            Some(Body::Json(body)) => call.send_json(body),
            Some(Body::Multipart(form)) => {
                let boundary = format!("----ankirepl{}", std::process::id());
                call.set(
                    "Content-Type",
                    &format!("multipart/form-data; boundary={boundary}"),
                )
                .send_bytes(&form.encode(&boundary))
            }
            None => call.call(),
        };
        match result {
            Ok(response) | Err(ureq::Error::Status(_, response)) => {
                let status = response.status();
                let body = response
                    .into_string()
                    .map_err(|e| format!("reading response body: {e}"))?;
                Ok(Response { status, body })
            }
            Err(e) => Err(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipart_encodes_fields_then_file() {
        let form = Multipart {
            fields: vec![("title".into(), "diagram".into())],
            file: FilePart {
                name: "file".into(),
                filename: "diagram.png".into(),
                content_type: "image/png".into(),
                data: vec![1, 2, 3],
            },
        };
        let bytes = form.encode("B");
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.starts_with(
                "--B\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\ndiagram\r\n--B\r\n"
            )
        );
        assert!(text.contains("name=\"file\"; filename=\"diagram.png\"\r\nContent-Type: image/png\r\n\r\n"));
        assert!(bytes.ends_with(b"\x01\x02\x03\r\n--B--\r\n"));
    }
}
