use super::*;
use crate::scene::{field_scene, FieldScene};
use erosion_ui::{declarative::*, design::{Colors, Corner, Style, SurfaceColor, Theme}, view, widgets::ViewModifiers};

const FIELD_THEME: Theme = Theme {
    light: Colors { background: "#F4EFDF", surface: "#E6EDDE", text: "#15382A", secondary: "#3C5845", accent: "#B63F20", error: "#972E25" },
    dark: Colors { background: "#192D25", surface: "#284335", text: "#FCF6E4", secondary: "#CDDDC8", accent: "#FF916A", error: "#FFA399" },
};


const CATCHER_BADGE: erosion_ui::design::TitleBadge = erosion_ui::design::TitleBadge {
    asset: "baseball_glove",
    label: "Catcher",
};

impl Model {
    pub(super) fn view(&self) -> ViewScreen<Msg> {
        if let Page::Terms(entry) = self.nav.current() {
            return terms_screen(*entry);
        }
        if let Page::Join(draft) = self.nav.current() {
            return self.join_sheet_view(draft);
        }
        if self.nav.current() == &Page::Rules {
            return rules_sheet();
        }
        let playing_turn = self.connected() && self.game.turn().is_some();
        let badge = playing_turn.then(|| if self.throwing() {
            erosion_ui::design::TitleBadge { asset: "kicking_shoe", label: "Kicker" }
        } else { CATCHER_BADGE });
        view! {
            screen("Field Catch").title_badge(badge).theme(FIELD_THEME).content_layout(0, 0).busy(self.active()) {
                toolbar {
                    if !self.active() {
                        toolbar_item("rules", "Game rules", "book")
                            .hint((!self.rules_opened).then(|| Bubble::new("How to play")))
                            .on_press(Msg::OpenRules);
                    }
                    if self.room == Room::Playing && !self.background {
                        let (label, icon) = if self.mic { ("Mute mic", "mic") } else { ("Unmute mic", "mic_muted") };
                        toolbar_item("mic", label, icon)
                            .enabled(!self.media_pending && !matches!(self.ar, ArMode::Preparing { .. }))
                            .on_press(Msg::ToggleMic);
                        if self.peer_calls {
                            toolbar_item("video-call", "Video call", "video_camera")
                                .enabled(self.call == Call::Idle)
                                .on_press(Msg::VideoCall);
                        }
                        toolbar_item("field-menu", "Field options", "ellipsis").on_press(Msg::ToggleFieldMenu);
                    }
                }
                if self.host && self.room == Room::WaitingForPartner {
                    scroll("field-setup").flexible() {
                        self.field_header();
                        self.preview_map().height(180);
                    }
                } else if self.active() {
                    if self.room != Room::Playing || self.field_menu { self.field_header(); }
                    if self.connected() && self.room != Room::Interrupted {
                        let clock = self.game_clock();
                        if let Some(bonus) = self.game.bonus(clock) {
                            catch_timers(self.game.remaining(clock).div_ceil(1000), bonus);
                        }
                        let scores = self.game.scores();
                        let (yours, partner) = if self.host { (scores.host, scores.guest) } else { (scores.guest, scores.host) };
                        column("scoreboard").padding(8) {
                            text("round", format!("Turn {} of 6 · {} caught", self.game.number(), self.game.score()), Role::Secondary)
                                .feedback(self.score_feedback, erosion_ui::design::Feedback::Pulse);
                            row("player-scores") {
                                text("your-score", format!("You {yours}"), Role::Accent);
                                text("partner-score", format!("Partner {partner}"), Role::Body);
                            }
                        }
                        if let Some(instruction) = self.game.status() {
                            text("game", instruction, Role::Body).padding(4);
                        }
                        if self.throwing() && matches!(self.game.turn(), Some(Turn::Preparing(_))) {
                            column("kicker-wait").padding((12, 8)).rounded(8)
                                .background(SurfaceColor { light: "#FFE5A6", dark: "#514328" }) {
                                text("kicker-wait-title", "You’re the kicker", Role::Title);
                                text("kicker-wait-detail", "You can aim once your partner taps “Ready to catch”.", Role::Body);
                            }
                        }
                        if self.throwing() && matches!(self.game.turn(), Some(Turn::Aiming { .. })) {
                            text("aim", joystick::readout(self.bearing, self.power), Role::Accent).padding(4);
                        }
                        if self.game.turn().is_some() {
                            let (label, accuracy) = self.gps_precision();
                            if let Some(metres) = accuracy {
                                flow("gps-reading", 4).padding(4) {
                                    text("gps-accuracy", label, Role::Secondary);
                                    text("gps-value", format!("±{metres:.1} m"), Role::Accent);
                                }
                            } else {
                                text("gps-accuracy", label, Role::Secondary).padding(4);
                            }
                        }
                        if let Some(field) = self.game.field() {
                            self.playing_field(field_scene(self, field));
                        } else {
                            overlay("playfield").flexible() {
                                self.preview_map();
                                self.role_flash();
                            }
                        }
                        match self.game.turn() {
                            None => { button("rematch", "Play again").on_press(Msg::Rematch); }
                            Some(turn) if !self.throwing() => { self.catcher_controls(turn); }
                            _ => {}
                        }
                    } else { self.preview_map(); }
                } else {
                    text("match-format", "Two players · Six turns", Role::Secondary).padding(8);
                    self.preview_map();
                    column("entry").padding(8) {
                        lobby();
                        button("review-terms", "Player terms").on_press(Msg::ReviewTerms);
                    }
                }
                if !self.status.is_empty() && (!self.connected() || self.room == Room::Interrupted || self.field_menu) {
                    text("status", &self.status, Role::Secondary).padding(4);
                }
            }
        }
    }

    #[cfg(test)]
    pub(super) fn screen(&self) -> Screen {
        self.view().into_parts().0
    }

    pub(super) fn can_join(&self) -> bool {
        !self.active() && matches!(self.nav.current(), Page::Join(draft) if invite::broker_code(draft).is_some())
    }

    fn join_sheet_view(&self, draft: &str) -> ViewScreen<Msg> {
        view! {
            screen("Join a Field").theme(FIELD_THEME).busy(self.active()) {
                submit_field("code", "Field code", draft)
                    .on_input(Msg::InviteEdited)
                    .on_submit(Msg::JoinField);
                if !self.status.is_empty() {
                    text("join-status", &self.status, Role::Secondary);
                }
                button("join", "Join Field").enabled(self.can_join()).on_press(Msg::JoinField);
                button("cancel-join", "Cancel").on_press(Msg::DismissJoin);
            }
        }
    }

    pub(super) fn gps_precision(&self) -> (&str, Option<f64>) {
        if let Some(field) = self.game.field() {
            return match field.accuracy_m {
                Some(m) => ("Catcher GPS", Some(m)),
                None => ("Catcher GPS uncertain · last known position", None),
            };
        }
        if self.throwing() {
            return ("Catcher GPS · waiting for catcher", None);
        }
        match self.location {
            LocationSharing::Acquiring { accuracy_m, .. } => (&self.status, accuracy_m),
            LocationSharing::Unavailable => ("GPS unavailable · check location permissions", None),
            LocationSharing::Tracking { fix, .. } => ("Catcher GPS", Some(fix.accuracy_m)),
            LocationSharing::Off => ("GPS starts when you tap Ready to catch", None),
        }
    }

    fn field_header(&self) -> Fragment<Msg> {
        view! {
            fragment() {
                let leave = button("leave", "Leave").padding(12).on_press(Msg::Leave);
                if self.entered() {
                    row("field-header") {
                        from_node(Control::CopyField {
                            label: "Field".into(), value: self.invite_phrase.clone(),
                            copied: self.copy_feedback == "Field code copied.",
                        }.key("copy-room")).accessibility_hint("Copy Field code")
                            .flexible().surface().rounded(8).padding(8).height(48).on_press(Msg::CopyCode);
                        leave;
                    }
                    if self.host && self.room == Room::WaitingForPartner {
                        let distances = [30, 60, 100].map(|id| erosion_ui::Item { id, label: format!("{id} m") }).into();
                        dropdown("max-distance", "Maximum kick distance", distances, self.field_rules.range.metres())
                            .on_pick(Msg::SetRange);
                        if self.field_rules.range == physics::KickRange::Long {
                            text("long-range-warning", "100 m is a long walk. If a catch would require running, choose a shorter distance or skip the catch.", Role::Accent).padding(4);
                        }
                        let gusts = ["None", "Light", "Moderate", "Strong"].into_iter().enumerate()
                            .map(|(id, label)| erosion_ui::Item { id: id as u32, label: label.into() }).collect();
                        dropdown("wind-gusts", "Wind gusts", gusts, self.field_rules.wind as u32)
                            .on_pick(Msg::SetWind);
                    }
                    if self.copy_feedback.starts_with("Couldn") {
                        text("copy-feedback", &self.copy_feedback, Role::Secondary);
                    }
                } else {
                    leave;
                }
            }
        }
    }

    fn role_flash(&self) -> Fragment<Msg> {
        use erosion_ui::design::{Presence, PresenceEffect::{Fade, SlowFade}};
        view! {
            fragment() {
                if self.now < self.role_flash_until && self.game.turn().is_some() {
                    let (asset, label) = if self.throwing() {
                        ("kicking_shoe", "Your turn to kick")
                    } else {
                        (CATCHER_BADGE.asset, "Your turn to catch")
                    };
                    from_node(erosion_ui::widgets::image("role-flash", label, asset))
                        .anchored(Corner::Center, 120, 120, 0)
                        .presence(Presence { enter: Some(Fade), exit: Some(SlowFade) });
                }
            }
        }
    }

    fn playing_field(&self, scene: FieldScene) -> Fragment<Msg> {
        view! {
            fragment() {
                match self.ar {
                    ArMode::Map => {
                        let watching = self.throwing() && self.peer_ar && self.call == Call::Idle;
                        if watching { text("ar-live", "Catcher’s AR view", Role::Accent); }
                        overlay("playfield").flexible() {
                            if watching {
                                from_node(Control::RtcVideo { local: false }.key("catcher-ar"));
                            } else {
                                map("field", scene.map).on_map_idle(Msg::MapMoved).on_map_heading(Msg::MapHeading);
                                icon_button("center", "Recenter", "recenter")
                                    .anchored(Corner::TopRight, 56, 56, 8).on_press(Msg::Recenter);
                            }
                            if let Some(status) = scene.status {
                                text("ball-state", status, Role::Body).surface().padding(8).rounded(8)
                                    .anchored(Corner::TopLeft, 220, 62, 8);
                            }
                            if self.throwing() && matches!(self.game.turn(), Some(Turn::Aiming { .. })) {
                                joystick::strip(self.bearing - self.map_heading, self.power, self.tilt_enabled);
                            }
                            if !self.throwing() && self.location.fix().is_some() {
                                button("view-ar", "View in AR").rounded(24)
                                    .anchored(Corner::BottomRight, 168, 52, 16).on_press(Msg::ViewAr);
                            }
                            self.role_flash();
                        }
                        if !watching && (scene.distance.is_none() || self.field_menu) { text("range-rings", "Range rings · 10 / 25 / 50 m", Role::Secondary); }
                    }
                    _ => {
                        if let Some(status) = scene.status { text("ball-state", status, Role::Secondary); }
                        row("ar-actions").padding(4) {
                            button("map-view", "Back to map").on_press(Msg::BackToMap);
                            button("share-ar", if self.share_ar { "Stop sharing" } else { "Share AR" })
                                .enabled(matches!(self.ar, ArMode::Viewing { .. }) && self.call == Call::Idle && scene.ar.is_some())
                                .accessibility_hint("Share or stop sharing your AR view with the kicker.")
                                .on_press(Msg::ToggleArShare);
                        }
                        if matches!(self.ar, ArMode::Preparing { .. }) {
                            text("handoff", "Preparing rear camera…", Role::Secondary);
                        } else if let Some(surface) = scene.ar {
                            field_catch_ar::field_view("ar-field", surface).flexible();
                        }
                    }
                }
                if let Some(distance) = scene.distance {
                    text("distance", distance, Role::Secondary);
                }
            }
        }
    }

    fn catcher_controls(&self, turn: Turn) -> Fragment<Msg> {
        view! {
            fragment() {
                if matches!(turn, Turn::Preparing(_)) {
                    column("ready-panel").padding(10) {
                        text("open-space", "Walk in open space. Stop to check your screen.", Role::Secondary);
                        button("ready", "Ready to catch").icon("✓").height(56).rounded(14)
                            .enabled(self.location.request().is_none())
                            .accessibility_hint("Shares your location with your partner for this catch.").on_press(Msg::Ready);
                    }
                } else {
                    button("cancel-catch", "Skip unsafe catch").accessibility_hint("Retry this turn and keep both scores").on_press(Msg::CancelCatch);
                }
            }
        }
    }

    fn preview_map(&self) -> ViewNode<Msg, Map> {
        let viewport = self.viewport.unwrap_or(Viewport {
            center: Coordinate {
                latitude: 37.7694,
                longitude: -122.4862,
            },
            zoom: 14.,
        });
        map("preview-map",
            erosion_ui::map::Map {
                center: viewport.center,
                zoom: viewport.zoom,
                recenter: 0,
                pins: vec![],
                overlays: vec![],
            },
        )
        .flexible()
        .on_map_idle(Msg::MapMoved)
    }
}

fn catch_timers(seconds: u64, bonus: u8) -> erosion_ui::Node {
    use erosion_ui::widgets::{column, row, text};
    let readout = |key, label, value| {
        let ink = Some(SurfaceColor { light: "#FCF4DC", dark: "#FCF4DC" });
        column(&format!("{key}-group"), vec![
            text(&format!("{key}-label"), label, Role::Body)
                .styled(Style { role: Role::Body, text_color: ink, ..Style::default() }),
            text(key, value, Role::Title)
                .styled(Style { role: Role::Title, text_color: ink, ..Style::default() }),
        ]).flexible()
    };
    row("catch-timers", vec![
        readout("catch-time", "Time to catch", format!("{}:{:02}", seconds / 60, seconds % 60)),
        readout("catch-countdown", "Speed bonus", format!("+{bonus} pts")),
    ]).styled(Style {
        padding: 8,
        surface_color: Some(SurfaceColor { light: "#193F30", dark: "#243E32" }),
        ..Style::default()
    })
}

fn terms_screen(entry: Entry) -> ViewScreen<Msg> {
    view! {
        screen("Field Catch player terms").theme(FIELD_THEME) {
            scroll("terms-scroll").flexible() {
                column("terms-copy").padding(12) {
                    text("terms-version", format!("Effective {TERMS_VERSION}"), Role::Secondary);
                    if cfg!(target_os = "android") {
                        text("ar-services", "The Android AR view uses Google Play Services for AR (ARCore). Google processes service data under the Google Privacy Policy: https://policies.google.com/privacy", Role::Body).padding(4);
                    }
                    for (i, line) in include_str!("../EULA.md").lines().filter(|line| !line.is_empty()).enumerate() {
                        let (label, role) = match line.strip_prefix("## ") {
                            Some(heading) => (heading, Role::Title),
                            None => (line, Role::Body),
                        };
                        text(&format!("terms-{i}"), label, role).padding(4);
                    }
                }
            }
            if entry != Entry::Review {
                button("accept-terms", "I agree").on_press(Msg::AcceptTerms);
            }
            button("close-terms", "Back").on_press(Msg::CloseTerms);
        }
    }
}

fn rules_sheet() -> ViewScreen<Msg> {
    view! {
        screen("Game rules").theme(FIELD_THEME) {
            scroll("rules-scroll").flexible() {
                column("rules-copy") {
                    text("concept-heading", "How to play", Role::Title);
                    text("concept", "Field Catch is an outdoor game for two people with phones. You kick a virtual ball on a shared map. Your partner catches it by walking to the place it lands in the real world.", Role::Body);
                    text("setup", "Find a clear, open space together. One player taps Create a Field and shares the code. The other taps Join a Field and enters it.", Role::Body);
                    text("objective", "The catcher taps Ready to catch, then the kicker aims and kicks. After each turn you swap jobs. See how many catches you can make together in six turns.", Role::Body);
                    row("catcher-heading") {
                        erosion_ui::widgets::image("catcher-glove", "Baseball glove", CATCHER_BADGE.asset).height(28);
                        text("catcher", "Catcher", Role::Title).flexible();
                    }
                    text("catcher-rule", "Find open space and tap Ready to catch. When the ball lands, walk within 12 metres of the flag. Two accurate GPS readings inside the zone register the catch. Tap Skip unsafe catch to retry without losing points.", Role::Body);
                    text("kicker", "👟 Kicker", Role::Title);
                    text("kicker-rule", "Drag the puck to aim. Drag farther for more power, then tap Kick. The creator sets the maximum kick distance and wind strength. Gusts can push the ball sideways.", Role::Body);
                    text("scoring", "Beat the clock", Role::Title);
                    text("scoring-rule", "You have 60 seconds from landing. The catcher earns 1 point plus up to 5 bonus points in the first 30 seconds. The bonus drops by 1 every 6 seconds. A miss earns 0.", Role::Body);
                }
            }
            button("dismiss-rules", "Done").on_press(Msg::DismissRules);
        }
    }
}

fn lobby() -> Fragment<Msg> {
    view! {
        fragment() {
            for (key, label, subtitle, icon, action) in [
                ("create", "Create a Field", "Get a code to share", "＋", Msg::Create),
                ("open-join", "Join a Field", "Enter your partner’s code", "↪", Msg::OpenJoin),
            ] {
                from_node(Control::ActionCard { label: label.into(), subtitle: subtitle.into(), icon }.key(key))
                    .surface().rounded(12).padding(16).on_press(action);
            }
        }
    }
}
