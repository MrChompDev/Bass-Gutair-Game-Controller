use crate::audio::NoteEvent;
use crate::config::MascotSettings;
use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use std::thread::{self, JoinHandle};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, oneshot};

pub struct MascotBridge {
    messages: Option<broadcast::Sender<String>>,
    shutdown: Option<oneshot::Sender<()>>,
    worker: Option<JoinHandle<()>>,
    status: String,
}

impl MascotBridge {
    pub fn start(config: &MascotSettings) -> Result<Self> {
        if !config.enabled {
            return Ok(Self {
                messages: None,
                shutdown: None,
                worker: None,
                status: "disabled".to_owned(),
            });
        }
        let (messages, _) = broadcast::channel(128);
        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let config = config.clone();
        let publisher = messages.clone();
        let worker = thread::Builder::new()
            .name("mascot-websocket".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                match runtime {
                    Ok(runtime) => {
                        runtime.block_on(serve(config, publisher, shutdown_rx, ready_tx))
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(format!("creating async runtime: {error}")));
                    }
                }
            })
            .context("starting mascot bridge")?;
        let status = ready_rx
            .recv()
            .context("mascot bridge did not initialize")?
            .map_err(|error| anyhow::anyhow!(error))?;
        Ok(Self {
            messages: Some(messages),
            shutdown: Some(shutdown_tx),
            worker: Some(worker),
            status,
        })
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn publish_note(&self, event: &NoteEvent) {
        let Some(messages) = &self.messages else {
            return;
        };
        let (state, source) = if event.off {
            ("neutral", "note_off")
        } else if event.onset {
            ("excited", "note_on")
        } else {
            return;
        };
        let message = serde_json::json!({
            "type": "mascot",
            "state": state,
            "source": source,
            "note": event.note.to_string(),
        });
        let _ = messages.send(message.to_string());
    }

    pub fn stop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for MascotBridge {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn serve(
    config: MascotSettings,
    messages: broadcast::Sender<String>,
    mut shutdown: oneshot::Receiver<()>,
    ready: std::sync::mpsc::Sender<Result<String, String>>,
) {
    let address = format!("{}:{}", config.ws_host, config.ws_port);
    let listener = match TcpListener::bind(&address).await {
        Ok(listener) => listener,
        Err(error) => {
            let _ = ready.send(Err(format!(
                "binding mascot WebSocket at {address}: {error}"
            )));
            return;
        }
    };
    let _ = ready.send(Ok(format!("ws://{address}")));
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                match accepted {
                    Ok((socket, _)) => {
                        tokio::spawn(handle_client(socket, messages.subscribe()));
                    }
                    Err(error) => log::warn!("mascot accept failed: {error}"),
                }
            }
        }
    }
}

async fn handle_client(socket: TcpStream, mut messages: broadcast::Receiver<String>) {
    let Ok(stream) = tokio_tungstenite::accept_async(socket).await else {
        return;
    };
    let (mut writer, mut reader) = stream.split();
    loop {
        tokio::select! {
            incoming = reader.next() => {
                if !matches!(incoming, Some(Ok(_))) { break; }
            }
            outgoing = messages.recv() => {
                match outgoing {
                    Ok(text) => {
                        if writer.send(tokio_tungstenite::tungstenite::Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
}
