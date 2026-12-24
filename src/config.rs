//! Config của khoi: ~/.config/khoi/khoi.conf
//!
//! Định dạng `khoa = gia_tri`, mỗi dòng một khóa, dòng bắt đầu bằng `#` là chú thích.
//!
//! ```text
//! visualizer = bars     # bars | circle
//! marquee = right-to-left  # right-to-left | left-to-right
//! ```

use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::now_playing::MarqueeDirection;
use crate::theme::config_dir;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Config {
    /// true = vòng tròn, false = cột
    pub circular: bool,
    /// Chiều chữ bài hát chạy ngang
    pub marquee: MarqueeDirection,
}

impl Config {
    pub fn load() -> Self {
        let mut config = Self::default();

        let Some(text) = path().and_then(|p| fs::read_to_string(p).ok()) else {
            return config;
        };

        for line in text.lines() {
            // Bỏ chú thích cuối dòng
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };

            match (key.trim(), value.trim().to_ascii_lowercase().as_str()) {
                ("visualizer", "circle" | "circular") => config.circular = true,
                ("visualizer", "bars" | "bar") => config.circular = false,
                ("marquee", "right-to-left" | "rtl" | "left") => {
                    config.marquee = MarqueeDirection::RightToLeft;
                }
                ("marquee", "left-to-right" | "ltr" | "right") => {
                    config.marquee = MarqueeDirection::LeftToRight;
                }
                _ => {}
            }
        }

        config
    }
}

fn path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("khoi.conf"))
}

/// Thời điểm file config được sửa lần cuối.
pub fn modified() -> Option<SystemTime> {
    fs::metadata(path()?).ok()?.modified().ok()
}
