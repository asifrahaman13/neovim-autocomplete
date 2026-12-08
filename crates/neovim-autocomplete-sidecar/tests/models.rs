use neovim_autocomplete_sidecar::models::Request;

#[test]
fn deserializes_ping() {
    let req: Request = serde_json::from_str(r#"{"method":"ping","id":"1"}"#).unwrap();
    match req {
        Request::Ping { id } => assert_eq!(id, "1"),
        _ => panic!("expected ping"),
    }
}

#[test]
fn deserializes_complete_with_default_max_tokens() {
    let raw = r#"{
        "method":"complete",
        "id":"2",
        "params":{
            "prefix":"fn main",
            "suffix":"",
            "filetype":"rust",
            "filepath":"src/main.rs"
        }
    }"#;
    let req: Request = serde_json::from_str(raw).unwrap();
    match req {
        Request::Complete { id, params } => {
            assert_eq!(id, "2");
            assert_eq!(params.filetype, "rust");
            assert_eq!(params.max_tokens, 1024);
            assert!(params.instruction.is_empty());
        }
        _ => panic!("expected complete"),
    }
}
