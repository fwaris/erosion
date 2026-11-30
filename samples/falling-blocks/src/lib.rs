mod view;
use erosion_ui::{
    app::ErosionApp,
    declarative::ViewScreen,
    design::{Point, PointerPhase},
    runtime::{persist, restore, Navigation, Routes, Transition},
    HostEvent,
};
use serde_json::{json, Value};
use std::path::PathBuf;

const W: usize = 10;
const H: usize = 20;
const COLORS: [&str; 7] = [
    "#55E5DA", "#FA9D70", "#80A8FF", "#EBC570", "#9AE684", "#C5A1FF", "#F582AA",
];
const SHAPES: [[(i8, i8); 4]; 7] = [
    [(-1, 0), (0, 0), (1, 0), (2, 0)],
    [(-1, -1), (-1, 0), (0, 0), (1, 0)],
    [(1, -1), (-1, 0), (0, 0), (1, 0)],
    [(0, 0), (1, 0), (0, 1), (1, 1)],
    [(0, -1), (1, -1), (-1, 0), (0, 0)],
    [(0, -1), (-1, 0), (0, 0), (1, 0)],
    [(-1, -1), (0, -1), (0, 0), (1, 0)],
];

#[derive(Clone, Copy)]
struct Piece {
    kind: u8,
    x: i8,
    y: i8,
    turns: u8,
}
impl Piece {
    fn cells(self) -> [(i8, i8); 4] {
        SHAPES[self.kind as usize].map(|(mut x, mut y)| {
            if self.kind != 3 {
                for _ in 0..self.turns {
                    (x, y) = (-y, x);
                }
            }
            (self.x + x, self.y + y)
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Playing,
    Paused,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Rotate,
    StepDown,
    HardDrop,
}

#[derive(Clone)]
pub enum Msg {
    StartGame,
    Restart,
    TogglePause,
    Move(Move),
    BoardPointer {
        phase: PointerPhase,
        point: Option<Point>,
    },
}

fn classify_swipe(start: Point, end: Point) -> Move {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    if dy > 24. && dy > dx.abs() {
        Move::HardDrop
    } else if dx < -14. {
        Move::Left
    } else if dx > 14. {
        Move::Right
    } else {
        Move::Rotate
    }
}

struct Game {
    board: [[u8; W]; H],
    falling: Piece,
    bag: Vec<u8>,
    seed: u64,
    score: u32,
    phase: Phase,
    last: Option<u64>,
    elapsed: u64,
}
impl Game {
    fn new(seed: u64) -> Self {
        let mut game = Self {
            board: [[0; W]; H],
            falling: Piece {
                kind: 0,
                x: 4,
                y: 1,
                turns: 0,
            },
            bag: vec![],
            seed,
            score: 0,
            phase: Phase::Playing,
            last: None,
            elapsed: 0,
        };
        game.spawn();
        game
    }
    fn spawn(&mut self) {
        if self.bag.is_empty() {
            self.bag = (0..7).collect();
            for i in (1..7).rev() {
                self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                self.bag.swap(i, ((self.seed >> 32) as usize) % (i + 1));
            }
        }
        self.falling = Piece {
            kind: self.bag.pop().unwrap(),
            x: 4,
            y: 1,
            turns: 0,
        };
        if !self.fits(self.falling) {
            self.phase = Phase::GameOver;
        }
    }
    fn fits(&self, piece: Piece) -> bool {
        piece.cells().into_iter().all(|(x, y)| {
            (0..W as i8).contains(&x)
                && y < H as i8
                && (y < 0 || self.board[y as usize][x as usize] == 0)
        })
    }
    fn shift(&mut self, x: i8, y: i8) -> bool {
        let next = Piece {
            x: self.falling.x + x,
            y: self.falling.y + y,
            ..self.falling
        };
        if self.fits(next) {
            self.falling = next;
            true
        } else {
            false
        }
    }
    fn rotate(&mut self) {
        for offset in [0, -1, 1] {
            let next = Piece {
                x: self.falling.x + offset,
                turns: (self.falling.turns + 1) % 4,
                ..self.falling
            };
            if self.fits(next) {
                self.falling = next;
                break;
            }
        }
    }
    fn land(&mut self) {
        if self.falling.cells().iter().any(|&(_, y)| y < 0) {
            self.phase = Phase::GameOver;
            return;
        }
        for (x, y) in self.falling.cells() {
            self.board[y as usize][x as usize] = self.falling.kind + 1;
        }
        let mut destination = H;
        for row in (0..H).rev() {
            if self.board[row].contains(&0) {
                destination -= 1;
                self.board[destination] = self.board[row];
            }
        }
        self.board[..destination].fill([0; W]);
        self.score += [0, 100, 300, 500, 800][destination.min(4)];
        self.spawn();
    }
    fn step(&mut self) {
        if !self.shift(0, 1) {
            self.land();
        }
    }
    fn apply_move(&mut self, movement: Move) {
        if self.phase != Phase::Playing {
            return;
        }
        match movement {
            Move::Left => {
                self.shift(-1, 0);
            }
            Move::Right => {
                self.shift(1, 0);
            }
            Move::Rotate => self.rotate(),
            Move::StepDown => self.step(),
            Move::HardDrop => {
                while self.shift(0, 1) {}
                self.land();
            }
        }
    }
    fn set_phase(&mut self, phase: Phase) {
        self.phase = phase;
        self.last = None;
        self.elapsed = 0;
    }
    fn tick(&mut self, millis: u64) {
        if self.phase != Phase::Playing {
            return;
        }
        if let Some(last) = self.last.replace(millis) {
            self.elapsed += millis.saturating_sub(last).min(1400);
        }
        while self.elapsed >= 700 && self.phase == Phase::Playing {
            self.elapsed -= 700;
            self.step();
        }
    }
}

enum Page {
    Lobby,
    Play(Box<Play>),
}

struct Play {
    game: Game,
    origin: Option<Point>,
}

impl Play {
    fn new(seed: u64) -> Self {
        Self { game: Game::new(seed), origin: None }
    }

    fn message(&mut self, msg: Msg) {
        match msg {
            Msg::StartGame | Msg::Restart => {}
            Msg::Move(movement) => self.game.apply_move(movement),
            Msg::TogglePause => {
                self.origin = None;
                match self.game.phase {
                    Phase::Playing => self.game.set_phase(Phase::Paused),
                    Phase::Paused => self.game.set_phase(Phase::Playing),
                    Phase::GameOver => {}
                }
            }
            Msg::BoardPointer { phase, point } => match phase {
                PointerPhase::Begin => self.origin = point,
                PointerPhase::End => {
                    if let (Some(start), Some(end)) = (self.origin.take(), point) {
                        self.game.apply_move(classify_swipe(start, end));
                    }
                }
                PointerPhase::Cancel => self.origin = None,
                PointerPhase::Move => {}
            },
        }
    }
}

pub struct FallingBlocks {
    nav: Routes<Page>,
    seed: u64,
    file: PathBuf,
    high: u32,
}

impl FallingBlocks {
    pub fn new(dir: PathBuf) -> Self {
        let file = dir.join("high-score.json");
        Self { nav: Routes::new(Page::Lobby), seed: 17, high: restore(&file), file }
    }

    fn message(&mut self, msg: Msg) {
        match (self.nav.current_mut(), msg) {
            (Page::Lobby, Msg::StartGame) => {
                self.seed += 1;
                self.nav.push_with_transition(Page::Play(Box::new(Play::new(self.seed))), Transition::Fade);
            }
            (Page::Play(play), Msg::Restart) => {
                self.seed += 1;
                **play = Play::new(self.seed);
            }
            (Page::Play(play), msg) => play.message(msg),
            _ => {}
        }
    }
}
impl ErosionApp for FallingBlocks {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) {
        self.message(msg);
        self.record_high_score();
    }

    fn view(&self) -> ViewScreen<Msg> {
        FallingBlocks::view(self)
    }

    fn uses_clock(&self) -> bool {
        matches!(self.nav.current(), Page::Play(_))
    }
    fn navigation(&self) -> Navigation {
        self.nav.navigation()
    }
    fn snapshot(&self) -> Value {
        json!({"version":1})
    }
    fn on_host_event(&mut self, event: HostEvent) {
        match (event, self.nav.current_mut()) {
            (HostEvent::Back, _) => self.nav.pop(),
            (HostEvent::Tick { millis }, Page::Play(play)) => play.game.tick(millis),
            (HostEvent::Lifecycle { foreground: false }, Page::Play(play)) => {
                if play.game.phase == Phase::Playing {
                    play.game.set_phase(Phase::Paused);
                }
                play.origin = None;
            }
            _ => {}
        }
        self.record_high_score();
    }
}

impl FallingBlocks {
    fn record_high_score(&mut self) {
        let Page::Play(play) = self.nav.current() else { return };
        if play.game.score > self.high {
            self.high = play.game.score;
            let _ = persist(&self.file, &self.high);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_bag_board_and_timing() {
        let mut a = Game::new(31);
        let mut b = Game::new(31);
        for ms in (0..10000).step_by(100) {
            for game in [&mut a, &mut b] {
                game.tick(ms);
                if ms % 900 == 0 && game.phase == Phase::Playing {
                    game.rotate();
                    while game.shift(0, 1) {}
                    game.land();
                }
            }
        }
        assert_eq!(a.board, b.board);
        assert_eq!(a.score, b.score);
        assert!(a.board.iter().flatten().any(|&x| x > 0));
    }
    #[test]
    fn clears_two_rows_and_rejects_wall_collision() {
        let mut game = Game::new(17);
        game.falling = Piece {
            kind: 3,
            x: 0,
            y: 18,
            turns: 0,
        };
        assert!(!game.shift(-1, 0));
        for row in &mut game.board[18..] {
            row[2..].fill(1);
        }
        game.land();
        assert_eq!(game.score, 300);
        assert_eq!(game.board, [[0; W]; H]);
    }

    #[test]
    fn saves_high_score_from_player_moves_and_clock_ticks() {
        for tick in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let mut app = FallingBlocks::new(directory.path().into());
            app.update(Msg::StartGame);
            let Page::Play(play) = app.nav.current_mut() else { panic!("expected game") };
            play.game.falling = Piece { kind: 3, x: 0, y: 18, turns: 0 };
            for row in &mut play.game.board[18..] {
                row[2..].fill(1);
            }
            if tick {
                app.on_host_event(HostEvent::Tick { millis: 0 });
                app.on_host_event(HostEvent::Tick { millis: 700 });
            } else {
                app.update(Msg::Move(Move::HardDrop));
            }
            assert_eq!(FallingBlocks::new(directory.path().into()).high, 300);
        }
    }

    #[test]
    fn gestures_use_board_coordinates_and_preserve_drop_precedence() {
        let start = Point { x: 40., y: 40. };
        for (dx, dy, expected) in [
            (0., 0., Move::Rotate),
            (-15., 0., Move::Left),
            (15., 25., Move::HardDrop),
            (25., 25., Move::Right),
            (14., 24., Move::Rotate),
        ] {
            assert_eq!(
                classify_swipe(
                    start,
                    Point {
                        x: start.x + dx,
                        y: start.y + dy
                    }
                ),
                expected
            );
        }
    }

    #[test]
    fn mounted_buttons_and_board_follow_the_same_game_rules() {
        use erosion_ui::{app::AppAdapter, runtime::Application};
        let app =
            FallingBlocks::new(std::env::temp_dir().join("erosion-falling-blocks-input-test"));
        let mut app = AppAdapter::new(app);
        let press = |key: &str| HostEvent::Press { key: key.into() };
        let pointer = |phase, x| HostEvent::Pointer {
            key: "board".into(),
            phase,
            points: vec![Point { x, y: 32. }],
        };
        app.screen();
        app.update(press("play"));
        assert!(app.screen().busy);
        fn game(app: &AppAdapter<FallingBlocks>) -> &Game {
            let Page::Play(play) = app.inner().nav.current() else { panic!("expected game") };
            &play.game
        }
        let x = game(&app).falling.x;
        app.update(press("left"));
        assert_eq!(game(&app).falling.x, x - 1);
        app.update(pointer(PointerPhase::Begin, 25.));
        app.update(pointer(PointerPhase::End, 50.));
        assert_eq!(game(&app).falling.x, x);
        app.update(pointer(PointerPhase::Begin, 25.));
        app.update(pointer(PointerPhase::Cancel, 25.));
        app.update(pointer(PointerPhase::End, 50.));
        assert_eq!(game(&app).falling.x, x);
        app.update(HostEvent::Lifecycle { foreground: false });
        assert!(!app.screen().busy);
        app.update(press("left"));
        assert_eq!(game(&app).falling.x, x);
        app.update(press("pause"));
        assert!(app.screen().busy);
        let mut blocks = app.into_inner();
        let Page::Play(play) = blocks.nav.current_mut() else { panic!("expected game") };
        play.game.phase = Phase::GameOver;
        let mut app = AppAdapter::new(blocks);
        app.screen();
        app.update(press("pause"));
        assert_eq!(game(&app).phase, Phase::GameOver);
        app.update(press("restart"));
        assert!(app.screen().busy);
        app.update(HostEvent::Back);
        assert!(!app.screen().busy);
        app.update(press("left"));
        assert!(matches!(app.inner().nav.current(), Page::Lobby));
        assert!(!app.inner().uses_clock());
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
erosion_native_host::export_app!("falling-blocks", |directory, _snapshot| Ok(Box::new(
    erosion_ui::app::AppAdapter::new(FallingBlocks::new(directory))
)));
