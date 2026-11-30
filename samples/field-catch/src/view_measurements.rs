use super::*;

// Run in release mode to measure complete screen construction, including dispatch bindings.
// Supplying EROSION_VIEW_CAPTURE also records screens and the renderer's update decisions.
#[test]
#[ignore = "view construction benchmark"]
fn measure_field_catch_views() {
    use std::{hint::black_box, time::Instant};
    fn capture(name: &str, m: &Model, previous: Option<&Screen>) -> Screen {
        let screen = m.screen();
        if let Some(dir) = std::env::var_os("EROSION_VIEW_CAPTURE") {
            let patch = previous.and_then(|old| erosion_ui::changes::compare(old, &screen));
            let payload = json!({"screen":screen,"patch":patch});
            std::fs::write(
                std::path::Path::new(&dir).join(format!("{name}.json")),
                serde_json::to_vec_pretty(&payload).unwrap(),
            )
            .unwrap();
        }
        screen
    }
    fn measure(name: &str, m: &Model) {
        for _ in 0..500 {
            black_box(black_box(m).screen());
        }
        let mut samples = [0u128; 7];
        for sample in &mut samples {
            let start = Instant::now();
            for _ in 0..10000 {
                black_box(black_box(m).screen());
            }
            *sample = start.elapsed().as_nanos() / 10000;
        }
        samples.sort();
        println!(
            "{name} ns/render median {} ({}..{})",
            samples[3], samples[0], samples[6]
        );
    }
    let mut join = Model::default();
    join.nav.present(Page::Join("ABC23456".into()));
    let before = capture("join", &join, None);
    join.status = "Field unavailable".into();
    capture("join-status", &join, Some(&before));
    measure("join", &join);
    let (mut host, mut guest) = peers();
    host.apply_player(Player::Guest, ready(100));
    let aiming = capture("aiming", &host, None);
    host.bearing = 15.;
    capture("aim-moved", &host, Some(&aiming));
    host.action(Action::ThrowBall(Aim::default()));
    deliver(&mut host, &mut guest);
    guest.location = LocationSharing::Tracking {
        request: 1,
        fix: fix(START, 100),
    };
    guest.ar = ArMode::Viewing {
        restore_video: false,
    };
    let flying = capture("ar-flight", &guest, None);
    guest.now += 80;
    let frame = capture("next-frame", &guest, Some(&flying));
    measure("ar-flight", &guest);
    host.now += 10_000;
    host.advance(MatchEvent::ClockAdvanced);
    host.sync();
    deliver(&mut host, &mut guest);
    assert!(matches!(guest.game.turn(), Some(Turn::CatchWindow { .. })));
    capture("touchdown", &guest, Some(&frame));
}
