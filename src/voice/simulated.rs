//! Fake voice source, useful to test without being in a call.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::{sync::mpsc, time::sleep};

use super::{Channel, Participant, SourceFuture, VoiceEvent, VoiceSource};
use crate::i18n::tr;

const NAMES: [&str; 5] = ["Ana", "Bruno", "Carla", "Diego", "Elena"];

pub struct SimulatedSource;

struct Member {
    participant: Participant,
    present: bool,
    speaking: bool,
}

impl VoiceSource for SimulatedSource {
    fn run(self: Box<Self>, events: mpsc::Sender<VoiceEvent>) -> SourceFuture {
        Box::pin(async move {
            let mut random = Random::from_clock();
            let mut members = create_members();
            let initial = vec![
                VoiceEvent::Connected {
                    user: tr!("Simulador", "Simulator", "Simulador"),
                },
                VoiceEvent::ChannelChanged {
                    channel: Some(Channel {
                        id: "simulated".into(),
                        name: tr!("Canal simulado", "Simulated channel", "Canal simulado"),
                    }),
                    participants: members
                        .iter()
                        .filter(|member| member.present)
                        .map(|member| member.participant.clone())
                        .collect(),
                },
            ];
            for event in initial {
                if events.send(event).await.is_err() {
                    return Ok(());
                }
            }

            loop {
                sleep(Duration::from_millis(300 + random.below(900))).await;
                let member = &mut members[random.below(NAMES.len() as u64) as usize];
                let toggles_presence = random.below(5) == 0;
                if member.present && random.below(4) == 0 {
                    let update = VoiceEvent::Updated(advance_flags(&mut member.participant));
                    if events.send(update).await.is_err() {
                        return Ok(());
                    }
                    continue;
                }
                if events
                    .send(advance_member(member, toggles_presence))
                    .await
                    .is_err()
                {
                    return Ok(());
                }
            }
        })
    }
}

/// Discord derives the default avatar from the high bits of the ID.
pub fn person_id(number: u32) -> String {
    (u64::from(number) << 22).to_string()
}

fn create_members() -> Vec<Member> {
    NAMES
        .iter()
        .enumerate()
        .map(|(index, name)| Member {
            participant: Participant {
                id: person_id(index as u32 + 1),
                display_name: (*name).into(),
                avatar: None,
                muted: false,
                deafened: false,
            },
            present: index < 3,
            speaking: false,
        })
        .collect()
}

/// Goes from available to muted, deafened and back.
fn advance_flags(participant: &mut Participant) -> Participant {
    (participant.muted, participant.deafened) = match (participant.muted, participant.deafened) {
        (false, _) => (true, false),
        (true, false) => (true, true),
        (true, true) => (false, false),
    };
    participant.clone()
}

/// Moves a member to its next state and returns the matching event.
fn advance_member(member: &mut Member, toggles_presence: bool) -> VoiceEvent {
    let user_id = member.participant.id.clone();
    if !member.present {
        member.present = true;
        return VoiceEvent::Joined(member.participant.clone());
    }
    if toggles_presence {
        member.present = false;
        member.speaking = false;
        return VoiceEvent::Left { user_id };
    }
    member.speaking = !member.speaking && !member.participant.muted;
    if member.speaking {
        VoiceEvent::SpeakingStarted { user_id }
    } else {
        VoiceEvent::SpeakingStopped { user_id }
    }
}

/// Small xorshift generator. Good enough for demo data.
struct Random(u64);

impl Random {
    fn from_clock() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |elapsed| elapsed.as_nanos() as u64);
        Self(nanos | 1)
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_cycles_through_consistent_states() {
        let mut member = create_members().remove(0);
        let user_id = member.participant.id.clone();
        assert_eq!(
            advance_member(&mut member, false),
            VoiceEvent::SpeakingStarted {
                user_id: user_id.clone()
            }
        );
        assert_eq!(
            advance_member(&mut member, true),
            VoiceEvent::Left { user_id }
        );
        assert!(matches!(
            advance_member(&mut member, true),
            VoiceEvent::Joined(_)
        ));
        assert!(!member.speaking);
    }
}
