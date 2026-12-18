//! Đọc màu do Noctalia xuất ra (qua user template) từ ~/.config/khoi/colors.conf.
//!
//! File có dạng `ten_mau=#rrggbb`, mỗi dòng một màu. Nếu file chưa có hoặc
//! thiếu màu nào thì dùng màu mặc định bên dưới.

use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use iced::Color;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    /// Nền của các khung (surface_container)
    pub surface_container: Color,
    /// Chữ chính (on_surface)
    pub on_surface: Color,
    /// Chữ phụ (on_surface_variant)
    pub on_surface_variant: Color,
    /// Viền khung (outline_variant)
    pub outline_variant: Color,
    /// Màu nhấn bình thường
    pub primary: Color,
    /// Màu khi mức dùng cao (>= 70%)
    pub tertiary: Color,
    /// Màu khi mức dùng rất cao (>= 90%)
    pub error: Color,
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            surface_container: Color::from_rgb8(0x1f, 0x1f, 0x2b),
            on_surface: Color::from_rgb8(0xe3, 0xe1, 0xec),
            on_surface_variant: Color::from_rgb8(0xa9, 0xa8, 0xb8),
            outline_variant: Color::from_rgb8(0x45, 0x46, 0x56),
            primary: Color::from_rgb8(0xb7, 0xc4, 0xff),
            tertiary: Color::from_rgb8(0xe8, 0xb9, 0xd4),
            error: Color::from_rgb8(0xff, 0xb4, 0xab),
        }
    }
}

impl Colors {
    pub fn load() -> Self {
        let mut colors = Self::default();

        let Some(text) = path().and_then(|p| fs::read_to_string(p).ok()) else {
            return colors;
        };

        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let Some(color) = parse_hex(value.trim()) else {
                continue;
            };

            match key.trim() {
                "surface_container" => colors.surface_container = color,
                "on_surface" => colors.on_surface = color,
                "on_surface_variant" => colors.on_surface_variant = color,
                "outline_variant" => colors.outline_variant = color,
                "primary" => colors.primary = color,
                "tertiary" => colors.tertiary = color,
                "error" => colors.error = color,
                _ => {}
            }
        }

        colors
    }
}

pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|dir| dir.join("khoi"))
}

fn path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("colors.conf"))
}

/// Thời điểm file màu được sửa lần cuối, dùng để biết khi nào cần đọc lại.
pub fn modified() -> Option<SystemTime> {
    fs::metadata(path()?).ok()?.modified().ok()
}

fn parse_hex(value: &str) -> Option<Color> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }

    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(Color::from_rgb8(byte(0)?, byte(2)?, byte(4)?))
}
