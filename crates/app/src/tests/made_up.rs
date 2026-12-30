//! A model that only exists here.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use async_trait::async_trait;
use rusty_core::{
    models::{AuthHeaders, Transport, WireFailure, WireFrame, WireFrames, WireRequest},
    protocol::{RunScope, Secret},
};
use serde_json::{json, Value};
use tokio::sync::Notify;

/// What the model does when it is asked.
pub enum Turn {
    Say(&'static str),
    /// The provider refuses.
    Fail(WireFailure),
    Call(&'static str, Value),
    /// Answers when the test goes on.
    WaitFor(Arc<Notify>, &'static str),
}

/// Answers like OpenRouter.
pub struct MadeUp {
    turns: Mutex<VecDeque<Turn>>,
    pub bodies: Mutex<Vec<Value>>,
    pub signed: Mutex<Vec<String>>,
    /// The user entered the code of a sign-in.
    pub entered: Notify,
}

impl MadeUp {
    pub fn new(turns: Vec<Turn>) -> Self {
        Self {
            turns: Mutex::new(turns.into()),
            bodies: Mutex::default(),
            signed: Mutex::default(),
            entered: Notify::default(),
        }
    }
}

fn frame(delta: Value, end: &str) -> String {
    let choice = json!({ "index": 0, "delta": delta, "finish_reason": end });
    json!({ "choices": [choice] }).to_string()
}

fn says(text: &str) -> String {
    frame(json!({ "content": text }), "stop")
}

fn calls(tool: &str, arguments: &Value) -> String {
    let function = json!({ "name": tool, "arguments": arguments.to_string() });
    let call = json!({ "index": 0, "id": "call-1", "type": "function", "function": function });
    frame(json!({ "tool_calls": [call] }), "tool_calls")
}

#[async_trait]
impl Transport for MadeUp {
    async fn send(
        &self,
        request: WireRequest,
        auth: &AuthHeaders,
        scope: &RunScope,
    ) -> Result<Box<dyn WireFrames>, WireFailure> {
        let headers = auth.headers.iter();
        let signed = headers.map(|(name, key)| format!("{name}: {}", key.reveal()));
        self.signed.lock().unwrap().extend(signed);
        self.bodies.lock().unwrap().extend(request.body);
        let turn = self.turns.lock().unwrap().pop_front();
        let answer = match turn.expect("the run asks no more than expected") {
            Turn::Say(text) => says(text),
            Turn::Fail(why) => return Err(why),
            Turn::Call(tool, arguments) => calls(tool, &arguments),
            Turn::WaitFor(go_on, text) => tokio::select! {
                () = go_on.notified() => says(text),
                () = scope.cancel.cancelled() => return Err(WireFailure::Cancelled),
            },
        };
        Ok(Box::new(Frames(vec![answer].into())))
    }

    async fn fetch(&self, request: WireRequest, _: &AuthHeaders) -> Result<Value, WireFailure> {
        if request.url.ends_with("/user") {
            return Ok(json!({ "login": "octocat" }));
        }
        if request.url.ends_with("/decisions") {
            // It finds everything hard.
            let score = json!({ "confidence": 0.9, "probabilities": { "2": 0.9, "1": 0.1 } });
            return Ok(json!({ "answers": { "question": score } }));
        }
        let model = |id: &str| json!({ "id": id, "name": id, "context_length": 100_000, "supported_parameters": ["tools", "reasoning"] });
        Ok(json!({ "data": [model("large"), model("small")] }))
    }

    /// Signs in as soon as the test says that the user entered the code.
    async fn exchange(&self, url: &str, _: Vec<(String, Secret)>) -> Result<Secret, WireFailure> {
        let answer = if url.ends_with("/device/code") {
            let page = "https://github.com/login/device";
            json!({ "device_code": "d", "user_code": "AB-12", "verification_uri": page, "expires_in": 900 })
        } else {
            self.entered.notified().await;
            json!({ "access_token": "a-token" })
        };
        Ok(Secret::new(answer.to_string()))
    }
}

struct Frames(VecDeque<String>);

#[async_trait]
impl WireFrames for Frames {
    async fn next(&mut self) -> Option<Result<WireFrame, WireFailure>> {
        let data = self.0.pop_front()?;
        Some(Ok(WireFrame { event: None, data }))
    }
}
