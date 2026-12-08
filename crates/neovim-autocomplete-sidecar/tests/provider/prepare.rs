use neovim_autocomplete_sidecar::provider::{Auth, Settings};

use super::support::{chat_messages, env};

fn prepared(pairs: &[(&str, &str)]) -> neovim_autocomplete_sidecar::provider::Prepared {
    Settings::resolve(env(pairs))
        .prepare(&chat_messages(), 1024)
        .expect("request should build")
}

#[test]
fn grok_default_request_uses_no_reasoning() {
    let settings = Settings::resolve(env(&[("XAI_API_KEY", "xai-key")]));
    let prepared = settings.prepare(&chat_messages(), 1024).unwrap();
    assert_eq!(prepared.url, "https://api.x.ai/v1/chat/completions");
    assert_eq!(prepared.auth, Auth::Bearer);
    assert_eq!(prepared.body["reasoning_effort"], "none");
    assert_eq!(prepared.body["model"], "grok-4.3");
}

#[test]
fn grok_4_7_uses_low_reasoning() {
    let prepared = prepared(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "grok"),
        ("NVIM_AUTOCOMPLETE_API_KEY", "k"),
        ("NVIM_AUTOCOMPLETE_MODEL", "grok-4.7"),
    ]);
    assert_eq!(prepared.body["reasoning_effort"], "low");
}

#[test]
fn anthropic_splits_system_and_clamps_tokens() {
    let settings = Settings::resolve(env(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "anthropic"),
        ("ANTHROPIC_API_KEY", "anthropic-key"),
    ]));
    let prepared = settings.prepare(&chat_messages(), 10).unwrap();
    assert_eq!(prepared.url, "https://api.anthropic.com/v1/messages");
    assert_eq!(prepared.auth, Auth::XApiKey);
    assert_eq!(prepared.headers[0].0, "anthropic-version");
    assert_eq!(prepared.body["system"], "sys");
    assert_eq!(prepared.body["messages"][0]["content"], "user");
    assert_eq!(prepared.body["max_tokens"], 32);
    assert!(prepared.body.get("reasoning_effort").is_none());
}

#[test]
fn azure_builds_a_deployment_url_and_api_key_header() {
    let prepared = prepared(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "azure"),
        ("AZURE_OPENAI_API_KEY", "azure-key"),
        ("AZURE_OPENAI_ENDPOINT", "https://contoso.openai.azure.com/"),
        ("AZURE_OPENAI_DEPLOYMENT", "gpt-4o"),
    ]);
    assert_eq!(
        prepared.url,
        "https://contoso.openai.azure.com/openai/deployments/gpt-4o/chat/completions?api-version=2024-10-21"
    );
    assert_eq!(prepared.auth, Auth::ApiKey);
    assert!(prepared.body.get("reasoning_effort").is_none());
}

#[test]
fn vertex_project_uses_the_regional_endpoint() {
    let prepared = prepared(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "vertex"),
        ("VERTEX_API_KEY", "vertex-key"),
        ("VERTEX_PROJECT", "my-proj"),
        ("VERTEX_LOCATION", "us-central1"),
        ("NVIM_AUTOCOMPLETE_MODEL", "gemini-2.5-flash"),
    ]);
    assert_eq!(
        prepared.url,
        "https://us-central1-aiplatform.googleapis.com/v1/projects/my-proj/locations/us-central1/publishers/google/models/gemini-2.5-flash:streamGenerateContent?alt=sse"
    );
    assert_eq!(prepared.auth, Auth::GoogleApiKey);
    assert_eq!(
        prepared.body["systemInstruction"]["parts"][0]["text"],
        "sys"
    );
    assert_eq!(prepared.body["generationConfig"]["maxOutputTokens"], 1024);
}

#[test]
fn vertex_without_a_project_uses_the_gemini_api() {
    let prepared = prepared(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "google"),
        ("GEMINI_API_KEY", "gem-key"),
    ]);
    assert!(
        prepared
            .url
            .starts_with("https://generativelanguage.googleapis.com/v1beta/models/")
    );
    assert!(
        prepared
            .url
            .contains("gemini-2.5-flash:streamGenerateContent")
    );
}

#[test]
fn bedrock_uses_the_openai_compatible_bearer_endpoint() {
    let prepared = prepared(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "bedrock"),
        ("AWS_BEARER_TOKEN_BEDROCK", "bedrock-key"),
        ("AWS_REGION", "eu-west-1"),
    ]);
    assert_eq!(
        prepared.url,
        "https://bedrock-runtime.eu-west-1.amazonaws.com/openai/v1/chat/completions"
    );
    assert_eq!(prepared.auth, Auth::Bearer);
    assert_eq!(prepared.body["model"], "amazon.nova-lite-v1:0");
}

#[test]
fn custom_requires_a_base_and_can_use_an_api_key_header() {
    let missing = Settings::resolve(env(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "custom"),
        ("NVIM_AUTOCOMPLETE_API_KEY", "k"),
        ("NVIM_AUTOCOMPLETE_MODEL", "local"),
    ]));
    assert!(missing.prepare(&chat_messages(), 1024).is_err());

    let prepared = prepared(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "custom"),
        ("NVIM_AUTOCOMPLETE_API_KEY", "k"),
        ("NVIM_AUTOCOMPLETE_MODEL", "local"),
        ("NVIM_AUTOCOMPLETE_API_BASE", "http://127.0.0.1:11434/v1"),
        ("NVIM_AUTOCOMPLETE_AUTH", "api-key"),
    ]);
    assert_eq!(prepared.url, "http://127.0.0.1:11434/v1/chat/completions");
    assert_eq!(prepared.auth, Auth::ApiKey);
}

#[test]
fn rejects_unsafe_url_segments() {
    let bad = Settings::resolve(env(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "azure"),
        ("AZURE_OPENAI_API_KEY", "k"),
        ("AZURE_OPENAI_ENDPOINT", "https://contoso.openai.azure.com"),
        ("AZURE_OPENAI_DEPLOYMENT", "gpt/4o"),
    ]));
    assert!(bad.prepare(&chat_messages(), 1024).is_err());
}
