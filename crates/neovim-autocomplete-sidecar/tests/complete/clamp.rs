use neovim_autocomplete_sidecar::complete::{clamp_completion, clamp_edit};

fn check(prefix: &str, suffix: &str, raw: &str, want: &str) {
    assert_eq!(
        clamp_completion(raw, prefix, suffix),
        want,
        "prefix={prefix:?} suffix={suffix:?} raw={raw:?}"
    );
}

#[test]
fn strips_markdown_fence() {
    check(
        "fn main() {",
        "",
        "```rust\n.println!(\"hi\");\n```",
        ".println!(\"hi\");",
    );
    check(
        "def f():\n",
        "",
        "```python\n    return 1\n```",
        "    return 1",
    );
}

#[test]
fn keeps_leading_newline_and_indent() {
    check("fn f() {", "", "\n    return 1;\n}", "\n    return 1;\n}");
    check("def f():\n", "", "    return 1", "    return 1");
}

#[test]
fn drops_indent_that_is_already_typed() {
    check("def f():\n    ", "", "    return 1", "return 1");
    check("if x:\n  ", "", "  y()", "y()");
    check("func f() {\n\t", "", "\treturn", "return");
}

#[test]
fn strips_prefix_overlap() {
    check(
        "fn main() {\n    print",
        "",
        "println!(\"x\");",
        "ln!(\"x\");",
    );
    check("for i in ", "", "in range(3):", "range(3):");
}

#[test]
fn keeps_coincidental_single_characters() {
    check("let a = fo", "", "o_bar;", "o_bar;");
    check("foo(", "", "(a, b))", "(a, b))");
}

#[test]
fn drops_closers_that_follow_the_cursor() {
    check("foo(", ")", "a, b)", "a, b");
    check("foo(", ")", "bar()", "bar()");
    check("x = \"", "\"", "hello\"", "hello");
    check("fn f() {", "}", "\n    x();\n}", "\n    x();\n");
    check("fn f() {\n    ", "\n}\n", "x();\n}", "x();");
    check(
        "local function f()\n  ",
        "\nend",
        "return 1\nend",
        "return 1",
    );
}

#[test]
fn keeps_nested_closers() {
    let raw = "if a {\n        b();\n    }";
    check("fn f() {\n    ", "\n}", raw, raw);
}

#[test]
fn keeps_space_before_following_text() {
    check("if ", "ready {", "not ", "not ");
}

#[test]
fn empty_stays_empty() {
    check("abc", "", "   ", "");
    check("abc", "", "\n\n", "");
}

#[test]
fn instruction_rows_keep_their_line_numbers() {
    let raw = "1|// local foo = 1\n2|// local bar = 2";
    assert!(clamp_edit(raw).starts_with("1|//"));
}
