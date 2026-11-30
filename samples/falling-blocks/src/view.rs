use super::*;
use erosion_ui::{
    declarative::{button, canvas, row, screen, text, Canvas, ViewNode, ViewScreen},
    design::{Draw, Role},
    view,
    widgets::ViewModifiers,
};

impl FallingBlocks {
    pub(super) fn view(&self) -> ViewScreen<Msg> {
        let page = self.nav.current();
        view! {
            screen("Falling Blocks").busy(matches!(page, Page::Play(play) if play.game.phase == Phase::Playing)) {
                match page {
                    Page::Lobby => {
                        text("title", "Falling Blocks", Role::Title);
                        text("subtitle", "Stack pieces and clear full rows.", Role::Secondary);
                        text("best", format!("Best score: {}", self.high), Role::Body);
                        button("play", "Start game").on_press(Msg::StartGame);
                    }
                    Page::Play(play) => {
                        let phase = play.game.phase;
                        text("score", format!("Score {}  Â·  Best {}", play.game.score, self.high), Role::Accent);
                        text("state", phase.status(), Role::Secondary);
                        board_canvas(&play.game);
                        row("move") {
                            button("left", "Left").on_press(Msg::Move(Move::Left));
                            button("rotate", "Rotate").on_press(Msg::Move(Move::Rotate));
                            button("right", "Right").on_press(Msg::Move(Move::Right));
                        }
                        row("drop_row") {
                            button("down", "Down").on_press(Msg::Move(Move::StepDown));
                            button("drop", "Drop").on_press(Msg::Move(Move::HardDrop));
                            button("pause", if phase == Phase::Paused { "Resume" } else { "Pause" })
                                .enabled(phase != Phase::GameOver).on_press(Msg::TogglePause);
                            button("restart", "Restart").on_press(Msg::Restart);
                        }
                    }
                }
            }
        }
    }
}

impl Phase {
    fn status(self) -> &'static str {
        match self {
            Self::Playing => "Tap to rotate. Swipe to move or drop.",
            Self::Paused => "Paused",
            Self::GameOver => "Game over",
        }
    }
}

fn board_canvas(game: &Game) -> ViewNode<Msg, Canvas> {
    let mut shapes = vec![Draw::Rect {
        x: 0.,
        y: 0.,
        width: 100.,
        height: 200.,
        color: "#242D2A".into(),
    }];
    for (y, line) in game.board.iter().enumerate() {
        for (x, &cell) in line.iter().enumerate() {
            shapes.push(tile(
                x as i8,
                y as i8,
                if cell == 0 {
                    "#303B36"
                } else {
                    COLORS[cell as usize - 1]
                },
            ));
        }
    }
    if game.phase != Phase::GameOver {
        for (x, y) in game.falling.cells() {
            if y >= 0 {
                shapes.push(tile(x, y, COLORS[game.falling.kind as usize]));
            }
        }
    }

    canvas("board", 100, 200).label("Falling blocks board").shapes(shapes)
    .flexible()
    .height(260)
    .on_pointer_endpoints(|phase, points| {
        let point = match phase {
            PointerPhase::Begin => points.first(),
            _ => points.last(),
        }
        .copied();
        Msg::BoardPointer { phase, point }
    })
}
fn tile(x: i8, y: i8, color: &str) -> Draw {
    Draw::Rect {
        x: x as f32 * 10. + 0.6,
        y: y as f32 * 10. + 0.6,
        width: 8.8,
        height: 8.8,
        color: color.into(),
    }
}
