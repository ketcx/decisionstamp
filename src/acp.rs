//! Runs a coding agent already installed and signed in on this computer, over
//! the Agent Client Protocol (one JSON message per line on stdin and stdout).
//! DecisionStamp never sees or stores the agent's credentials.

use serde_json::{Value, json};
use std::{path::Path, process::Stdio};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
};

/// The agent stopped and is waiting for an answer.
#[derive(Debug, Clone)]
pub struct Permission {
    pub title: String,
    /// The agent's own label: "read", "edit", "delete"... Empty if it gave none.
    pub kind: String,
    /// Exact input of the tool, as the agent sent it.
    pub input: Value,
    options: Vec<(String, String)>,
}

impl Permission {
    /// Everything the reviewer, human or model, needs to read. Empty if the agent
    /// left out the title or the input: a title alone is not enough to judge.
    pub fn action(&self) -> String {
        let no_input = match &self.input {
            Value::Null => true,
            Value::String(text) => text.trim().is_empty(),
            Value::Array(items) => items.is_empty(),
            Value::Object(fields) => fields.is_empty(),
            _ => false,
        };
        if no_input || self.title.trim().is_empty() {
            return String::new();
        }
        format!("{}\n{}", self.title, self.input)
    }

    fn option(&self, kind: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(k, _)| k == kind)
            .map(|(_, id)| id.as_str())
    }
}

pub struct Agent {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    session: String,
    next_id: u64,
}

type Result<T> = std::result::Result<T, String>;

impl Agent {
    /// `command` is the program and its arguments, for example `["agy", "acp"]`.
    pub async fn start(command: &[&str], dir: &Path) -> Result<Self> {
        let (program, args) = command.split_first().ok_or("empty agent command")?;
        let mut child = Command::new(program)
            .args(args)
            .current_dir(dir)
            // The agent signs in with its own account, not with our key.
            .env_remove("GEMINI_API_KEY")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("could not start {program}: {e}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let lines = BufReader::new(child.stdout.take().ok_or("no stdout")?).lines();
        let mut agent = Self {
            child,
            stdin,
            lines,
            session: String::new(),
            next_id: 0,
        };
        agent
            .call(
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}},
                    "clientInfo": {"name": "decisionstamp", "version": env!("CARGO_PKG_VERSION")}
                }),
            )
            .await?;
        let session = agent
            .call("session/new", json!({"cwd": dir, "mcpServers": []}))
            .await?;
        agent.session = session["sessionId"]
            .as_str()
            .ok_or("the agent gave no session")?
            .to_string();
        Ok(agent)
    }

    /// Sends one message and runs the turn to the end. `decide` is called each
    /// time the agent stops; false rejects the action, an error also ends the turn.
    /// Gives back what the agent said and why the turn ended.
    pub async fn prompt<F>(&mut self, text: &str, mut decide: F) -> Result<(String, String)>
    where
        F: AsyncFnMut(Permission) -> Result<bool>,
    {
        let id = self
            .send(
                "session/prompt",
                json!({
                    "sessionId": self.session,
                    "prompt": [{"type": "text", "text": text}]
                }),
            )
            .await?;
        let mut said = String::new();
        loop {
            let message = self.read().await?;
            if message["id"] == json!(id) && message["method"].is_null() {
                let result = result_of(message)?;
                return Ok((
                    said,
                    result["stopReason"]
                        .as_str()
                        .unwrap_or("unknown")
                        .to_string(),
                ));
            }
            match message["method"].as_str() {
                Some("session/request_permission") => {
                    let permission = permission(&message["params"]);
                    // Only our own session can ask. Anything else is rejected unseen.
                    let answer = if message["params"]["sessionId"] == json!(self.session) {
                        decide(permission.clone()).await
                    } else {
                        Ok(false)
                    };
                    let outcome = outcome(&permission, answer == Ok(true));
                    self.write(json!({"jsonrpc": "2.0", "id": message["id"], "result": {"outcome": outcome}}))
                        .await?;
                    answer?;
                }
                Some("session/update") => {
                    let update = &message["params"]["update"];
                    if update["sessionUpdate"] == "agent_message_chunk" {
                        said.push_str(update["content"]["text"].as_str().unwrap_or_default());
                    }
                }
                _ => self.refuse(&message).await?,
            }
        }
    }

    pub async fn stop(mut self) {
        let _ = self.child.kill().await;
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.send(method, params).await?;
        loop {
            let message = self.read().await?;
            if message["id"] == json!(id) && message["method"].is_null() {
                return result_of(message);
            }
            self.refuse(&message).await?;
        }
    }

    /// Any request we do not implement gets an error, so the agent never hangs.
    async fn refuse(&mut self, message: &Value) -> Result<()> {
        if message["id"].is_null() || message["method"].is_null() {
            return Ok(());
        }
        self.write(json!({
            "jsonrpc": "2.0", "id": message["id"],
            "error": {"code": -32601, "message": "method not supported"}
        }))
        .await
    }

    async fn send(&mut self, method: &str, params: Value) -> Result<u64> {
        let id = self.next_id;
        self.next_id += 1;
        self.write(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await?;
        Ok(id)
    }

    async fn write(&mut self, message: Value) -> Result<()> {
        let line = format!("{message}\n");
        self.stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|e| format!("the agent closed: {e}"))
    }

    async fn read(&mut self) -> Result<Value> {
        loop {
            let line = self
                .lines
                .next_line()
                .await
                .map_err(|e| e.to_string())?
                .ok_or("the agent closed")?;
            if let Ok(message) = serde_json::from_str::<Value>(&line) {
                if std::env::var_os("DECISIONSTAMP_TRACE").is_some() {
                    eprintln!("< {line}");
                }
                return Ok(message);
            }
        }
    }
}

fn result_of(mut message: Value) -> Result<Value> {
    match message["error"]["message"].as_str() {
        Some(error) => Err(format!("the agent answered: {error}")),
        None => Ok(message["result"].take()),
    }
}

fn permission(params: &Value) -> Permission {
    let call = &params["toolCall"];
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    Permission {
        title: text(&call["title"]),
        kind: text(&call["kind"]),
        input: call["rawInput"].clone(),
        options: params["options"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| (text(&o["kind"]), text(&o["optionId"])))
            .collect(),
    }
}

/// Only ever allows once. If the option we need is missing, cancels.
fn outcome(permission: &Permission, approved: bool) -> Value {
    let kind = if approved {
        "allow_once"
    } else {
        "reject_once"
    };
    match permission.option(kind) {
        Some(id) => json!({"outcome": "selected", "optionId": id}),
        None => json!({"outcome": "cancelled"}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_grants_more_than_once() {
        let only_always = permission(&json!({
            "toolCall": {"title": "Run ls"},
            "options": [{"kind": "allow_always", "optionId": "a", "name": "Always"}]
        }));
        assert_eq!(outcome(&only_always, true), json!({"outcome": "cancelled"}));
        assert_eq!(
            outcome(&only_always, false),
            json!({"outcome": "cancelled"})
        );
    }

    #[test]
    fn keeps_the_label_and_needs_details() {
        let ask = |call: Value| permission(&json!({"toolCall": call}));
        let full =
            ask(json!({"title": "old.txt", "kind": "delete", "rawInput": {"path": "old.txt"}}));
        assert_eq!(full.kind, "delete");
        assert_eq!(full.action(), "old.txt\n{\"path\":\"old.txt\"}");
        for call in [
            json!({}),
            json!({"title": "Edit file"}),
            json!({"title": "Edit file", "rawInput": {}}),
            json!({"rawInput": {"path": "old.txt"}}),
        ] {
            assert_eq!(ask(call.clone()).action(), "", "{call}");
        }
    }
}
