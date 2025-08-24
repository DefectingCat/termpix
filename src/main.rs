use std::time::Duration;

use anyhow::{Context, anyhow};
use clap::Parser;
use ffmpeg_next::{format::input, media::Type};

mod cli;

/// 终端默认宽度
const DEFAULT_WIDTH: u32 = 80;
/// 终端默认高度
const DEFAULT_HEIGHT: u32 = 24;

fn main() -> anyhow::Result<()> {
    let args = cli::Args::parse();

    ffmpeg_next::init().with_context(|| "Failed to initialize ffmpeg")?;

    // open video file
    let ictx = input(&args.input).with_context(|| "Failed to open input file")?;
    let input = ictx
        .streams()
        .best(Type::Video)
        .ok_or(anyhow!("No video stream found"))?;
    let video_stream_index = input.index();
    dbg!(video_stream_index);

    // decode
    let codec = ffmpeg_next::codec::context::Context::from_parameters(input.parameters())
        .with_context(|| "Failed to create codec context")?;
    let decoder = codec
        .decoder()
        .video()
        .with_context(|| "Failed to create decoder")?;

    // get video fps
    let fps = input.rate();
    let base_duration = if fps.0 == 0 {
        Duration::from_secs(40) // about 25 fps
    } else {
        Duration::from_secs_f64(1.0 / fps.0 as f64)
    };
    let frame_duration = base_duration.div_f64(args.speed);

    let (term_width, term_height) = get_term_size().unwrap_or((DEFAULT_WIDTH, DEFAULT_HEIGHT));
    let target_width = args.width.unwrap_or(term_width);
    let target_height = args.height.unwrap_or(term_height);
    dbg!(target_width, target_height);

    println!("Hello, world!");
    Ok(())
}

/// 获取终端尺寸
fn get_term_size() -> Option<(u32, u32)> {
    use termion::terminal_size;

    match terminal_size() {
        Ok((w, h)) => Some((w as u32, h as u32)),
        Err(err) => {
            eprintln!("Error getting terminal size: {err}");
            None
        }
    }
}
