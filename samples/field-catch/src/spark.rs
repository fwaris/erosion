//! Firebase Realtime Database signaling. The native hosts only perform HTTPS.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
};

const ROOM_LIFETIME_MS: u64 = 3_600_000;
const MAX_SIGNALS: u16 = 128;
const MAX_CREATE_ATTEMPTS: u8 = 8;

#[derive(Default)]
pub(super) struct Spark {
    uid: String,
    create_attempt: u8,
    next_signal: u16,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Reply {
    Create,
    Join,
    Poll,
    Write,
}

#[derive(Serialize)]
#[serde(tag = "method", rename_all = "UPPERCASE")]
pub(super) enum Request {
    Get { path: String },
    Put { path: String, body: Write },
}

#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum Write {
    Room { host: String, expires: u64 },
    Guest(String),
    Signal(Signal),
}

#[derive(Deserialize)]
struct RoomRecord {
    guest: Option<String>,
    #[serde(default)]
    host_signals: BTreeMap<String, Signal>,
    #[serde(default)]
    guest_signals: BTreeMap<String, Signal>,
}

impl Model {
    pub(super) fn start_spark(&mut self, uid: String) {
        self.spark = Some(Spark {
            uid,
            ..Default::default()
        });
        if self.host {
            self.create_spark_room();
        } else {
            let uid = self.spark.as_ref().unwrap().uid.clone();
            self.spark_request(
                Reply::Join,
                Request::Put {
                    path: format!("fields/{}/guest", self.code),
                    body: Write::Guest(uid),
                },
            );
        }
    }

    fn spark_request(&mut self, reply: Reply, request: Request) {
        self.rtc(RtcCommand::Database {
            reply,
            request,
            token: self.token.clone(),
        });
    }

    fn create_spark_room(&mut self) {
        let spark = self.spark.as_mut().unwrap();
        if spark.create_attempt >= MAX_CREATE_ATTEMPTS {
            self.stop("Could not create a Field. Check the database configuration and try again.");
            return;
        }
        // Firebase gives every anonymous session a fresh, randomly allocated UID.
        // Hash it with the retry counter to pick a compact invite.
        let mut hash = DefaultHasher::new();
        (spark.uid.as_str(), spark.create_attempt).hash(&mut hash);
        self.code = invite::compact_code(hash.finish());
        spark.create_attempt += 1;
        let host = spark.uid.clone();
        self.spark_request(
            Reply::Create,
            Request::Put {
                path: format!("fields/{}", self.code),
                body: Write::Room {
                    host,
                    expires: self.wall_ms.saturating_add(ROOM_LIFETIME_MS),
                },
            },
        );
    }

    pub(super) fn spark_broker(&mut self, request: BrokerRequest) {
        match request {
            BrokerRequest::Enter { .. } => unreachable!("Spark enters after authentication"),
            BrokerRequest::Ice { .. } => self.process(RtcEvent::Ice {
                servers: vec![protocol::IceServer::stun()],
            }),
            BrokerRequest::Signal { code, signal } => {
                let spark = self.spark.as_mut().unwrap();
                if spark.next_signal >= MAX_SIGNALS {
                    // Leave is still allowed in its reserved final slot.
                    if !matches!(signal, Signal::Leave(_)) {
                        self.stop("Field signaling limit reached.");
                        return;
                    }
                }
                spark.next_signal += 1;
                let mailbox = if self.host {
                    "host_signals"
                } else {
                    "guest_signals"
                };
                let slot = format!("s{:03}", spark.next_signal);
                self.spark_request(
                    Reply::Write,
                    Request::Put {
                        path: format!("fields/{code}/{mailbox}/{slot}"),
                        body: Write::Signal(signal),
                    },
                );
            }
            BrokerRequest::Poll { code, .. } => self.spark_request(
                Reply::Poll,
                Request::Get {
                    path: format!("fields/{code}"),
                },
            ),
        }
    }

    pub(super) fn spark_reply(&mut self, reply: Reply, status: u16, body: Value) {
        if self.spark.is_none() {
            return;
        }
        if !matches!(status, 200..=299) {
            match (reply, status) {
                (Reply::Create, 401 | 403) => self.create_spark_room(),
                (Reply::Join, 401 | 403 | 404) => self.stop("Field unavailable, full, or expired."),
                _ => {
                    self.stop("Field database request failed. Check your connection and try again.")
                }
            }
            return;
        }
        match reply {
            Reply::Create | Reply::Join => self.process(RtcEvent::Enter {
                code: self.code.clone(),
            }),
            Reply::Write => {}
            Reply::Poll => {
                let Ok(record) = serde_json::from_value::<RoomRecord>(body) else {
                    self.stop("Field is unavailable or expired.");
                    return;
                };
                let signals = if self.host {
                    record.guest_signals
                } else {
                    record.host_signals
                };
                // Native writes can finish out of order. Read only the contiguous
                // prefix so a later candidate cannot move the cursor past an offer.
                let mut pending = Vec::new();
                for (slot, signal) in signals {
                    let Some(seq) = slot.strip_prefix('s').and_then(|n| n.parse::<u64>().ok())
                    else {
                        continue;
                    };
                    if seq <= self.cursor {
                        continue;
                    }
                    if seq != self.cursor + pending.len() as u64 + 1 {
                        break;
                    }
                    pending.push(protocol::SequencedSignal { seq, signal });
                }
                self.process(RtcEvent::Poll {
                    signals: pending,
                    paired: record.guest.is_some(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spark_create_join_and_poll_share_the_existing_rtc_flow() {
        let alice = |host| Model {
            host,
            wall_ms: 100_000,
            room: Room::Entering,
            ..Default::default()
        };
        let mut host = alice(true);
        host.process(RtcEvent::SparkAuth {
            token: "host-token".into(),
            uid: "host-uid".into(),
        });
        let occupied_code = host.code.clone();
        host.spark_reply(Reply::Create, 401, Value::Null);
        assert!(host.room == Room::Entering);
        let code = host.code.clone();
        assert_ne!(code, occupied_code);
        let phrase = invite::phrase(&code).unwrap();
        let parts: Vec<_> = phrase.split_whitespace().collect();
        assert_eq!(parts.len(), 3);
        assert!(parts[0].len() <= 4 && parts[1].len() <= 4);
        assert!(matches!(parts[2].as_bytes(), [b'0'..=b'9']));
        assert_eq!(
            invite::phrase(&code).and_then(|phrase| invite::broker_code(&phrase)),
            Some(code.clone())
        );
        assert!(
            matches!(host.effects.last(),Some(Effect::Rtc {command,..}) if *command == json!({
                "op":"database","reply":"create","method":"PUT","path":format!("fields/{code}"),
                "body":{"host":"host-uid","expires":3_700_000},"token":"host-token"
            }))
        );
        host.spark_reply(Reply::Create, 200, Value::Null);
        assert!(host.room == Room::WaitingForPartner);
        assert!(
            matches!(host.effects.last(),Some(Effect::Rtc {command,..}) if command["op"]=="open")
        );

        let mut guest = alice(false);
        guest.code = code.clone();
        guest.process(RtcEvent::SparkAuth {
            token: "guest-token".into(),
            uid: "guest-uid".into(),
        });
        assert!(
            matches!(guest.effects.last(),Some(Effect::Rtc {command,..}) if *command == json!({
                "op":"database","reply":"join","method":"PUT","path":format!("fields/{code}/guest"),
                "body":"guest-uid","token":"guest-token"
            }))
        );
        guest.spark_reply(Reply::Join, 200, json!("guest-uid"));
        host.spark_reply(Reply::Poll, 200, json!({"guest":"guest-uid"}));
        assert!(host.room == Room::Connecting);
        assert!(
            matches!(host.effects.last(),Some(Effect::Rtc {command,..}) if command["op"]=="offer")
        );

        host.process(RtcEvent::Local {
            signal: Signal::Offer("SDP".into()),
        });
        assert!(
            matches!(host.effects.last(),Some(Effect::Rtc {command,..}) if *command == json!({
                "op":"database","reply":"write","method":"PUT","path":format!("fields/{code}/host_signals/s001"),
                "body":{"type":"offer","body":"SDP"},"token":"host-token"
            }))
        );
        let candidate = json!({"type":"candidate","body":"ICE"});
        guest.spark_reply(
            Reply::Poll,
            200,
            json!({
                "guest":"guest-uid","host_signals":{"s002":candidate}
            }),
        );
        assert_eq!(guest.cursor, 0);
        guest.spark_reply(Reply::Poll, 200, json!({
            "guest":"guest-uid","host_signals":{"s001":{"type":"offer","body":"SDP"},"s002":candidate}
        }));
        assert_eq!(guest.cursor, 2);
        let signals: Vec<_> = guest
            .effects
            .iter()
            .filter_map(|e| match e {
                Effect::Rtc { command, .. } if command["op"] == "signal" => {
                    command["type"].as_str()
                }
                _ => None,
            })
            .collect();
        assert_eq!(signals, ["offer", "candidate"]);
    }
}
