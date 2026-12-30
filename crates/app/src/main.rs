//! Verification app entry point — First Preview v0.0.1.
//!
//! Current form: a small CLI that runs the test-pattern source through
//! the stub upscaler and prints metrics, plus a benchmark mode. The
//! windowed preview UI replaces `main`'s loop in the M2/M3 milestones
//! while reusing the same crates.
//!
//! Usage:
//!   app                 run 30 test-pattern frames and print metrics
//!   app --benchmark     benchmark the upscaler at the default settings
//!   app --denoise 3     set denoise level (1..=5)
//!   app --no-denoise    disable denoise
//!   app --preview DIR   write input/output preview images (PPM) and metrics

use capture::{FrameSource, TestPatternSource};
use config::{DenoiseLevel, Settings};
use frame::{BufferPool, RgbaFrame};
use infer::{benchmark, StubUpscaler, Upscaler};
use present::{NullPresenter, Presenter};
use std::time::Instant;

fn parse_settings(args: &[String]) -> Result<(Settings, bool, Option<String>), String> {
    let mut settings = Settings::default();
    let mut run_benchmark = false;
    let mut preview_dir: Option<String> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--benchmark" => run_benchmark = true,
            "--preview" => {
                preview_dir = Some(
                    iter.next()
                        .ok_or("--preview needs an output directory")?
                        .clone(),
                );
            }
            "--no-denoise" => settings.denoise_enabled = false,
            "--denoise" => {
                let value = iter.next().ok_or("--denoise needs a level 1..=5")?;
                let level: u8 = value.parse().map_err(|_| "invalid denoise level")?;
                settings.denoise_level =
                    DenoiseLevel::from_u8(level).ok_or("denoise level must be 1..=5")?;
                settings.denoise_enabled = true;
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    settings.validate()?;
    Ok((settings, run_benchmark, preview_dir))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (settings, run_benchmark, preview_dir) = parse_settings(&args)?;

    println!("SmoothUp — First Preview v0.0.1 (Built with Muse)");
    println!(
        "input {}x{} -> output {}x{} @ {} Hz, fps cap {}",
        settings.input.width,
        settings.input.height,
        settings.output.width,
        settings.output.height,
        settings.display_refresh_hz,
        settings.fps_cap
    );
    println!(
        "denoise: {} (level {})",
        if settings.denoise_enabled { "on" } else { "off" },
        settings.denoise_level.as_u8()
    );

    let mut source = TestPatternSource::new(24);
    let mut input = RgbaFrame::new(settings.input.width, settings.input.height);
    source.next_frame(&mut input)?;

    let mut upscaler = StubUpscaler::new();
    println!("upscaler: {}", upscaler.name());

    if let Some(dir) = preview_dir {
        return run_preview(&settings, &mut source, &mut upscaler, &dir);
    }

    if run_benchmark {
        // Smaller frame count: the CPU stub is far slower than the NPU path.
        let result = benchmark(&mut upscaler, &input, &settings, 10)?;
        println!(
            "benchmark: {} frames, avg {:.2} ms ({:.1} fps), p95 {:.2} ms, max {:.2} ms",
            result.frames,
            result.average.as_secs_f64() * 1000.0,
            result.fps(),
            result.p95.as_secs_f64() * 1000.0,
            result.max.as_secs_f64() * 1000.0
        );
        return Ok(());
    }

    let pool = BufferPool::new(4, settings.output.width, settings.output.height);
    let mut presenter = NullPresenter::default();
    let frames = 30u64;
    let start = Instant::now();
    for _ in 0..frames {
        source.next_frame(&mut input)?;
        let Some(mut output) = pool.acquire() else {
            // Pool exhausted: drop the frame instead of allocating.
            continue;
        };
        upscaler.process(&input, &mut output, &settings)?;
        presenter.present(&output)?;
        pool.release(output);
    }
    let elapsed = start.elapsed();
    println!(
        "presented {} frames in {:.2} s ({:.1} fps, stub path)",
        presenter.presented,
        elapsed.as_secs_f64(),
        presenter.presented as f64 / elapsed.as_secs_f64()
    );
    Ok(())
}


fn write_ppm(path: &std::path::Path, frame: &RgbaFrame) -> Result<(), String> {
    use std::io::Write;
    let mut file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    write!(file, "P6\n{} {}\n255\n", frame.width, frame.height).map_err(|e| e.to_string())?;
    let mut rgb = Vec::with_capacity((frame.width as usize) * (frame.height as usize) * 3);
    for px in frame.pixels.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    file.write_all(&rgb).map_err(|e| e.to_string())?;
    Ok(())
}

fn run_preview(
    settings: &Settings,
    source: &mut TestPatternSource,
    upscaler: &mut StubUpscaler,
    dir: &str,
) -> Result<(), String> {
    let dir = std::path::Path::new(dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;

    let mut input = RgbaFrame::new(settings.input.width, settings.input.height);
    // Advance a few frames so the moving block is not at the edge.
    for _ in 0..10 {
        source.next_frame(&mut input)?;
    }
    let mut output = RgbaFrame::new(settings.output.width, settings.output.height);

    let start = Instant::now();
    upscaler.process(&input, &mut output, settings)?;
    let elapsed = start.elapsed();

    write_ppm(&dir.join("input.ppm"), &input)?;
    write_ppm(&dir.join("output.ppm"), &output)?;

    let metrics = format!(
        "SmoothUp - First Preview v0.0.1 (Built with Muse)\n\
         input: {}x{}\noutput: {}x{} @ {} Hz (fps cap {})\n\
         denoise: {} level {}\nupscaler: {}\n\
         single-frame process time: {:.2} ms\n",
        settings.input.width,
        settings.input.height,
        settings.output.width,
        settings.output.height,
        settings.display_refresh_hz,
        settings.fps_cap,
        if settings.denoise_enabled { "on" } else { "off" },
        settings.denoise_level.as_u8(),
        upscaler.name(),
        elapsed.as_secs_f64() * 1000.0
    );
    std::fs::write(dir.join("metrics.txt"), &metrics).map_err(|e| e.to_string())?;
    print!("{metrics}");
    println!("preview written to {}", dir.display());
    Ok(())
}
