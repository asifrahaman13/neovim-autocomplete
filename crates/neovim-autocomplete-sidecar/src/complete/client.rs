use super::{Completion, build_messages, clamp_completion, clamp_edit};
use crate::config::Config;
use crate::models::CompleteParams;
use crate::provider::{PrepareError, StreamSignal, consume_sse_line};

use bytes::Bytes;
use futures_util::StreamExt;
use thiserror::Error;
use tokio::sync::oneshot;
use tracing::debug;

fn finish(raw: &str, params: &CompleteParams) -> Completion {
    if params.instruction.trim().is_empty() {
        let mut done = clamp_completion(raw, &params.prefix, &params.suffix);
        // JSON rejects a comma before a closing bracket.
        if params.filetype == "json" && params.suffix.trim_start().starts_with(['}', ']']) {
            done.text.truncate(done.text.trim_end_matches(',').len());
        }
        done
    } else {
        Completion {
            text: clamp_edit(raw),
            replace: 0,
        }
    }
}

#[derive(Debug, Error)]
pub enum CompleteError {
    #[error("cancelled")]
    Cancelled,
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("api status {status}: {body}")]
    Api { status: u16, body: String },
    #[error("empty completion stream")]
    Empty,
}

#[derive(Clone)]
pub struct CompletionClient {
    http: reqwest::Client,
    config: Config,
}

impl CompletionClient {
    pub fn new(config: Config) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .timeout(config.timeout)
            .connect_timeout(config.connect_timeout)
            .pool_idle_timeout(std::time::Duration::from_secs(90))
            .pool_max_idle_per_host(4)
            .tcp_nodelay(true)
            .tcp_keepalive(std::time::Duration::from_secs(30))
            .build()?;
        Ok(Self { http, config })
    }

    pub fn provider_name(&self) -> &str {
        self.config.provider_name()
    }

    /// Stream a completion; invoke `on_partial` as text grows; abort on cancel.
    pub async fn complete(
        &self,
        params: CompleteParams,
        mut cancel_rx: oneshot::Receiver<()>,
        mut on_partial: impl FnMut(&Completion),
    ) -> Result<Completion, CompleteError> {
        let messages = build_messages(&params);
        let prepared = self.config.prepare(&params, &messages).map_err(|err| {
            let status = match err {
                PrepareError::Unauthorized(_) => 401,
                PrepareError::Config(_) => 400,
            };
            CompleteError::Api {
                status,
                body: err.to_string(),
            }
        })?;
        let Some(api_key) = self.config.settings.api_key.as_deref() else {
            return Err(CompleteError::Api {
                status: 401,
                body: self.config.settings.missing_key_message(),
            });
        };

        let mut request = self
            .http
            .post(&prepared.url)
            .header("accept", "text/event-stream");
        request = match prepared.auth.header_name() {
            None => request.bearer_auth(api_key),
            Some(name) => request.header(name, api_key),
        };
        for (name, value) in &prepared.headers {
            request = request.header(*name, value);
        }

        debug!(
            provider = self.provider_name(),
            model = %self.config.settings.model,
            "completion start"
        );

        let pending = request.json(&prepared.body).send();
        let response = tokio::select! {
            biased;
            _ = &mut cancel_rx => return Err(CompleteError::Cancelled),
            resp = pending => resp?,
        };

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = clip_body(response.text().await.unwrap_or_default());
            return Err(CompleteError::Api { status, body });
        }

        let mut stream = response.bytes_stream();
        let mut out = String::with_capacity(512);
        let mut buf = String::new();
        let mut last_partial_len = 0usize;
        const PARTIAL_EVERY: usize = 40;

        loop {
            let next = tokio::select! {
                biased;
                _ = &mut cancel_rx => return Err(CompleteError::Cancelled),
                chunk = stream.next() => chunk,
            };

            let Some(chunk) = next else {
                break;
            };
            let chunk: Bytes = chunk?;
            buf.push_str(&String::from_utf8_lossy(&chunk));

            while let Some(pos) = buf.find('\n') {
                let mut line = buf[..pos].to_string();
                buf.drain(..=pos);
                if line.ends_with('\r') {
                    line.pop();
                }
                match consume_sse_line(prepared.wire, &line, &mut out) {
                    StreamSignal::Ignore => {}
                    StreamSignal::Fail(message) => {
                        return Err(CompleteError::Api {
                            status: 502,
                            body: clip_body(message),
                        });
                    }
                    StreamSignal::Done => {
                        let done = finish(&out, &params);
                        debug!(len = done.text.len(), "completion ready");
                        return Ok(done);
                    }
                    StreamSignal::Delta => {
                        if out.len() >= 8
                            && (last_partial_len == 0
                                || out.len().saturating_sub(last_partial_len) >= PARTIAL_EVERY)
                        {
                            let preview = finish(&out, &params);
                            if !preview.text.is_empty() {
                                on_partial(&preview);
                                last_partial_len = out.len();
                            }
                        }
                    }
                }
            }
        }

        if out.is_empty() {
            return Err(CompleteError::Empty);
        }
        Ok(finish(&out, &params))
    }
}

fn clip_body(body: String) -> String {
    const MAX: usize = 800;
    if body.len() <= MAX {
        return body;
    }
    let mut end = MAX;
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &body[..end])
}
