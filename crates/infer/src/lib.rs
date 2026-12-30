//! Inference: integrated denoise + upscale model on the Intel NPU.
//!
//! Product path (planned): ONNX Runtime + OpenVINO Execution Provider,
//! Intel Copilot+ PCs only, no CPU fallback.
//!
//! This skeleton provides a CPU stub upscaler so the pipeline, UI, and
//! benchmark harness can be verified before the model is wired in.
//! The stub is *not* a quality reference.

use config::Settings;
use frame::RgbaFrame;
use std::time::{Duration, Instant};

pub trait Upscaler {
    /// Denoise (per settings) and upscale `input` into `output`.
    /// `output` is a pooled buffer and is resized in place.
    fn process(&mut self, input: &RgbaFrame, output: &mut RgbaFrame, settings: &Settings)
        -> Result<(), String>;

    fn name(&self) -> &'static str;
}

/// Nearest-neighbour upscale with an optional light box-blur denoise.
/// Exists only to exercise the pipeline end to end.
pub struct StubUpscaler {
    scratch: Vec<u8>,
}

impl StubUpscaler {
    pub fn new() -> Self {
        Self { scratch: Vec::new() }
    }
}

impl Default for StubUpscaler {
    fn default() -> Self {
        Self::new()
    }
}

impl Upscaler for StubUpscaler {
    fn process(
        &mut self,
        input: &RgbaFrame,
        output: &mut RgbaFrame,
        settings: &Settings,
    ) -> Result<(), String> {
        let (iw, ih) = (input.width as usize, input.height as usize);
        let (ow, oh) = (settings.output.width as usize, settings.output.height as usize);
        if iw == 0 || ih == 0 {
            return Err("input frame is empty".to_string());
        }

        // Optional light denoise on the input, blended by level strength.
        // `scratch` keeps its capacity between frames (no steady-state alloc).
        let source: &[u8] = if settings.denoise_enabled {
            self.scratch.resize(input.pixels.len(), 0);
            let blend = settings.denoise_level.strength() * 0.5;
            for y in 0..ih {
                for x in 0..iw {
                    let i = (y * iw + x) * 4;
                    for c in 0..3 {
                        let mut sum = 0u32;
                        let mut count = 0u32;
                        for dy in -1i32..=1 {
                            for dx in -1i32..=1 {
                                let sx = x as i32 + dx;
                                let sy = y as i32 + dy;
                                if sx >= 0 && sy >= 0 && (sx as usize) < iw && (sy as usize) < ih {
                                    sum += u32::from(
                                        input.pixels[((sy as usize) * iw + sx as usize) * 4 + c],
                                    );
                                    count += 1;
                                }
                            }
                        }
                        let blurred = sum as f32 / count as f32;
                        let original = f32::from(input.pixels[i + c]);
                        self.scratch[i + c] =
                            (original + (blurred - original) * blend).clamp(0.0, 255.0) as u8;
                    }
                    self.scratch[i + 3] = input.pixels[i + 3];
                }
            }
            &self.scratch
        } else {
            &input.pixels
        };

        output.resize(settings.output.width, settings.output.height);
        for y in 0..oh {
            let sy = y * ih / oh;
            for x in 0..ow {
                let sx = x * iw / ow;
                let si = (sy * iw + sx) * 4;
                let di = (y * ow + x) * 4;
                output.pixels[di..di + 4].copy_from_slice(&source[si..si + 4]);
            }
        }
        output.sequence = input.sequence;
        output.captured_at = input.captured_at;
        Ok(())
    }

    fn name(&self) -> &'static str {
        "stub (CPU nearest-neighbour, verification only)"
    }
}

/// Placeholder for the real NPU path. Wiring this up is the M1 milestone:
/// load the integrated model with ONNX Runtime + OpenVINO EP and confirm
/// the Intel NPU is the device actually executing it.
pub struct OpenVinoUpscaler {
    _private: (),
}

impl OpenVinoUpscaler {
    pub fn new() -> Result<Self, String> {
        Err("OpenVINO NPU path is not implemented yet (M1 milestone)".to_string())
    }
}

#[derive(Debug, Clone)]
pub struct BenchmarkResult {
    pub frames: u32,
    pub average: Duration,
    pub p95: Duration,
    pub max: Duration,
}

impl BenchmarkResult {
    pub fn fps(&self) -> f64 {
        if self.average.is_zero() {
            0.0
        } else {
            1.0 / self.average.as_secs_f64()
        }
    }
}

/// Run `process` repeatedly on a fixed input and summarise timings.
pub fn benchmark(
    upscaler: &mut dyn Upscaler,
    input: &RgbaFrame,
    settings: &Settings,
    frames: u32,
) -> Result<BenchmarkResult, String> {
    let mut output = RgbaFrame::new(settings.output.width, settings.output.height);
    // Warm-up so first-run effects do not pollute the numbers.
    upscaler.process(input, &mut output, settings)?;

    let mut samples = Vec::with_capacity(frames as usize);
    for _ in 0..frames {
        let start = Instant::now();
        upscaler.process(input, &mut output, settings)?;
        samples.push(start.elapsed());
    }
    samples.sort();
    let total: Duration = samples.iter().sum();
    let average = total / frames.max(1);
    let p95 = samples[((frames as usize) * 95 / 100).min(samples.len() - 1)];
    let max = *samples.last().unwrap_or(&Duration::ZERO);
    Ok(BenchmarkResult {
        frames,
        average,
        p95,
        max,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use config::Resolution;

    #[test]
    fn stub_upscales_to_output_size() {
        let settings = Settings {
            input: Resolution::new(4, 4),
            output: Resolution::new(8, 8),
            ..Settings::default()
        };
        let input = RgbaFrame::new(4, 4);
        let mut output = RgbaFrame::new(1, 1);
        StubUpscaler::new()
            .process(&input, &mut output, &settings)
            .expect("stub process");
        assert_eq!((output.width, output.height), (8, 8));
        assert_eq!(output.pixels.len(), 8 * 8 * 4);
    }
}
