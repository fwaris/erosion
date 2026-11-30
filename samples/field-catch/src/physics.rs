// Keep the trajectory compact enough for a playing field. Its time and
// height are tuned independently so the catcher has time to follow the ball.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub distance: f64,
    pub drift: f64,
    pub height: f64,
    pub touchdown_ms: Option<u64>,
}

pub fn duration_ms(power: f64) -> u64 {
    8_000 + (2_000. * power.clamp(0., 1.)).round() as u64
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KickRange { #[default] Short, Medium, Long }
impl KickRange {
    pub fn metres(self) -> u32 {
        match self { Self::Short => 30, Self::Medium => 60, Self::Long => 100 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Wind { None, Light, #[default] Moderate, Strong }
impl Wind {
    pub fn scale(self) -> f64 {
        match self { Self::None => 0., Self::Light => 0.5, Self::Moderate => 1., Self::Strong => 1.5 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rules { pub range: KickRange, pub wind: Wind }
impl Rules {
    pub fn distance(self, power: f64) -> f64 {
        15. + (f64::from(self.range.metres()) - 15.) * power.clamp(0., 1.)
    }
}

pub fn sample(rules: Rules, power: f64, wind_seed: u64, elapsed_ms: u64) -> Sample {
    let power = power.clamp(0., 1.);
    let duration = duration_ms(power);
    let t = elapsed_ms.min(duration) as f64 / duration as f64;
    let drift = rules.wind.scale() * (gust(wind_seed, 0.15, t) + gust(wind_seed.rotate_right(13), 0.52, t));
    let forward = rules.distance(power) * t * (1.25 - 0.25 * t);
    // Bound the ground distance from the kick even when a gust pushes sideways.
    let scale = (f64::from(rules.range.metres()) / forward.hypot(drift)).min(1.);
    Sample {
        distance: forward * scale,
        drift: drift * scale,
        height: (10. + 5. * power) * 4. * t * (1. - t),
        touchdown_ms: (elapsed_ms >= duration).then_some(duration),
    }
}

// Smooth gusts push the ball sideways and leave it displaced at touchdown.
fn gust(seed: u64, start: f64, t: f64) -> f64 {
    let direction = if seed & 1 == 0 { 1. } else { -1. };
    let strength = 2. + ((seed >> 1) & 0xff) as f64 / 255. * 5.;
    let progress = ((t - start) / 0.4).clamp(0., 1.);
    direction * strength * progress * progress * (3. - 2. * progress)
}

pub fn wind_seed(time: u64, attempt: u64) -> u64 {
    let bits = time ^ attempt.rotate_left(17);
    let mixed = (bits ^ (bits >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d049bb133111eb);
    mixed ^ (mixed >> 31)
}
