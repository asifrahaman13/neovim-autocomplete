use neovim_autocomplete_sidecar::complete::{clamp_completion, clamp_output};

#[test]
fn strips_markdown_fence() {
    let raw = "```rust\n.println!(\"hi\");\n```";
    assert_eq!(clamp_completion(raw, "fn main() {"), ".println!(\"hi\");");
}

#[test]
fn strips_prefix_overlap() {
    let prefix = "fn main() {\n    print";
    let raw = "println!(\"x\");";
    assert_eq!(clamp_completion(raw, prefix), "ln!(\"x\");");
}

#[test]
fn empty_stays_empty() {
    assert_eq!(clamp_completion("   ", "abc"), "");
}

#[test]
fn instruction_rows_keep_their_line_numbers() {
    let raw = "1|// local foo = 1\n2|// local bar = 2";
    let kept = clamp_output(raw, "local foo = 1", false);
    assert!(kept.starts_with("1|//"));
}
