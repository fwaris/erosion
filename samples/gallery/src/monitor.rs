//! Route-owned display state and an app-owned, cancellable quote feed.
use super::{Msg, Page};
use erosion_ui::widgets::ViewModifiers;
use erosion_ui::{
    app::{AppSender, TrySendError},
    declarative::*,
    design::Role,
    view,
};
use std::{sync::mpsc, thread, time::Duration};

#[cfg(feature = "charts")]
pub(super) mod history;

const SYMBOLS: [&str; 3] = ["ALDR", "BRCH", "CEDR"];

#[derive(Clone, Copy)]
pub(super) struct Quotes {
    #[cfg(feature = "charts")]
    timestamp: u64,
    prices: [i32; 3],
    changes: [i32; 3],
}
impl Quotes {
    fn next(self, step: u64) -> Self {
        let changes = std::array::from_fn(|i| ((step % 23 * 7 + i as u64 * 5) % 23) as i32 - 11);
        Self {
            prices: std::array::from_fn(|i| self.prices[i] + changes[i]),
            #[cfg(feature = "charts")]
            timestamp: self.timestamp,
            changes,
        }
    }
}

pub(super) struct Dashboard {
    #[cfg(feature = "charts")]
    pub(super) history: history::History,
    quotes: Quotes,
    received: u64,
    paused: bool,
    run: Option<u64>,
}
impl Default for Dashboard {
    fn default() -> Self {
        Self {
            #[cfg(feature = "charts")]
            history: history::History::default(),
            quotes: Quotes {
                #[cfg(feature = "charts")]
                timestamp: 0,
                prices: [4200, 6750, 9125],
                changes: [0; 3],
            },
            received: 0,
            paused: false,
            run: None,
        }
    }
}
impl Dashboard {
    pub fn toggle(&mut self) {
        self.paused = !self.paused;
    }
    pub fn receive(&mut self, run: u64, quotes: Quotes) {
        if !self.paused && self.run == Some(run) {
            self.received += 1;
            self.quotes = quotes;
            #[cfg(feature = "charts")]
            self.history
                .push(self.received, quotes.prices[0], quotes.timestamp);
        }
    }
    pub fn view(&self) -> ViewScreen<Msg> {
        let button_title = if self.paused {
            "Resume feed"
        } else {
            "Pause feed"
        };
        #[cfg(feature = "charts")]
        let chart = self.history.view();
        #[cfg(not(feature = "charts"))]
        let chart = fragment();
        view! { screen("Live monitor") {
            scroll("monitor-content").flexible() {
                text("feed-source", "Simulated quotes", Role::Title);
                for (i, symbol) in SYMBOLS.iter().enumerate() {
                    let price = self.quotes.prices[i] as f64 / 100.;
                    let change = self.quotes.changes[i] as f64 / 100.;
                    text(symbol, format!("{symbol}   ${price:.2}   {change:+.2}"), Role::Body);
                }
                text("batch-count", format!("Batches received: {}", self.received), Role::Secondary);
                button("toggle-feed", button_title).on_press(Msg::ToggleFeed);
                chart;
            }
        }}
    }
}

#[derive(Default)]
pub(super) struct Feed {
    pub sender: Option<AppSender<Msg>>,
    pub foreground: bool,
    next_run: u64,
    // Dropping the sole sender disconnects recv_timeout and wakes the worker immediately.
    cancel: Option<mpsc::Sender<()>>,
}
impl Feed {
    pub fn reconcile(&mut self, page: &mut Page) {
        let Page::Monitor(model) = page else {
            self.cancel.take();
            return;
        };
        let Some(sender) = self
            .sender
            .as_ref()
            .filter(|_| self.foreground && !model.paused)
        else {
            model.run = None;
            self.cancel.take();
            return;
        };
        if model.run.is_some() {
            return;
        }
        self.next_run += 1;
        let run = self.next_run;
        let sender = sender.clone();
        let mut quotes = model.quotes;
        let mut step = model.received;
        let (cancel, stop) = mpsc::channel();
        self.cancel = Some(cancel);
        model.run = Some(run);
        thread::spawn(move || {
            while let Err(mpsc::RecvTimeoutError::Timeout) =
                stop.recv_timeout(Duration::from_secs(1))
            {
                step += 1;
                quotes = quotes.next(step);
                #[cfg(feature = "charts")]
                {
                    quotes.timestamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                }
                match sender.try_send(Msg::QuoteBatch(run, quotes)) {
                    Ok(()) | Err(TrySendError::Full(_)) => {}
                    Err(TrySendError::Closed(_)) => break,
                }
            }
        });
    }
}

#[cfg(test)]
mod benchmark;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Gallery;
    use erosion_ui::{app::AppAdapter, runtime::Application, HostEvent};
    use std::sync::Arc;

    #[test]
    fn only_the_current_run_can_update_a_dashboard() {
        let mut app = AppAdapter::new(Gallery::new(None));
        app.attach(Arc::new(|| {}));
        app.update(HostEvent::Lifecycle { foreground: true });
        fn press(app: &mut AppAdapter<Gallery>, key: &str) {
            app.screen();
            app.update(HostEvent::Press { key: key.into() });
        }
        fn dashboard(app: &AppAdapter<Gallery>) -> &Dashboard {
            let Page::Monitor(model) = app.inner().nav.current() else {
                panic!("expected monitor")
            };
            model
        }
        fn quote(app: &mut AppAdapter<Gallery>, run: u64, quotes: Quotes) {
            assert!(app
                .inner()
                .feed
                .sender
                .as_ref()
                .unwrap()
                .try_send(Msg::QuoteBatch(run, quotes))
                .is_ok());
            app.deliver_message().unwrap();
        }
        press(&mut app, "monitor");
        let old = dashboard(&app).run.unwrap();
        let quotes = dashboard(&app).quotes.next(1);
        quote(&mut app, old, quotes);
        assert_eq!(dashboard(&app).received, 1);
        press(&mut app, "toggle-feed");
        quote(&mut app, old, quotes);
        press(&mut app, "toggle-feed");
        let resumed = dashboard(&app).run.unwrap();
        assert_ne!(old, resumed);
        quote(&mut app, old, quotes);
        assert_eq!(dashboard(&app).received, 1);
        quote(&mut app, resumed, quotes);
        assert_eq!(dashboard(&app).received, 2);
        app.update(HostEvent::Back);
        press(&mut app, "monitor");
        quote(&mut app, resumed, quotes);
        assert_eq!(dashboard(&app).received, 0);
    }
}
