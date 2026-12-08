//! One completion call, six credential backends.
//!
//! The HTTP loop lives in `complete::client`. This module only decides the URL,
//! the auth header, the JSON body, and how one SSE line becomes text.

use serde_json::{Value, json};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderId {
    Grok,
    Anthropic,
    Azure,
    Vertex,
    Bedrock,
    Custom,
}

impl ProviderId {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "grok" | "xai" => Some(Self::Grok),
            "anthropic" => Some(Self::Anthropic),
            "azure" => Some(Self::Azure),
            "vertex" | "google" => Some(Self::Vertex),
            "bedrock" => Some(Self::Bedrock),
            "custom" | "openai" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Grok => "grok",
            Self::Anthropic => "anthropic",
            Self::Azure => "azure",
            Self::Vertex => "vertex",
            Self::Bedrock => "bedrock",
            Self::Custom => "custom",
        }
    }

    fn default_model(self) -> Option<&'static str> {
        match self {
            Self::Grok => Some("grok-4.3"),
            Self::Anthropic => Some("claude-sonnet-4-5"),
            Self::Azure => None,
            Self::Vertex => Some("gemini-2.5-flash"),
            Self::Bedrock => Some("amazon.nova-lite-v1:0"),
            Self::Custom => None,
        }
    }

    fn key_hint(self) -> &'static str {
        match self {
            Self::Grok => "XAI_API_KEY or NVIM_AUTOCOMPLETE_API_KEY",
            Self::Anthropic => "ANTHROPIC_API_KEY or NVIM_AUTOCOMPLETE_API_KEY",
            Self::Azure => "AZURE_OPENAI_API_KEY or NVIM_AUTOCOMPLETE_API_KEY",
            Self::Vertex => {
                "VERTEX_API_KEY, GOOGLE_API_KEY, GEMINI_API_KEY, or NVIM_AUTOCOMPLETE_API_KEY"
            }
            Self::Bedrock => {
                "AWS_BEARER_TOKEN_BEDROCK, BEDROCK_API_KEY, or NVIM_AUTOCOMPLETE_API_KEY"
            }
            Self::Custom => "NVIM_AUTOCOMPLETE_API_KEY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auth {
    Bearer,
    ApiKey,
    XApiKey,
    GoogleApiKey,
}

impl Auth {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
            "api-key" => Self::ApiKey,
            "x-api-key" => Self::XApiKey,
            "x-goog-api-key" | "google" => Self::GoogleApiKey,
            _ => Self::Bearer,
        }
    }

    pub fn header_name(self) -> Option<&'static str> {
        match self {
            Self::Bearer => None,
            Self::ApiKey => Some("api-key"),
            Self::XApiKey => Some("x-api-key"),
            Self::GoogleApiKey => Some("x-goog-api-key"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasoningEffort {
    None,
    Low,
}

impl ReasoningEffort {
    pub fn for_grok_model(model: &str) -> Self {
        if model.contains("4.3") || model.contains("non-reasoning") {
            Self::None
        } else {
            Self::Low
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    OpenAi,
    Anthropic,
    Gemini,
}

#[derive(Clone)]
pub struct Settings {
    pub provider: ProviderId,
    pub unknown_provider: Option<String>,
    pub model: String,
    pub api_key: Option<String>,
    pub api_base: Option<String>,
    pub azure_endpoint: Option<String>,
    pub azure_deployment: Option<String>,
    pub azure_api_version: String,
    pub vertex_project: Option<String>,
    pub vertex_location: String,
    pub aws_region: String,
    pub auth: Auth,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("provider", &self.provider)
            .field("unknown_provider", &self.unknown_provider)
            .field("model", &self.model)
            .field("api_key", &self.api_key.as_ref().map(|_| "[redacted]"))
            .field("api_base", &self.api_base)
            .field("azure_endpoint", &self.azure_endpoint)
            .field("azure_deployment", &self.azure_deployment)
            .field("vertex_project", &self.vertex_project)
            .field("vertex_location", &self.vertex_location)
            .field("aws_region", &self.aws_region)
            .field("auth", &self.auth)
            .finish()
    }
}

impl Settings {
    pub fn from_env() -> Self {
        Self::resolve(|key| std::env::var(key).ok())
    }

    pub fn resolve(get: impl Fn(&str) -> Option<String>) -> Self {
        let read = |key: &str| {
            let legacy = key
                .strip_prefix("NVIM_AUTOCOMPLETE_")
                .map(|rest| format!("GROKPLETE_{rest}"));
            get(key)
                .or_else(|| legacy.and_then(|name| get(&name)))
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };

        let unknown_provider = match read("NVIM_AUTOCOMPLETE_PROVIDER") {
            Some(name) => match ProviderId::parse(&name) {
                Some(_) => None,
                None => Some(name),
            },
            None => None,
        };
        let provider = read("NVIM_AUTOCOMPLETE_PROVIDER")
            .as_deref()
            .and_then(ProviderId::parse)
            .unwrap_or(ProviderId::Grok);

        let model = read("NVIM_AUTOCOMPLETE_MODEL")
            .or_else(|| {
                if provider == ProviderId::Azure {
                    read("AZURE_OPENAI_DEPLOYMENT")
                } else {
                    None
                }
            })
            .or_else(|| provider.default_model().map(str::to_string))
            .unwrap_or_default();

        let api_key = read("NVIM_AUTOCOMPLETE_API_KEY").or_else(|| match provider {
            ProviderId::Grok => read("XAI_API_KEY"),
            ProviderId::Anthropic => read("ANTHROPIC_API_KEY"),
            ProviderId::Azure => read("AZURE_OPENAI_API_KEY"),
            ProviderId::Vertex => read("VERTEX_API_KEY")
                .or_else(|| read("GOOGLE_API_KEY"))
                .or_else(|| read("GEMINI_API_KEY")),
            ProviderId::Bedrock => {
                read("AWS_BEARER_TOKEN_BEDROCK").or_else(|| read("BEDROCK_API_KEY"))
            }
            ProviderId::Custom => None,
        });

        let auth = match provider {
            ProviderId::Grok | ProviderId::Bedrock => Auth::Bearer,
            ProviderId::Anthropic => Auth::XApiKey,
            ProviderId::Azure => Auth::ApiKey,
            ProviderId::Vertex => Auth::GoogleApiKey,
            ProviderId::Custom => Auth::parse(read("NVIM_AUTOCOMPLETE_AUTH").as_deref()),
        };

        Self {
            provider,
            unknown_provider,
            model,
            api_key,
            api_base: read("NVIM_AUTOCOMPLETE_API_BASE"),
            azure_endpoint: read("AZURE_OPENAI_ENDPOINT"),
            azure_deployment: read("AZURE_OPENAI_DEPLOYMENT"),
            azure_api_version: read("AZURE_OPENAI_API_VERSION")
                .unwrap_or_else(|| "2024-10-21".to_string()),
            vertex_project: read("VERTEX_PROJECT"),
            vertex_location: read("VERTEX_LOCATION").unwrap_or_else(|| "us-central1".to_string()),
            aws_region: read("AWS_REGION")
                .or_else(|| read("AWS_DEFAULT_REGION"))
                .unwrap_or_else(|| "us-east-1".to_string()),
            auth,
        }
    }

    pub fn label(&self) -> &str {
        self.unknown_provider
            .as_deref()
            .unwrap_or_else(|| self.provider.as_str())
    }

    pub fn missing_key_message(&self) -> String {
        if let Some(name) = &self.unknown_provider {
            return format!("unknown provider `{name}`");
        }
        format!(
            "{} api key is not set ({})",
            self.provider.as_str(),
            self.provider.key_hint()
        )
    }

    pub fn prepare(&self, messages: &[Value], max_tokens: u32) -> Result<Prepared, PrepareError> {
        if let Some(name) = &self.unknown_provider {
            return Err(PrepareError::Config(format!(
                "unknown provider `{name}` (expected grok, anthropic, azure, vertex, bedrock, or custom)"
            )));
        }
        if self
            .api_key
            .as_deref()
            .filter(|value| !value.is_empty())
            .is_none()
        {
            return Err(PrepareError::Unauthorized(self.missing_key_message()));
        }
        if self.model.is_empty() {
            return Err(PrepareError::Config(match self.provider {
                ProviderId::Azure => {
                    "AZURE_OPENAI_DEPLOYMENT or NVIM_AUTOCOMPLETE_MODEL is required".into()
                }
                ProviderId::Custom => {
                    "NVIM_AUTOCOMPLETE_MODEL is required for a custom endpoint".into()
                }
                _ => "NVIM_AUTOCOMPLETE_MODEL is required".into(),
            }));
        }

        let max_tokens = max_tokens.clamp(32, 1024);
        let (url, wire, headers, body) = match self.provider {
            ProviderId::Grok => {
                let url = join_origin(
                    self.api_base.as_deref(),
                    "https://api.x.ai/v1",
                    "/chat/completions",
                )?;
                let mut body = openai_body(&self.model, messages, max_tokens);
                body["reasoning_effort"] =
                    json!(ReasoningEffort::for_grok_model(&self.model).as_str());
                (url, Wire::OpenAi, Vec::new(), body)
            }
            ProviderId::Anthropic => {
                let url = join_origin(
                    self.api_base.as_deref(),
                    "https://api.anthropic.com",
                    "/v1/messages",
                )?;
                let headers = vec![("anthropic-version", "2023-06-01".to_string())];
                (
                    url,
                    Wire::Anthropic,
                    headers,
                    anthropic_body(&self.model, messages, max_tokens)?,
                )
            }
            ProviderId::Azure => {
                let url = azure_url(self)?;
                (
                    url,
                    Wire::OpenAi,
                    Vec::new(),
                    openai_body(&self.model, messages, max_tokens),
                )
            }
            ProviderId::Vertex => {
                let url = vertex_url(self)?;
                (
                    url,
                    Wire::Gemini,
                    Vec::new(),
                    gemini_body(messages, max_tokens)?,
                )
            }
            ProviderId::Bedrock => {
                require_segment("AWS_REGION", &self.aws_region)?;
                let origin = format!(
                    "https://bedrock-runtime.{}.amazonaws.com/openai/v1",
                    self.aws_region
                );
                let url = join_origin(self.api_base.as_deref(), &origin, "/chat/completions")?;
                (
                    url,
                    Wire::OpenAi,
                    Vec::new(),
                    openai_body(&self.model, messages, max_tokens),
                )
            }
            ProviderId::Custom => {
                let base = self.api_base.as_deref().ok_or_else(|| {
                    PrepareError::Config(
                        "NVIM_AUTOCOMPLETE_API_BASE is required for a custom endpoint (OpenAI-compatible origin, for example https://api.openai.com/v1)".into(),
                    )
                })?;
                let url = join_origin(Some(base), base, "/chat/completions")?;
                (
                    url,
                    Wire::OpenAi,
                    Vec::new(),
                    openai_body(&self.model, messages, max_tokens),
                )
            }
        };

        Ok(Prepared {
            url,
            wire,
            auth: self.auth,
            headers,
            body,
        })
    }
}

pub struct Prepared {
    pub url: String,
    pub wire: Wire,
    pub auth: Auth,
    pub headers: Vec<(&'static str, String)>,
    pub body: Value,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PrepareError {
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Config(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum StreamSignal {
    Ignore,
    Delta,
    Done,
    Fail(String),
}

pub fn consume_sse_line(wire: Wire, line: &str, out: &mut String) -> StreamSignal {
    let line = line.trim();
    if line.is_empty() {
        return StreamSignal::Ignore;
    }
    match wire {
        Wire::OpenAi => consume_openai(line, out),
        Wire::Anthropic => consume_anthropic(line, out),
        Wire::Gemini => consume_gemini(line, out),
    }
}

fn openai_body(model: &str, messages: &[Value], max_tokens: u32) -> Value {
    json!({
        "model": model,
        "messages": messages,
        "max_tokens": max_tokens,
        "temperature": 0.2,
        "stream": true,
    })
}

fn anthropic_body(model: &str, messages: &[Value], max_tokens: u32) -> Result<Value, PrepareError> {
    let (system, user) = split_prompt(messages)?;
    let mut body = json!({
        "model": model,
        "max_tokens": max_tokens,
        "temperature": 0.2,
        "stream": true,
        "messages": [{"role": "user", "content": user}],
    });
    if !system.is_empty() {
        body["system"] = json!(system);
    }
    Ok(body)
}

fn gemini_body(messages: &[Value], max_tokens: u32) -> Result<Value, PrepareError> {
    let (system, user) = split_prompt(messages)?;
    let mut body = json!({
        "contents": [{"role": "user", "parts": [{"text": user}]}],
        "generationConfig": {"maxOutputTokens": max_tokens, "temperature": 0.2},
    });
    if !system.is_empty() {
        body["systemInstruction"] = json!({"parts": [{"text": system}]});
    }
    Ok(body)
}

fn split_prompt(messages: &[Value]) -> Result<(String, String), PrepareError> {
    let mut system = String::new();
    let mut user = String::new();
    for message in messages {
        let role = message["role"].as_str().unwrap_or("");
        let content = message["content"].as_str().unwrap_or("");
        let slot = if role == "system" {
            &mut system
        } else {
            &mut user
        };
        if !slot.is_empty() {
            slot.push('\n');
        }
        slot.push_str(content);
    }
    if user.is_empty() {
        return Err(PrepareError::Config("prompt has no user message".into()));
    }
    Ok((system, user))
}

fn azure_url(settings: &Settings) -> Result<String, PrepareError> {
    if let Some(base) = settings.api_base.as_deref()
        && base.contains("/chat/completions")
    {
        require_https("NVIM_AUTOCOMPLETE_API_BASE", base)?;
        return Ok(base.trim_end_matches('/').to_string());
    }
    let endpoint = settings
        .api_base
        .as_deref()
        .or(settings.azure_endpoint.as_deref())
        .ok_or_else(|| {
            PrepareError::Config(
                "AZURE_OPENAI_ENDPOINT is required (https://RESOURCE.openai.azure.com)".into(),
            )
        })?;
    require_https("AZURE_OPENAI_ENDPOINT", endpoint)?;
    let deployment = settings
        .azure_deployment
        .as_deref()
        .filter(|value| !value.is_empty())
        .unwrap_or(settings.model.as_str());
    require_segment("AZURE_OPENAI_DEPLOYMENT", deployment)?;
    require_segment("AZURE_OPENAI_API_VERSION", &settings.azure_api_version)?;
    let endpoint = endpoint.trim_end_matches('/');
    Ok(format!(
        "{endpoint}/openai/deployments/{deployment}/chat/completions?api-version={}",
        settings.azure_api_version
    ))
}

fn vertex_url(settings: &Settings) -> Result<String, PrepareError> {
    if let Some(base) = settings.api_base.as_deref() {
        if base.contains(":streamGenerateContent") {
            require_https("NVIM_AUTOCOMPLETE_API_BASE", base)?;
            return Ok(base.trim_end_matches('/').to_string());
        }
        return Err(PrepareError::Config(
            "NVIM_AUTOCOMPLETE_API_BASE for vertex must be the full streamGenerateContent URL"
                .into(),
        ));
    }
    require_segment("model", &settings.model)?;
    if let Some(project) = settings.vertex_project.as_deref() {
        require_segment("VERTEX_PROJECT", project)?;
        require_segment("VERTEX_LOCATION", &settings.vertex_location)?;
        Ok(format!(
            "https://{}-aiplatform.googleapis.com/v1/projects/{project}/locations/{}/publishers/google/models/{}:streamGenerateContent?alt=sse",
            settings.vertex_location, settings.vertex_location, settings.model
        ))
    } else {
        Ok(format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:streamGenerateContent?alt=sse",
            settings.model
        ))
    }
}

fn join_origin(
    override_base: Option<&str>,
    default_origin: &str,
    suffix: &str,
) -> Result<String, PrepareError> {
    let origin = override_base
        .unwrap_or(default_origin)
        .trim_end_matches('/');
    require_http_origin(origin)?;
    let parts: Vec<&str> = suffix.split('/').filter(|part| !part.is_empty()).collect();
    for keep in (0..=parts.len()).rev() {
        let matched = parts[..keep].join("/");
        let already = keep == 0 || origin.ends_with(&format!("/{matched}"));
        if !already {
            continue;
        }
        let rest = &parts[keep..];
        if rest.is_empty() {
            return Ok(origin.to_string());
        }
        return Ok(format!("{origin}/{}", rest.join("/")));
    }
    Ok(format!("{origin}{suffix}"))
}

fn require_http_origin(origin: &str) -> Result<(), PrepareError> {
    if origin.starts_with("https://") || origin.starts_with("http://") {
        Ok(())
    } else {
        Err(PrepareError::Config(format!(
            "api base must start with http:// or https:// ({origin})"
        )))
    }
}

fn require_https(name: &str, value: &str) -> Result<(), PrepareError> {
    if value.starts_with("https://") {
        Ok(())
    } else {
        Err(PrepareError::Config(format!(
            "{name} must start with https://"
        )))
    }
}

fn require_segment(name: &str, value: &str) -> Result<(), PrepareError> {
    let ok = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok {
        Ok(())
    } else {
        Err(PrepareError::Config(format!(
            "{name} has characters that cannot go in a URL"
        )))
    }
}

fn data_payload(line: &str) -> Option<&str> {
    line.strip_prefix("data:").map(str::trim_start)
}

fn consume_openai(line: &str, out: &mut String) -> StreamSignal {
    let Some(data) = data_payload(line) else {
        return StreamSignal::Ignore;
    };
    if data == "[DONE]" {
        return StreamSignal::Done;
    }
    let Ok(value) = serde_json::from_str::<Value>(data) else {
        return StreamSignal::Ignore;
    };
    if let Some(message) = value["error"]["message"].as_str() {
        return StreamSignal::Fail(message.to_string());
    }
    let mut added = false;
    if let Some(choices) = value["choices"].as_array() {
        for choice in choices {
            if let Some(text) = choice["delta"]["content"].as_str() {
                out.push_str(text);
                added = true;
            }
        }
    }
    if added {
        StreamSignal::Delta
    } else {
        StreamSignal::Ignore
    }
}

fn consume_anthropic(line: &str, out: &mut String) -> StreamSignal {
    if let Some(name) = line.strip_prefix("event:") {
        return if name.trim() == "message_stop" {
            StreamSignal::Done
        } else {
            StreamSignal::Ignore
        };
    }
    let Some(data) = data_payload(line) else {
        return StreamSignal::Ignore;
    };
    let Ok(value) = serde_json::from_str::<Value>(data) else {
        return StreamSignal::Ignore;
    };
    match value["type"].as_str() {
        Some("message_stop") => StreamSignal::Done,
        Some("error") => StreamSignal::Fail(
            value["error"]["message"]
                .as_str()
                .unwrap_or("anthropic stream error")
                .to_string(),
        ),
        Some("content_block_delta") => {
            if let Some(text) = value["delta"]["text"].as_str() {
                out.push_str(text);
                StreamSignal::Delta
            } else {
                StreamSignal::Ignore
            }
        }
        _ => StreamSignal::Ignore,
    }
}

fn consume_gemini(line: &str, out: &mut String) -> StreamSignal {
    let data = data_payload(line).unwrap_or(line);
    let Ok(value) = serde_json::from_str::<Value>(data) else {
        return StreamSignal::Ignore;
    };
    if let Some(message) = value["error"]["message"].as_str() {
        return StreamSignal::Fail(message.to_string());
    }
    let mut added = false;
    let Some(candidates) = value["candidates"].as_array() else {
        return StreamSignal::Ignore;
    };
    for candidate in candidates {
        let Some(parts) = candidate["content"]["parts"].as_array() else {
            continue;
        };
        for part in parts {
            if part["thought"].as_bool() == Some(true) {
                continue;
            }
            if let Some(text) = part["text"].as_str() {
                out.push_str(text);
                added = true;
            }
        }
    }
    if added {
        StreamSignal::Delta
    } else {
        StreamSignal::Ignore
    }
}
