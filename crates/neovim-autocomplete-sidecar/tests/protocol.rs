use serde_json::json;

#[test]
fn ping_request_shape_is_tagged() {
    let raw = r#"{"method":"ping","id":"1"}"#;
    let value: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(value["method"], "ping");
    assert_eq!(value["id"], "1");
}

#[test]
fn complete_response_names_the_provider() {
    let resp = json!({
        "id": "abc",
        "ok": true,
        "result": { "text": "hello", "provider": "grok", "done": true }
    });
    assert_eq!(resp["result"]["provider"], "grok");
    assert_eq!(resp["result"]["done"], true);
}
