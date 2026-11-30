use super::*;
use erosion_ui::{runtime::Application, HostEvent};

// Run in release mode with and without Gallery's default features.
#[test]
#[ignore]
fn measure_full_window() {
    use erosion_ui::{
        declarative::MountedView,
        runtime::{Engine, Request, Routes},
        Screen,
    };
    use std::{
        path::PathBuf,
        time::{Duration, Instant},
    };

    thread_local! { static RENDER: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) }; }

    struct Bench {
        model: Dashboard,
        mounted: MountedView<Msg>,
        nav: Routes<()>,
    }
    impl Application for Bench {
        fn update(&mut self, _: HostEvent) {
            let seq = self.model.received + 1;
            let quote = self.model.quotes.next(seq);
            #[cfg(feature = "charts")]
            let quote = Quotes {
                timestamp: 43200 + seq,
                ..quote
            };
            self.model.receive(1, quote);
        }
        fn screen(&self) -> Screen {
            let start = Instant::now();
            let screen = self.mounted.render(self.model.view());
            if self.model.received > 60 {
                RENDER.with(|total| total.set(total.get() + start.elapsed()));
            }
            screen
        }
        fn snapshot(&self) -> serde_json::Value {
            serde_json::Value::Null
        }
        fn navigation(&self) -> erosion_ui::runtime::Navigation {
            self.nav.navigation()
        }
    }
    fn factory(
        _: &str,
        _: PathBuf,
        _: Option<serde_json::Value>,
    ) -> Result<Box<dyn Application>, String> {
        let mut nav = Routes::new(());
        nav.push(());
        Ok(Box::new(Bench {
            model: Dashboard {
                run: Some(1),
                ..Default::default()
            },
            mounted: MountedView::default(),
            nav,
        }))
    }
    let mut engine = Engine::default();
    engine
        .reply(
            Request::Open {
                directory: PathBuf::new(),
                snapshot: None,
                app: "gallery".into(),
                incremental: true,
            },
            factory,
        )
        .unwrap();
    let mut elapsed = Duration::ZERO;
    RENDER.with(|r| r.set(Duration::ZERO));
    let mut bytes = 0;
    let mut patches = 0;
    for seq in 1..=1060 {
        let start = Instant::now();
        let reply = engine
            .reply(
                Request::Dispatch {
                    route: 1,
                    base: Some(seq),
                    event: HostEvent::Poll,
                },
                factory,
            )
            .unwrap();
        let encoded = serde_json::to_vec(&reply).unwrap();
        if seq > 60 {
            elapsed += start.elapsed();
            bytes += encoded.len();
            patches += usize::from(reply.get("changes").is_some());
        }
    }
    println!(
        "mean Rust render {:.2} us",
        RENDER.with(|total| total.get().as_secs_f64() * 1000.)
    );
    println!("mean Rust update/render/serialize {:.2} us, mean reply {:.1} bytes, {patches}/1000 patches", elapsed.as_secs_f64()*1000., bytes as f64/1000.);
}
