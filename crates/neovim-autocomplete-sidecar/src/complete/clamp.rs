/// Normalize model output into insertable ghost text.
pub fn clamp_completion(raw: &str, prefix: &str) -> String {
    clamp_output(raw, prefix, true)
}

/// `strip_overlap` is for inline completion only. Instruction rows start with
/// `12|...`, and that leading number is also how many source lines end, so
/// overlap stripping deletes the line marker and the edit cannot be applied.
pub fn clamp_output(raw: &str, prefix: &str, strip_overlap: bool) -> String {
    let mut text = raw.trim_start().to_string();
    text = strip_fences(&text);
    text = text.trim_start().to_string();
    if strip_overlap {
        text = strip_overlap_with_prefix(&text, prefix);
    }
    trim_trailing_blank_lines(&mut text);

    let max_chars = if strip_overlap { 8_000 } else { 48_000 };
    if text.chars().count() > max_chars {
        text = text.chars().take(max_chars).collect();
    }

    text
}

fn strip_fences(text: &str) -> String {
    let trimmed = text.trim();
    if !trimmed.starts_with("```") {
        return trimmed.to_string();
    }

    let mut lines = trimmed.lines();
    let _ = lines.next(); // opening ```lang
    let body: Vec<&str> = lines.collect();
    if body.is_empty() {
        return String::new();
    }

    let end = if body.last().is_some_and(|l| l.trim() == "```") {
        body.len() - 1
    } else {
        body.len()
    };
    body[..end].join("\n")
}

fn strip_overlap_with_prefix(completion: &str, prefix: &str) -> String {
    if completion.is_empty() || prefix.is_empty() {
        return completion.to_string();
    }

    let prefix_tail: Vec<char> = {
        let chars: Vec<char> = prefix.chars().collect();
        let n = chars.len().min(200);
        chars[chars.len() - n..].to_vec()
    };
    let comp: Vec<char> = completion.chars().collect();
    let max = comp.len().min(prefix_tail.len());

    for n in (1..=max).rev() {
        if prefix_tail.ends_with(&comp[..n]) {
            return comp[n..].iter().collect();
        }
    }
    completion.to_string()
}

fn trim_trailing_blank_lines(text: &mut String) {
    while text.ends_with('\n') {
        text.pop();
    }
    *text = text.trim_end().to_string();
}
