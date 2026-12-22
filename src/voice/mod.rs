//! Source-agnostic voice events. Nothing outside this module knows about Discord RPC.

pub mod discord;
pub mod simulated;

use std::{future::Future, pin::Pin};

use tokio::sync::mpsc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participant {
    pub id: String,
    pub display_name: String,
    /// Discord avatar hash, if the user has a custom avatar.
    pub avatar: Option<String>,
    pub muted: bool,
    pub deafened: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceEvent {
    Connected {
        user: String,
    },
    /// The user has to accept a dialog inside Discord.
    AuthorizationRequired,
    /// The source is unavailable. Consumers must drop every participant.
    Disconnected {
        reason: String,
    },
    /// Full snapshot that replaces any previous participants.
    ChannelChanged {
        channel: Option<Channel>,
        participants: Vec<Participant>,
    },
    Joined(Participant),
    Updated(Participant),
    Left {
        user_id: String,
    },
    SpeakingStarted {
        user_id: String,
    },
    SpeakingStopped {
        user_id: String,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// Needs user action. Retrying would not help.
    #[error("{0}")]
    Fatal(String),
    /// Temporary problem. The source retries on its own.
    #[error("{0}")]
    Retry(String),
}

pub type SourceFuture = Pin<Box<dyn Future<Output = Result<(), SourceError>> + Send>>;

pub trait VoiceSource: Send {
    /// Runs until the receiver is dropped or a fatal error happens.
    fn run(self: Box<Self>, events: mpsc::Sender<VoiceEvent>) -> SourceFuture;
}
