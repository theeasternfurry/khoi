use std::path::Path;
use std::time::SystemTime;

use sysinfo::{Disks, System};

use crate::config::{self, Config};
use crate::now_playing::NowPlaying;
use crate::theme::{self, Colors};
use crate::visualizer::Visualizer;

const GIB: f64 = 1_073_741_824.0;

#[derive(Debug, Clone, Copy)]
pub struct Usage {
    pub used_gib: f64,
    pub total_gib: f64,
}

impl Usage {
    fn from_bytes(used: u64, total: u64) -> Self {
        Self {
            used_gib: used as f64 / GIB,
            total_gib: total as f64 / GIB,
        }
    }

    pub fn percent(&self) -> f64 {
        if self.total_gib > 0.0 {
            self.used_gib / self.total_gib * 100.0
        } else {
            0.0
        }
    }
}

pub struct Model {
    system: System,
    disks: Disks,
    pub visualizer: Visualizer,
    pub now_playing: NowPlaying,
    pub colors: Colors,
    colors_modified: Option<SystemTime>,
    config_modified: Option<SystemTime>,
}

impl Model {
    pub fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_usage();
        system.refresh_memory();

        let config = Config::load();

        Self {
            system,
            disks: Disks::new_with_refreshed_list(),
            visualizer: Visualizer {
                circular: config.circular,
                ..Visualizer::default()
            },
            now_playing: NowPlaying::new(config.marquee),
            colors: Colors::load(),
            colors_modified: theme::modified(),
            config_modified: config::modified(),
        }
    }

    pub fn refresh(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.disks.refresh(true);
        self.reload_colors_if_changed();
        self.reload_config_if_changed();
    }

    /// Đọc lại ~/.config/khoi/khoi.conf khi file đổi.
    fn reload_config_if_changed(&mut self) {
        let modified = config::modified();
        if modified != self.config_modified {
            self.config_modified = modified;
            let config = Config::load();
            self.visualizer.circular = config.circular;
            self.now_playing.set_direction(config.marquee);
        }
    }

    /// Noctalia ghi lại file màu mỗi khi đổi wallpaper / theme.
    fn reload_colors_if_changed(&mut self) {
        let modified = theme::modified();
        if modified != self.colors_modified {
            self.colors_modified = modified;
            self.colors = Colors::load();
        }
    }

    pub fn cpu_percent(&self) -> f32 {
        self.system.global_cpu_usage()
    }

    pub fn cpu_count(&self) -> usize {
        self.system.cpus().len()
    }

    pub fn memory(&self) -> Usage {
        Usage::from_bytes(self.system.used_memory(), self.system.total_memory())
    }

    pub fn swap(&self) -> Usage {
        Usage::from_bytes(self.system.used_swap(), self.system.total_swap())
    }

    pub fn disk(&self) -> Option<Usage> {
        let list = self.disks.list();
        let disk = list
            .iter()
            .find(|disk| disk.mount_point() == Path::new("/"))
            .or_else(|| list.first())?;

        let total = disk.total_space();
        let used = total.saturating_sub(disk.available_space());

        Some(Usage::from_bytes(used, total))
    }
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}
