//! Kinds of providers that the user can add, with what is usual for each.
//!
//! They only fill in the form. A provider that is not here is added in the same way, with its own address.

use super::{OwnServer, Speaks};

/// See the module.
pub struct ServerKind {
    pub label: &'static str,
    pub address: &'static str,
    pub speaks: Speaks,
    pub needs_key: bool,
}

/// Every kind: first those for any address, then those on this computer, and then services.
pub static SERVER_KINDS: [ServerKind; 16] = [
    any("Any, speaks like OpenAI", Speaks::ChatCompletions),
    any("Any, speaks like OpenAI (Responses)", Speaks::Responses),
    any("Any, speaks like Anthropic", Speaks::Messages),
    local("Ollama", "http://localhost:11434/v1"),
    local("LM Studio", "http://localhost:1234/v1"),
    local("vLLM", "http://localhost:8000/v1"),
    local("llama.cpp", "http://localhost:8080/v1"),
    service("Cerebras", "https://api.cerebras.ai/v1"),
    service("DeepInfra", "https://api.deepinfra.com/v1/openai"),
    service("DeepSeek", "https://api.deepseek.com/v1"),
    service("Fireworks", "https://api.fireworks.ai/inference/v1"),
    service("Groq", "https://api.groq.com/openai/v1"),
    service("Hugging Face", "https://router.huggingface.co/v1"),
    service("NVIDIA", "https://integrate.api.nvidia.com/v1"),
    service("Together", "https://api.together.ai/v1"),
    service("xAI", "https://api.x.ai/v1"),
];

const fn any(label: &'static str, speaks: Speaks) -> ServerKind {
    ServerKind {
        label,
        address: "",
        speaks,
        needs_key: true,
    }
}

const fn local(label: &'static str, address: &'static str) -> ServerKind {
    ServerKind {
        label,
        address,
        speaks: Speaks::ChatCompletions,
        needs_key: false,
    }
}

const fn service(label: &'static str, address: &'static str) -> ServerKind {
    ServerKind {
        label,
        address,
        speaks: Speaks::ChatCompletions,
        needs_key: true,
    }
}

impl ServerKind {
    /// The place in [`SERVER_KINDS`] of what the user described.
    pub fn place_of(server: &OwnServer) -> Option<usize> {
        let mut kinds = SERVER_KINDS.iter();
        let known = kinds.position(|kind| kind.address == server.address);
        known.or_else(|| {
            let mut kinds = SERVER_KINDS.iter();
            kinds.position(|kind| kind.address.is_empty() && kind.speaks == server.speaks)
        })
    }

    /// A name for the user. `None` when the kind is not one provider.
    pub fn name(&self) -> Option<&'static str> {
        (!self.address.is_empty()).then_some(self.label)
    }
}
