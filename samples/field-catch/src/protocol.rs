use crate::{
    call::CallSignal,
    game::{Action, Match},
};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize)]
pub(super) struct Packet {
    pub(super) v: u8,
    #[serde(rename = "match")]
    pub(super) match_id: u64,
    pub(super) turn: u8,
    pub(super) attempt: u64,
    pub(super) body: PeerMessage,
}
#[derive(Serialize, Deserialize)]
pub(super) enum PeerMessage {
    State {
        game: Match,
        clock: u64,
        revision: u64,
    },
    Action(Action),
    Away,
    LeftField,
    Heartbeat,
    CallsSupported,
    ArView(bool),
    Microphone(bool),
    Call {
        id: u64,
        signal: CallSignal,
    },
}

// Native RTC callbacks use "kind"; commands back to the host use "op".
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum RtcEvent {
    Error {
        message: Option<String>,
    },
    BrokerError { message: String },
    Auth {
        token: String,
    },
    Enter {
        code: String,
    },
    Ice {
        #[serde(rename = "iceServers")]
        servers: Vec<IceServer>,
    },
    Opened,
    SparkAuth {
        token: String,
        uid: String,
    },
    Database {
        reply: crate::spark::Reply,
        status: u16,
        body: serde_json::Value,
    },
    #[serde(rename = "signal")]
    SignalAcknowledged,
    ArStreamStarted,
    Local {
        #[serde(flatten)]
        signal: Signal,
    },
    Poll {
        signals: Vec<SequencedSignal>,
        paired: bool,
    },
    Connected,
    Data {
        body: IncomingPacket,
    },
    DataJson {
        #[serde(deserialize_with = "decode_packet_json")]
        body: Option<IncomingPacket>,
    },
    CallPanel {
        id: u64,
        action: PanelAction,
    },
    Media {
        revision: u64,
        #[serde(default)]
        mic: bool,
        #[serde(default)]
        camera: bool,
        message: Option<String>,
    },
    #[serde(other)]
    Unknown,
}

impl RtcEvent {
    pub(super) fn decode(message: serde_json::Value) -> Self {
        serde_json::from_value(message).unwrap_or_else(|_| Self::Error {
            message: Some("Invalid response from the Field Catch connection.".into()),
        })
    }
}

// Older peers may use a completely different body. Read their version even
// when their payload cannot be decoded as the current Packet.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum IncomingPacket {
    Decoded(Packet),
    Header { v: Option<u64> },
}
fn decode_packet_json<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<IncomingPacket>, D::Error> {
    let json = String::deserialize(deserializer)?;
    Ok(serde_json::from_str(&json).ok())
}

#[cfg(any(target_os = "android", test))]
fn encode_packet_json<S: serde::Serializer>(packet: &Packet, serializer: S) -> Result<S::Ok, S::Error> {
    let json = serde_json::to_string(packet).map_err(serde::ser::Error::custom)?;
    serializer.serialize_str(&json)
}

pub(super) const PEER_VERSION: u8 = 7;

#[derive(Serialize, Deserialize)]
pub(super) struct IceServer {
    urls: IceUrls,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    credential: Option<String>,
}
impl IceServer {
    pub(super) fn stun() -> Self {
        Self {
            urls: IceUrls::Many(vec!["stun:stun.l.google.com:19302".into()]),
            username: None,
            credential: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum IceUrls {
    One(String),
    Many(Vec<String>),
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", content = "body", rename_all = "snake_case")]
pub(super) enum Signal {
    Offer(String),
    Answer(String),
    // The SDP and ICE strings belong to WebRTC and pass through Rust unchanged.
    Candidate(String),
    Leave(EmptyBody),
}
#[derive(Serialize, Deserialize)]
pub(super) enum EmptyBody {
    #[serde(rename = "")]
    Empty,
}

#[derive(Deserialize)]
pub(super) struct SequencedSignal {
    pub seq: u64,
    #[serde(flatten)]
    pub signal: Signal,
}

#[derive(Serialize)]
#[serde(tag = "name", content = "data", rename_all = "snake_case")]
pub(super) enum BrokerRequest {
    Enter {
        create: bool,
        code: String,
        #[serde(rename = "shortInvite")]
        short_invite: bool,
    },
    Ice {
        code: String,
    },
    Signal {
        code: String,
        #[serde(flatten)]
        signal: Signal,
    },
    Poll {
        code: String,
        after: u64,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum PanelAction {
    Accept,
    SwitchCamera,
    EndVideo,
    Mic,
    Camera,
    #[serde(other)]
    Unknown,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum PanelPhase {
    Idle,
    Outgoing,
    Incoming,
    Active,
}

#[derive(Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum RtcCommand {
    Auth,
    BindField,
    Http {
        #[serde(flatten)]
        request: BrokerRequest,
        token: String,
    },
    Open {
        servers: Vec<IceServer>,
        host: bool,
    },
    Offer,
    Database {
        reply: crate::spark::Reply,
        #[serde(flatten)]
        request: crate::spark::Request,
        token: String,
    },
    Signal {
        #[serde(flatten)]
        signal: Signal,
    },
    Send {
        #[cfg_attr(target_os = "android", serde(serialize_with = "encode_packet_json"))]
        body: Packet,
    },
    AudioPlayout {
        enabled: bool,
    },
    Media {
        revision: u64,
        mic: bool,
        camera: bool,
    },
    FlipCamera {
        revision: u64,
    },
    CallPanel {
        phase: PanelPhase,
        id: u64,
        mic: bool,
        camera: bool,
        pending: bool,
    },
    Close,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn broker_and_rtc_keep_the_native_wire_format() {
        let http = |request| {
            serde_json::to_value(RtcCommand::Http {
                request,
                token: "t".into(),
            })
            .unwrap()
        };
        assert_eq!(
            http(BrokerRequest::Enter {
                code: "ABC".into(),
                create: true,
                short_invite: true
            }),
            json!({"op":"http","token":"t","name":"enter","data":{"code":"ABC","create":true,"shortInvite":true}})
        );
        assert_eq!(
            http(BrokerRequest::Signal {
                code: "ABC".into(),
                signal: Signal::Leave(EmptyBody::Empty)
            }),
            json!({"op":"http","token":"t","name":"signal","data":{"code":"ABC","type":"leave","body":""}})
        );
        for (kind, body) in [
            ("offer", "offer SDP"),
            ("answer", "answer SDP"),
            ("candidate", r#"{"mid":"0","index":0,"sdp":"candidate"}"#),
        ] {
            let wire =
                json!({"kind":"poll","paired":true,"signals":[{"seq":4,"type":kind,"body":body}]});
            let RtcEvent::Poll {
                signals,
                paired: true,
            } = RtcEvent::decode(wire)
            else {
                panic!("expected poll")
            };
            let item = signals.into_iter().next().unwrap();
            assert_eq!(item.seq, 4);
            assert_eq!(
                json!(RtcCommand::Signal {
                    signal: item.signal
                }),
                json!({"op":"signal","type":kind,"body":body})
            );
        }
        for urls in [json!("stun:host"), json!(["stun:host"])] {
            let servers = json!([{"urls":urls,"username":"u","credential":"p"}]);
            let RtcEvent::Ice { servers: decoded } =
                RtcEvent::decode(json!({"kind":"ice","iceServers":servers}))
            else {
                panic!("expected ICE configuration")
            };
            assert_eq!(
                json!(RtcCommand::Open {
                    servers: decoded,
                    host: false
                }),
                json!({"op":"open","host":false,"servers":servers})
            );
        }
    }

    #[test]
    fn android_round_trip_preserves_unsigned_packet_fields() {
        #[derive(Serialize)]
        struct AndroidCommand {
            #[serde(serialize_with = "encode_packet_json")]
            body: Packet,
        }

        let command = json!(AndroidCommand {
            body: Packet {
                v: PEER_VERSION,
                match_id: u64::MAX,
                turn: 1,
                attempt: u64::MAX - 1,
                body: PeerMessage::Heartbeat,
            },
        });
        let RtcEvent::DataJson {
            body: Some(IncomingPacket::Decoded(packet)),
        } = RtcEvent::decode(json!({"kind":"data_json","body":command["body"]}))
        else {
            panic!("Android should deliver an intact typed packet");
        };
        assert_eq!(packet.match_id, u64::MAX);
        assert_eq!(packet.attempt, u64::MAX - 1);
        assert!(matches!(
            RtcEvent::decode(json!({"kind":"data_json","body":"invalid JSON"})),
            RtcEvent::DataJson { body: None }
        ));
    }

    #[test]
    fn distinguishes_future_callbacks_from_malformed_known_callbacks() {
        assert!(matches!(
            RtcEvent::decode(json!({"kind":"future_event"})),
            RtcEvent::Unknown
        ));
        assert!(matches!(
            RtcEvent::decode(json!({"kind":"signal","seq":10})),
            RtcEvent::SignalAcknowledged
        ));
        assert!(matches!(
            RtcEvent::decode(json!({"kind":"poll","paired":true,"signals":"invalid"})),
            RtcEvent::Error { .. }
        ));
        assert!(matches!(
            RtcEvent::decode(json!({"kind":"call_panel","id":5,"action":"switch-camera"})),
            RtcEvent::CallPanel {
                id: 5,
                action: PanelAction::SwitchCamera
            }
        ));
    }
}
