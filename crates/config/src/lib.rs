//! Shared settings for the verification app and the future resident app.
//!
//! This crate is intentionally OS-independent so the same configuration
//! types can be reused when the shell changes from a normal window to a
//! tray-resident overlay.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Game,
    Video,
}

impl Mode {
    pub fn default_denoise_level(self) -> DenoiseLevel {
        match self {
            Mode::Game => DenoiseLevel::Level2,
            Mode::Video => DenoiseLevel::Level3,
        }
    }
}

/// Denoise strength in five steps. On/off is a separate toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DenoiseLevel {
    Level1,
    Level2,
    Level3,
    Level4,
    Level5,
}

impl DenoiseLevel {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Level1 => 1,
            Self::Level2 => 2,
            Self::Level3 => 3,
            Self::Level4 => 4,
            Self::Level5 => 5,
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            1 => Self::Level1,
            2 => Self::Level2,
            3 => Self::Level3,
            4 => Self::Level4,
            5 => Self::Level5,
            _ => return None,
        })
    }

    /// Condition-input value for an integrated denoise + upscale model.
    pub fn strength(self) -> f32 {
        self.as_u8() as f32 / 5.0
    }

    /// Real-CUGAN up2x weight variant for this level (M1 decision).
    /// Lv1=no-denoise, Lv2=conservative, Lv3=denoise1x,
    /// Lv4=denoise2x, Lv5=denoise3x. Denoise off uses Lv1.
    pub fn real_cugan_variant(self) -> &'static str {
        match self {
            Self::Level1 => "no-denoise",
            Self::Level2 => "conservative",
            Self::Level3 => "denoise1x",
            Self::Level4 => "denoise2x",
            Self::Level5 => "denoise3x",
        }
    }

    pub fn next(self) -> Self {
        Self::from_u8(self.as_u8() % 5 + 1).expect("level is always in 1..=5")
    }
}

/// Model direction decided 2026-12-29: a lightweight integrated
/// denoise + upscale model (SAFMN/SPAN class, INT8) is the primary
/// target. Real-CUGAN remains only as an M1 measurement reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelProfile {
    Lightweight,
    RealCuganReference,
}

impl Default for ModelProfile {
    fn default() -> Self {
        Self::Lightweight
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

impl Resolution {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub fn pixels(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub mode: Mode,
    pub input: Resolution,
    pub output: Resolution,
    pub display_refresh_hz: u32,
    pub fps_cap: u32,
    pub denoise_enabled: bool,
    pub denoise_level: DenoiseLevel,
    pub model_profile: ModelProfile,
}

impl Default for Settings {
    /// Defaults for the current development machine:
    /// Intel Core Ultra 7 258V, 2880x1800 display at 120 Hz.
    fn default() -> Self {
        Self {
            mode: Mode::Game,
            input: Resolution::new(1440, 900),
            output: Resolution::new(2880, 1800),
            display_refresh_hz: 120,
            fps_cap: 60,
            denoise_enabled: true,
            denoise_level: Mode::Game.default_denoise_level(),
            model_profile: ModelProfile::default(),
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if self.input.width == 0 || self.input.height == 0 {
            return Err("input resolution must not be zero".to_string());
        }
        if self.output.width == 0 || self.output.height == 0 {
            return Err("output resolution must not be zero".to_string());
        }
        if self.fps_cap == 0 {
            return Err("fps cap must not be zero".to_string());
        }
        if self.display_refresh_hz != 0 && self.display_refresh_hz % self.fps_cap != 0 {
            // Not fatal for the verification app, but frame pacing is
            // cleaner when the cap divides the refresh rate (30/40/60 at 120 Hz).
            return Err(format!(
                "fps cap {} does not divide refresh rate {} Hz",
                self.fps_cap, self.display_refresh_hz
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denoise_levels_cycle() {
        assert_eq!(DenoiseLevel::Level5.next(), DenoiseLevel::Level1);
        assert_eq!(DenoiseLevel::from_u8(0), None);
        assert!((DenoiseLevel::Level3.strength() - 0.6).abs() < f32::EPSILON);
    }

    #[test]
    fn real_cugan_mapping_covers_five_levels() {
        assert_eq!(DenoiseLevel::Level1.real_cugan_variant(), "no-denoise");
        assert_eq!(DenoiseLevel::Level2.real_cugan_variant(), "conservative");
        assert_eq!(DenoiseLevel::Level5.real_cugan_variant(), "denoise3x");
    }

    #[test]
    fn default_settings_are_valid() {
        assert!(Settings::default().validate().is_ok());
    }
}

/// How AI inference is scheduled against the frame budget.
///
/// Even when inference cannot sustain the target fps, the display rate is
/// protected by GPU-side warp / spatial upscale, and AI quality is applied
/// to as many frames as the budget allows (graceful degradation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityTier {
    /// AI on every frame.
    FullAi,
    /// AI every 2nd frame, motion-compensated warp in between.
    AiEvery2,
    /// AI every 3rd frame, warp + tile cache in between.
    AiEvery3,
    /// AI every 4th frame, warp + tile cache in between.
    AiEvery4,
    /// No AI; GPU spatial upscale + sharpen only.
    SpatialOnly,
}

impl QualityTier {
    /// Frames between AI inferences (0 = AI disabled).
    pub fn ai_interval(self) -> u32 {
        match self {
            Self::FullAi => 1,
            Self::AiEvery2 => 2,
            Self::AiEvery3 => 3,
            Self::AiEvery4 => 4,
            Self::SpatialOnly => 0,
        }
    }

    /// Pick a tier from measured inference time and the fps cap.
    /// Keeps a 15% headroom so jitter does not immediately drop frames.
    pub fn for_inference_ms(inference_ms: f32, fps_cap: u32) -> Self {
        if fps_cap == 0 || !inference_ms.is_finite() || inference_ms <= 0.0 {
            return Self::SpatialOnly;
        }
        let budget_ms = 1000.0 / fps_cap as f32 * 0.85;
        let ratio = inference_ms / budget_ms;
        if ratio <= 1.0 {
            Self::FullAi
        } else if ratio <= 2.0 {
            Self::AiEvery2
        } else if ratio <= 3.0 {
            Self::AiEvery3
        } else if ratio <= 4.0 {
            Self::AiEvery4
        } else {
            Self::SpatialOnly
        }
    }
}

#[cfg(test)]
mod quality_tier_tests {
    use super::*;

    #[test]
    fn tier_follows_inference_budget() {
        // 60 fps budget with headroom is about 14.2 ms.
        assert_eq!(QualityTier::for_inference_ms(10.0, 60), QualityTier::FullAi);
        assert_eq!(QualityTier::for_inference_ms(25.0, 60), QualityTier::AiEvery2);
        assert_eq!(QualityTier::for_inference_ms(40.0, 60), QualityTier::AiEvery3);
        assert_eq!(QualityTier::for_inference_ms(55.0, 60), QualityTier::AiEvery4);
        assert_eq!(QualityTier::for_inference_ms(200.0, 60), QualityTier::SpatialOnly);
        assert_eq!(QualityTier::AiEvery4.ai_interval(), 4);
    }
}

/// Tray menu model shared by the verification app and the future
/// resident app. The shell renders this; state changes apply from
/// the next frame and are saved to the per-app profile.
#[derive(Debug, Clone, PartialEq)]
pub struct TrayMenuState {
    pub enabled: bool,
    /// AI AUTO: mode, denoise level, fps cap and degradation tier
    /// are chosen automatically. Manual changes override per item.
    pub ai_auto: bool,
    /// AI load reduction: cap the inference budget to limit heat,
    /// power draw and fan noise, at the cost of update frequency.
    pub ai_load_reduction: bool,
    /// Opt-in sharing of learning data (statistics / codebook /
    /// adapter updates, never raw frames). Default off; refusing
    /// must not degrade local features.
    pub share_learning_data: bool,
    pub recording: bool,
    pub target_window: Option<String>,
    pub mode: Mode,
    pub denoise_enabled: bool,
    pub denoise_level: DenoiseLevel,
    pub fps_cap: u32,
    pub show_stats: bool,
}

impl TrayMenuState {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            enabled: true,
            ai_auto: false,
            ai_load_reduction: false,
            share_learning_data: false,
            recording: false,
            target_window: None,
            mode: settings.mode,
            denoise_enabled: settings.denoise_enabled,
            denoise_level: settings.denoise_level,
            fps_cap: settings.fps_cap,
            show_stats: false,
        }
    }

    /// Left click toggles enable/disable.
    pub fn toggle_enabled(&mut self) {
        self.enabled = !self.enabled;
    }
}

/// Learning-database epoch: entries are deduplicated by content
/// hash and only deltas since the epoch date are kept. At each
/// version up the database is re-aggregated, a new epoch date is
/// set, and the image-quality / load balance defaults are updated
/// from accumulated statistics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearningDbEpoch {
    /// ISO date (YYYY-MM-DD) of the baseline.
    pub baseline_date: String,
    pub version: String,
}
