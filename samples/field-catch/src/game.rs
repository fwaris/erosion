use erosion_ui::capabilities::{Coordinate, Fix};
use serde::{Deserialize, Serialize};

const EARTH_M: f64 = 6_371_000.0;
use crate::physics;
const MAX_BONUS_POINTS: u64 = 5;
const BONUS_WINDOW_MS: u64 = 30_000;
pub const WINDOW_MS: u64 = 60_000;
pub const RADIUS_M: f64 = 12.0;
pub const MAX_FIX_ACCURACY_M: f64 = 10.;

pub fn target(p: Coordinate, bearing: f64, distance: f64) -> Coordinate {
    let arc = distance / EARTH_M;
    let lat = p.latitude.to_radians();
    let angle = bearing.to_radians();
    let end = (lat.sin() * arc.cos() + lat.cos() * arc.sin() * angle.cos())
        .clamp(-1., 1.)
        .asin();
    let delta = (angle.sin() * arc.sin() * lat.cos()).atan2(arc.cos() - lat.sin() * end.sin());
    Coordinate {
        latitude: end.to_degrees(),
        longitude: (p.longitude + delta.to_degrees() + 180.).rem_euclid(360.) - 180.,
    }
}
/// Local east/north distances for the short throws used in Field Catch.
pub fn offsets(origin: Coordinate, point: Coordinate) -> [f64; 2] {
    let longitude = (point.longitude - origin.longitude + 180.).rem_euclid(360.) - 180.;
    [
        EARTH_M * longitude.to_radians() * origin.latitude.to_radians().cos(),
        EARTH_M * (point.latitude - origin.latitude).to_radians(),
    ]
}

pub fn distance(a: Coordinate, b: Coordinate) -> f64 {
    let half_lat = ((b.latitude - a.latitude).to_radians() / 2.).sin();
    let half_lon = ((b.longitude - a.longitude).to_radians() / 2.).sin();
    let h = half_lat.powi(2)
        + a.latitude.to_radians().cos() * b.latitude.to_radians().cos() * half_lon.powi(2);
    2. * EARTH_M * h.clamp(0., 1.).sqrt().asin()
}
pub fn usable(f: Fix, wall_ms: u64) -> bool {
    f.point.latitude.abs() <= 90.
        && f.point.longitude.abs() <= 180.
        && !f.reduced
        && (0.0..=MAX_FIX_ACCURACY_M).contains(&f.accuracy_m)
        && f.timestamp_ms <= wall_ms
        && wall_ms - f.timestamp_ms <= 5_000
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct TurnNumber(u8);
impl TryFrom<u8> for TurnNumber {
    type Error = &'static str;
    fn try_from(n: u8) -> Result<Self, Self::Error> {
        if (1..=6).contains(&n) {
            Ok(Self(n))
        } else {
            Err("turn must be 1 through 6")
        }
    }
}
impl From<TurnNumber> for u8 {
    fn from(n: TurnNumber) -> u8 {
        n.0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Player {
    Host,
    Guest,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scores {
    pub host: u8,
    pub guest: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Round {
    pub rules: physics::Rules,
    pub number: TurnNumber,
    pub caught: u8,
    pub points: Scores,
    pub attempt: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreparationReason {
    MatchStarted,
    NextTurnAfter(TurnOutcome),
    RetryingAfter(RetryReason),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnOutcome {
    Caught,
    Missed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetryReason {
    CatchCancelled,
    PlayInterrupted,
    NoUsableGpsDuringCatchWindow,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Field {
    pub rules: physics::Rules,
    pub origin: Coordinate,
    pub position: Coordinate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accuracy_m: Option<f64>,
    last_fix: u64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Aim {
    pub bearing: f64,
    pub power: f64,
}
impl Default for Aim {
    fn default() -> Self {
        Self {
            bearing: 0.,
            power: 0.,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Flight {
    pub aim: Aim,
    pub launched_at: u64,
    pub wind_seed: u64,
}
impl Field {
    pub fn spawn(self) -> Coordinate {
        target(self.origin, 0., 5.)
    }
    pub fn sample(self, flight: Flight, now: u64) -> (Coordinate, physics::Sample) {
        let sample = physics::sample(
            self.rules,
            flight.aim.power,
            flight.wind_seed,
            now.saturating_sub(flight.launched_at),
        );
        (
            target(
                self.spawn(),
                flight.aim.bearing + sample.drift.atan2(sample.distance).to_degrees(),
                sample.distance.hypot(sample.drift),
            ),
            sample,
        )
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Landing {
    pub landing: Coordinate,
    lands_at: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatchEvidence {
    NoUsableFix,
    OutsideOrUnconfirmed,
    OneInside,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Turn {
    Preparing(PreparationReason),
    Aiming {
        field: Field,
    },
    InFlight {
        field: Field,
        flight: Flight,
    },
    CatchWindow {
        field: Field,
        throw: Landing,
        evidence: CatchEvidence,
    },
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Match {
    Playing { round: Round, turn: Turn },
    Complete { caught: u8, points: Scores },
}
impl Default for Match {
    fn default() -> Self {
        Self::new(physics::Rules::default())
    }
}
impl Match {
    pub fn new(rules: physics::Rules) -> Self {
        Self::Playing {
            round: Round {
                rules,
                number: TurnNumber(1),
                caught: 0,
                points: Scores::default(),
                attempt: 1,
            },
            turn: Turn::Preparing(PreparationReason::MatchStarted),
        }
    }
}
impl Match {
    // Rebase launch to zero so the guest never compares clocks from two phones.
    pub fn snapshot(mut self, now: u64) -> (Self, u64) {
        let clock = match &mut self {
            Self::Playing {
                turn: Turn::InFlight { flight, .. },
                ..
            } => {
                let elapsed = now.saturating_sub(flight.launched_at);
                flight.launched_at = 0;
                elapsed
            }
            Self::Playing {
                turn: Turn::CatchWindow { throw, .. },
                ..
            } => {
                let elapsed = now.saturating_sub(throw.lands_at);
                throw.lands_at = 0;
                elapsed
            }
            _ => 0,
        };
        (self, clock)
    }
    pub fn number(self) -> u8 {
        match self {
            Self::Playing { round, .. } => round.number.0,
            Self::Complete { .. } => 6,
        }
    }
    pub fn attempt(self) -> u64 {
        match self {
            Self::Playing { round, .. } => round.attempt,
            Self::Complete { .. } => 0,
        }
    }
    pub fn score(self) -> u8 {
        match self {
            Self::Playing { round, .. } => round.caught,
            Self::Complete { caught, .. } => caught,
        }
    }
    pub fn scores(self) -> Scores {
        match self {
            Self::Playing { round, .. } => round.points,
            Self::Complete { points, .. } => points,
        }
    }
    pub fn points(self) -> u8 {
        let scores = self.scores();
        scores.host.saturating_add(scores.guest)
    }
    pub fn bonus(self, now: u64) -> Option<u8> {
        self.landing()
            .map(|throw| bonus_points(now.saturating_sub(throw.lands_at)))
    }
    pub fn thrower(self) -> Player {
        if self.number() % 2 == 1 {
            Player::Host
        } else {
            Player::Guest
        }
    }
    pub fn turn(self) -> Option<Turn> {
        match self {
            Self::Playing { turn, .. } => Some(turn),
            Self::Complete { .. } => None,
        }
    }
    pub fn field(self) -> Option<Field> {
        match self.turn()? {
            Turn::Aiming { field, .. }
            | Turn::InFlight { field, .. }
            | Turn::CatchWindow { field, .. } => Some(field),
            Turn::Preparing(_) => None,
        }
    }
    pub fn landing(self) -> Option<Landing> {
        match self.turn()? {
            Turn::CatchWindow { throw, .. } => Some(throw),
            _ => None,
        }
    }
    pub fn observed_after_landing(self, clock: u64, sample_age: u64) -> bool {
        self.landing().is_some_and(|t| {
            clock
                .checked_sub(t.lands_at)
                .is_some_and(|elapsed| sample_age <= elapsed)
        })
    }
    pub fn remaining(self, now: u64) -> u64 {
        match self.turn() {
            Some(Turn::CatchWindow { throw, .. }) => {
                throw.lands_at.saturating_add(WINDOW_MS).saturating_sub(now)
            }
            _ => 0,
        }
    }
    pub fn status(self) -> Option<&'static str> {
        use PreparationReason::*;
        Some(match self.turn() {
            Some(Turn::Preparing(reason)) => match reason {
                MatchStarted => "Waiting for the catcher to get ready.",
                NextTurnAfter(_) => return None,
                RetryingAfter(RetryReason::CatchCancelled) => {
                    "Catch cancelled. Choose a spot and ready up again."
                }
                RetryingAfter(RetryReason::PlayInterrupted) => {
                    "Interrupted turn. Choose a spot to resume."
                }
                RetryingAfter(RetryReason::NoUsableGpsDuringCatchWindow) => {
                    "Turn void: GPS unavailable."
                }
            },
            Some(Turn::InFlight { .. }) => "Ball in flight",
            Some(Turn::Aiming { .. } | Turn::CatchWindow { .. }) => return None,
            None => "Match complete",
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Action {
    ReadyAt {
        fix: Fix,
        sampled_at: u64,
    },
    PositionObserved {
        fix: Fix,
        sampled_at: u64,
        after_landing: bool,
    },
    ThrowBall(Aim),
    CancelCatch,
    Rematch,
}
pub enum MatchEvent {
    Player(Player, Action),
    ClockAdvanced,
    PlayInterrupted,
}

fn retry_attempt(mut round: Round, reason: RetryReason) -> Match {
    round.attempt += 1;
    Match::Playing {
        round,
        turn: Turn::Preparing(PreparationReason::RetryingAfter(reason)),
    }
}
fn bonus_points(elapsed: u64) -> u8 {
    BONUS_WINDOW_MS.saturating_sub(elapsed).div_ceil(BONUS_WINDOW_MS / MAX_BONUS_POINTS) as u8
}
fn finish_turn(mut round: Round, outcome: TurnOutcome, points: u8) -> Match {
    if round.number.0 % 2 == 1 {
        round.points.guest += points;
    } else {
        round.points.host += points;
    }
    round.caught += u8::from(outcome == TurnOutcome::Caught);
    match TurnNumber::try_from(round.number.0 + 1) {
        Ok(next) => {
            round.number = next;
            round.attempt = 1;
            Match::Playing {
                round,
                turn: Turn::Preparing(PreparationReason::NextTurnAfter(outcome)),
            }
        }
        Err(_) => Match::Complete {
            caught: round.caught,
            points: round.points,
        },
    }
}

/// Update the field for a newer sample, then judge it only during the catch window.
fn observe_position(
    round: Round,
    mut turn: Turn,
    fix: Fix,
    sampled_at: u64,
    after_landing: bool,
    now: u64,
) -> Match {
    let (field, window) = match &mut turn {
        Turn::Preparing(_) => return Match::Playing { round, turn },
        Turn::Aiming { field, .. } | Turn::InFlight { field, .. } => (field, None),
        Turn::CatchWindow {
            field,
            throw,
            evidence,
        } => (field, Some((throw, evidence))),
    };
    if fix.timestamp_ms <= field.last_fix {
        return Match::Playing { round, turn };
    }
    field.last_fix = fix.timestamp_ms;
    if !usable(fix, sampled_at) {
        field.accuracy_m = None;
        if let Some((_, evidence @ CatchEvidence::OneInside)) = window {
            *evidence = CatchEvidence::OutsideOrUnconfirmed;
        }
        return Match::Playing { round, turn };
    }
    field.position = fix.point;
    field.accuracy_m = Some(fix.accuracy_m);
    if let Some((throw, evidence)) = window {
        if after_landing && sampled_at - fix.timestamp_ms <= now - throw.lands_at {
            let inside = distance(fix.point, throw.landing) <= RADIUS_M;
            if inside && *evidence == CatchEvidence::OneInside {
                return finish_turn(
                    round,
                    TurnOutcome::Caught,
                    1 + bonus_points(now - throw.lands_at),
                );
            }
            *evidence = if inside {
                CatchEvidence::OneInside
            } else {
                CatchEvidence::OutsideOrUnconfirmed
            };
        }
    }
    Match::Playing { round, turn }
}

/// The host applies deadlines first, then an action belonging to this attempt.
pub fn step_match(state: Match, event: MatchEvent, now: u64) -> Match {
    let Match::Playing { round, mut turn } = state else {
        return state;
    };
    if let Turn::InFlight { field, flight } = turn {
        let (landing, sample) = field.sample(flight, now);
        if let Some(duration) = sample.touchdown_ms {
            let throw = Landing {
                landing,
                lands_at: flight.launched_at.saturating_add(duration),
            };
            turn = Turn::CatchWindow {
                field,
                throw,
                evidence: CatchEvidence::NoUsableFix,
            };
        }
    }
    if let Turn::CatchWindow {
        throw, evidence, ..
    } = turn
    {
        if now >= throw.lands_at.saturating_add(WINDOW_MS) {
            return if evidence == CatchEvidence::NoUsableFix {
                retry_attempt(round, RetryReason::NoUsableGpsDuringCatchWindow)
            } else {
                finish_turn(round, TurnOutcome::Missed, 0)
            };
        }
    }
    match event {
        MatchEvent::ClockAdvanced => {}
        MatchEvent::PlayInterrupted => return retry_attempt(round, RetryReason::PlayInterrupted),
        MatchEvent::Player(actor, action) => match action {
            Action::ReadyAt { fix, sampled_at }
                if actor != state.thrower()
                    && matches!(turn, Turn::Preparing(_))
                    && usable(fix, sampled_at) =>
            {
                let field = Field {
                    rules: round.rules,
                    origin: fix.point,
                    position: fix.point,
                    accuracy_m: Some(fix.accuracy_m),
                    last_fix: fix.timestamp_ms,
                };
                turn = Turn::Aiming { field };
            }
            Action::CancelCatch
                if actor != state.thrower() && !matches!(turn, Turn::Preparing(_)) =>
            {
                return retry_attempt(round, RetryReason::CatchCancelled)
            }
            Action::ThrowBall(aim)
                if actor == state.thrower() && aim.bearing.is_finite() && aim.power.is_finite() =>
            {
                if let Turn::Aiming { field, .. } = turn {
                    let aim = Aim {
                        bearing: aim.bearing.rem_euclid(360.),
                        power: aim.power.clamp(0., 1.),
                    };
                    turn = Turn::InFlight {
                        field,
                        flight: Flight {
                            aim,
                            launched_at: now,
                            wind_seed: physics::wind_seed(
                                now,
                                round.attempt ^ u64::from(round.number.0),
                            ),
                        },
                    };
                }
            }
            Action::PositionObserved {
                fix,
                sampled_at,
                after_landing,
            } if actor != state.thrower() => {
                return observe_position(round, turn, fix, sampled_at, after_landing, now);
            }
            _ => {}
        },
    }
    Match::Playing { round, turn }
}
