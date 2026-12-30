//! Presentation boundary.
//!
//! The verification app shows input/output previews in a normal window.
//! The future resident app will show a click-through overlay instead.
//! Both implement this trait so the core pipeline does not change.

use frame::RgbaFrame;

pub trait Presenter {
    fn present(&mut self, frame: &RgbaFrame) -> Result<(), String>;
}

/// Discards frames but counts them. Used by the CLI skeleton and tests.
#[derive(Default)]
pub struct NullPresenter {
    pub presented: u64,
    pub last_sequence: Option<u64>,
}

impl Presenter for NullPresenter {
    fn present(&mut self, frame: &RgbaFrame) -> Result<(), String> {
        self.presented += 1;
        self.last_sequence = Some(frame.sequence);
        Ok(())
    }
}

// TODO(M2/M3): window preview presenter (DirectX swap chain via the
// `windows` crate, or an egui/wgpu shell). Keep `unsafe` inside this crate.
