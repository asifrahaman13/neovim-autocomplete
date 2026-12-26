use neovim_autocomplete_sidecar::complete::{clamp_completion, clamp_edit, closer_tail_len};

fn check(prefix: &str, suffix: &str, raw: &str, want: &str) {
    assert_eq!(
        clamp_completion(raw, prefix, suffix).text,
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

/// The line after accepting: `replace` bytes of the suffix are removed.
fn accepted(prefix: &str, suffix: &str, raw: &str) -> String {
    let done = clamp_completion(raw, prefix, suffix);
    format!("{prefix}{}{}", done.text, &suffix[done.replace..])
}

#[test]
fn closers_after_the_cursor_appear_once() {
    let cases = [
        ("foo(", ")", "a, b)", "foo(a, b)"),
        ("foo(", ")", "bar()", "foo(bar())"),
        ("foo(", ")", "a, b", "foo(a, b)"),
        ("foo(bar(", "))", "x)", "foo(bar(x))"),
        ("x = \"", "\"", "hello\"", "x = \"hello\""),
        ("fn f() {", "}", "\n    x();\n}", "fn f() {\n    x();\n}"),
        ("if (", ") {", "a) {", "if (a) {"),
    ];
    for (prefix, suffix, raw, want) in cases {
        assert_eq!(accepted(prefix, suffix, raw), want, "raw={raw:?}");
    }
}

#[test]
fn writes_past_auto_paired_closers() {
    let raw = "a: int, b: int) -> int:\n    return a + b";
    let want = format!("def add({raw}");
    assert_eq!(accepted("def add(", ")", raw), want);
    assert_eq!(accepted("def add(", "):", raw), want);
    assert_eq!(accepted("def add(", "):", "a, b"), "def add(a, b):");
    assert_eq!(closer_tail_len("):\n    pass"), 2);
    assert_eq!(closer_tail_len(") {"), 0);
}

#[test]
fn drops_closer_lines_below_the_cursor() {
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

#[test]
fn indented_body_gets_its_line_break() {
    check("def f(n):", "", "    return n", "\n    return n");
    check("x = a ?", "", " b", " b");
}

#[test]
fn fits_inside_brackets() {
    assert_eq!(accepted("map((x) => ", ")", "x * 2;"), "map((x) => x * 2)");
    assert_eq!(accepted("Option<", "> {", "i32>"), "Option<i32> {");
    assert_eq!(
        accepted("Vec<", ">", "Box<dyn Fn() -> u8>"),
        "Vec<Box<dyn Fn() -> u8>>"
    );
}

#[test]
fn does_not_repeat_the_block_opener() {
    check("def f(n):", "", ":\n    return n", "\n    return n");
}

#[test]
fn does_not_repeat_the_next_line() {
    check("x = 1", "\ny = 2\n", "\ny = 2", "");
    check("a = 0", "\ny = 2", "\nb = 1\ny = 2", "\nb = 1");
}

#[test]
fn does_not_leave_the_old_return_type_behind() {
    let raw = "a: int, b: int) -> int:\n    return a + b";
    let want = format!("def add({raw}");
    for suffix in [") -> int:", ") -> None:", "):", ")"] {
        assert_eq!(accepted("def add(", suffix, raw), want, "suffix={suffix:?}");
    }
    let body = "(a) -> int:\n    return a";
    assert_eq!(
        accepted("def add", " -> int:", body),
        format!("def add{body}")
    );
    assert_eq!(
        accepted("if (", ") {", "a) {\n    b();"),
        "if (a) {\n    b();"
    );
    assert_eq!(accepted("foo(", ") + 1", "x)"), "foo(x) + 1");
}
