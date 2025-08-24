use std::io;
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail};
use clap::Parser;
use ffmpeg_next::format::Pixel;
use ffmpeg_next::util::frame::Video;
use ffmpeg_next::{format::input, media::Type};
use image::DynamicImage;

mod cli;

/// 终端默认宽度
const DEFAULT_WIDTH: u32 = 80;
/// 终端默认高度
const DEFAULT_HEIGHT: u32 = 24;
// 字符集，从暗到亮
const ASCII_CHARS: &str = " .,:;ox%#@";

fn main() -> anyhow::Result<()> {
    let args = cli::Args::parse();

    ffmpeg_next::init().with_context(|| "Failed to initialize ffmpeg")?;

    // open video file
    let mut ictx = input(&args.input).with_context(|| "Failed to open input file")?;
    let input = ictx
        .streams()
        .best(Type::Video)
        .ok_or(anyhow!("No video stream found"))?;
    let video_stream_index = input.index();
    dbg!(video_stream_index);

    // decode
    let codec = ffmpeg_next::codec::context::Context::from_parameters(input.parameters())
        .with_context(|| "Failed to create codec context")?;
    let mut decoder = codec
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

    // handle video frames
    let mut frame_count = 0;
    let mut last_frame_time = Instant::now();

    for (stream, packet) in ictx.packets() {
        // 跳过非视频流
        if stream.index() != video_stream_index {
            continue;
        }

        // 发送帧到解码器
        decoder
            .send_packet(&packet)
            .with_context(|| "Failed to send packet")?;

        let mut decoded = Video::empty();
        // 处理解码器返回的帧
        while decoder.receive_frame(&mut decoded).is_ok() {
            // 计算需要等待的时间以维持正确的帧率
            let elapsed = last_frame_time.elapsed();
            if elapsed < frame_duration {
                std::thread::sleep(frame_duration - elapsed);
            }
            last_frame_time = Instant::now();

            let format = decoded.format();
            let ascii_frame = match format {
                Pixel::YUV420P | Pixel::YUV422P | Pixel::YUV444P | Pixel::YUV444P9 => {
                    yuv_to_ascii(&decoded, target_width, target_height)
                        .with_context(|| "Failed to convert frame to ascii")?
                }
                Pixel::RGB24 => rgb_to_ascii(&decoded, target_width, target_height)
                    .with_context(|| "Failed to convert frame to ascii")?,
                _ => bail!("Input frame is not YUV4"),
            };

            // let ascii_frame = yuv_to_ascii(&decoded, target_width, target_height)
            //     .with_context(|| "Failed to convert frame to ascii")?;
            clear_terminal().with_context(|| "Failed to clear terminal")?;
            // println!(
            //     "视频帧: {}, 尺寸: {}x{}",
            //     frame_count, target_width, target_height
            // );
            println!("{}", ascii_frame);

            frame_count += 1;

            // 检查用户输入
            // if check_for_quit().with_context(|| "Failed to check for quit")? {
            //     println!("Quit");
            //     return Ok(());
            // }
        }
    }

    println!("Done, Total freams: {}", frame_count);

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

/// 转换为 ascii
fn rgb_to_ascii(frame: &Video, width: u32, height: u32) -> anyhow::Result<String> {
    use ffmpeg_next::format::Pixel;
    use ffmpeg_next::software::scaling::{context::Context, flag::Flags};
    use image::{GenericImageView, Pixel as imagePixel};
    use rayon::prelude::*;

    let mut rbg_frame = Video::empty();

    // 创建转换器上下文
    let mut converter = Context::get(
        frame.format(),
        frame.width(),
        frame.height(),
        Pixel::RGB24,
        frame.width(),
        frame.height(),
        Flags::BILINEAR,
    )
    .with_context(|| "Failed to create converter")?;

    // 转换为 RGB
    converter
        .run(frame, &mut rbg_frame)
        .with_context(|| "Failed to convert frame to RGB")?;

    // 转换为 image 可处理的格式
    let data = rbg_frame.data(0);
    let image = DynamicImage::ImageRgb8(
        image::RgbImage::from_raw(rbg_frame.width(), rbg_frame.height(), data.to_vec())
            .ok_or(anyhow!("Failed to convert frame to RGB"))?,
    );

    // 调整图像大小
    let resized = image.resize_exact(width, height, image::imageops::FilterType::Nearest);

    // 使用 rayon 处理每一行
    let rows: Vec<String> = (0..height)
        .into_par_iter()
        .map(|y| {
            let mut row = String::with_capacity(width as usize);
            for x in 0..width {
                let pixel = resized.get_pixel(x, y);
                // let (r, g, b, _) = pixel.channels4();
                let channels = pixel.channels();
                let r = *channels.first().unwrap_or(&0);
                let g = *channels.get(1).unwrap_or(&0);
                let b = *channels.get(2).unwrap_or(&0);

                // 计算灰度值
                let gray = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) as u8;

                // 将灰度值映射到字符集
                let char_index = (gray as f32 / 255.0 * (ASCII_CHARS.len() - 1) as f32) as u8;
                let ascii_char = ASCII_CHARS.chars().nth(char_index as usize).unwrap_or(' ');

                row.push(ascii_char);
            }
            row
        })
        .collect();

    // 添加换行符
    Ok(rows.join("\n"))
}

fn clear_terminal() -> io::Result<()> {
    use std::io::{self, Write};

    print!("{}", termion::clear::All);
    // print!("{}", termion::cursor::Goto(1, 1));
    io::stdout().flush()
}

/// 直接处理 YUV
fn yuv_to_ascii(frame: &Video, width: u32, height: u32) -> anyhow::Result<String> {
    use ffmpeg_next::format::Pixel;
    use ffmpeg_next::software::scaling::{context::Context, flag::Flags};
    use rayon::prelude::*;

    // 确保输入帧是YUV格式（大多数视频都是YUV编码）
    let format = frame.format();
    match format {
        Pixel::YUV420P | Pixel::YUV422P | Pixel::YUV444P | Pixel::YUV444P9 => {}
        _ => bail!("Input frame is not YUV4"),
    }

    // 创建缩放上下文，直接缩放到目标尺寸（保持YUV格式）
    let mut scaler = Context::get(
        format,
        frame.width(),
        frame.height(),
        format, // 输出格式保持与输入一致（YUV）
        width,
        height,
        Flags::BILINEAR,
    )?;

    // 缩放帧到目标尺寸
    let mut scaled_frame = Video::empty();
    scaler.run(frame, &mut scaled_frame)?;

    // 提取Y通道（亮度信息）
    let y_plane = scaled_frame.data(0); // YUV格式中第一个平面通常是Y通道
    let y_stride = scaled_frame.stride(0); // 每行字节数
    let width = scaled_frame.width() as usize;
    let height = scaled_frame.height() as usize;

    // 并行处理每行的亮度数据
    let rows: Vec<String> = (0..height)
        .into_par_iter()
        .map(|y| {
            let mut row = String::with_capacity(width);
            // 计算当前行在Y平面中的起始位置
            let row_start = y * y_stride;

            for x in 0..width {
                // 获取Y通道值（亮度）
                let y_value = y_plane[row_start + x];

                // 直接使用亮度值映射到字符集（无需RGB转灰度）
                let char_index = (y_value as f32 / 255.0 * (ASCII_CHARS.len() - 1) as f32) as usize;
                let ascii_char = ASCII_CHARS.chars().nth(char_index).unwrap_or(' ');

                row.push(ascii_char);
            }
            row
        })
        .collect();

    Ok(rows.join("\n"))
}
