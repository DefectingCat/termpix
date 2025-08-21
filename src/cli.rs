use clap::Parser;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Args {
    /// 视频文件路径
    #[arg(short, long)]
    pub input: String,

    /// 字符宽度（默认：终端宽度）
    #[arg(short, long)]
    pub width: Option<u32>,

    /// 字符高度（默认：终端高度）
    #[arg(short, long)]
    pub height: Option<u32>,

    /// 播放速度（例如：0.5=半速，2=两倍速）
    #[arg(short, long, default_value_t = 1.0)]
    pub speed: f64,
}
