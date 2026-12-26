/// What accepting a suggestion does at the cursor.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Completion {
    pub text: String,
    /// Bytes after the cursor that `text` retypes, so accepting removes them.
    pub replace: usize,
}

/// Length of the rest of the cursor line when it is only closers and
/// punctuation, as auto-pairs leaves it. The model is not shown that part, so it
/// can write past it: `def f(|)` becomes `a, b):` and a body.
pub fn closer_tail_len(suffix: &str) -> usize {
    let line = suffix.split('\n').next().unwrap_or("").trim_end();
    let only = line.chars().all(|c| ")]}\"'`:;,".contains(c));
    let closes = line.chars().any(|c| ")]}\"'`".contains(c));
    if only && closes { line.len() } else { 0 }
}

/// Normalize model output into text that can be inserted at the cursor.
///
/// Leading newlines and indentation are part of the insertion and are kept.
pub fn clamp_completion(raw: &str, prefix: &str, suffix: &str) -> Completion {
    let text = raw.replace("\r\n", "\n").replace("<CURSOR>", "");
    let text = if text.trim_start().starts_with("```") {
        strip_fences(&text)
    } else {
        text
    };
    if text.trim().is_empty() {
        return Completion::default();
    }

    let mut text = strip_overlap_with_prefix(&text, prefix);
    // The block opener is already typed: `def f():` then `:\n    body`.
    if prefix.ends_with(':') && text.starts_with(":\n") {
        text.remove(0);
    }
    if opens_block(prefix) && (text.starts_with("  ") || text.starts_with('\t')) {
        // An indented body without its line break.
        text.insert(0, '\n');
    }
    // Trailing spaces separate the insertion from text that follows on the line.
    let line_end = suffix.split('\n').next().unwrap_or("").trim().is_empty();
    let keep = if line_end {
        text.trim_end().len()
    } else {
        text.trim_end_matches('\n').len()
    };
    text.truncate(keep);

    // Runs after trimming: a newline left in front of a removed closer is needed.
    // A statement terminator cannot precede a closer: `map((x) => x;)`.
    if suffix.starts_with([')', ']', ',']) && !text.contains('\n') {
        text.truncate(text.trim_end_matches(';').len());
    }
    let replace = reconcile_with_suffix(&mut text, suffix);
    if text.trim().is_empty() {
        return Completion::default();
    }
    Completion {
        text: truncate_chars(text, 8_000),
        replace,
    }
}

/// Normalize SEARCH/REPLACE output for instruction edits.
pub fn clamp_edit(raw: &str) -> String {
    truncate_chars(strip_fences(raw).trim().to_string(), 48_000)
}

/// True when the cursor sits right after something that opens an indented block.
fn opens_block(prefix: &str) -> bool {
    let line = prefix.rsplit('\n').next().unwrap_or("");
    line.ends_with([':', '{'])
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

/// Make `text` agree with what already follows the cursor. Returns how many
/// bytes after the cursor the insertion replaces; repeated lines further
/// down are removed from `text` instead.
fn reconcile_with_suffix(text: &mut String, suffix: &str) -> usize {
    let mut lines = suffix.split('\n');
    let rest = lines.next().unwrap_or("").trim_end();

    if rest.len() >= 3 && text.ends_with(rest) {
        text.truncate(text.len() - rest.len());
        return 0;
    }
    let replace = retyped_len(text, rest);
    if rewrites_line(text, rest, replace) {
        return rest.len();
    }
    if replace > 0 {
        return replace;
    }

    // Lines that already follow the cursor line, matched with their indentation.
    let below: Vec<&str> = lines
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .collect();
    let own: Vec<&str> = text.split('\n').collect();
    for k in (1..=below.len().min(own.len().saturating_sub(1))).rev() {
        let tail = &own[own.len() - k..];
        // Exact repeats only; very short lines must be closers to count.
        if tail == &below[..k]
            && tail
                .iter()
                .all(|line| is_closer(line) || line.trim().len() >= 4)
        {
            let keep = own[..own.len() - k].join("\n");
            text.truncate(keep.trim_end().len());
            break;
        }
    }
    0
}

/// True when `text` already contains its own version of everything left on the
/// cursor line, such as a return type, so none of the old text may survive.
fn rewrites_line(text: &str, rest: &str, retyped: usize) -> bool {
    let first = text.split('\n').next().unwrap_or("").trim_end();
    let old = rest.trim();
    // Written past the line: the old text would otherwise land after the body.
    let restated = text.contains('\n') && old.len() >= 3 && first.contains(old);
    // Closes the bracket and opens the block itself: `a) -> str:` over `) -> int:`.
    let reopened = retyped > 0
        && [':', '{']
            .iter()
            .any(|&c| old.ends_with(c) && first.ends_with(c));
    restated || reopened
}

/// Leading bytes of `rest` whose closers `text` already supplies, because it
/// closes brackets or quotes that were opened before the cursor.
fn retyped_len(text: &str, rest: &str) -> usize {
    let mut spare = [')', ']', '}', '>', '"', '\'', '`'].map(|c| (c, unopened(text, c)));
    let mut len = 0;
    for (i, c) in rest.char_indices() {
        if let Some((_, count)) = spare.iter_mut().find(|(closer, _)| *closer == c) {
            if *count == 0 {
                break;
            }
            *count -= 1;
            len = i + 1;
        } else if !":;,".contains(c) {
            break;
        }
    }
    if len > 0 {
        len += rest[len..]
            .chars()
            .take_while(|c| ":;,".contains(*c) && text.contains(*c))
            .count();
    }
    len
}

/// How many of `closer` in `text` have no opener inside `text`.
fn unopened(text: &str, closer: char) -> usize {
    let opener = match closer {
        ')' => '(',
        ']' => '[',
        '}' => '{',
        // Arrows are not closing angle brackets.
        '>' => {
            return unopened(
                &text
                    .replace("->", "")
                    .replace("=>", "")
                    .replace('>', ")")
                    .replace('<', "("),
                ')',
            );
        }
        quote => return text.matches(quote).count() % 2,
    };
    let (mut depth, mut extra) = (0usize, 0);
    for c in text.chars() {
        if c == opener {
            depth += 1;
        } else if c == closer {
            match depth.checked_sub(1) {
                Some(rest) => depth = rest,
                None => extra += 1,
            }
        }
    }
    extra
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
