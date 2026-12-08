//! Stdio protocol types shared by the sidecar and the Neovim client.

mod request;
mod response;

pub use request::{CompleteParams, Request};
pub use response::Response;
