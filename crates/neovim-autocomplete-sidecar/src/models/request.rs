use serde::Deserialize;

/// One inbound JSON line from Neovim.
#[derive(Debug, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum Request {
    Ping { id: String },
    Complete { id: String, params: CompleteParams },
    Cancel { id: String },
    Shutdown { id: String },
}

/// Fill-in-the-middle window around the cursor.
#[derive(Debug, Clone, Deserialize)]
pub struct CompleteParams {
    pub prefix: String,
    pub suffix: String,
    pub filetype: String,
    pub filepath: String,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    /// Optional user instruction from the prompt float. Empty for inline completion.
    #[serde(default)]
    pub instruction: String,
    /// 1-based cursor line. Zero when the client did not send one.
    #[serde(default)]
    pub cursor_line: u32,
    /// 1-based line the instruction applies to. Zero means the cursor line.
    #[serde(default)]
    pub target_line: u32,
    /// Inclusive 1-based start of the editable range.
    #[serde(default)]
    pub range_start: u32,
    /// Inclusive 1-based end of the editable range.
    #[serde(default)]
    pub range_end: u32,
    /// Numbered excerpt of the buffer, built by Neovim.
    #[serde(default)]
    pub numbered: String,
}

fn default_max_tokens() -> u32 {
    1024
}
