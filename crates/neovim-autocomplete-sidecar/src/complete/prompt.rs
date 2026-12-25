use super::closer_tail_len;
use crate::models::CompleteParams;
use serde_json::{Value, json};

const SYSTEM: &str = "\
You are a code completion engine embedded in an editor (Copilot-style).
The code contains one <CURSOR> marker. Your reply replaces that marker byte for byte.
Return ONLY the inserted text: no markdown fences, prose, quotes or <CURSOR> marker.

Whitespace is inserted exactly as you send it:
- If the insertion belongs on a new line, start with a newline and the full indentation.
- The text before <CURSOR> on its line is already typed. Do not repeat it or its indentation.
- Indent every following line to match the file.

Do not repeat code that already appears before or after <CURSOR>, including closing
brackets, quotes and `end` keywords. Use only names the shown code supports.
Finish the current statement, expression or block. Prefer a useful, coherent chunk
over a one-token hint. If nothing useful should be inserted, return an empty string.
Code that is already complete, such as x = 1<CURSOR>, gets nothing or a new line.

Examples, as code => reply (\\n in a reply stands for a real line break):
def size(items: list)<CURSOR> => -> int:\\n    return len(items)
def size(items: list) -> int:<CURSOR> => \\n    return len(items)
const inc = (n) => <CURSOR> => n + 1;
list.filter((n) => <CURSOR>) => n > 0";

const MAX_PREFIX_CHARS: usize = 8_000;
const MAX_SUFFIX_CHARS: usize = 2_500;
const MAX_HEADER_CHARS: usize = 2_000;
const MAX_NOTES_CHARS: usize = 1_500;

pub fn build_messages(params: &CompleteParams) -> Vec<Value> {
    let prefix = tail_chars(&params.prefix, MAX_PREFIX_CHARS);
    let suffix = head_chars(&params.suffix, MAX_SUFFIX_CHARS);
    let suffix = &suffix[closer_tail_len(suffix)..];

    if !params.instruction.trim().is_empty() && !params.numbered.is_empty() {
        let start = if params.range_start == 0 {
            params.target_line.max(params.cursor_line)
        } else {
            params.range_start
        };
        let end = if params.range_end == 0 {
            start
        } else {
            params.range_end
        };
        let token = comment_token(&params.filetype);
        let user = format!(
            "Edit `{filepath}` ({filetype}). Line numbers are 1-based.\n\
             Cursor line: {cursor}. Visible range: lines {start}-{end}.\n\
             Return one search/replace block per change, and nothing else:\n\
             <<<<<<< SEARCH\n\
             exact text copied from the file\n\
             =======\n\
             replacement text\n\
             >>>>>>> REPLACE\n\
             Rules:\n\
             - SEARCH is the smallest exact span that must change: a word, a line, or several lines.\n\
             - Copy SEARCH character for character, including indentation.\n\
             - To comment a line, SEARCH is that line and REPLACE is `{token} ` plus the same line.\n\
             - Do not include unchanged text. No commentary.\n\n\
             Instruction:\n{instruction}\n\n\
             File excerpt, lines {start}-{end}. Copy SEARCH from this text only:\n{numbered}",
            filepath = if params.filepath.is_empty() {
                "<unnamed>"
            } else {
                params.filepath.as_str()
            },
            filetype = params.filetype,
            cursor = params.cursor_line,
            instruction = params.instruction.trim(),
            numbered = params.numbered,
            token = token,
        );
        return vec![
            json!({"role": "system", "content": "You are a source editor embedded in Neovim. Return only exact SEARCH/REPLACE blocks."}),
            json!({"role": "user", "content": user}),
        ];
    }

    let task = if params.instruction.trim().is_empty() {
        "Write the insertion only.".to_string()
    } else {
        format!(
            "Apply this instruction at <CURSOR> and return only the text to insert:\n{}",
            params.instruction.trim()
        )
    };

    let mut user = format!(
        "Complete at <CURSOR> for a `{filetype}` file `{filepath}`.\n{task}\n",
        filetype = params.filetype,
        filepath = if params.filepath.is_empty() {
            "<unnamed>"
        } else {
            params.filepath.as_str()
        },
    );
    if !params.indent.is_empty() {
        user.push_str(&format!("Indent unit: {}.\n", params.indent));
    }
    if !params.header.is_empty() {
        let header = head_chars(&params.header, MAX_HEADER_CHARS);
        user.push_str(&format!(
            "\nStart of the file, for reference only:\n<HEADER>\n{header}\n</HEADER>\n"
        ));
    }
    if !params.diagnostics.is_empty() {
        let notes = head_chars(&params.diagnostics, MAX_NOTES_CHARS);
        user.push_str(&format!(
            "\nDiagnostics near the cursor:\n<DIAGNOSTICS>\n{notes}\n</DIAGNOSTICS>\n"
        ));
    }
    user.push_str(&format!("\n<CODE>\n{prefix}<CURSOR>{suffix}\n</CODE>"));

    vec![
        json!({"role": "system", "content": SYSTEM}),
        json!({"role": "user", "content": user}),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CommentStyle {
    Lua,
    Hash,
    Html,
    C,
}

impl CommentStyle {
    fn from_filetype(filetype: &str) -> Self {
        match filetype {
            "lua" | "sql" => Self::Lua,
            "python" | "sh" | "bash" | "zsh" | "ruby" | "toml" | "yaml" | "yml" => Self::Hash,
            "html" | "xml" | "markdown" => Self::Html,
            _ => Self::C,
        }
    }

    fn token(self) -> &'static str {
        match self {
            Self::Lua => "--",
            Self::Hash => "#",
            Self::Html => "<!--",
            Self::C => "//",
        }
    }
}

fn comment_token(filetype: &str) -> &'static str {
    CommentStyle::from_filetype(filetype).token()
}

fn tail_chars(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let start = s.len().saturating_sub(max);
    let start = s
        .char_indices()
        .find(|(i, _)| *i >= start)
        .map(|(i, _)| i)
        .unwrap_or(0);
    &s[start..]
}

fn head_chars(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let end = s
        .char_indices()
        .take_while(|(i, _)| *i < max)
        .map(|(i, c)| i + c.len_utf8())
        .last()
        .unwrap_or(0);
    &s[..end]
}
