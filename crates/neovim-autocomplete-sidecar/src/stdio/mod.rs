//! Newline-delimited JSON over the process stdin and stdout.

use crate::complete::{CompleteError, CompletionClient};
use crate::models::{Request, Response};
use serde_json::json;
use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{Mutex, mpsc, oneshot};
use tracing::{debug, info, warn};

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

type CancelMap = Mutex<HashMap<String, oneshot::Sender<()>>>;

pub async fn run(client: CompletionClient, interactive: bool) -> Result<(), ServerError> {
    let stdin = BufReader::new(tokio::io::stdin());
    let mut lines = stdin.lines();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    let cancels: Arc<CancelMap> = Arc::new(Mutex::new(HashMap::new()));
    let client = Arc::new(client);

    let writer = tokio::spawn(async move {
        let mut stdout = tokio::io::stdout();
        while let Some(line) = out_rx.recv().await {
            if stdout.write_all(line.as_bytes()).await.is_err() {
                break;
            }
            if stdout.write_all(b"\n").await.is_err() {
                break;
            }
            if stdout.flush().await.is_err() {
                break;
            }
        }
    });

    loop {
        if interactive {
            eprint!("> ");
            let _ = std::io::stderr().flush();
        }
        let Some(line) = lines.next_line().await? else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }

        let request: Request = match serde_json::from_str(&line) {
            Ok(req) => req,
            Err(err) => {
                warn!(error = %err, "invalid request");
                let _ = out_tx.send(
                    serde_json::to_string(&Response::err(
                        "unknown",
                        format!("invalid json: {err}"),
                    ))
                    .unwrap_or_default(),
                );
                continue;
            }
        };

        match request {
            Request::Ping { id } => {
                info!(%id, method = "ping", "request");
                let _ = out_tx.send(serde_json::to_string(&Response::ok(
                    id,
                    json!({"pong": true}),
                ))?);
            }
            Request::Shutdown { id } => {
                info!(%id, method = "shutdown", "request");
                cancel_all(&cancels).await;
                let _ = out_tx.send(serde_json::to_string(&Response::ok(
                    id,
                    json!({"bye": true}),
                ))?);
                break;
            }
            Request::Cancel { id } => {
                info!(%id, method = "cancel", "request");
                let mut map = cancels.lock().await;
                if let Some(tx) = map.remove(&id) {
                    let _ = tx.send(());
                }
            }
            Request::Complete { id, params } => {
                info!(%id, method = "complete", filetype = %params.filetype, "request");
                cancel_all(&cancels).await;

                let (cancel_tx, cancel_rx) = oneshot::channel();
                cancels.lock().await.insert(id.clone(), cancel_tx);

                let out = out_tx.clone();
                let cancels = Arc::clone(&cancels);
                let client = Arc::clone(&client);
                let cancel_id = id.clone();
                let provider = client.provider_name().to_string();

                tokio::spawn(async move {
                    let partial_id = cancel_id.clone();
                    let partial_out = out.clone();
                    let partial_provider = provider.clone();
                    let result = client
                        .complete(*params, cancel_rx, move |partial| {
                            let _ = partial_out.send(
                                serde_json::to_string(&Response::ok(
                                    partial_id.clone(),
                                    json!({
                                        "text": partial.text,
                                        "replace": partial.replace,
                                        "provider": partial_provider,
                                        "done": false,
                                    }),
                                ))
                                .unwrap_or_default(),
                            );
                        })
                        .await;

                    cancels.lock().await.remove(&cancel_id);

                    let payload = match result {
                        Ok(done) => Response::ok(
                            cancel_id,
                            json!({
                                "text": done.text,
                                "replace": done.replace,
                                "provider": provider,
                                "done": true,
                            }),
                        ),
                        Err(CompleteError::Cancelled) => Response::err(cancel_id, "cancelled"),
                        Err(err) => Response::err(cancel_id, err.to_string()),
                    };
                    let _ = out.send(serde_json::to_string(&payload).unwrap_or_default());
                });
            }
        }
    }

    drop(out_tx);
    let _ = writer.await;
    debug!("sidecar shutdown");
    Ok(())
}

async fn cancel_all(cancels: &CancelMap) {
    let mut map = cancels.lock().await;
    for (_, tx) in map.drain() {
        let _ = tx.send(());
    }
}
