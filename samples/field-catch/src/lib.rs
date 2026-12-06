mod ar;
mod call;
use call::Call;
mod game;
mod invite;
pub use invite::invite_code;
mod joystick;
mod physics;
use erosion_ui::{
    capabilities::{Fix, Operation, Outcome},
    design::Role,
    runtime::Effect,
    Control, HostEvent,
};
#[cfg(test)]
use erosion_ui::Screen;
use game::{Action, Aim, Match, MatchEvent, Player, Turn};
use serde::{Deserialize, Serialize};
mod protocol;
use protocol::{
    BrokerRequest, EmptyBody, IncomingPacket, Packet, PanelAction, PanelPhase, PeerMessage,
    RtcCommand, RtcEvent, Signal, PEER_VERSION,
};
mod scene;
mod spark;
mod view;
use erosion_ui::{capabilities::Coordinate, app::{AppAdapter, ErosionApp}, design::Point};
const TERMS_VERSION: &str = "2026-11-27";

#[derive(Clone, Copy, PartialEq)]
enum Entry { Create, Join, Review }

#[derive(Clone, PartialEq)]
enum Msg {
    Create,
    ReviewTerms,
    AcceptTerms,
    CloseTerms,
    SetRange(u32),
    SetWind(u32),
    OpenJoin,
    OpenRules,
    DismissRules,
    DismissJoin,
    ToggleFieldMenu,
    JoinField,
    InviteEdited(String),
    Leave,
    CopyCode,
    VideoCall,
    ToggleMic,
    ToggleCamera,
    ViewAr,
    BackToMap,
    ToggleArShare,
    Recenter,
    MapHeading(f64),
    MapMoved(Coordinate, f64),
    Ready,
    CancelCatch,
    Rematch,
    Calibrate,
    West,
    East,
    Near,
    Far,
    Kick,
    AimAt(Option<Point>),
}
#[derive(Default, PartialEq)]
enum Room {
    #[default]
    Lobby,
    Entering,
    WaitingForPartner,
    Connecting,
    Playing,
    Interrupted,
}

use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

fn wall() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
#[derive(Default, PartialEq)]
enum ArMode {
    #[default]
    Map,
    Preparing {
        restore_video: bool,
    },
    Viewing {
        restore_video: bool,
    },
}
#[derive(Default)]
enum LocationSharing {
    #[default]
    Off,
    Unavailable,
    Acquiring {
        request: u64,
        accuracy_m: Option<f64>,
    },
    Tracking {
        request: u64,
        fix: Fix,
    },
}
impl LocationSharing {
    fn request(&self) -> Option<u64> {
        match self {
            Self::Acquiring { request, .. } | Self::Tracking { request, .. } => Some(*request),
            _ => None,
        }
    }
    fn fix(&self) -> Option<Fix> {
        match self {
            Self::Tracking { fix, .. } => Some(*fix),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Viewport {
    center: erosion_ui::capabilities::Coordinate,
    zoom: f64,
}
impl Viewport {
    fn valid(self) -> bool {
        self.center.latitude.abs() <= 90.
            && self.center.longitude.abs() <= 180.
            && self.zoom.is_finite()
            && (-2. ..=26.).contains(&self.zoom)
    }
}
#[derive(Default, PartialEq)]
enum Page {
    #[default]
    Field,
    Join(String),
    Rules,
    Terms(Entry),
}

#[derive(Default)]
struct Model {
    game: Match,
    field_rules: physics::Rules,
    terms_accepted: bool,
    rules_opened: bool,
    score_feedback: u64,
    role_flash_until: u64,
    field_menu: bool,
    room: Room,
    wall_ms: u64,
    snapshot_clock: u64,
    revision: u64,
    code: String,
    nav: erosion_ui::runtime::Routes<Page>,
    invite_phrase: String,
    host: bool,
    background: bool,
    last_peer: u64,
    heartbeat_at: u64,
    copy_request: Option<u64>,
    copy_feedback: String,
    polling: bool,
    session: u64,
    match_id: u64,
    cursor: u64,
    poll_at: u64,
    sync_at: u64,
    now: u64,
    effects: Vec<Effect>,
    token: String,
    spark: Option<spark::Spark>,
    status: String,
    location: LocationSharing,
    request: u64,
    last_send: u64,
    recenter: u64,
    map_heading: f64,
    viewport: Option<Viewport>,
    framed_field: bool,
    calibrating: bool,
    tilt_enabled: bool,
    state_received_at: u64,
    neutral: (f64, f64),
    bearing: f64,
    power: f64,
    call: Call,
    peer_calls: bool,
    call_serial: u64,
    last_invite: u64,
    copied_until: u64,
    mic: bool,
    peer_mic: bool,
    camera: bool,
    ar: ArMode,
    share_ar: bool,
    peer_ar: bool,
    media_pending: bool,
    media_revision: u64,
    requested_mic: bool,
}
impl Model {
    fn active(&self) -> bool {
        self.room != Room::Lobby
    }
    fn connected(&self) -> bool {
        matches!(self.room, Room::Playing | Room::Interrupted)
    }
    fn entered(&self) -> bool {
        !matches!(self.room, Room::Lobby | Room::Entering)
    }
    fn game_clock(&self) -> u64 {
        if self.host {
            self.now
        } else {
            self.snapshot_clock
                .saturating_add(self.now.saturating_sub(self.state_received_at))
        }
    }
    fn throwing(&self) -> bool {
        (self.game.thrower() == Player::Host) == self.host
    }

    fn rtc(&mut self, command: RtcCommand) {
        self.effects.push(Effect::Rtc {
            generation: self.session,
            command: serde_json::to_value(command).expect("RTC commands serialize to JSON"),
        });
    }
    fn set_peer_mic(&mut self, enabled: bool) {
        if self.peer_mic != enabled {
            self.peer_mic = enabled;
            self.rtc(RtcCommand::AudioPlayout { enabled });
        }
    }
    fn media(&mut self, mic: bool, camera: bool) {
        self.requested_mic = mic;
        self.media_revision += 1;
        self.rtc(RtcCommand::Media {
            mic,
            camera,
            revision: self.media_revision,
        });
    }
    fn http(&mut self, request: BrokerRequest) {
        if self.spark.is_some() {
            self.spark_broker(request);
            return;
        }
        self.rtc(RtcCommand::Http {
            request,
            token: self.token.clone(),
        });
    }
    fn data(&mut self, body: PeerMessage) {
        let p = Packet {
            v: PEER_VERSION,
            match_id: self.match_id,
            turn: self.game.number(),
            attempt: self.game.attempt(),
            body,
        };
        self.rtc(RtcCommand::Send { body: p })
    }
    fn sync(&mut self) {
        if self.host && self.connected() {
            self.revision += 1;
            let (game, clock) = self.game.snapshot(self.now);
            self.data(PeerMessage::State {
                game,
                clock,
                revision: self.revision,
            });
        }
    }
    fn start(&mut self, host: bool) {
        if self.active() {
            return;
        }
        if !host {
            let Page::Join(draft) = self.nav.current() else { return };
            let Some(code) = invite::broker_code(draft) else {
                self.status = "Enter the invite code from your partner’s Field.".into();
                return;
            };
            self.code = code;
        }
        self.peer_calls = false;
        self.peer_ar = false;
        self.peer_mic = false;
        self.last_invite = 0;
        self.invite_phrase.clear();
        self.revision = 0;
        self.copy_request = None;
        self.bearing = 0.;
        self.power = Aim::default().power;
        self.copy_feedback.clear();
        self.session += 1;
        self.framed_field = false;
        self.host = host;
        self.room = Room::Entering;
        self.background = false;
        self.heartbeat_at = 0;
        self.match_id = if host { self.wall_ms } else { 0 };
        self.game = Match::new(self.field_rules);
        self.cursor = 0;
        self.polling = false;
        self.status = "Connecting…".into();
        self.rtc(RtcCommand::Auth)
    }
    fn stop_ar_share(&mut self) {
        if std::mem::take(&mut self.share_ar) {
            self.data(PeerMessage::ArView(false));
        }
    }
    fn exit_ar(&mut self) {
        self.stop_ar_share();
        let previous = std::mem::take(&mut self.ar);
        if matches!(
            previous,
            ArMode::Preparing {
                restore_video: true
            } | ArMode::Viewing {
                restore_video: true
            }
        ) && self.connected()
            && self.room != Room::Interrupted
            && !self.background
        {
            self.media_pending = true;
            self.media(self.mic, true);
        }
    }
    fn stop_watch(&mut self) {
        self.peer_ar = false;
        self.exit_ar();
        if let Some(id) = self.location.request() {
            self.location = LocationSharing::Off;
            self.effects.push(Effect::CancelCapability { id })
        }
    }
    fn pause_play(&mut self) {
        if self.room == Room::Interrupted {
            return;
        }
        self.dismiss_call(true);
        self.room = Room::Interrupted;
        self.set_peer_mic(false);
        self.stop_watch();
        self.location = LocationSharing::Off;
        self.effects.push(Effect::Tilt { enabled: false });
        self.media(false, false);
        if self.host {
            self.game = game::step_match(self.game, MatchEvent::PlayInterrupted, self.now);
            self.sync();
        }
        self.status = "Waiting up to 30 seconds for your partner…".into();
    }
    fn stop(&mut self, msg: &str) {
        self.role_flash_until = 0;
        self.field_menu = false;
        self.dismiss_call(false);
        self.room = Room::Lobby;
        self.stop_watch();
        self.effects.push(Effect::Tilt { enabled: false });
        self.rtc(RtcCommand::Close);
        self.polling = false;
        self.mic = false;
        self.peer_mic = false;
        self.camera = false;
        self.media_pending = false;
        self.location = LocationSharing::Off;
        self.token.clear();
        self.spark = None;
        self.status = msg.into()
    }
    fn process(&mut self, event: RtcEvent) {
        // The broker introduces peers. Its last HTTP reply can arrive after
        // WebRTC has already taken ownership of the live session.
        if self.connected() && matches!(&event,
            RtcEvent::Opened | RtcEvent::Connected | RtcEvent::Local { .. } |
            RtcEvent::Poll { .. } | RtcEvent::Database { .. } | RtcEvent::BrokerError { .. }
        ) {
            return;
        }
        match event {
            RtcEvent::BrokerError { message } => self.stop(&message),
            RtcEvent::Error { message } => {
                self.stop(message.as_deref().unwrap_or("Connection failed."))
            }
            RtcEvent::SparkAuth { token, uid } => {
                self.token = token;
                self.start_spark(uid);
            }
            RtcEvent::Database {
                reply,
                status,
                body,
            } => self.spark_reply(reply, status, body),
            RtcEvent::Auth { token } => {
                self.token = token;
                self.http(BrokerRequest::Enter {
                    create: self.host,
                    code: self.code.clone(),
                    short_invite: true,
                });
            }
            RtcEvent::Enter { code } => {
                self.code = code;
                let Some(phrase) = invite::phrase(&self.code) else {
                    self.stop("The broker returned an invalid Field code.");
                    return;
                };
                if matches!(self.nav.current(), Page::Join(_)) {
                    self.nav.pop();
                    // Native modal teardown releases the sheet-owned signaling callback.
                    self.rtc(RtcCommand::BindField);
                }
                self.invite_phrase = phrase;
                self.room = Room::WaitingForPartner;
                self.status = "Waiting for your partner".into();
                self.http(BrokerRequest::Ice {
                    code: self.code.clone(),
                })
            }
            RtcEvent::Ice { servers } => self.rtc(RtcCommand::Open {
                servers,
                host: self.host,
            }),
            RtcEvent::SignalAcknowledged | RtcEvent::Unknown => {}
            RtcEvent::ArStreamStarted => {
                if self.share_ar && !self.throwing() && matches!(self.ar, ArMode::Viewing { .. }) {
                    self.data(PeerMessage::ArView(true));
                }
            }
            RtcEvent::Opened => {
                self.polling = true;
                self.poll_at = 0
            }
            RtcEvent::Local { signal } => self.http(BrokerRequest::Signal {
                code: self.code.clone(),
                signal,
            }),
            RtcEvent::Poll { signals, paired } => {
                for protocol::SequencedSignal { seq, signal } in signals {
                    if seq <= self.cursor {
                        continue;
                    }
                    self.cursor = seq;
                    if matches!(signal, Signal::Leave(_)) {
                        self.stop("Your partner left.");
                        return;
                    }
                    self.rtc(RtcCommand::Signal { signal });
                }
                if self.room == Room::WaitingForPartner && paired {
                    self.room = Room::Connecting;
                    if self.host {
                        self.rtc(RtcCommand::Offer)
                    }
                }
                self.polling = true;
                self.poll_at = self.now + 1500;
            }
            RtcEvent::Connected => {
                self.polling = false;
                self.room = Room::Playing;
                self.last_peer = self.wall_ms;
                self.data(PeerMessage::CallsSupported);
                self.status = "Connected".into();
                self.sync()
            }
            RtcEvent::Data { body } | RtcEvent::DataJson { body: Some(body) } => match body {
                IncomingPacket::Decoded(packet) if packet.v == PEER_VERSION => self.receive(packet),
                IncomingPacket::Header { v: Some(version) }
                    if version == u64::from(PEER_VERSION) => {}
                _ => self.stop("Update Field Catch on both phones to play together."),
            },
            RtcEvent::DataJson { body: None } => {}
            RtcEvent::CallPanel { id, action } => self.panel_event(id, action),
            RtcEvent::Media {
                revision,
                mic,
                camera,
                message,
            } => {
                if revision != self.media_revision {
                    return;
                }
                self.media_pending = false;
                if self.mic != mic {
                    self.mic = mic;
                    self.data(PeerMessage::Microphone(mic));
                }
                self.camera = camera;
                if let ArMode::Preparing { restore_video } = self.ar {
                    if !self.camera {
                        self.ar = ArMode::Viewing { restore_video };
                    }
                }
                if let Some(message) = message {
                    self.status = message
                }
            }
        }
    }
    fn receive(&mut self, p: Packet) {
        if self.background || !self.connected() {
            return;
        }
        self.last_peer = self.wall_ms;
        let current = p.match_id == self.match_id
            && p.turn == self.game.number()
            && p.attempt == self.game.attempt();
        match p.body {
            PeerMessage::CallsSupported => {
                if !self.peer_calls {
                    self.peer_calls = true;
                    self.data(PeerMessage::CallsSupported);
                }
            }
            PeerMessage::Call { id, signal } => self.call_signal(id, signal),
            PeerMessage::LeftField => self.stop("Your partner left."),
            PeerMessage::Heartbeat => {
                if self.room == Room::Interrupted {
                    self.room = Room::Playing;
                    self.status = "Partner reconnected. Ready up to resume.".into();
                    self.data(PeerMessage::Microphone(self.mic));
                    self.sync();
                }
            }
            PeerMessage::Microphone(enabled) if self.room == Room::Playing => {
                self.set_peer_mic(enabled)
            }
            PeerMessage::ArView(active)
                if current
                    && self.throwing()
                    && self.room == Room::Playing
                    && self.game.field().is_some() =>
            {
                self.peer_ar = active
            }
            PeerMessage::Away if current => self.pause_play(),
            PeerMessage::State {
                game,
                clock,
                revision,
            } if !self.host
                && p.match_id >= self.match_id
                && revision > self.revision
                && game.number() == p.turn
                && game.attempt() == p.attempt =>
            {
                if !current {
                    self.end_attempt();
                }
                self.game = game;
                self.match_id = p.match_id;
                self.snapshot_clock = clock;
                self.revision = revision;
                self.state_received_at = self.now;
            }
            PeerMessage::Action(action) if self.host && current && self.room == Room::Playing => {
                self.apply_player(Player::Guest, action)
            }
            _ => {}
        }
    }
    fn action(&mut self, action: Action) {
        if !self.connected() {
            return;
        }
        if self.host {
            self.apply_player(Player::Host, action)
        } else {
            self.data(PeerMessage::Action(action))
        }
    }
    fn apply_player(&mut self, player: Player, action: Action) {
        if matches!(self.game, Match::Complete { .. }) && matches!(action, Action::Rematch) {
            self.match_id += 1;
            self.game = Match::new(self.field_rules);
        } else {
            self.advance(MatchEvent::Player(player, action));
        }
        self.sync()
    }
    fn end_attempt(&mut self) {
        self.stop_watch();
        self.calibrating = false;
        self.tilt_enabled = false;
        self.bearing = 0.;
        self.power = Aim::default().power;
        self.effects.push(Effect::Tilt { enabled: false });
    }
    fn advance(&mut self, event: MatchEvent) {
        let old = self.game;
        self.game = game::step_match(old, event, self.now);
        if old.number() != self.game.number() || old.attempt() != self.game.attempt() {
            self.end_attempt();
        }
    }
    fn dismiss_join(&mut self) {
        if self.active() {
            self.stop("");
        }
        self.nav.pop();
        self.status.clear();
    }
    fn manual_aim(&mut self) {
        if self.tilt_enabled {
            self.effects.push(Effect::Tilt { enabled: false });
        }
        self.tilt_enabled = false;
        self.calibrating = false;
    }

    fn enter(&mut self, entry: Entry) {
        match entry {
            Entry::Create => self.start(true),
            Entry::Join => {
                self.nav.present(Page::Join(String::new()));
                self.status.clear();
            }
            Entry::Review => {}
        }
    }

    fn message(&mut self, msg: Msg) {
        if matches!(
            msg,
            Msg::West | Msg::East | Msg::Near | Msg::Far | Msg::Calibrate | Msg::Kick
        ) {
            if !self.connected()
                || !self.throwing()
                || !matches!(self.game.turn(), Some(Turn::Aiming { .. }))
            {
                return;
            }
            if msg != Msg::Calibrate {
                self.manual_aim();
            }
        }
        if self.room == Room::Interrupted
            && self.active()
            && !matches!(msg, Msg::Leave | Msg::MapMoved(..))
        {
            return;
        }
        match msg {
            Msg::VideoCall if self.room == Room::Playing => self.invite_call(),
            Msg::SetRange(id) if self.host && self.room == Room::WaitingForPartner => {
                self.field_rules.range = match id {
                    30 => physics::KickRange::Short, 60 => physics::KickRange::Medium,
                    100 => physics::KickRange::Long, _ => return,
                };
                self.game = Match::new(self.field_rules);
            }
            Msg::SetWind(id) if self.host && self.room == Room::WaitingForPartner => {
                self.field_rules.wind = match id {
                    0 => physics::Wind::None, 1 => physics::Wind::Light,
                    2 => physics::Wind::Moderate, 3 => physics::Wind::Strong, _ => return,
                };
                self.game = Match::new(self.field_rules);
            }
            Msg::Create | Msg::OpenJoin | Msg::ReviewTerms
                if !self.active() && self.nav.current() == &Page::Field => {
                let entry = match msg {
                    Msg::Create => Entry::Create,
                    Msg::OpenJoin => Entry::Join,
                    _ => Entry::Review,
                };
                if entry == Entry::Review || !self.terms_accepted {
                    self.nav.present(Page::Terms(entry));
                } else {
                    self.enter(entry);
                }
            }
            Msg::AcceptTerms => {
                if let Page::Terms(entry @ (Entry::Join | Entry::Create)) = self.nav.current() {
                    let entry = *entry;
                    self.terms_accepted = true;
                    self.nav.pop();
                    self.enter(entry);
                }
            }
            Msg::CloseTerms if matches!(self.nav.current(), Page::Terms(_)) => self.nav.pop(),
            Msg::OpenRules if !self.active() && self.nav.current() == &Page::Field => {
                self.rules_opened = true;
                self.nav.present(Page::Rules);
            }
            Msg::DismissRules if self.nav.current() == &Page::Rules => { self.nav.pop(); }
            Msg::DismissJoin if matches!(self.nav.current(), Page::Join(_)) => self.dismiss_join(),
            Msg::JoinField if matches!(self.nav.current(), Page::Join(_)) && self.can_join() => self.start(false),
            Msg::Leave => {
                if self.active() {
                    if self.connected() {
                        self.data(PeerMessage::LeftField);
                    } else if self.entered() {
                        self.http(BrokerRequest::Signal {
                            code: self.code.clone(),
                            signal: Signal::Leave(EmptyBody::Empty),
                        });
                    }
                    self.stop("Field closed.")
                }
            }
            Msg::CopyCode if self.active() && self.entered() => {
                self.request += 1;
                self.copy_request = Some(self.request);
                self.effects.push(Effect::Capability {
                    id: self.request,
                    request: Operation::ClipboardWrite {
                        text: self.invite_phrase.clone(),
                    },
                });
            }
            Msg::ViewAr
                if self.call == Call::Idle
                    && self.connected()
                    && self.location.request().is_some()
                    && !self.throwing()
                    && self.ar == ArMode::Map
                    && self.game.field().is_some() =>
            {
                if self.media_pending {
                    self.status =
                        "Waiting for the camera or microphone change. Try View in AR again.".into();
                } else if self.location.fix().is_some() {
                    // The camera can start tracking while we wait for a fresh alignment fix.
                    self.media_pending = true;
                    self.ar = ArMode::Preparing {
                        restore_video: self.camera,
                    };
                    self.media(self.mic, false);
                } else {
                    self.status =
                        "Waiting for a fresh precise location. Try View in AR again.".into();
                }
            }
            Msg::BackToMap => self.exit_ar(),
            Msg::ToggleArShare => {
                if !self.throwing()
                    && self.room == Room::Playing
                    && self.call == Call::Idle
                    && matches!(self.ar, ArMode::Viewing { .. })
                {
                    if self.share_ar {
                        self.stop_ar_share();
                    } else {
                        self.share_ar = true;
                    }
                }
            }
            Msg::ToggleCamera
                if !matches!(self.call, Call::Active(_)) || self.ar != ArMode::Map => {}
            Msg::ToggleCamera | Msg::ToggleMic
                if self.connected()
                    && !self.media_pending
                    && !matches!(self.ar, ArMode::Preparing { .. }) =>
            {
                self.media_pending = true;
                self.media(
                    if msg == Msg::ToggleMic {
                        !self.mic
                    } else {
                        self.mic
                    },
                    if msg == Msg::ToggleCamera {
                        !self.camera
                    } else {
                        self.camera
                    },
                )
            }
            Msg::Ready
                if self.connected()
                    && !self.throwing()
                    && matches!(self.game.turn(), Some(Turn::Preparing(_)))
                    && self.location.request().is_none() =>
            {
                self.request += 1;
                self.location = LocationSharing::Acquiring {
                    request: self.request,
                    accuracy_m: None,
                };
                self.effects.push(Effect::Capability {
                    id: self.request,
                    request: Operation::Locate { watch: true },
                });
                self.status = "Waiting for accurate GPS".into();
            }
            Msg::Calibrate => {
                self.tilt_enabled = true;
                self.calibrating = true;
                self.effects.push(Effect::Tilt { enabled: true });
            }
            Msg::West => self.bearing -= 15.,
            Msg::East => self.bearing += 15.,
            Msg::Near => self.power = (self.power - 0.25).max(0.),
            Msg::Far => self.power = (self.power + 0.25).min(1.),
            Msg::Kick => {
                self.action(Action::ThrowBall(Aim {
                    bearing: self.bearing,
                    power: self.power,
                }));
            }
            Msg::CancelCatch if !self.throwing() && self.game.field().is_some() => {
                self.stop_watch();
                self.action(Action::CancelCatch)
            }
            Msg::ToggleFieldMenu => self.field_menu = !self.field_menu,
            Msg::Recenter => {
                if let Some(field) = self.game.field() {
                    self.viewport = Some(Viewport {
                        center: field.position,
                        zoom: 18.,
                    });
                    self.recenter += 1;
                }
            }
            Msg::Rematch => self.action(Action::Rematch),
            Msg::InviteEdited(value) if !self.active() => {
                if let Page::Join(draft) = self.nav.current_mut() {
                    *draft = value;
                    self.status.clear();
                }
            }
            Msg::MapHeading(degrees) => {
                if degrees.is_finite() {
                    self.map_heading = degrees.rem_euclid(360.);
                }
            }
            Msg::MapMoved(center, zoom) => {
                let viewport = Viewport { center, zoom };
                if self.ar == ArMode::Map && viewport.valid() {
                    self.viewport = Some(viewport);
                }
            }
            Msg::AimAt(Some(point))
                if self.throwing()
                    && self.connected()
                    && matches!(self.game.turn(), Some(Turn::Aiming { .. })) =>
            {
                if let Some(aim) = joystick::aim_at(point, self.bearing, self.map_heading) {
                    self.manual_aim();
                    self.bearing = aim.bearing;
                    self.power = aim.power;
                }
            }
            Msg::VideoCall
            | Msg::OpenRules
            | Msg::SetRange(_)
            | Msg::SetWind(_)
            | Msg::DismissRules
            | Msg::Create | Msg::ReviewTerms | Msg::CloseTerms
            | Msg::OpenJoin
            | Msg::DismissJoin
            | Msg::JoinField
            | Msg::CopyCode
            | Msg::ViewAr
            | Msg::ToggleCamera
            | Msg::ToggleMic
            | Msg::Ready
            | Msg::CancelCatch
            | Msg::InviteEdited(_)
            | Msg::AimAt(_) => {}
        }
    }
}
impl Model {
    fn location_updated(&mut self, id: u64, fix: Fix) {
        let acquiring = matches!(self.location, LocationSharing::Acquiring { .. });
        let sampled_at = self.wall_ms;
        let usable = game::usable(fix, sampled_at);
        if acquiring && !usable {
            self.location = LocationSharing::Acquiring {
                request: id,
                accuracy_m: (!fix.reduced && fix.accuracy_m.is_finite() && fix.accuracy_m > game::MAX_FIX_ACCURACY_M)
                    .then_some(fix.accuracy_m),
            };
            self.status = if fix.reduced {
                "Enable precise location for Field Catch.".into()
            } else if fix.accuracy_m > game::MAX_FIX_ACCURACY_M {
                format!(
                    "Waiting for ±{:.0} m or better.",
                    game::MAX_FIX_ACCURACY_M
                )
            } else {
                "Waiting for a fresh location fix.".into()
            };
            return;
        }
        // AR can use the latest precise reading even between network updates.
        // Coarser readings still go to the host for normal catch validation.
        if usable
            && self
                .location
                .fix()
                .is_none_or(|previous| fix.timestamp_ms > previous.timestamp_ms)
        {
            self.location = LocationSharing::Tracking { request: id, fix };
        }
        let action = if acquiring {
            self.status.clear();
            Action::ReadyAt { fix, sampled_at }
        } else {
            if self.now < self.last_send.saturating_add(1000) {
                return;
            }
            Action::PositionObserved {
                fix,
                sampled_at,
                after_landing: self.game.observed_after_landing(
                    self.game_clock(),
                    sampled_at.saturating_sub(fix.timestamp_ms),
                ),
            }
        };
        self.last_send = self.now;
        self.action(action);
    }

    fn handle(&mut self, e: HostEvent) {
        match e {
            HostEvent::Tilt { roll, pitch }
                if self.tilt_enabled && matches!(self.game.turn(), Some(Turn::Aiming { .. })) =>
            {
                if self.calibrating {
                    self.neutral = (roll, pitch);
                    self.calibrating = false;
                }
                let x = roll - self.neutral.0;
                let y = self.neutral.1 - pitch;
                if x.hypot(y) > 0.04 {
                    self.bearing = (self.map_heading + x.atan2(y).to_degrees()).rem_euclid(360.);
                    self.power = (x.hypot(y) / 0.65).min(1.)
                }
            }
            HostEvent::CapabilityResult { id, outcome } if self.copy_request == Some(id) => {
                self.copy_request = None;
                self.copied_until = self.now + 2000;
                self.copy_feedback = if matches!(outcome, Outcome::Completed) {
                    "Field code copied."
                } else {
                    "Couldn’t copy the Field code."
                }
                .into();
            }
            HostEvent::CapabilityResult { id, outcome } if self.location.request() == Some(id) => {
                match outcome {
                    Outcome::Location { fix } => self.location_updated(id, fix),
                    Outcome::Denied | Outcome::Failed | Outcome::Unavailable => {
                        self.stop_watch();
                        self.location = LocationSharing::Unavailable;
                        self.status =
                            "Precise location is unavailable. Check location permissions.".into()
                    }
                    _ => {}
                }
            }
            HostEvent::Tick { .. } => {
                self.expire_call();
                if self.now >= self.copied_until {
                    self.copy_feedback.clear();
                }
                let millis = self.now;
                if self.background {
                    return;
                }
                if self.connected() {
                    let idle = self.wall_ms.saturating_sub(self.last_peer);
                    if idle >= 30_000 {
                        self.stop("Connection timed out. Create a new Field.");
                        return;
                    }
                    if millis >= self.heartbeat_at {
                        self.heartbeat_at = millis + 1000;
                        self.data(PeerMessage::Heartbeat);
                    }
                    if idle >= 5000 {
                        self.pause_play();
                    }
                    if self.room == Room::Interrupted {
                        return;
                    }
                }
                if self.polling && millis >= self.poll_at {
                    self.polling = false;
                    self.http(BrokerRequest::Poll {
                        code: self.code.clone(),
                        after: self.cursor,
                    })
                }
                if self.host && matches!(self.game.turn(), Some(Turn::InFlight { .. })) {
                    self.advance(MatchEvent::ClockAdvanced);
                    if self.game.landing().is_some() {
                        self.sync();
                    }
                }
                if self.host && self.connected() && millis >= self.sync_at {
                    self.sync_at = millis + 1000;
                    self.advance(MatchEvent::ClockAdvanced);
                    self.sync()
                }
            }
            HostEvent::Lifecycle { foreground: false } if self.connected() => {
                self.background = true;
                self.data(PeerMessage::Away);
                self.pause_play();
            }
            HostEvent::Lifecycle { foreground: true } if self.active() && self.background => {
                self.background = false;
                if !self.connected() {
                    self.poll_at = 0;
                } else if self.wall_ms.saturating_sub(self.last_peer) >= 30_000 {
                    self.stop("Field timed out while away.");
                } else {
                    self.data(PeerMessage::Heartbeat);
                }
            }
            HostEvent::Lifecycle { foreground: false } if self.active() && self.entered() => {
                self.background = true;
            }
            HostEvent::Back if matches!(self.nav.current(), Page::Rules | Page::Terms(_)) => { self.nav.pop(); }
            HostEvent::Back if self.field_menu => self.field_menu = false,
            HostEvent::Back if matches!(self.nav.current(), Page::Join(_)) => self.dismiss_join(),
            HostEvent::Back if self.ar != ArMode::Map => self.exit_ar(),
            HostEvent::Back | HostEvent::Lifecycle { foreground: false } if self.active() => {
                self.stop("Session ended. Rejoin to play again.")
            }
            _ => {}
        }
    }
}

/// Inputs to the reducer. Only the native adapter knows the JSON transport.
enum AppInput {
    Ui(Msg),
    Rtc { generation: u64, event: RtcEvent },
    Platform(HostEvent),
}

impl AppInput {
    fn from_host(event: HostEvent) -> Self {
        match event {
            HostEvent::Rtc {
                generation,
                message,
            } => Self::Rtc {
                generation,
                event: RtcEvent::decode(message),
            },
            event => Self::Platform(event),
        }
    }
}

fn update(mut model: Model, event: AppInput, now: u64, wall_ms: u64) -> (Model, Vec<Effect>) {
    model.now = now;
    model.wall_ms = wall_ms;
    let before = model.panel();
    let previous_thrower = model.game.thrower();
    let previous_score = (model.connected() && (model.host || model.revision > 0))
        .then_some((model.match_id, model.game.points()));
    match event {
        AppInput::Ui(msg) => model.message(msg),
        AppInput::Platform(event) => model.handle(event),
        AppInput::Rtc { generation, event } => {
            if model.active() && generation == model.session {
                model.process(event);
            }
        }
    }
    if previous_score.is_some_and(|(id, _)| id == model.match_id)
        && model.room == Room::Playing && model.game.turn().is_some()
        && model.game.thrower() != previous_thrower {
        model.role_flash_until = now.saturating_add(2_000);
    }
    if previous_score.is_some_and(|(id, points)| id == model.match_id && model.game.points() > points) {
        model.score_feedback += 1;
    }
    if !model.framed_field {
        if let Some(field) = model.game.field() {
            model.viewport = Some(Viewport {
                center: field.origin,
                zoom: 18.,
            });
            model.framed_field = true;
            model.recenter += 1;
        }
    }
    if before != model.panel() && (before.0 != Call::Idle || model.call != Call::Idle) {
        model.render_call();
    }
    let commands = std::mem::take(&mut model.effects);
    (model, commands)
}
struct FieldCatch {
    model: Model,
    effects: Vec<Effect>,
    started: std::time::Instant,
    terms_file: Option<std::path::PathBuf>,
    rules_file: Option<std::path::PathBuf>,
    viewport_file: Option<std::path::PathBuf>,
}
impl Default for FieldCatch {
    fn default() -> Self {
        Self {
            model: Model::default(),
            effects: vec![],
            started: std::time::Instant::now(),
            terms_file: None,
            rules_file: None,
            viewport_file: None,
        }
    }
}
impl FieldCatch {
    pub fn open(directory: std::path::PathBuf) -> Self {
        let path = directory.join("field-map-viewport.json");
        let viewport: Option<Viewport> = erosion_ui::runtime::restore(&path);
        let mut app = Self::default();
        app.model.viewport = viewport.filter(|v| v.valid());
        app.viewport_file = Some(path);
        let terms_file = directory.join("accepted-player-terms.json");
        app.model.terms_accepted = erosion_ui::runtime::restore::<String>(&terms_file) == TERMS_VERSION;
        app.terms_file = Some(terms_file);
        let rules_file = directory.join("opened-game-rules.json");
        app.model.rules_opened = erosion_ui::runtime::restore(&rules_file);
        app.rules_file = Some(rules_file);
        app
    }
}
impl ErosionApp for FieldCatch {
    type Msg = Msg;
    fn navigation(&self) -> erosion_ui::runtime::Navigation {
        self.model.nav.navigation().handle_root_back()
    }
    fn snapshot(&self) -> Value {
        json!({})
    }
    fn effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }
    fn keep_screen_awake(&self) -> bool {
        self.model.room == Room::Playing && self.model.game.turn().is_some() && !self.model.background
    }
    fn uses_clock(&self) -> bool {
        self.model.active()
    }
    fn view(&self) -> erosion_ui::declarative::ViewScreen<Msg> {
        self.model.view()
    }
    fn update(&mut self, msg: Msg) {
        self.apply(AppInput::Ui(msg));
    }
    fn on_host_event(&mut self, event: HostEvent) {
        self.apply(AppInput::from_host(event));
    }
}
impl FieldCatch {
    fn apply(&mut self, event: AppInput) {
        let previously_accepted = self.model.terms_accepted;
        let previously_opened = self.model.rules_opened;
        let previous_viewport = self.model.viewport;
        let (model, commands) = update(
            std::mem::take(&mut self.model),
            event,
            self.started.elapsed().as_millis() as u64,
            wall(),
        );
        if model.terms_accepted && !previously_accepted {
            if let Some(path) = &self.terms_file {
                let _ = erosion_ui::runtime::persist(path, &TERMS_VERSION);
            }
        }
        if model.rules_opened && !previously_opened {
            if let Some(path) = &self.rules_file {
                let _ = erosion_ui::runtime::persist(path, &true);
            }
        }
        if model.viewport != previous_viewport {
            if let Some(path) = &self.viewport_file {
                let _ = erosion_ui::runtime::persist(path, &model.viewport);
            }
        }
        self.model = model;
        self.effects.extend(commands);
    }
}

#[cfg(test)]
mod replay_tests;

#[cfg(test)]
mod ar_tests {
    use super::*;
    use erosion_ui::capabilities::Coordinate;

    #[test]
    fn join_sheet_validates_retries_and_dismisses() {
        let mut app = Model::default();
        app.terms_accepted = true;
        app.message(Msg::OpenJoin);
        app.message(Msg::InviteEdited("invalid".into()));
        app.message(Msg::JoinField);
        assert!(matches!(app.nav.current(), Page::Join(_)) && !app.active() && app.effects.is_empty());
        let phrase = invite::phrase("ABC23456").unwrap();
        app.message(Msg::InviteEdited(phrase.clone()));
        app.message(Msg::JoinField);
        app.process(RtcEvent::Error {
            message: Some("Field unavailable".into()),
        });
        assert!(matches!(app.nav.current(), Page::Join(_)) && !app.active());
        assert!(matches!(app.nav.current(), Page::Join(text) if text == &phrase));
        assert_eq!(app.status, "Field unavailable");
        app.message(Msg::JoinField);
        app.process(RtcEvent::Enter {
            code: "ABC23456".into(),
        });
        assert!(app.entered() && !matches!(app.nav.current(), Page::Join(_)));
        let mut idle = Model::default();
        idle.terms_accepted = true;
        idle.message(Msg::OpenJoin);
        idle.message(Msg::InviteEdited("unfinished".into()));
        idle.handle(HostEvent::Back);
        assert!(!idle.active() && !matches!(idle.nav.current(), Page::Join(_)) && idle.effects.is_empty());
        idle.message(Msg::OpenJoin);
        assert!(matches!(idle.nav.current(), Page::Join(text) if text.is_empty()));
    }

    #[test]
    fn copy_room_then_return_from_messaging() {
        let mut app = Model::default();
        app.start(true);
        app.effects.clear();
        app.message(Msg::CopyCode);
        assert!(app.effects.is_empty());
        app.process(RtcEvent::Enter {
            code: "ABC23456".into(),
        });
        app.message(Msg::CopyCode);
        assert!(matches!(app.effects.pop(), Some(Effect::Capability {
            request: Operation::ClipboardWrite { text }, .. }) if invite::broker_code(&text).as_deref() == Some("ABC23456") && text.contains(' ')));
        app.handle(HostEvent::CapabilityResult {
            id: app.request,
            outcome: Outcome::Completed,
        });
        assert_eq!(app.copy_feedback, "Field code copied.");
        app.handle(HostEvent::Lifecycle { foreground: false });
        app.handle(HostEvent::Lifecycle { foreground: true });
        assert!(app.active() && app.entered() && !app.background);
        assert_eq!(app.code, "ABC23456");
    }

    #[test]
    fn switching_views_keeps_the_throw_and_restores_only_previously_enabled_video() {
        for video in [false, true] {
            let point = Coordinate {
                latitude: 37.,
                longitude: -122.,
            };
            let fix = Fix {
                point,
                timestamp_ms: 100,
                accuracy_m: 3.,
                reduced: false,
            };
            let mut app = Model {
                room: Room::Playing,
                wall_ms: 6_100, // Stationary catcher: the ready fix has expired.
                location: LocationSharing::Tracking { request: 1, fix },
                camera: video,
                mic: true,
                ..Default::default()
            };
            app.game = game::step_match(
                app.game,
                MatchEvent::Player(
                    Player::Guest,
                    Action::ReadyAt {
                        fix,
                        sampled_at: 100,
                    },
                ),
                100,
            );
            app.message(Msg::ViewAr);
            assert!(matches!(app.ar, ArMode::Preparing { .. }));
            assert!(
                matches!(app.effects.pop(), Some(Effect::Rtc { command, .. })
                if command == json!({"op":"media","camera":false,"mic":true,"revision":1}))
            );
            app.process(RtcEvent::Media {
                revision: 1,
                camera: false,
                mic: true,
                message: None,
            });
            assert!(matches!(app.ar, ArMode::Viewing { .. }));
            fn surface(app: &Model) -> Value {
                fn find(v: &Value) -> Option<&Value> {
                    if v["key"] == "ar-field" {
                        assert_eq!(v["renderer"], "catch-field");
                        return v.get("properties");
                    }
                    v.get("children")?.as_array()?.iter().find_map(find)
                }
                find(&json!(app.screen())["root"]).unwrap().clone()
            }
            let rest = surface(&app);
            assert_eq!(rest["phase"], "aim");
            assert!(rest.get("landing_beacon_radius_m").is_none());
            assert!(rest.get("landing").is_none());
            assert_eq!(rest["ball"][1], 0.);
            app.game = game::step_match(
                app.game,
                MatchEvent::Player(
                    Player::Host,
                    Action::ThrowBall(Aim {
                        bearing: 45.,
                        power: 0.5,
                    }),
                ),
                100,
            );
            app.now = 600;
            let flying = surface(&app);
            assert_eq!(flying["phase"], "flight");
            assert_eq!(flying["ball_radius_m"], rest["ball_radius_m"]);
            assert!(flying.get("landing_beacon_radius_m").is_none());
            assert!(flying.get("landing").is_none());
            assert!(flying["ball"][1].as_f64().unwrap() > 0.);
            assert_ne!(flying["next_ball"], flying["ball"]);
            let path = &flying["flight_path"];
            assert_eq!(path["elapsed_ms"], 500);
            assert_eq!(path["duration_ms"], 9_000);
            let points = path["points"].as_array().unwrap();
            assert_eq!(points.len(), 37);
            assert_eq!(points[2], flying["ball"]);
            assert_eq!(points.last().unwrap()[1], 0.);
            app.now = 850;
            let later = surface(&app);
            assert_eq!(later["flight_path"]["id"], path["id"]);
            assert_eq!(later["flight_path"]["elapsed_ms"], 750);
            assert_eq!(later["flight_path"]["points"], path["points"]);
            app.game = game::step_match(app.game, MatchEvent::ClockAdvanced, 10_100);
            let landed = surface(&app);
            assert_eq!(landed["phase"], "landed");
            assert_eq!(landed["ball_radius_m"], flying["ball_radius_m"]);
            assert!(landed["landing_beacon_radius_m"].as_f64().unwrap() > landed["ball_radius_m"].as_f64().unwrap());
            assert!(surface(&app)["landing"].is_array());
            assert!(surface(&app).get("flight_path").is_none());
            let before = serde_json::to_value(&app.game).unwrap();
            app.message(Msg::BackToMap);
            assert!(app.ar == ArMode::Map);
            if video {
                assert!(
                    matches!(app.effects.pop(), Some(Effect::Rtc { command, .. })
                    if command == json!({"op":"media","camera":true,"mic":true,"revision":2}))
                );
            }
            assert!(app.effects.is_empty());
            assert_eq!(before, serde_json::to_value(&app.game).unwrap());
        }
    }
}

pub fn open(directory: std::path::PathBuf, _snapshot: Option<Value>) -> Result<Box<dyn erosion_ui::runtime::Application>, String> {
    Ok(Box::new(AppAdapter::new(FieldCatch::open(directory))))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
erosion_native_host::export_app!("field-catch", open);
