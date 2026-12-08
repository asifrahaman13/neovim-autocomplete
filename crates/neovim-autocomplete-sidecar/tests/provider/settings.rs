use neovim_autocomplete_sidecar::provider::{Auth, ProviderId, ReasoningEffort, Settings};

use super::support::env;

#[test]
fn grok_is_the_default_and_uses_its_own_key() {
    let settings = Settings::resolve(env(&[("XAI_API_KEY", "xai-key")]));
    assert_eq!(settings.provider, ProviderId::Grok);
    assert_eq!(settings.model, "grok-4.3");
    assert_eq!(settings.api_key.as_deref(), Some("xai-key"));
    assert_eq!(settings.auth, Auth::Bearer);
}

#[test]
fn universal_key_overrides_the_provider_key() {
    let settings = Settings::resolve(env(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "anthropic"),
        ("NVIM_AUTOCOMPLETE_API_KEY", "universal"),
        ("ANTHROPIC_API_KEY", "anthropic-key"),
        ("XAI_API_KEY", "xai-key"),
    ]));
    assert_eq!(settings.api_key.as_deref(), Some("universal"));
    assert_eq!(settings.auth, Auth::XApiKey);
}

#[test]
fn anthropic_does_not_read_the_grok_key() {
    let settings = Settings::resolve(env(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "anthropic"),
        ("XAI_API_KEY", "xai-key"),
        ("ANTHROPIC_API_KEY", "anthropic-key"),
    ]));
    assert_eq!(settings.api_key.as_deref(), Some("anthropic-key"));
    assert_eq!(settings.auth, Auth::XApiKey);
}

#[test]
fn auth_parse_is_an_enum() {
    assert_eq!(Auth::parse(Some("api-key")), Auth::ApiKey);
    assert_eq!(Auth::parse(Some("x-api-key")), Auth::XApiKey);
    assert_eq!(Auth::parse(Some("bearer")), Auth::Bearer);
    assert_eq!(Auth::parse(None), Auth::Bearer);
    assert_eq!(Auth::ApiKey.header_name(), Some("api-key"));
    assert_eq!(Auth::Bearer.header_name(), None);
}

#[test]
fn grok_reasoning_effort_follows_the_model() {
    assert_eq!(
        ReasoningEffort::for_grok_model("grok-4.3"),
        ReasoningEffort::None
    );
    assert_eq!(
        ReasoningEffort::for_grok_model("grok-4.7"),
        ReasoningEffort::Low
    );
    assert_eq!(ReasoningEffort::None.as_str(), "none");
    assert_eq!(ReasoningEffort::Low.as_str(), "low");
}

#[test]
fn legacy_grokplete_env_names_still_resolve() {
    let settings = Settings::resolve(env(&[
        ("GROKPLETE_PROVIDER", "anthropic"),
        ("GROKPLETE_API_KEY", "legacy"),
        ("ANTHROPIC_API_KEY", "provider-key"),
    ]));
    assert_eq!(settings.provider, ProviderId::Anthropic);
    assert_eq!(settings.api_key.as_deref(), Some("legacy"));

    let preferred = Settings::resolve(env(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "vertex"),
        ("GROKPLETE_PROVIDER", "anthropic"),
        ("NVIM_AUTOCOMPLETE_API_KEY", "new"),
        ("GROKPLETE_API_KEY", "old"),
    ]));
    assert_eq!(preferred.provider, ProviderId::Vertex);
    assert_eq!(preferred.auth, Auth::GoogleApiKey);
    assert_eq!(preferred.api_key.as_deref(), Some("new"));
}

#[test]
fn debug_does_not_print_the_key() {
    let settings = Settings::resolve(env(&[("NVIM_AUTOCOMPLETE_API_KEY", "super-secret-value")]));
    let rendered = format!("{settings:?}");
    assert!(!rendered.contains("super-secret-value"));
    assert!(rendered.contains("[redacted]"));
}

#[test]
fn unknown_provider_keeps_the_raw_name() {
    let settings = Settings::resolve(env(&[
        ("NVIM_AUTOCOMPLETE_PROVIDER", "nope"),
        ("NVIM_AUTOCOMPLETE_API_KEY", "k"),
    ]));
    assert_eq!(settings.label(), "nope");
    assert!(
        settings
            .prepare(&super::support::chat_messages(), 1024)
            .is_err()
    );
}
