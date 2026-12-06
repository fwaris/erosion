use erosion_ui::app::AppAdapter;
use erosion_ui::runtime::Application;
use super::*;
use crate::call::CallSignal;
use erosion_ui::capabilities::Coordinate;
use game::{CatchEvidence, PreparationReason::*, RetryReason::*, TurnOutcome::*};

#[path = "view_measurements.rs"]
mod view_measurements;

const START: Coordinate = Coordinate {
    latitude: 48.,
    longitude: 179.99999,
};
fn fix(point: Coordinate, t: u64) -> Fix {
    Fix {
        point,
        timestamp_ms: t,
        accuracy_m: 4.,
        reduced: false,
    }
}
fn ready(t: u64) -> Action {
    Action::ReadyAt {
        fix: fix(START, t),
        sampled_at: t,
    }
}
fn observing(point: Coordinate, t: u64) -> Action {
    Action::PositionObserved {
        fix: fix(point, t),
        sampled_at: t,
        after_landing: true,
    }
}
fn play(m: Match, p: Player, action: Action, t: u64) -> Match {
    game::step_match(m, MatchEvent::Player(p, action), t)
}
fn flight() -> Match {
    let m = play(Match::default(), Player::Guest, ready(100), 100);
    play(m, Player::Host, Action::ThrowBall(Aim::default()), 100)
}
fn retry(m: Match, why: game::RetryReason) {
    assert!(matches!(m.turn(),Some(Turn::Preparing(RetryingAfter(r))) if r==why));
}
#[test]
fn only_the_catcher_cancels_each_active_phase() {
    let start = Match::default();
    let aiming = play(start, Player::Guest, ready(100), 100);
    let flying = flight();
    let landed = game::step_match(flying, MatchEvent::ClockAdvanced, 10100);
    for (m, now) in [(aiming, 100), (flying, 101), (landed, 10100)] {
        assert_eq!(play(m, Player::Host, Action::CancelCatch, now).attempt(), 1);
        let cancelled = play(m, Player::Guest, Action::CancelCatch, now);
        retry(cancelled, CatchCancelled);
        assert_eq!(
            (cancelled.number(), cancelled.score(), cancelled.attempt()),
            (1, 0, 2)
        );
        assert_eq!(
            play(cancelled, Player::Guest, Action::CancelCatch, now).attempt(),
            2
        );
    }
    assert_eq!(
        play(start, Player::Guest, Action::CancelCatch, 0).attempt(),
        1
    );
    retry(
        game::step_match(flying, MatchEvent::PlayInterrupted, 101),
        PlayInterrupted,
    );
    retry(
        play(flying, Player::Guest, Action::CancelCatch, 68100),
        NoUsableGpsDuringCatchWindow,
    );
}

#[test]
fn gps_streak_and_deadlines() {
    let mut m = flight();
    let landed = game::step_match(m, MatchEvent::ClockAdvanced, 8_100);
    assert_eq!(landed.bonus(8_100), Some(5));
    assert_eq!(landed.bonus(14_099), Some(5));
    assert_eq!(landed.bonus(14_100), Some(4));
    assert_eq!(landed.bonus(38_099), Some(1));
    assert_eq!(landed.bonus(38_100), Some(0));
    let target = landed.landing().unwrap().landing;
    m = play(
        m,
        Player::Guest,
        Action::PositionObserved {
            fix: fix(target, 10099),
            sampled_at: 10100,
            after_landing: false,
        },
        10101,
    );
    assert!(matches!(
        m.turn(),
        Some(Turn::CatchWindow {
            evidence: CatchEvidence::NoUsableFix,
            ..
        })
    ));
    m = play(m, Player::Guest, observing(target, 10200), 10200);
    m = play(m, Player::Guest, observing(target, 10200), 10201);
    assert_eq!(m.score(), 0);
    let inaccurate = Fix {
        accuracy_m: 25.,
        ..fix(target, 10300)
    };
    m = play(
        m,
        Player::Guest,
        Action::PositionObserved {
            fix: inaccurate,
            sampled_at: 10300,
            after_landing: true,
        },
        10300,
    );
    assert!(matches!(
        m.turn(),
        Some(Turn::CatchWindow {
            evidence: CatchEvidence::OutsideOrUnconfirmed,
            ..
        })
    ));
    m = play(m, Player::Guest, observing(target, 10500), 10500);
    let late = play(m, Player::Guest, observing(target, 68100), 68100);
    assert!(matches!(
        late.turn(),
        Some(Turn::Preparing(NextTurnAfter(Missed)))
    ));
    let caught = play(m, Player::Guest, observing(target, 10600), 10600);
    assert_eq!(
        (caught.score(), caught.number(), caught.points()),
        (1, 2, 6)
    );
    let slower = play(m, Player::Guest, observing(target, 38_100), 38_100);
    assert_eq!((slower.score(), slower.points()), (1, 1));
    assert!(matches!(
        caught.turn(),
        Some(Turn::Preparing(NextTurnAfter(Caught)))
    ));
}
#[test]
fn accuracy_follows_the_plotted_fix() {
    let mut game = play(Match::default(), Player::Guest, ready(100), 100);
    assert_eq!(game.field().unwrap().accuracy_m, Some(4.));
    let point = game::target(START, 90., 5.);
    for (time, radius, expected) in [(200, 22., None), (300, 3., Some(3.))] {
        let mut sample = fix(point, time);
        sample.accuracy_m = radius;
        game = play(
            game,
            Player::Guest,
            Action::PositionObserved {
                fix: sample,
                sampled_at: time,
                after_landing: false,
            },
            time,
        );
        let field = game.field().unwrap();
        assert_eq!(field.accuracy_m, expected);
        assert_eq!(
            field.position,
            if expected.is_some() { point } else { START }
        );
    }
}

#[test]
fn rules_hint_survives_relaunch_until_the_rules_are_opened() {
    let dir = std::env::temp_dir().join(format!("field-catch-rules-{}", std::process::id()));
    let has_hint = |app: &FieldCatch| app.model.screen().toolbar.iter()
        .any(|action| action.key == "rules" && action.hint.as_ref().map(|bubble| bubble.text.as_str()) == Some("How to play"));
    assert!(has_hint(&FieldCatch::open(dir.clone())));
    let mut app = FieldCatch::open(dir.clone());
    let (_, bindings) = app.model.view().into_parts();
    assert!(bindings.resolve(HostEvent::Press { key: "rules-hint".into() }).is_err());
    let open_rules = bindings.resolve(HostEvent::Press { key: "rules".into() }).ok().unwrap();
    app.apply(AppInput::Ui(open_rules));
    assert!(matches!(app.model.nav.current(), Page::Rules));
    app.apply(AppInput::Ui(Msg::DismissRules));
    assert!(!has_hint(&app));
    let mut reopened = FieldCatch::open(dir.clone());
    assert!(!has_hint(&reopened));
    reopened.apply(AppInput::Ui(Msg::OpenRules));
    assert!(matches!(reopened.model.nav.current(), Page::Rules));
    std::fs::remove_file(dir.join("opened-game-rules.json")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn player_terms_gate_both_entries_and_restore_only_the_current_agreement() {
    let directory = std::env::temp_dir().join(format!("field-catch-terms-{}", std::process::id()));
    let mut app = FieldCatch::open(directory.clone());
    app.apply(AppInput::Ui(Msg::Create));
    assert!(matches!(app.model.nav.current(), Page::Terms(Entry::Create)));
    assert!(!app.model.active());
    app.apply(AppInput::Platform(HostEvent::Back));
    app.apply(AppInput::Ui(Msg::AcceptTerms));
    assert!(!app.model.terms_accepted);
    app.apply(AppInput::Ui(Msg::OpenJoin));
    assert!(matches!(app.model.nav.current(), Page::Terms(Entry::Join)));
    app.apply(AppInput::Ui(Msg::AcceptTerms));
    assert!(matches!(app.model.nav.current(), Page::Join(_)));
    let mut reopened = FieldCatch::open(directory.clone());
    reopened.apply(AppInput::Ui(Msg::Create));
    assert!(reopened.model.active());
    let path = directory.join("accepted-player-terms.json");
    erosion_ui::runtime::persist(&path, &"older").unwrap();
    assert!(!FieldCatch::open(directory.clone()).model.terms_accepted);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn panned_map_survives_a_cancelled_attempt_and_relaunch() {
    let dir = std::env::temp_dir().join(format!("field-catch-viewport-{}", std::process::id()));
    let mut app = FieldCatch::open(dir.clone());
    let (mut host, _) = peers();
    host.apply_player(Player::Guest, ready(100));
    app.model = host;
    let mut app = AppAdapter::new(app);
    app.screen();
    app.update(HostEvent::MapIdle {
        key: "field".into(),
        center: START,
        zoom: 18.,
    });
    let panned = Viewport {
        center: game::target(START, 90., 30.),
        zoom: 16.,
    };
    app.update(HostEvent::MapIdle {
        key: "field".into(),
        center: panned.center,
        zoom: panned.zoom,
    });
    let mut app = app.into_inner();
    app.model.apply_player(Player::Guest, Action::CancelCatch);
    assert_eq!(app.model.viewport, Some(panned));
    let restored = FieldCatch::open(dir.clone()).model.viewport.unwrap();
    assert!(game::distance(restored.center, panned.center) < 0.001);
    assert_eq!(restored.zoom, panned.zoom);
    std::fs::remove_file(dir.join("field-map-viewport.json")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn rotating_the_map_reprojects_the_puck_and_new_drags_follow_screen_axes() {
    let (mut host, _) = peers();
    host.apply_player(Player::Guest, ready(100));
    let up = erosion_ui::design::Point { x: 80., y: 26. };
    host.message(Msg::AimAt(Some(up)));
    let before = host.screen();
    host.message(Msg::MapHeading(270.));
    let patch = json!(erosion_ui::changes::compare(&before, &host.screen()).unwrap());
    assert_eq!(patch.as_array().unwrap().len(), 1);
    assert_eq!(patch[0]["key"], "aim-stick");
    assert_eq!((host.bearing, host.power), (0., 1.));
    host.message(Msg::AimAt(Some(up)));
    assert_eq!((host.bearing, host.power), (270., 1.));
    host.message(Msg::AimAt(Some(erosion_ui::design::Point { x: 134., y: 80. })));
    assert_eq!((host.bearing, host.power), (0., 1.));
}

#[test]
fn dragging_the_puck_patches_only_the_readout_puck_and_aim_marker() {
    let (mut host, _) = peers();
    host.apply_player(Player::Guest, ready(100));
    let before = host.screen();
    host.message(Msg::AimAt(Some(erosion_ui::design::Point { x: 103., y: 66. })));
    let after = host.screen();
    let patch = json!(erosion_ui::changes::compare(&before, &after).expect("incremental drag"));
    let changes = patch.as_array().unwrap();
    assert_eq!(changes.len(), 3);
    assert!(changes.iter().any(|c| c["key"] == "aim" && c["set"] == "label"));
    assert!(changes.iter().any(|c| c["key"] == "aim-stick" && c["set"] == "shapes"));
    let map = changes.iter().find(|c| c["set"] == "map_overlays").unwrap();
    let overlays = map["value"].as_array().unwrap();
    assert_eq!(overlays.len(), 1);
    assert_eq!(overlays[0][0], 0);
    let guide = &overlays[0][1];
    let start = host.game.field().unwrap().spawn();
    assert_eq!(guide["kind"], "line_with_endpoint");
    assert_eq!(guide["end"], json!(game::target(start, host.bearing, host.game.field().unwrap().rules.distance(host.power))));
}

#[test]
fn kicker_wait_banner_follows_catcher_readiness() {
    let (mut kicker, mut catcher) = peers();
    let waiting = |player: &Model| json!(player.screen()).to_string().contains("\"kicker-wait\"");
    assert!(waiting(&kicker));
    assert!(!waiting(&catcher));
    kicker.apply_player(Player::Guest, ready(100));
    deliver(&mut kicker, &mut catcher);
    assert!(!waiting(&kicker));
    kicker.apply_player(Player::Guest, Action::CancelCatch);
    deliver(&mut kicker, &mut catcher);
    assert!(waiting(&kicker));
    assert!(!waiting(&catcher));
}

#[test]
fn catcher_only_sees_landing_after_contact() {
    let (mut h, mut g) = peers();
    h.apply_player(Player::Guest, ready(100));
    deliver(&mut h, &mut g);
    let screen = |m: &Model| serde_json::to_string(&m.screen()).unwrap();
    let map = |m: &Model| json!(crate::scene::field_scene(m, m.game.field().unwrap()).map);
    let aiming = map(&h);
    assert_eq!(aiming["pins"][1]["glyph"], "🟠");
    let line = &aiming["overlays"][0];
    assert_eq!(line["kind"], "line_with_endpoint");
    assert_eq!(line["start"], aiming["pins"][1]["point"]);
    assert_eq!(line["label"], "Aim point");
    assert_eq!(line["radius_m"], 2.5);
    assert_eq!(aiming["overlays"][1]["radius_m"], 4.);
    let catcher_overlays = map(&g)["overlays"].as_array().unwrap().clone();
    assert_eq!(catcher_overlays.len(), 3);
    for ring in catcher_overlays {
        assert_eq!(ring["kind"], "polyline");
        assert_eq!(ring["points"].as_array().unwrap().len(), 73);
    }
    let resting = screen(&g);
    assert!(!resting.contains("ball-state"));
    assert_eq!(h.game.status(), None);
    assert!(screen(&h).contains("% power") && !resting.contains("% power"));
    assert_eq!(aiming["pins"][1]["title"], "Ball");
    assert!(!resting.contains("Kick heading") && !resting.contains("Catch zone"));
    h.message(Msg::Kick);
    assert!(!screen(&h).contains("line_with_endpoint"));
    deliver(&mut h, &mut g);
    assert!(g.game.landing().is_none());
    assert!(!json!(g.game).to_string().contains("landing"));
    let flying = screen(&g);
    assert!(flying.contains("ball-state") && flying.contains("m high") && flying.contains("m from catcher"));
    assert!(!flying.contains("Landing flag") && !flying.contains("m to target"));
    h.now += 10_000;
    h.advance(MatchEvent::ClockAdvanced);
    h.sync();
    deliver(&mut h, &mut g);
    assert!(screen(&g).contains("Landing flag") && screen(&g).contains("Catch zone"));
    for player in [&h, &g] {
        let layout = screen(player);
        assert_eq!(player.screen().title, "Field Catch");
        let badge = player.screen().root.style().unwrap().title_badge;
        assert_eq!(badge.map(|b| b.asset), Some(if player.throwing() { "kicking_shoe" } else { "baseball_glove" }));
        assert!(!layout.contains("ball-state") && !layout.contains(r#""key":"game""#));
        let score = layout.find("scoreboard").unwrap();
        assert!(layout.find("Time to catch").unwrap() < score);
        assert!(layout.find("Speed bonus").unwrap() < score);
        assert!(layout.find("m to target").unwrap() > score);
    }
    let landed = map(&h);
    assert_eq!(landed["pins"][1]["glyph"], "🚩");
    assert_eq!(landed["overlays"][0]["radius_m"], game::RADIUS_M);
    assert_eq!(landed["overlays"][1]["label"], "GPS accuracy");
}

#[test]
fn creator_rules_reach_the_peer_and_limit_every_flight() {
    use physics::{KickRange, Rules, Wind};
    let (mut host, mut guest) = peers();
    host.room = Room::WaitingForPartner;
    host.message(Msg::SetRange(100));
    assert!(json!(host.screen()).to_string().contains("long-range-warning"));
    host.message(Msg::SetRange(60));
    assert!(!json!(host.screen()).to_string().contains("long-range-warning"));
    host.message(Msg::SetRange(100));
    host.message(Msg::SetWind(0));
    host.process(RtcEvent::Connected);
    host.message(Msg::SetRange(30));
    host.apply_player(Player::Guest, ready(100));
    deliver(&mut host, &mut guest);
    let rules = Rules { range: KickRange::Long, wind: Wind::None };
    assert_eq!(host.game.field().unwrap().rules, rules);
    assert_eq!(guest.game.field().unwrap().rules, rules);
    for range in [KickRange::Short, KickRange::Medium, KickRange::Long] {
        for wind in [Wind::None, Wind::Light, Wind::Moderate, Wind::Strong] {
            let rules = Rules { range, wind };
            for time in (0..=10000).step_by(100) {
                let sample = physics::sample(rules, 1., 0, time);
                assert!(sample.distance.hypot(sample.drift) <= f64::from(range.metres()) + 1e-8);
                if wind == Wind::None { assert_eq!(sample.drift, 0.); }
            }
            let landed = physics::sample(rules, 1., 0, 10000);
            assert!((landed.distance.hypot(landed.drift) - f64::from(range.metres())).abs() < 1e-8);
        }
    }
}

#[test]
fn screen_awake_follows_the_foreground_match() {
    let mut app = FieldCatch::default();
    assert!(!app.keep_screen_awake());
    app.model.room = Room::Playing;
    assert!(app.keep_screen_awake());
    app.model.background = true;
    assert!(!app.keep_screen_awake());
    app.model.background = false;
    app.model.game = Match::Complete { caught: 0, points: Default::default() };
    assert!(!app.keep_screen_awake());
}

#[test]
fn trajectory_and_relative_peer_clock() {
    let m = flight();
    let seed = physics::wind_seed(1_000, 1);
    let end = physics::sample(physics::Rules::default(), 0.5, seed, 10_000);
    assert_eq!(end.touchdown_ms, Some(9_000));
    assert_eq!(physics::sample(physics::Rules::default(), 0.5, seed, 0).distance, 0.);
    assert_eq!(physics::sample(physics::Rules::default(), 0.5, seed, 0).drift, 0.);
    assert!(physics::sample(physics::Rules::default(), 0.5, seed, 4_500).height > 10.);
    assert_ne!(physics::sample(physics::Rules::default(), 0.5, seed, 4_500).drift, 0.);
    assert!(physics::sample(physics::Rules::default(), 0.5, seed, 8_999).touchdown_ms.is_none());
    assert_eq!(physics::sample(physics::Rules::default(), 0.5, seed, 9_000).distance, end.distance);
    assert!(physics::sample(physics::Rules::default(), 1., seed, 10_000).distance > end.distance);
    let (peer, clock) = m.snapshot(850);
    let sample = |state: Match, time| match state.turn().unwrap() {
        Turn::InFlight { field, flight } => field.sample(flight, time).0,
        _ => panic!("expected flight"),
    };
    assert_eq!(sample(peer, clock + 200), sample(m, 1050));
    for n in [0, 7, 255] {
        assert!(serde_json::from_value::<game::TurnNumber>(json!(n)).is_err());
    }
}

// Use the same serialized commands and receive path as the real data channel.
fn outbound(model: &mut Model) -> Vec<Value> {
    std::mem::take(&mut model.effects)
        .into_iter()
        .filter_map(|e| match e {
            Effect::Rtc { command, .. } if command["op"] == "send" => Some(command["body"].clone()),
            _ => None,
        })
        .collect()
}
fn deliver(from: &mut Model, to: &mut Model) {
    for body in outbound(from) {
        to.process(RtcEvent::decode(json!({"kind":"data","body":body})));
    }
}
fn peers() -> (Model, Model) {
    let mut host = Model {
        room: Room::Playing,
        host: true,
        match_id: 42,
        now: 100,
        ..Default::default()
    };
    let mut guest = Model {
        room: Room::Playing,
        now: 90_000,
        ..Default::default()
    };
    host.sync();
    deliver(&mut host, &mut guest);
    (host, guest)
}

#[test]
fn score_feedback_requires_a_new_score_in_an_established_match() {
    let (_, mut guest) = peers();
    guest.revision = 0;
    for (revision, points, expected) in [(1, 2, 0), (2, 5, 1), (2, 5, 1), (3, 5, 1)] {
        let mut game = guest.game;
        if let Match::Playing { ref mut round, .. } = game { round.points.guest = points; }
        let packet = Packet {
            v: PEER_VERSION, match_id: guest.match_id, turn: game.number(), attempt: game.attempt(),
            body: PeerMessage::State { game, clock: 100, revision },
        };
        let event = AppInput::Rtc {
            generation: guest.session,
            event: RtcEvent::Data { body: IncomingPacket::Decoded(packet) },
        };
        (guest, _) = update(guest, event, 100, 100);
        assert_eq!(guest.score_feedback, expected);
    }
}

#[test]
fn role_flash_expires_without_replaying_on_peer_updates() {
    let (_, mut guest) = peers();
    assert_eq!(guest.role_flash_until, 0);
    for (turn, revision, now, expected) in [(2, 2, 100, Some("kicking_shoe")),
        (2, 3, 2099, Some("kicking_shoe")), (2, 4, 2100, None),
        (3, 5, 2200, Some("baseball_glove"))] {
        let mut game = guest.game;
        if let Match::Playing { ref mut round, .. } = game {
            round.number = turn.try_into().unwrap();
        }
        let packet = Packet {
            v: PEER_VERSION, match_id: guest.match_id, turn, attempt: game.attempt(),
            body: PeerMessage::State { game, clock: 0, revision },
        };
        let event = AppInput::Rtc {
            generation: guest.session,
            event: RtcEvent::Data { body: IncomingPacket::Decoded(packet) },
        };
        (guest, _) = update(guest, event, now, now);
        let screen = serde_json::to_string(&guest.screen()).unwrap();
        assert_eq!(screen.contains("role-flash"), expected.is_some());
        if let Some(asset) = expected {
            assert!(screen.contains(asset) && screen.contains("slow_fade"));
        }
    }
}

#[test]
fn manual_adjustments_take_over_from_tilt_and_release_holds_aim() {
    let (mut host, _) = peers();
    host.apply_player(Player::Guest, ready(100));
    host.message(Msg::Calibrate);
    host.handle(HostEvent::Tilt {
        roll: 0.2,
        pitch: 0.1,
    });
    host.handle(HostEvent::Tilt {
        roll: 0.5,
        pitch: 0.1,
    });
    assert!((host.bearing - 90.).abs() < 0.01);
    host.message(Msg::Calibrate);
    host.handle(HostEvent::Tilt {
        roll: 0.6,
        pitch: -0.1,
    });
    assert_eq!(host.neutral, (0.6, -0.1));
    let (_, bindings) = host.view().into_parts();
    let rotate_left = bindings.resolve(HostEvent::Press { key: "west".into() }).ok().unwrap();
    host.message(rotate_left);
    assert!(!host.tilt_enabled);
    host.handle(HostEvent::Tilt {
        roll: -0.8,
        pitch: 0.7,
    });
    assert!((host.bearing - 75.).abs() < 0.01);
    for _ in 0..8 {
        host.message(Msg::Far);
    }
    assert_eq!(host.power, 1.);
    for _ in 0..8 {
        host.message(Msg::Near);
    }
    assert_eq!(host.power, 0.);
    host.message(Msg::Calibrate);
    host.message(
        host.view()
            .into_parts()
            .1
            .resolve(HostEvent::Pointer {
                key: "aim-stick".into(),
                phase: erosion_ui::design::PointerPhase::End,
                points: vec![erosion_ui::design::Point { x: 80., y: 17. }],
            })
            .ok()
            .unwrap(),
    );
    assert!(!host.tilt_enabled);
    assert_eq!((host.bearing, host.power), (0., 1.));
    assert!(matches!(host.game.turn(), Some(Turn::Aiming { .. })));
    host.message(Msg::Kick);
    assert!(matches!(host.game.turn(), Some(Turn::InFlight { .. })));
    let flight = json!(host.game);
    host.message(Msg::Kick);
    assert_eq!(json!(host.game), flight);
}

#[test]
fn pickup_from_ar_and_late_camera_acknowledgments() {
    let (_, mut g) = peers();
    g.ar = ArMode::Viewing {
        restore_video: false,
    };
    g.call_signal(1, CallSignal::Invite);
    g.dismiss_call(true);
    assert!(matches!(g.ar, ArMode::Viewing { .. }));
    g.call_signal(3, CallSignal::Invite);
    g.call_action(PanelAction::Accept);
    assert!(g.ar == ArMode::Map);
    let start = g.media_revision;
    g.dismiss_call(true);
    g.process(RtcEvent::Media {
        revision: start,
        mic: false,
        camera: true,
        message: None,
    });
    assert!(!g.camera && g.media_pending);
    g.process(RtcEvent::Media {
        revision: g.media_revision,
        mic: false,
        camera: false,
        message: None,
    });
    assert!(!g.camera && !g.media_pending && g.call == Call::Idle);
}

#[test]
fn established_call_survives_late_broker_results_and_leaves_over_the_peer_channel() {
    let (mut host, mut guest) = peers();
    host.room = Room::Connecting;
    host.polling = true;
    host.process(RtcEvent::Connected);
    host.call = Call::Active(3);
    guest.call = Call::Active(3);
    host.process(RtcEvent::Poll { paired: true, signals: vec![] });
    host.process(RtcEvent::Database { reply: spark::Reply::Poll, status: 403, body: Value::Null });
    let failure = || RtcEvent::decode(json!({"kind":"broker_error","message":"Room offline"}));
    host.process(failure());
    assert!(host.room == Room::Playing && !host.polling);
    assert_eq!(host.call, Call::Active(3));
    host.message(Msg::Leave);
    deliver(&mut host, &mut guest);
    assert!(host.room == Room::Lobby && guest.room == Room::Lobby);
    assert_eq!(guest.call, Call::Idle);
    guest.room = Room::Connecting;
    guest.process(failure());
    assert!(guest.room == Room::Lobby);
}

#[test]
fn silent_call_recovers_to_a_callable_field_or_times_out() {
    let (mut host, mut guest) = peers();
    host.peer_calls = true;
    host.call = Call::Active(3);
    guest.call = Call::Active(3);
    host.wall_ms = 5_100;
    guest.data(PeerMessage::Microphone(true));
    deliver(&mut guest, &mut host);
    host.handle(HostEvent::Tick { millis: host.now });
    assert_eq!(host.call, Call::Active(3));
    host.wall_ms += 5_001;
    host.handle(HostEvent::Tick { millis: host.now });
    assert!(host.room == Room::Interrupted && host.call == Call::Idle);
    deliver(&mut host, &mut guest);
    assert_eq!(guest.call, Call::Idle);
    guest.data(PeerMessage::Heartbeat);
    deliver(&mut guest, &mut host);
    assert!(host.room == Room::Playing);
    host.message(Msg::VideoCall);
    deliver(&mut host, &mut guest);
    assert!(matches!(guest.call, Call::Incoming(..)));
    host.wall_ms += 30_001;
    host.handle(HostEvent::Tick { millis: host.now });
    assert!(host.room == Room::Lobby && host.call == Call::Idle);
}

#[test]
fn calls_are_field_owned_and_glare_favors_the_creator() {
    let (mut h, mut g) = peers();
    for m in [&mut h, &mut g] {
        m.peer_calls = true;
        m.message(Msg::VideoCall);
    }
    deliver(&mut h, &mut g);
    deliver(&mut g, &mut h);
    deliver(&mut h, &mut g);
    let Call::Incoming(id, _) = g.call else {
        panic!("guest should ring")
    };
    g.mic = true;
    g.call_action(PanelAction::Accept);
    deliver(&mut g, &mut h);
    assert_eq!(h.call, Call::Active(id));
    h.match_id += 1;
    h.call_action(PanelAction::EndVideo);
    deliver(&mut h, &mut g);
    assert_eq!(g.call, Call::Idle);
    assert!(g.mic);
    g.call_signal(id, CallSignal::Invite);
    assert_eq!(g.call, Call::Idle);
    h.message(Msg::VideoCall);
    deliver(&mut h, &mut g);
    g.dismiss_call(true);
    deliver(&mut g, &mut h);
    assert_eq!(h.call, Call::Idle);
    h.message(Msg::VideoCall);
    deliver(&mut h, &mut g);
    h.now += 30_000;
    h.expire_call();
    deliver(&mut h, &mut g);
    assert_eq!(g.call, Call::Idle);
    h.message(Msg::VideoCall);
    deliver(&mut h, &mut g);
    h.dismiss_call(true);
    deliver(&mut h, &mut g);
    assert_eq!(g.call, Call::Idle);
}
#[test]
fn accurate_fix_can_ready_immediately_and_survives_a_coarser_update() {
    let (mut host, mut guest) = peers();
    guest.message(Msg::Ready);
    let request = guest.location.request().unwrap();
    let report = |fix| HostEvent::CapabilityResult {
        id: request,
        outcome: Outcome::Location { fix },
    };
    guest.wall_ms = 1_000;
    guest.handle(report(Fix {
        accuracy_m: 15.,
        ..fix(START, 1_000)
    }));
    assert!(guest.location.fix().is_none());
    assert_eq!(guest.gps_precision().1, Some(15.));
    guest.handle(report(fix(START, 1_000)));
    deliver(&mut guest, &mut host);
    assert!(matches!(host.game.turn(), Some(Turn::Aiming { .. })));
    assert!(guest.status.is_empty());
    assert_eq!(host.gps_precision(), ("Catcher GPS", Some(4.)));
    let screen = json!(host.screen());
    let reading = screen["root"]["children"].as_array().unwrap().iter()
        .find(|node| node["key"] == "gps-reading").unwrap();
    assert_eq!(reading["children"][0]["style"]["role"], "secondary");
    assert_eq!(reading["children"][1]["label"], "±4.0 m");
    assert_eq!(reading["children"][1]["style"]["role"], "accent");

    guest.wall_ms = 2_000;
    guest.now += 1_000;
    guest.handle(report(Fix {
        accuracy_m: 18.,
        ..fix(START, 2_000)
    }));
    assert_eq!(guest.location.fix().unwrap().timestamp_ms, 1_000);
    deliver(&mut guest, &mut host);
    assert!(host.game.field().unwrap().accuracy_m.is_none());
}

#[test]
fn ready_and_stale_callbacks_do_not_cancel_a_replacement_attempt() {
    let (mut host, mut guest) = peers();
    assert!(guest.location.request().is_none());
    guest.message(Msg::Ready);
    let first = guest.location.request().unwrap();
    guest.message(Msg::Ready);
    assert_eq!(guest.location.request(), Some(first));
    guest.handle(HostEvent::CapabilityResult {
        id: first,
        outcome: Outcome::Denied,
    });
    assert!(guest.location.request().is_none());
    deliver(&mut guest, &mut host);
    assert_eq!(host.game.attempt(), 1);
    guest.message(Msg::Ready);
    let id = guest.location.request().unwrap();
    guest.wall_ms = 100;
    let observed = |id| HostEvent::CapabilityResult {
        id,
        outcome: Outcome::Location {
            fix: fix(START, 100),
        },
    };
    guest.handle(observed(first));
    assert!(outbound(&mut guest).is_empty());
    guest.handle(observed(id));
    deliver(&mut guest, &mut host);
    deliver(&mut host, &mut guest);
    assert!(matches!(guest.game.turn(), Some(Turn::Aiming { .. })));
    guest.action(observing(START, 200));
    let stale = outbound(&mut guest).pop().unwrap();
    guest.message(Msg::CancelCatch);
    let cancel = outbound(&mut guest).pop().unwrap();
    host.process(RtcEvent::decode(json!({"kind":"data","body":cancel})));
    deliver(&mut host, &mut guest);
    retry(guest.game, CatchCancelled);
    guest.action(ready(300));
    deliver(&mut guest, &mut host);
    for body in [cancel, stale] {
        host.process(RtcEvent::decode(json!({"kind":"data","body":body})));
    }
    assert_eq!(host.game.attempt(), 2);
    assert!(matches!(host.game.turn(), Some(Turn::Aiming { .. })));
    guest.handle(observed(id));
    assert!(outbound(&mut guest).is_empty());
    guest.process(RtcEvent::decode(json!({"kind":"data","body":{"v":1}})));
    assert!(guest.room == Room::Lobby && guest.status.contains("Update"));
}

#[test]
fn replay_six_turns_with_independent_clocks() {
    let (mut host, mut guest) = peers();
    for number in 1..=6 {
        let before = host.game.scores();
        let host_throws = host.throwing();
        let act = |h: &mut Model, g: &mut Model, by_host: bool, a: Action| {
            if by_host {
                h.action(a)
            } else {
                g.action(a);
                deliver(g, h)
            }
            deliver(h, g);
        };
        act(&mut host, &mut guest, !host_throws, ready(10));
        if number == 6 {
            act(&mut host, &mut guest, !host_throws, Action::CancelCatch);
            retry(guest.game, CatchCancelled);
            assert_eq!(guest.game.number(), 6);
            act(&mut host, &mut guest, !host_throws, ready(11));
        }
        act(
            &mut host,
            &mut guest,
            host_throws,
            Action::ThrowBall(Aim::default()),
        );
        host.now += 8_500;
        guest.now += 8_500;
        host.advance(MatchEvent::ClockAdvanced);
        let landing = host.game.landing().unwrap().landing;
        act(
            &mut host,
            &mut guest,
            !host_throws,
            observing(landing, 3012),
        );
        if number == 6 {
            host.now += 60000;
            host.advance(MatchEvent::ClockAdvanced);
            host.sync();
            deliver(&mut host, &mut guest);
        } else {
            host.now += 1;
            guest.now += 1;
            act(
                &mut host,
                &mut guest,
                !host_throws,
                observing(landing, 3013),
            );
        }
        let after = host.game.scores();
        assert_eq!(after, guest.game.scores());
        if number == 6 {
            assert_eq!(after, before);
        } else if host_throws {
            assert!(after.guest > before.guest && after.host == before.host);
        } else {
            assert!(after.host > before.host && after.guest == before.guest);
        }
        for (model, yours, partner) in [(&host, after.host, after.guest), (&guest, after.guest, after.host)] {
            let screen = serde_json::to_string(&model.screen()).unwrap();
            assert!(screen.contains(&format!("You {yours}")) && screen.contains(&format!("Partner {partner}")));
        }
        assert_eq!(
            (host.game.number(), host.game.score()),
            (guest.game.number(), guest.game.score())
        );
    }
    assert!(matches!(guest.game, Match::Complete { caught: 5, .. }));
    guest.action(Action::Rematch);
    deliver(&mut guest, &mut host);
    deliver(&mut host, &mut guest);
    assert!(matches!(
        guest.game.turn(),
        Some(Turn::Preparing(MatchStarted))
    ));
    assert_eq!((guest.match_id, guest.game.score()), (43, 0));
    assert_eq!(guest.game.scores(), game::Scores::default());
}

#[test]
fn rtc_bridge_checks_session_before_handling_a_typed_event() {
    let mut app = FieldCatch::default();
    app.model.room = Room::Entering;
    app.model.session = 8;
    app.model.host = true;
    let auth = |generation| HostEvent::Rtc {
        generation,
        message: json!({"kind":"auth","token":"test-token"}),
    };
    let mut app = AppAdapter::new(app);
    app.update(auth(7));
    assert!(app.effects().is_empty());
    app.update(auth(8));
    assert!(
        matches!(app.effects().as_slice(), [Effect::Rtc {generation:8,command}]
        if command == &json!({"op":"http","name":"enter","token":"test-token",
                              "data":{"create":true,"code":"","shortInvite":true}}))
    );
}

#[test]
fn ar_share_requires_opt_in_and_a_frame_and_stops_on_exit() {
    let (mut kicker, mut catcher) = peers();
    kicker.apply_player(Player::Guest, ready(100));
    deliver(&mut kicker, &mut catcher);
    catcher.ar = ArMode::Viewing {
        restore_video: false,
    };

    catcher.process(RtcEvent::ArStreamStarted);
    deliver(&mut catcher, &mut kicker);
    assert!(!kicker.peer_ar);
    catcher.message(Msg::ToggleArShare);
    deliver(&mut catcher, &mut kicker);
    assert!(!kicker.peer_ar);

    catcher.process(RtcEvent::ArStreamStarted);
    deliver(&mut catcher, &mut kicker);
    assert!(kicker.peer_ar);
    assert!(json!(kicker.screen()).to_string().contains("catcher-ar"));
    catcher.message(Msg::BackToMap);
    deliver(&mut catcher, &mut kicker);
    assert!(!kicker.peer_ar);
    assert!(!catcher.share_ar);
    assert!(!json!(kicker.screen()).to_string().contains("catcher-ar"));
}

#[test]
fn microphones_start_muted_and_peer_audio_does_not_unmute_input() {
    let (mut host, mut guest) = peers();
    assert!(!host.mic && !guest.mic && !host.peer_mic && !guest.peer_mic);
    host.message(Msg::ToggleMic);
    assert!(!host.mic);
    deliver(&mut host, &mut guest);
    assert!(!guest.peer_mic);

    let report = |revision, mic| RtcEvent::Media {
        revision,
        mic,
        camera: false,
        message: None,
    };
    host.process(report(host.media_revision, true));
    deliver(&mut host, &mut guest);
    assert!(guest.peer_mic);
    assert!(!guest.mic && !guest.requested_mic);
    assert!(matches!(guest.effects.last(),Some(Effect::Rtc {command,..})
        if command == &json!({"op":"audio_playout","enabled":true})));

    host.message(Msg::ToggleMic);
    host.process(report(host.media_revision, false));
    deliver(&mut host, &mut guest);
    assert!(!guest.peer_mic && !guest.mic);
    assert!(matches!(guest.effects.last(),Some(Effect::Rtc {command,..})
        if command == &json!({"op":"audio_playout","enabled":false})));
}
