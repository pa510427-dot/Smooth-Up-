//! Frame sources for the verification app.
//!
//! Planned sources:
//! 1. Window capture via Windows Graphics Capture (main path, Windows only)
//! 2. Video / still image files (reproducible quality checks)
//! 3. Generated test patterns (controlled resolution and noise)
//!
//! This skeleton implements the test-pattern source and leaves the
//! Windows capture path as a clearly marked stub.

use frame::RgbaFrame;

pub trait FrameSource {
    fn next_frame(&mut self, frame: &mut RgbaFrame) -> Result<bool, String>;
}

/// Deterministic gradient + moving block + pseudo-noise pattern.
/// Useful for checking scaling, denoise strength, and frame pacing
/// without depending on a real game or video.
pub struct TestPatternSource {
    sequence: u64,
    noise_amount: u8,
}

impl TestPatternSource {
    pub fn new(noise_amount: u8) -> Self {
        Self {
            sequence: 0,
            noise_amount,
        }
    }
}

impl FrameSource for TestPatternSource {
    fn next_frame(&mut self, frame: &mut RgbaFrame) -> Result<bool, String> {
        let (w, h) = (frame.width as usize, frame.height as usize);
        let block_x = ((self.sequence as usize) * 8) % w.max(1);
        let mut state = 0x9e37_79b9u32 ^ (self.sequence as u32).wrapping_mul(0x85eb_ca6b);

        for y in 0..h {
            for x in 0..w {
                // Cheap deterministic pseudo-noise (xorshift32).
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                let noise = ((state >> 24) as i16 - 128) * i16::from(self.noise_amount) / 128;

                let in_block = x >= block_x && x < block_x + w / 8 && y > h / 3 && y < 2 * h / 3;
                let (r, g, b): (u8, u8, u8) = if in_block {
                    (240, 200, 40)
                } else {
                    (
                        (x * 255 / w.max(1)) as u8,
                        (y * 255 / h.max(1)) as u8,
                        128,
                    )
                };
                let i = (y * w + x) * 4;
                frame.pixels[i] = (i16::from(r) + noise).clamp(0, 255) as u8;
                frame.pixels[i + 1] = (i16::from(g) + noise).clamp(0, 255) as u8;
                frame.pixels[i + 2] = (i16::from(b) + noise).clamp(0, 255) as u8;
                frame.pixels[i + 3] = 255;
            }
        }
        frame.sequence = self.sequence;
        frame.captured_at = std::time::Instant::now();
        self.sequence += 1;
        Ok(true)
    }
}

/// Stub for Windows Graphics Capture. To be implemented with the
/// `windows` crate (windows-rs) behind `#[cfg(windows)]`, keeping all
/// `unsafe` COM interop inside this crate.
pub struct WindowCaptureSource {
    _private: (),
}

impl WindowCaptureSource {
    pub fn new() -> Result<Self, String> {
        Err("window capture is not implemented yet (M2 milestone)".to_string())
    }
}
