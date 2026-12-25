mod clamp;
mod client;
mod prompt;

pub use clamp::{Completion, clamp_completion, clamp_edit, closer_tail_len};
pub use client::{CompleteError, CompletionClient};
pub use prompt::build_messages;
