use neovim_autocomplete_sidecar::complete::build_messages;
use neovim_autocomplete_sidecar::models::CompleteParams;

fn params(prefix: &str, filetype: &str) -> CompleteParams {
    CompleteParams {
        prefix: prefix.to_string(),
        suffix: String::new(),
        filetype: filetype.to_string(),
        filepath: "a.rs".into(),
        max_tokens: 256,
        instruction: String::new(),
        cursor_line: 0,
        target_line: 0,
        range_start: 0,
        range_end: 0,
        numbered: String::new(),
    }
}

#[test]
fn truncates_long_prefix_from_tail() {
    let prefix = "a".repeat(12_000);
    let messages = build_messages(&params(&prefix, "rust"));
    let user = messages[1]["content"].as_str().unwrap();
    assert!(user.contains("<PREFIX>"));
    assert!(user.len() < prefix.len());
}

#[test]
fn includes_instruction_when_present() {
    let mut sample = params("fn main() {\n", "rust");
    sample.suffix = "\n}".into();
    sample.filepath = "main.rs".into();
    sample.max_tokens = 64;
    sample.instruction = "return the exit code".into();
    sample.cursor_line = 12;
    sample.target_line = 40;
    sample.range_start = 1;
    sample.range_end = 40;
    sample.numbered = "   1 | fn main() {}".into();
    let messages = build_messages(&sample);
    let user = messages[1]["content"].as_str().unwrap();
    assert!(user.contains("return the exit code"));
    assert!(user.contains("<<<<<<< SEARCH"));
    assert!(user.contains("// "));
}

#[test]
fn lua_instruction_uses_lua_comment_token() {
    let mut sample = params("local x = 1\n", "lua");
    sample.instruction = "comment it".into();
    sample.numbered = "1|local x = 1".into();
    sample.range_start = 1;
    sample.range_end = 1;
    let messages = build_messages(&sample);
    let user = messages[1]["content"].as_str().unwrap();
    assert!(user.contains("-- "));
}
