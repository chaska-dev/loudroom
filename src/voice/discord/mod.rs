//! Voice source backed by the local Discord desktop client.

mod auth;
mod ipc;
mod session;

use std::time::Duration;

use tokio::{net::windows::named_pipe::ClientOptions, sync::mpsc, time::sleep};

use self::{
    auth::Authenticator,
    ipc::{RpcClient, RpcError},
};
use super::{SourceError, SourceFuture, VoiceEvent, VoiceSource};
use crate::{credentials::AppCredentials, i18n::tr};

const PIPE_COUNT: u8 = 10;
const MIN_RETRY_DELAY: Duration = Duration::from_secs(2);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

const CLOSE_INVALID_CLIENT_ID: i64 = 4000;
const ERROR_INVALID_PERMISSIONS: i64 = 4006;

pub struct DiscordSource {
    app: AppCredentials,
}

impl DiscordSource {
    pub fn new(app: AppCredentials) -> Self {
        Self { app }
    }
}

impl VoiceSource for DiscordSource {
    fn run(self: Box<Self>, events: mpsc::Sender<VoiceEvent>) -> SourceFuture {
        Box::pin(async move {
            let authenticator = Authenticator::new(self.app)?;
            let mut delay = MIN_RETRY_DELAY;
            let mut last_reason = String::new();
            loop {
                let mut authenticated = false;
                let reason = match run_once(&authenticator, &events, &mut authenticated).await {
                    Ok(()) => return Ok(()),
                    Err(SourceError::Fatal(reason)) => return Err(SourceError::Fatal(reason)),
                    Err(SourceError::Retry(reason)) => reason,
                };
                if authenticated {
                    delay = MIN_RETRY_DELAY;
                }
                // Report a repeated failure only once.
                if authenticated || reason != last_reason {
                    let event = VoiceEvent::Disconnected {
                        reason: reason.clone(),
                    };
                    if events.send(event).await.is_err() {
                        return Ok(());
                    }
                }
                // Looking for the pipe is cheap, so there is no need to back off.
                let waiting_for_discord = reason == discord_closed();
                last_reason = reason;
                sleep(delay).await;
                if events.is_closed() {
                    return Ok(());
                }
                delay = if waiting_for_discord {
                    MIN_RETRY_DELAY
                } else {
                    (delay * 2).min(MAX_RETRY_DELAY)
                };
            }
        })
    }
}

async fn run_once(
    authenticator: &Authenticator,
    events: &mpsc::Sender<VoiceEvent>,
    authenticated: &mut bool,
) -> Result<(), SourceError> {
    let mut client = open_client(authenticator.client_id()).await?;
    let user = authenticator.authenticate(&mut client, events).await?;
    *authenticated = true;
    if events.send(VoiceEvent::Connected { user }).await.is_err() {
        return Ok(());
    }
    session::run(&mut client, events).await
}

fn discord_closed() -> String {
    tr!(
        "Discord no está abierto",
        "Discord is not open",
        "O Discord não está aberto"
    )
}

/// Uses the first pipe that completes the handshake.
async fn open_client(client_id: &str) -> Result<RpcClient, SourceError> {
    let mut last_error = SourceError::Retry(discord_closed());
    for index in 0..PIPE_COUNT {
        let path = format!(r"\\?\pipe\discord-ipc-{index}");
        let Ok(pipe) = ClientOptions::new().open(path) else {
            continue;
        };
        match RpcClient::connect(pipe, client_id).await {
            Ok(client) => return Ok(client),
            Err(error) => last_error = error.into(),
        }
    }
    Err(last_error)
}

impl From<RpcError> for SourceError {
    fn from(error: RpcError) -> Self {
        match &error {
            RpcError::Closed {
                code: Some(CLOSE_INVALID_CLIENT_ID),
                ..
            }
            | RpcError::Api {
                code: ERROR_INVALID_PERMISSIONS,
                ..
            } => Self::Fatal(error.to_string()),
            _ => Self::Retry(error.to_string()),
        }
    }
}
