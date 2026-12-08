use neovim_autocomplete_sidecar::provider::{StreamSignal, Wire, consume_sse_line};

#[test]
fn parses_each_wire_format() {
    let mut out = String::new();
    assert_eq!(
        consume_sse_line(
            Wire::OpenAi,
            r#"data: {"choices":[{"delta":{"content":"fn "}}]}"#,
            &mut out
        ),
        StreamSignal::Delta
    );
    assert_eq!(
        consume_sse_line(Wire::OpenAi, "data: [DONE]", &mut out),
        StreamSignal::Done
    );
    assert_eq!(out, "fn ");

    out.clear();
    assert_eq!(
        consume_sse_line(
            Wire::Anthropic,
            r#"data: {"type":"content_block_delta","delta":{"type":"text_delta","text":"hi"}}"#,
            &mut out
        ),
        StreamSignal::Delta
    );
    assert_eq!(
        consume_sse_line(Wire::Anthropic, "event: message_stop", &mut out),
        StreamSignal::Done
    );
    assert_eq!(out, "hi");

    out.clear();
    let line = r#"data: {"candidates":[{"content":{"parts":[{"thought":true,"text":"think"},{"text":"code"}]}}]}"#;
    assert_eq!(
        consume_sse_line(Wire::Gemini, line, &mut out),
        StreamSignal::Delta
    );
    assert_eq!(out, "code");
}
