/// Normalize model output into text that can be inserted at the cursor.
///
/// Leading newlines and indentation are part of the insertion and are kept.
pub fn clamp_completion(raw: &str, prefix: &str, suffix: &str) -> String {
    let text = raw.replace("\r\n", "\n").replace("<CURSOR>", "");
    let text = if text.trim_start().starts_with("```") {
        strip_fences(&text)
    } else {
        text
    };
    if text.trim().is_empty() {
        return String::new();
    }

    let mut text = strip_overlap_with_prefix(&text, prefix);
    // Trailing spaces separate the insertion from text that follows on the line.
    let line_end = suffix.split('\n').next().unwrap_or("").trim().is_empty();
    let keep = if line_end {
        text.trim_end().len()
    } else {
        text.trim_end_matches('\n').len()
    };
    text.truncate(keep);

    // Runs after trimming: a newline left in front of a removed closer is needed.
    strip_overlap_with_suffix(&mut text, suffix);
    if text.trim().is_empty() {
        return String::new();
    }
    truncate_chars(text, 8_000)
}

/// Normalize SEARCH/REPLACE output for instruction edits.
pub fn clamp_edit(raw: &str) -> String {
    truncate_chars(strip_fences(raw).trim().to_string(), 48_000)
}

fn truncate_chars(mut text: String, max: usize) -> String {
    if let Some((end, _)) = text.char_indices().nth(max) {
        text.truncate(end);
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

/// Drop text the model repeated from before the cursor.
///
/// A short match is usually coincidence (`fo` + `o_bar`), so it must start on a
/// token boundary and be three characters long or be the whole current line.
fn strip_overlap_with_prefix(completion: &str, prefix: &str) -> String {
    let prefix: Vec<char> = prefix.chars().collect();
    let comp: Vec<char> = completion.chars().collect();
    let line_len = prefix.iter().rev().take_while(|c| **c != '\n').count();
    let max = comp.len().min(prefix.len()).min(500);

    for n in (1..=max).rev() {
        let start = prefix.len() - n;
        if prefix[start..] != comp[..n] {
            continue;
        }
        let mid_token = start > 0 && is_word(prefix[start - 1]) && is_word(comp[0]);
        if !mid_token && (n >= 3 || n == line_len) {
            return comp[n..].iter().collect();
        }
    }
    completion.to_string()
}

/// Drop closers and line tails that already exist after the cursor.
fn strip_overlap_with_suffix(text: &mut String, suffix: &str) {
    let mut lines = suffix.split('\n');
    let rest = lines.next().unwrap_or("").trim_end();

    let ends: Vec<usize> = rest.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
    for &end in ends.iter().rev() {
        let dup = &rest[..end];
        if !text.ends_with(dup) {
            continue;
        }
        if closes_unopened(text, dup) || (dup.len() >= 3 && dup == rest) {
            text.truncate(text.len() - dup.len());
            return;
        }
    }

    // Whole closing lines below the cursor, matched with their indentation.
    let below: Vec<&str> = lines
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .collect();
    let own: Vec<&str> = text.split('\n').collect();
    for k in (1..=below.len().min(own.len().saturating_sub(1))).rev() {
        let tail = &own[own.len() - k..];
        if tail == &below[..k] && tail.iter().all(|line| is_closer(line)) {
            let keep = own[..own.len() - k].join("\n");
            text.truncate(keep.trim_end().len());
            return;
        }
    }
}

/// True when `text` has more of one of `dup`'s closers than of its opener.
fn closes_unopened(text: &str, dup: &str) -> bool {
    let count = |c: char| text.matches(c).count();
    dup.chars().any(|c| match c {
        ')' => count(')') > count('('),
        ']' => count(']') > count('['),
        '}' => count('}') > count('{'),
        '"' | '\'' | '`' => count(c) % 2 == 1,
        _ => false,
    })
}

fn is_closer(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("</")
        || matches!(
            line.trim_end_matches([';', ',', ')']),
            "end" | "fi" | "done" | "esac"
        )
        || (!line.is_empty() && line.chars().all(|c| "})];,".contains(c)))
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
