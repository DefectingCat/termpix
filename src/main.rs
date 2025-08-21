use anyhow::{Context, anyhow};
use clap::Parser;
use ffmpeg_next::{format::input, media::Type};

mod cli;

fn main() -> anyhow::Result<()> {
    let args = cli::Args::parse();

    ffmpeg_next::init().with_context(|| "Failed to initialize ffmpeg")?;

    // open video file
    let mut ictx = input(&args.input).with_context(|| "Failed to open input file")?;
    let input = ictx
        .streams()
        .best(Type::Video)
        .ok_or(anyhow!("No video stream found"))?;

    println!("Hello, world!");
    Ok(())
}
