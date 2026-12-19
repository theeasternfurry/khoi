use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Duration;

use iced::futures::channel::mpsc::Sender;
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::{Color, Element, Subscription, Task};

pub mod bars;
pub mod circle;

use crate::app::Message;

/// Số dải tần FFT
pub const BANDS: usize = 32;

#[derive(Debug, Clone)]
pub struct Visualizer {
    /// Giá trị 0.0..=1.0 cho từng dải
    pub bands: [f32; BANDS],
    /// Bật/tắt vòng tròn thay vì cột
    pub circular: bool,
}

impl Default for Visualizer {
    fn default() -> Self {
        Self {
            bands: [0.0; BANDS],
            circular: false,
        }
    }
}

impl Visualizer {
    pub fn toggle_mode(&mut self) {
        self.circular = !self.circular;
    }
}

pub fn subscription(_v: &Visualizer) -> Subscription<Message> {
    Subscription::run(cava_stream)
}

fn cava_stream() -> impl Stream<Item = Message> {
    iced::stream::channel(16, |mut out: Sender<Message>| async move {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded::<[f32; BANDS]>();

        // Thread riêng đọc stdout của cava (blocking).
        // Nếu cava chưa chạy được hoặc thoát (ví dụ khởi động cùng session khi
        // PipeWire chưa sẵn sàng) thì thử lại sau vài giây.
        std::thread::spawn(move || {
            let Some(dir) = crate::theme::config_dir() else {
                return;
            };
            let conf = dir.join("cava.conf");

            while !tx.is_closed() {
                match Command::new("cava")
                    .arg("-p")
                    .arg(&conf)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    Ok(mut child) => {
                        if let Some(stdout) = child.stdout.take() {
                            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                                let mut bands = [0.0f32; BANDS];
                                for (i, v) in line
                                    .split(';')
                                    .filter(|s| !s.is_empty())
                                    .take(BANDS)
                                    .enumerate()
                                {
                                    bands[i] =
                                        (v.parse::<f32>().unwrap_or(0.0) / 1000.0).clamp(0.0, 1.0);
                                }
                                if tx.unbounded_send(bands).is_err() {
                                    let _ = child.kill();
                                    let _ = child.wait();
                                    return;
                                }
                            }
                        }
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                    Err(err) => {
                        eprintln!("khoi: không chạy được cava ({err}); config: {conf:?}");
                    }
                }

                std::thread::sleep(Duration::from_secs(2));
            }
        });

        while let Some(bands) = rx.next().await {
            let _ = out.send(Message::Bands(bands)).await;
        }
    })
}

pub fn update(visualizer: &mut Visualizer, message: Message) -> Task<Message> {
    match message {
        Message::Bands(bands) => {
            visualizer.bands = bands;
            Task::none()
        }
        Message::ToggleVisualizerMode => {
            visualizer.toggle_mode();
            Task::none()
        }
        _ => Task::none(),
    }
}

pub fn view<'a>(visualizer: &'a Visualizer, color: Color) -> Element<'a, Message> {
    if visualizer.circular {
        circle::view(visualizer, color)
    } else {
        bars::view(visualizer, color)
    }
}
