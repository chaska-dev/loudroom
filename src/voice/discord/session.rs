//! Follows the selected voice channel on an authenticated connection.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::ipc::{RpcClient, RpcError, RpcEvent};
use crate::voice::{Channel, Participant, SourceError, VoiceEvent};

const CHANNEL_SELECT: &str = "VOICE_CHANNEL_SELECT";
const CHANNEL_EVENTS: [&str; 5] = [
    "VOICE_STATE_CREATE",
    "VOICE_STATE_UPDATE",
    "VOICE_STATE_DELETE",
    "SPEAKING_START",
    "SPEAKING_STOP",
];

#[derive(Deserialize)]
struct RawChannel {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    voice_states: Vec<RawVoiceState>,
}

#[derive(Deserialize)]
struct RawVoiceState {
    user: RawUser,
    nick: Option<String>,
    #[serde(default)]
    voice_state: RawFlags,
}

#[derive(Deserialize)]
struct RawUser {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawFlags {
    mute: bool,
    deaf: bool,
    self_mute: bool,
    self_deaf: bool,
}

#[derive(Deserialize)]
struct RawSpeaking {
    user_id: String,
}

impl From<RawVoiceState> for Participant {
    fn from(raw: RawVoiceState) -> Self {
        let flags = raw.voice_state;
        Self {
            id: raw.user.id,
            display_name: raw
                .nick
                .or(raw.user.global_name)
                .unwrap_or(raw.user.username),
            avatar: raw.user.avatar,
            muted: flags.mute || flags.self_mute,
            deafened: flags.deaf || flags.self_deaf,
        }
    }
}

struct Session<'a> {
    client: &'a mut RpcClient,
    subscribed_channel: Option<String>,
    participants: HashMap<String, Participant>,
}

/// Runs until the connection fails or the receiver is dropped.
pub async fn run(
    client: &mut RpcClient,
    events: &mpsc::Sender<VoiceEvent>,
) -> Result<(), SourceError> {
    client.subscribe(CHANNEL_SELECT, json!({})).await?;
    let mut session = Session {
        client,
        subscribed_channel: None,
        participants: HashMap::new(),
    };
    let snapshot = session.sync_channel().await?;
    if events.send(snapshot).await.is_err() {
        return Ok(());
    }

    loop {
        let event = session.client.next_event().await?;
        let output = if event.name == CHANNEL_SELECT {
            let selected = event.data["channel_id"].as_str();
            if selected == session.subscribed_channel.as_deref() {
                continue;
            }
            Some(session.sync_channel().await?)
        } else {
            session.apply(event)?
        };
        if let Some(output) = output
            && events.send(output).await.is_err()
        {
            return Ok(());
        }
    }
}

impl Session<'_> {
    /// Moves subscriptions to the selected channel and returns its snapshot.
    async fn sync_channel(&mut self) -> Result<VoiceEvent, RpcError> {
        loop {
            let data = self
                .client
                .request("GET_SELECTED_VOICE_CHANNEL", json!({}))
                .await?;
            let channel: Option<RawChannel> = serde_json::from_value(data)?;
            let selected = channel.as_ref().map(|channel| channel.id.clone());
            // Subscribing before the final snapshot avoids missing events in between.
            if selected != self.subscribed_channel {
                self.move_subscriptions(selected).await?;
                continue;
            }

            let (channel, states) = match channel {
                Some(raw) => (
                    Some(Channel {
                        id: raw.id,
                        name: raw.name,
                    }),
                    raw.voice_states,
                ),
                None => (None, Vec::new()),
            };
            let participants: Vec<Participant> = states.into_iter().map(Into::into).collect();
            self.participants = participants
                .iter()
                .map(|participant| (participant.id.clone(), participant.clone()))
                .collect();
            return Ok(VoiceEvent::ChannelChanged {
                channel,
                participants,
            });
        }
    }

    async fn move_subscriptions(&mut self, target: Option<String>) -> Result<(), RpcError> {
        if let Some(previous) = self.subscribed_channel.take() {
            for event in CHANNEL_EVENTS {
                match self
                    .client
                    .unsubscribe(event, json!({ "channel_id": previous }))
                    .await
                {
                    // The old channel may no longer exist.
                    Ok(()) | Err(RpcError::Api { .. }) => {}
                    Err(error) => return Err(error),
                }
            }
            // Voice events do not carry a channel ID, so drop the old channel's leftovers.
            self.client
                .retain_pending(|event| event.name == CHANNEL_SELECT);
        }
        if let Some(target) = target {
            for event in CHANNEL_EVENTS {
                self.client
                    .subscribe(event, json!({ "channel_id": target }))
                    .await?;
            }
            self.subscribed_channel = Some(target);
        }
        Ok(())
    }

    /// Updates the local state. Returns `None` if nothing relevant changed.
    fn apply(&mut self, event: RpcEvent) -> Result<Option<VoiceEvent>, RpcError> {
        Ok(match event.name.as_str() {
            "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => {
                let participant: Participant = parse::<RawVoiceState>(event.data)?.into();
                let previous = self
                    .participants
                    .insert(participant.id.clone(), participant.clone());
                match previous {
                    None => Some(VoiceEvent::Joined(participant)),
                    Some(previous) if previous != participant => {
                        Some(VoiceEvent::Updated(participant))
                    }
                    Some(_) => None,
                }
            }
            "VOICE_STATE_DELETE" => {
                let user_id = parse::<RawVoiceState>(event.data)?.user.id;
                self.participants
                    .remove(&user_id)
                    .map(|_| VoiceEvent::Left { user_id })
            }
            "SPEAKING_START" => self
                .known_speaker(event.data)?
                .map(|user_id| VoiceEvent::SpeakingStarted { user_id }),
            "SPEAKING_STOP" => self
                .known_speaker(event.data)?
                .map(|user_id| VoiceEvent::SpeakingStopped { user_id }),
            _ => None,
        })
    }

    fn known_speaker(&self, data: Value) -> Result<Option<String>, RpcError> {
        let user_id = parse::<RawSpeaking>(data)?.user_id;
        Ok(self.participants.contains_key(&user_id).then_some(user_id))
    }
}

fn parse<T: serde::de::DeserializeOwned>(data: Value) -> Result<T, RpcError> {
    Ok(serde_json::from_value(data)?)
}

#[cfg(test)]
mod tests {
    use tokio::io::DuplexStream;

    use super::{super::ipc::testing::*, *};

    const OP_FRAME: u32 = 1;

    fn voice_state(id: &str, name: &str) -> Value {
        json!({
            "nick": name,
            "mute": false,
            "volume": 100,
            "voice_state": { "mute": false, "deaf": false, "self_mute": false, "self_deaf": false, "suppress": false },
            "user": { "id": id, "username": name, "discriminator": "0", "avatar": null, "bot": false }
        })
    }

    fn channel(id: &str, members: &[(&str, &str)]) -> Value {
        let states: Vec<Value> = members
            .iter()
            .map(|(id, name)| voice_state(id, name))
            .collect();
        json!({ "id": id, "name": id, "type": 2, "voice_states": states })
    }

    /// Answers one command and checks that it is the expected one.
    async fn answer(
        stream: &mut DuplexStream,
        command: &str,
        channel_id: Option<&str>,
        data: Value,
    ) {
        let (_, request) = read_json(stream).await.unwrap();
        assert_eq!(request["cmd"], command);
        assert_eq!(request["args"]["channel_id"].as_str(), channel_id);
        let response = json!({ "cmd": command, "nonce": request["nonce"], "data": data });
        write_json(stream, OP_FRAME, &response).await;
    }

    async fn answer_channel_events(stream: &mut DuplexStream, command: &str, channel_id: &str) {
        for _ in CHANNEL_EVENTS {
            answer(stream, command, Some(channel_id), json!({})).await;
        }
    }

    async fn dispatch(stream: &mut DuplexStream, event: &str, data: Value) {
        let body = json!({ "cmd": "DISPATCH", "evt": event, "data": data, "nonce": null });
        write_json(stream, OP_FRAME, &body).await;
    }

    #[tokio::test]
    async fn follows_people_and_channel_changes() {
        let (local, mut remote) = tokio::io::duplex(64 * 1024);
        let server = tokio::spawn(async move {
            let get = "GET_SELECTED_VOICE_CHANNEL";
            accept_handshake(&mut remote).await;
            answer(&mut remote, "SUBSCRIBE", None, json!({})).await;
            answer(&mut remote, get, None, channel("A", &[("1", "Ana")])).await;
            answer_channel_events(&mut remote, "SUBSCRIBE", "A").await;
            answer(&mut remote, get, None, channel("A", &[("1", "Ana")])).await;

            dispatch(&mut remote, "VOICE_STATE_CREATE", voice_state("2", "Beto")).await;
            // A repeated state must not produce another event.
            dispatch(&mut remote, "VOICE_STATE_UPDATE", voice_state("2", "Beto")).await;
            dispatch(&mut remote, "SPEAKING_START", json!({ "user_id": "2" })).await;
            dispatch(&mut remote, "SPEAKING_STOP", json!({ "user_id": "2" })).await;
            dispatch(&mut remote, "VOICE_STATE_DELETE", voice_state("2", "Beto")).await;

            dispatch(&mut remote, CHANNEL_SELECT, json!({ "channel_id": "B" })).await;
            // Leftover from channel A: it must be discarded.
            dispatch(&mut remote, "VOICE_STATE_CREATE", voice_state("9", "Old")).await;
            answer(&mut remote, get, None, channel("B", &[("3", "Caro")])).await;
            answer_channel_events(&mut remote, "UNSUBSCRIBE", "A").await;
            answer_channel_events(&mut remote, "SUBSCRIBE", "B").await;
            answer(&mut remote, get, None, channel("B", &[("3", "Caro")])).await;

            dispatch(&mut remote, CHANNEL_SELECT, json!({ "channel_id": null })).await;
            answer(&mut remote, get, None, Value::Null).await;
            answer_channel_events(&mut remote, "UNSUBSCRIBE", "B").await;
            answer(&mut remote, get, None, Value::Null).await;
        });

        let (sender, mut receiver) = mpsc::channel(32);
        let mut client = RpcClient::connect(local, "id").await.unwrap();
        // The fake server hangs up at the end, which must be reported as retryable.
        let result = run(&mut client, &sender).await;
        assert!(matches!(result, Err(SourceError::Retry(_))));
        server.await.unwrap();
        drop(sender);

        let person =
            |id, name| Participant::from(parse::<RawVoiceState>(voice_state(id, name)).unwrap());
        let snapshot = |id: &str, participants| VoiceEvent::ChannelChanged {
            channel: Some(Channel {
                id: id.into(),
                name: id.into(),
            }),
            participants,
        };
        let mut received = Vec::new();
        while let Some(event) = receiver.recv().await {
            received.push(event);
        }
        assert_eq!(
            received,
            [
                snapshot("A", vec![person("1", "Ana")]),
                VoiceEvent::Joined(person("2", "Beto")),
                VoiceEvent::SpeakingStarted {
                    user_id: "2".into()
                },
                VoiceEvent::SpeakingStopped {
                    user_id: "2".into()
                },
                VoiceEvent::Left {
                    user_id: "2".into()
                },
                snapshot("B", vec![person("3", "Caro")]),
                VoiceEvent::ChannelChanged {
                    channel: None,
                    participants: vec![],
                },
            ]
        );
    }
}
