//! A small JSON-RPC client. One line out is a request, one line in is an answer.

use std::io::{BufRead, Write};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::{Error, Result};

/// `R` is where we read answers and `W` is where we write requests.
///
/// In the app these are the pipes of the Python process. In the tests they
/// are plain bytes in memory, so the tests do not need Python.
pub struct Client<R, W> {
    reader: R,
    writer: W,
    last_id: u64,
}

#[derive(Deserialize)]
struct Answer {
    id: Option<u64>,
    result: Option<Value>,
    error: Option<AnswerError>,
}

#[derive(Deserialize)]
struct AnswerError {
    message: String,
}

#[derive(Deserialize)]
struct ToolResult {
    content: Vec<Content>,
    #[serde(rename = "isError", default)]
    is_error: bool,
}

#[derive(Deserialize)]
struct Content {
    text: String,
}

impl<R: BufRead, W: Write> Client<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Client {
            reader,
            writer,
            last_id: 0,
        }
    }

    /// Says hello. The protocol requires this before any other request.
    pub fn initialize(&mut self) -> Result<()> {
        self.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "retract", "version": env!("CARGO_PKG_VERSION") },
            }),
        )?;
        // A notification has no id, and the tool does not answer it.
        self.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
    }

    /// Runs one tool and gives back its answer as JSON.
    pub fn call_tool(&mut self, name: &str, arguments: Value) -> Result<Value> {
        let result = self.request(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )?;
        let result: ToolResult = serde_json::from_value(result)?;
        let text: String = result.content.into_iter().map(|c| c.text).collect();
        if result.is_error {
            return Err(Error::Refused(text));
        }
        // The tool puts JSON inside a JSON string, so we parse a second time.
        Ok(serde_json::from_str(&text)?)
    }

    /// Sends a request, then waits for the answer with the same id.
    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.last_id += 1;
        let id = self.last_id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;

        loop {
            let mut line = String::new();
            // Zero bytes means that the other side closed the pipe.
            if self.reader.read_line(&mut line)? == 0 {
                return Err(Error::Stopped);
            }
            let answer: Answer = serde_json::from_str(&line)?;
            if let Some(error) = answer.error {
                return Err(Error::Refused(error.message));
            }
            if answer.id == Some(id) {
                return Ok(answer.result.unwrap_or(Value::Null));
            }
        }
    }

    fn send(&mut self, message: &Value) -> Result<()> {
        writeln!(self.writer, "{message}")?;
        self.writer.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A client that reads `answers` and keeps what it sends in a `Vec`.
    fn client(answers: &str) -> Client<&[u8], Vec<u8>> {
        Client::new(answers.as_bytes(), Vec::new())
    }

    #[test]
    fn reads_the_json_inside_the_answer() {
        let mut c = client(
            r#"{"id":1,"result":{"content":[{"type":"text","text":"{\"requests\": 3}"}],"isError":false}}"#,
        );
        let answer = c.call_tool("fdb_status", json!({})).unwrap();
        assert_eq!(answer["requests"], 3);

        let sent = String::from_utf8(c.writer).unwrap();
        assert!(sent.ends_with('\n'));
        let sent: Value = serde_json::from_str(&sent).unwrap();
        assert_eq!(sent["method"], "tools/call");
        assert_eq!(sent["params"]["name"], "fdb_status");
    }

    #[test]
    fn gives_the_reason_when_the_tool_refuses() {
        let mut c = client(
            r#"{"id":1,"result":{"content":[{"type":"text","text":"Run setup first."}],"isError":true}}"#,
        );
        match c.call_tool("fdb_write_letters", json!({})) {
            Err(Error::Refused(reason)) => assert_eq!(reason, "Run setup first."),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn skips_an_answer_to_a_different_request() {
        let mut c = client("{\"id\":99,\"result\":1}\n{\"id\":1,\"result\":2}\n");
        assert_eq!(c.request("ping", json!({})).unwrap(), 2);
    }

    #[test]
    fn reports_a_closed_pipe() {
        let result = client("").request("ping", json!({}));
        assert!(matches!(result, Err(Error::Stopped)));
    }

    #[test]
    fn reports_text_that_is_not_json() {
        let result = client("Traceback\n").request("ping", json!({}));
        assert!(matches!(result, Err(Error::BadAnswer(_))));
    }
}
