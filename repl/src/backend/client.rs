//! The one place that talks to the backend, and where an auth token would be attached.

use crate::backend::http::{Body, Method, Multipart, Request, Transport};
use serde_json::Value;

pub struct Client<T: Transport> {
    transport: T,
    token: Option<String>,
}

impl<T: Transport> Client<T> {
    pub fn new(transport: T) -> Self {
        Client {
            transport,
            token: std::env::var("ANKI_TOKEN").ok(),
        }
    }

    #[cfg(test)]
    pub fn transport(&self) -> &T {
        &self.transport
    }

    pub fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, String> {
        self.call(Method::Get, path, query, None)
    }

    pub fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        self.call(Method::Post, path, &[], Some(Body::Json(body)))
    }

    pub fn patch(&self, path: &str, body: Value) -> Result<Value, String> {
        self.call(Method::Patch, path, &[], Some(Body::Json(body)))
    }

    pub fn post_query(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, String> {
        self.call(Method::Post, path, query, None)
    }

    pub fn post_multipart(&self, path: &str, form: Multipart) -> Result<Value, String> {
        self.call(Method::Post, path, &[], Some(Body::Multipart(form)))
    }

    pub fn delete(&self, path: &str) -> Result<Value, String> {
        self.call(Method::Delete, path, &[], None)
    }

    fn call(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Body>,
    ) -> Result<Value, String> {
        let request = Request {
            method,
            path: path.to_string(),
            query: query
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            body,
        };
        let response = self.transport.send(&request, self.token.as_deref())?;
        if (200..300).contains(&response.status) {
            if response.body.trim().is_empty() {
                return Ok(Value::Null);
            }
            return serde_json::from_str(&response.body).map_err(|e| format!("bad JSON from {path}: {e}"));
        }
        Err(error_line(response.status, &response.body))
    }
}

pub fn error_line(status: u16, body: &str) -> String {
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            ["message", "error"]
                .iter()
                .find_map(|k| v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()))
                .map(String::from)
        })
        .unwrap_or_else(|| body.trim().chars().take(200).collect());
    format!("{status} {detail}").trim_end().to_string()
}

#[cfg(test)]
pub mod fake {
    use crate::backend::http::{Request, Response, Transport};
    use std::cell::RefCell;

    pub struct Fake {
        pub responses: RefCell<Vec<Result<Response, String>>>,
        pub requests: RefCell<Vec<Request>>,
    }

    impl Fake {
        pub fn new(responses: Vec<Result<Response, String>>) -> Self {
            Fake {
                responses: RefCell::new(responses.into_iter().rev().collect()),
                requests: RefCell::new(vec![]),
            }
        }

        pub fn ok(body: &str) -> Result<Response, String> {
            Ok(Response {
                status: 200,
                body: body.into(),
            })
        }
    }

    impl Transport for Fake {
        fn send(&self, request: &Request, _token: Option<&str>) -> Result<Response, String> {
            self.requests.borrow_mut().push(request.clone());
            self.responses
                .borrow_mut()
                .pop()
                .unwrap_or(Err("no scripted response".into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::Fake;
    use super::*;
    use crate::backend::http::Response;

    #[test]
    fn parses_json_and_empty_bodies() {
        let client = Client::new(Fake::new(vec![Fake::ok(r#"{"items":[]}"#), Fake::ok("")]));
        assert_eq!(
            client.get("/api/collections", &[]).unwrap()["items"],
            serde_json::json!([])
        );
        assert_eq!(client.delete("/x").unwrap(), Value::Null);
    }

    #[test]
    fn errors_are_one_line() {
        assert_eq!(
            error_line(404, r#"{"message":"Collection not found"}"#),
            "404 Collection not found"
        );
        assert_eq!(
            error_line(500, r#"{"error":"Internal Server Error"}"#),
            "500 Internal Server Error"
        );
        assert_eq!(error_line(502, "bad gateway\n"), "502 bad gateway");
        assert_eq!(error_line(409, ""), "409");
        let client = Client::new(Fake::new(vec![Ok(Response {
            status: 400,
            body: r#"{"message":"nope"}"#.into(),
        })]));
        assert_eq!(client.post("/x", Value::Null).unwrap_err(), "400 nope");
    }

    #[test]
    fn transport_failure_passes_through() {
        let client = Client::new(Fake::new(vec![Err("connection refused".into())]));
        assert_eq!(client.get("/x", &[]).unwrap_err(), "connection refused");
    }
}
